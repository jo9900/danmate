//! A small RTMP client that can do one thing: publish a stream.
//! Written from Adobe's published RTMP 1.0 and AMF0 specifications.

use std::io::{self, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use socket2::SockRef;

const DEFAULT_PORT: u16 = 1935;
const HANDSHAKE_SIZE: usize = 1536;
const CONNECT_LIMIT: Duration = Duration::from_secs(8);
const ANSWER_LIMIT: Duration = Duration::from_secs(8);
/// A write that takes this long means the connection is gone.
const WRITE_LIMIT: Duration = Duration::from_secs(6);
const OUR_CHUNK_SIZE: usize = 60_000;
const DEFAULT_CHUNK_SIZE: usize = 128;
/// Larger than any answer a publisher gets; protects against nonsense sizes.
const MAX_ANSWER: usize = 1 << 20;
/// Tells the other side how much may be in flight between its confirmations.
const WINDOW: u32 = 2_500_000;
const FLASH_VERSION: &str = "FMLE/3.0 (compatible; StreamerPal)";

const SET_CHUNK_SIZE: u8 = 1;
const USER_CONTROL: u8 = 4;
const WINDOW_SIZE: u8 = 5;
const AUDIO: u8 = 8;
const VIDEO: u8 = 9;
const METADATA: u8 = 18;
const COMMAND: u8 = 20;

const PING_REQUEST: u16 = 6;
const PING_ANSWER: u16 = 7;

const CONTROL_CHANNEL: u8 = 2;
const COMMAND_CHANNEL: u8 = 3;
const MEDIA_CHANNEL: u8 = 4;

#[derive(Debug)]
pub enum RtmpError {
    /// The address cannot be used at all.
    BadAddress,
    Io(io::Error),
    /// The server answered and said no, for example to an outdated key.
    Refused(String),
}

impl From<io::Error> for RtmpError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

type Result<T> = std::result::Result<T, RtmpError>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaKind {
    Audio,
    Video,
}

/// Where to stream to. Its `Debug` output leaves out the key.
#[derive(Clone, PartialEq)]
pub struct Target {
    host: String,
    port: u16,
    app: String,
    base: String,
    key: String,
}

impl std::fmt::Debug for Target {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}", self.host, self.port)
    }
}

impl Target {
    /// `server` as in `rtmp://host[:port]/app/`; the key is sent on its own.
    pub fn new(server: &str, key: &str) -> Result<Self> {
        let rest = server.strip_prefix("rtmp://").ok_or(RtmpError::BadAddress)?;
        let (authority, app) = rest.split_once('/').ok_or(RtmpError::BadAddress)?;
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().map_err(|_| RtmpError::BadAddress)?),
            None => (authority, DEFAULT_PORT),
        };
        let app = app.trim_end_matches('/');
        if host.is_empty() || app.is_empty() || key.is_empty() {
            return Err(RtmpError::BadAddress);
        }
        Ok(Self {
            host: host.to_owned(),
            port,
            app: app.to_owned(),
            base: format!("rtmp://{authority}/{app}"),
            key: key.to_owned(),
        })
    }
}

pub struct StreamFacts {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_kbps: u32,
    pub audio_kbps: u32,
}

pub struct Publisher {
    writer: TcpStream,
    reader: ChunkReader<BufReader<TcpStream>>,
    stream_id: u32,
    buffer: Vec<u8>,
}

impl Publisher {
    /// Connects and returns once the server accepted the stream.
    /// `send_buffer` limits how much the system may queue out of sight.
    pub fn connect(target: &Target, send_buffer: usize) -> Result<Self> {
        let socket = open_socket(target, send_buffer)?;
        let mut writer = socket.try_clone()?;
        let mut reader = BufReader::new(socket);
        shake_hands(&mut writer, &mut reader)?;

        let mut publisher = Self { writer, reader: ChunkReader::new(reader), stream_id: 0, buffer: Vec::new() };
        publisher.announce(target)?;
        // From here on answers are only looked at when they are already there.
        Ok(publisher)
    }

    fn announce(&mut self, target: &Target) -> Result<()> {
        self.send(CONTROL_CHANNEL, SET_CHUNK_SIZE, 0, 0, &(OUR_CHUNK_SIZE as u32).to_be_bytes())?;
        self.send(CONTROL_CHANNEL, WINDOW_SIZE, 0, 0, &WINDOW.to_be_bytes())?;
        let connect = Amf::command("connect", 1.0)
            .object(&[
                ("app", Value::Text(&target.app)),
                ("type", Value::Text("nonprivate")),
                ("flashVer", Value::Text(FLASH_VERSION)),
                ("tcUrl", Value::Text(&target.base)),
            ])
            .0;
        self.send(COMMAND_CHANNEL, COMMAND, 0, 0, &connect)?;
        self.wait_for_result(1.0)?;

        let release = Amf::command("releaseStream", 2.0).null().text(&target.key).0;
        self.send(COMMAND_CHANNEL, COMMAND, 0, 0, &release)?;
        let prepare = Amf::command("FCPublish", 3.0).null().text(&target.key).0;
        self.send(COMMAND_CHANNEL, COMMAND, 0, 0, &prepare)?;
        let create = Amf::command("createStream", 4.0).null().0;
        self.send(COMMAND_CHANNEL, COMMAND, 0, 0, &create)?;
        self.stream_id = self.wait_for_result(4.0)?;

        let publish = Amf::command("publish", 5.0).null().text(&target.key).text("live").0;
        self.send(COMMAND_CHANNEL, COMMAND, 0, self.stream_id, &publish)?;
        self.wait_for_publish()
    }

    /// Waits for the answer to command `id` and returns the number in it, if any.
    fn wait_for_result(&mut self, id: f64) -> Result<u32> {
        let deadline = Instant::now() + ANSWER_LIMIT;
        loop {
            let Some(answer) = self.next_command(deadline)? else { continue };
            if answer.id != id {
                continue;
            }
            match answer.name.as_str() {
                "_result" => return Ok(answer.number.unwrap_or(0.0) as u32),
                "_error" => return Err(RtmpError::Refused(answer.code)),
                _ => {}
            }
        }
    }

    fn wait_for_publish(&mut self) -> Result<()> {
        let deadline = Instant::now() + ANSWER_LIMIT;
        loop {
            let Some(answer) = self.next_command(deadline)? else { continue };
            if answer.name == "onStatus" {
                return check_status(&answer);
            }
        }
    }

    fn next_command(&mut self, deadline: Instant) -> Result<Option<Command>> {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::from(io::ErrorKind::TimedOut).into());
        }
        let message = self.reader.next_message()?;
        self.handle(message)
    }

    /// Answers pings and hands back commands.
    fn handle(&mut self, message: Message) -> Result<Option<Command>> {
        match message.kind {
            USER_CONTROL if message.body.len() >= 6 && message.body[..2] == PING_REQUEST.to_be_bytes() => {
                let mut answer = PING_ANSWER.to_be_bytes().to_vec();
                answer.extend(&message.body[2..6]);
                self.send(CONTROL_CHANNEL, USER_CONTROL, 0, 0, &answer)?;
                Ok(None)
            }
            COMMAND => Ok(Command::parse(&message.body)),
            _ => Ok(None),
        }
    }

    /// Handles what the server sent in the meantime, without waiting for more.
    pub fn check_answers(&mut self) -> Result<()> {
        while self.reader.has_input()? {
            let message = self.reader.next_message()?;
            if let Some(command) = self.handle(message)?
                && command.name == "onStatus"
            {
                check_status(&command)?;
            }
        }
        Ok(())
    }

    pub fn send_facts(&mut self, facts: &StreamFacts) -> Result<()> {
        let body = Amf(Vec::new())
            .text("@setDataFrame")
            .text("onMetaData")
            .object(&[
                ("width", Value::Number(facts.width.into())),
                ("height", Value::Number(facts.height.into())),
                ("framerate", Value::Number(facts.fps.into())),
                ("videocodecid", Value::Number(7.0)),
                ("videodatarate", Value::Number(facts.video_kbps.into())),
                ("audiocodecid", Value::Number(10.0)),
                ("audiodatarate", Value::Number(facts.audio_kbps.into())),
                ("audiosamplerate", Value::Number(48_000.0)),
                ("audiosamplesize", Value::Number(16.0)),
                ("stereo", Value::Flag(true)),
                ("encoder", Value::Text("StreamerPal")),
            ])
            .0;
        self.send(MEDIA_CHANNEL, METADATA, 0, self.stream_id, &body)
    }

    pub fn send_media(&mut self, kind: MediaKind, time_ms: u32, body: &[u8]) -> Result<()> {
        let kind = if kind == MediaKind::Audio { AUDIO } else { VIDEO };
        self.send(MEDIA_CHANNEL, kind, time_ms, self.stream_id, body)
    }

    /// Tells the server that the stream ends here, as far as it still listens.
    pub fn close(mut self) {
        let end = Amf::command("deleteStream", 6.0).null().number(self.stream_id.into()).0;
        let _ = self.send(COMMAND_CHANNEL, COMMAND, 0, 0, &end);
        let _ = self.writer.shutdown(std::net::Shutdown::Write);
    }

    fn send(&mut self, channel: u8, kind: u8, time_ms: u32, stream_id: u32, body: &[u8]) -> Result<()> {
        self.buffer.clear();
        write_chunks(&mut self.buffer, channel, kind, time_ms, stream_id, body);
        self.writer.write_all(&self.buffer)?;
        Ok(())
    }
}

fn check_status(status: &Command) -> Result<()> {
    if status.code == "NetStream.Publish.Start" || status.level != "error" {
        return Ok(());
    }
    Err(RtmpError::Refused(status.code.clone()))
}

fn open_socket(target: &Target, send_buffer: usize) -> Result<TcpStream> {
    let mut last = RtmpError::BadAddress;
    for address in (target.host.as_str(), target.port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, CONNECT_LIMIT) {
            Ok(socket) => {
                socket.set_nodelay(true)?;
                socket.set_read_timeout(Some(ANSWER_LIMIT))?;
                socket.set_write_timeout(Some(WRITE_LIMIT))?;
                let _ = SockRef::from(&socket).set_send_buffer_size(send_buffer);
                return Ok(socket);
            }
            Err(error) => last = error.into(),
        }
    }
    Err(last)
}

fn shake_hands(writer: &mut TcpStream, reader: &mut impl Read) -> Result<()> {
    let mut hello = vec![0_u8; 1 + HANDSHAKE_SIZE];
    hello[0] = 3;
    rand::fill(&mut hello[9..]);
    writer.write_all(&hello)?;
    let mut answer = vec![0_u8; 1 + HANDSHAKE_SIZE];
    reader.read_exact(&mut answer)?;
    writer.write_all(&answer[1..])?;
    let mut echo = vec![0_u8; HANDSHAKE_SIZE];
    reader.read_exact(&mut echo)?;
    Ok(())
}

fn write_chunks(out: &mut Vec<u8>, channel: u8, kind: u8, time_ms: u32, stream_id: u32, body: &[u8]) {
    const EXTENDED: u32 = 0xFF_FFFF;
    let is_extended = time_ms >= EXTENDED;
    out.push(channel);
    out.extend(&time_ms.min(EXTENDED).to_be_bytes()[1..]);
    out.extend(&(body.len() as u32).to_be_bytes()[1..]);
    out.push(kind);
    out.extend(stream_id.to_le_bytes());
    for (index, chunk) in body.chunks(OUR_CHUNK_SIZE).enumerate() {
        if index > 0 {
            out.push(0xC0 | channel);
        }
        if is_extended {
            out.extend(time_ms.to_be_bytes());
        }
        out.extend(chunk);
    }
}

struct Message {
    kind: u8,
    body: Vec<u8>,
}

#[derive(Clone, Default)]
struct ChannelState {
    length: usize,
    kind: u8,
    is_extended: bool,
    body: Vec<u8>,
}

struct ChunkReader<R> {
    input: R,
    chunk_size: usize,
    channels: std::collections::HashMap<u32, ChannelState>,
}

impl ChunkReader<BufReader<TcpStream>> {
    fn has_input(&mut self) -> io::Result<bool> {
        if !self.input.buffer().is_empty() {
            return Ok(true);
        }
        let socket = self.input.get_ref();
        socket.set_nonblocking(true)?;
        let peeked = socket.peek(&mut [0]);
        socket.set_nonblocking(false)?;
        match peeked {
            Ok(0) => Err(io::ErrorKind::ConnectionAborted.into()),
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(error) => Err(error),
        }
    }
}

impl<R: Read> ChunkReader<R> {
    fn new(input: R) -> Self {
        Self { input, chunk_size: DEFAULT_CHUNK_SIZE, channels: std::collections::HashMap::new() }
    }

    fn bytes<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.input.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn next_message(&mut self) -> io::Result<Message> {
        loop {
            let Some(message) = self.next_chunk()? else { continue };
            if message.kind == SET_CHUNK_SIZE && message.body.len() >= 4 {
                let size = u32::from_be_bytes([message.body[0], message.body[1], message.body[2], message.body[3]]);
                self.chunk_size = (size as usize & 0x7FFF_FFFF).clamp(1, MAX_ANSWER);
                continue;
            }
            return Ok(message);
        }
    }

    fn next_chunk(&mut self) -> io::Result<Option<Message>> {
        let [first] = self.bytes()?;
        let id = match first & 0x3F {
            0 => 64 + u32::from(self.bytes::<1>()?[0]),
            1 => {
                let [low, high] = self.bytes()?;
                64 + u32::from(low) + u32::from(high) * 256
            }
            id => id.into(),
        };
        let mut state = self.channels.remove(&id).unwrap_or_default();
        let format = first >> 6;
        if format < 3 {
            let time = self.bytes::<3>()?;
            state.is_extended = time == [0xFF; 3];
        }
        if format < 2 {
            let [a, b, c, kind] = self.bytes()?;
            state.length = u32::from_be_bytes([0, a, b, c]) as usize;
            state.kind = kind;
            state.body.clear();
        }
        if format == 0 {
            self.bytes::<4>()?;
        }
        if state.is_extended {
            self.bytes::<4>()?;
        }
        if state.length > MAX_ANSWER {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let start = state.body.len();
        let count = self.chunk_size.min(state.length - start);
        state.body.resize(start + count, 0);
        self.input.read_exact(&mut state.body[start..])?;
        let message = (state.body.len() == state.length)
            .then(|| Message { kind: state.kind, body: std::mem::take(&mut state.body) });
        self.channels.insert(id, state);
        Ok(message)
    }
}

enum Value<'a> {
    Number(f64),
    Flag(bool),
    Text(&'a str),
}

struct Amf(Vec<u8>);

impl Amf {
    fn command(name: &str, id: f64) -> Self {
        Self(Vec::new()).text(name).number(id)
    }

    fn number(mut self, value: f64) -> Self {
        self.0.push(0);
        self.0.extend(value.to_be_bytes());
        self
    }

    fn null(mut self) -> Self {
        self.0.push(5);
        self
    }

    fn text(mut self, value: &str) -> Self {
        self.0.push(2);
        self.name(value);
        self
    }

    fn name(&mut self, value: &str) {
        self.0.extend((value.len() as u16).to_be_bytes());
        self.0.extend(value.as_bytes());
    }

    fn object(mut self, fields: &[(&str, Value<'_>)]) -> Self {
        self.0.push(3);
        for (name, value) in fields {
            self.name(name);
            self = match value {
                Value::Number(value) => self.number(*value),
                Value::Text(value) => self.text(value),
                Value::Flag(value) => {
                    self.0.extend([1, u8::from(*value)]);
                    self
                }
            };
        }
        self.0.extend([0, 0, 9]);
        self
    }
}

/// The parts of a server command that matter here.
#[derive(Debug, Default, PartialEq)]
struct Command {
    name: String,
    id: f64,
    number: Option<f64>,
    level: String,
    code: String,
}

impl Command {
    fn parse(body: &[u8]) -> Option<Self> {
        let mut input = AmfReader(body);
        let mut command = Self::default();
        let AmfValue::Text(name) = input.value()? else { return None };
        command.name = name;
        if let Some(AmfValue::Number(id)) = input.value() {
            command.id = id;
        }
        while let Some(value) = input.value() {
            match value {
                AmfValue::Number(number) => command.number = Some(number),
                AmfValue::Object(fields) => {
                    for (name, text) in fields {
                        match name.as_str() {
                            "level" => command.level = text,
                            "code" => command.code = text,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        Some(command)
    }
}

enum AmfValue {
    Number(f64),
    Text(String),
    /// Only the text fields.
    Object(Vec<(String, String)>),
    Other,
}

struct AmfReader<'a>(&'a [u8]);

impl AmfReader<'_> {
    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let (head, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(head)
    }

    fn name(&mut self) -> Option<String> {
        let length = u16::from_be_bytes(self.take(2)?.try_into().ok()?);
        Some(String::from_utf8_lossy(self.take(length.into())?).into_owned())
    }

    fn value(&mut self) -> Option<AmfValue> {
        match self.take(1)?[0] {
            0 => Some(AmfValue::Number(f64::from_be_bytes(self.take(8)?.try_into().ok()?))),
            1 => self.take(1).map(|_| AmfValue::Other),
            2 => self.name().map(AmfValue::Text),
            3 => self.fields(),
            5 | 6 => Some(AmfValue::Other),
            8 => {
                self.take(4)?;
                self.fields()
            }
            _ => None,
        }
    }

    fn fields(&mut self) -> Option<AmfValue> {
        let mut fields = Vec::new();
        loop {
            let name = self.name()?;
            if name.is_empty() && self.0.first() == Some(&9) {
                self.take(1)?;
                return Some(AmfValue::Object(fields));
            }
            if let AmfValue::Text(text) = self.value()? {
                fields.push((name, text));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_address() {
        let target = Target::new("rtmp://live-push.example.com/live-bvc/", "?streamname=a&key=b").unwrap();
        assert_eq!((target.host.as_str(), target.port), ("live-push.example.com", 1935));
        assert_eq!((target.app.as_str(), target.base.as_str()), ("live-bvc", "rtmp://live-push.example.com/live-bvc"));
        assert_eq!(Target::new("rtmp://127.0.0.1:1936/live", "k").unwrap().port, 1936);
        assert!(Target::new("https://example.com/live", "k").is_err());
        assert!(Target::new("rtmp://example.com/live", "").is_err());
    }

    #[test]
    fn debug_output_hides_the_key() {
        let target = Target::new("rtmp://example.com/live", "very-secret").unwrap();
        assert!(!format!("{target:?}").contains("very-secret"));
    }

    #[test]
    fn long_message_survives_chunking() {
        let body: Vec<u8> = (0..150_000_u32).map(|value| value as u8).collect();
        for time in [5, 0x0100_0000] {
            let mut wire = Vec::new();
            write_chunks(&mut wire, MEDIA_CHANNEL, VIDEO, time, 1, &body);
            let mut reader = ChunkReader::new(wire.as_slice());
            reader.chunk_size = OUR_CHUNK_SIZE;
            let message = reader.next_message().unwrap();
            assert_eq!(message.kind, VIDEO);
            assert!(message.body == body);
        }
    }

    #[test]
    fn reads_a_refusal() {
        let body = Amf::command("onStatus", 0.0)
            .null()
            .object(&[("level", Value::Text("error")), ("code", Value::Text("NetStream.Publish.BadName"))])
            .0;
        let command = Command::parse(&body).unwrap();
        assert!(matches!(check_status(&command), Err(RtmpError::Refused(code)) if code == "NetStream.Publish.BadName"));
    }

    #[test]
    fn broken_answers_do_not_panic() {
        let body = Amf::command("_result", 1.0).object(&[("code", Value::Text("x"))]).0;
        for end in 0..body.len() {
            let _ = Command::parse(&body[..end]);
        }
    }
}
