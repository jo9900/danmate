//! Connection to the logged-in user's own live room message stream.
//! Incoming chat, gifts and so on are published on the shared event bus.

use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::api::{form_encode, ApiClient, CommandError, ErrorCode};
use super::messages::parse_command;
use super::packet::{self, Packet};
use super::room::{fetch_nav, own_room_id};
use super::wbi;
use crate::events::{now_ms, EventBus};
use crate::logs;

pub const STATUS_EVENT_NAME: &str = "danmaku-status";

const BUVID_PATH: &str = "/x/web-frontend/getbuvid";
const STREAM_INFO_PATH: &str = "/xlive/web-room/v1/index/getDanmuInfo";
const STREAM_INFO_TYPE: &str = "0";
const STREAM_INFO_WEB_LOCATION: &str = "444.8";
const FALLBACK_STREAM_URL: &str = "wss://broadcastlv.chat.bilibili.com:443/sub";

const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const BACKOFF_INITIAL: Duration = Duration::from_secs(1);
const BACKOFF_MAX: Duration = Duration::from_secs(30);
/// The server answers every heartbeat, so this many silent intervals mean a dead socket.
const SILENT_INTERVALS_BEFORE_DROP: u32 = 3;

const DETAIL_CONNECTION_LOST: &str = "connectionLost";
const DETAIL_AUTH_REJECTED: &str = "authRejected";
const LOG_SCOPE: &str = "bilibili";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
type StatusListener = Arc<dyn Fn(&DanmakuStatus) + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum DanmakuStatus {
    Disconnected,
    Connecting,
    Connected,
    Error { detail: String },
}

impl DanmakuStatus {
    fn error(detail: &str) -> Self {
        Self::Error { detail: detail.to_owned() }
    }
}

/// Everything needed to open and authenticate one connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamTarget {
    pub urls: Vec<String>,
    pub token: String,
    pub room_id: u64,
    pub uid: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub heartbeat: Duration,
    pub handshake_timeout: Duration,
    pub backoff_initial: Duration,
    pub backoff_max: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            heartbeat: HEARTBEAT_INTERVAL,
            handshake_timeout: HANDSHAKE_TIMEOUT,
            backoff_initial: BACKOFF_INITIAL,
            backoff_max: BACKOFF_MAX,
        }
    }
}

#[derive(Deserialize)]
struct BuvidData {
    buvid: String,
}

#[derive(Deserialize)]
struct StreamInfoData {
    token: String,
    #[serde(default)]
    host_list: Vec<StreamHost>,
}

#[derive(Deserialize)]
struct StreamHost {
    host: String,
    wss_port: u16,
}

async fn fetch_buvid(client: &ApiClient) -> Result<String, CommandError> {
    let data: BuvidData = client
        .get(&client.endpoints().main, BUVID_PATH, "", None)
        .await?
        .into_data()?;
    Ok(data.buvid)
}

fn stream_urls(hosts: &[StreamHost]) -> Vec<String> {
    if hosts.is_empty() {
        return vec![FALLBACK_STREAM_URL.to_owned()];
    }
    hosts.iter().map(|host| format!("wss://{}:{}/sub", host.host, host.wss_port)).collect()
}

pub async fn fetch_stream_target(client: &ApiClient) -> Result<StreamTarget, CommandError> {
    let nav = fetch_nav(client).await?;
    let keys = nav.wbi_keys.ok_or_else(|| CommandError::unexpected("no signing keys"))?;
    let room_id = own_room_id(client).await?;
    let buvid = fetch_buvid(client).await?;
    let params = [
        ("id", room_id.to_string()),
        ("type", STREAM_INFO_TYPE.to_owned()),
        ("web_location", STREAM_INFO_WEB_LOCATION.to_owned()),
    ];
    let borrowed: Vec<(&str, &str)> = params.iter().map(|(key, value)| (*key, value.as_str())).collect();
    let query = wbi::signed_query(&borrowed, &keys, now_ms() / 1000)
        .ok_or_else(|| CommandError::unexpected("signing keys unusable"))?;
    let cookie = form_encode(&[("buvid3", &buvid)]);
    let info: StreamInfoData = client
        .get(&client.endpoints().live, STREAM_INFO_PATH, &query, Some(&cookie))
        .await?
        .into_data()?;
    logs::register_secret(&info.token);
    Ok(StreamTarget {
        urls: stream_urls(&info.host_list),
        token: info.token,
        room_id,
        uid: client.uid()?,
    })
}

struct SessionEnd {
    reason: &'static str,
    was_connected: bool,
}

fn publish_commands(packets: Vec<Packet>, bus: &EventBus) {
    let commands = packets.into_iter().filter(|packet| packet.operation == packet::OP_COMMAND);
    for command in commands {
        let Ok(json) = serde_json::from_slice::<serde_json::Value>(&command.body) else {
            continue;
        };
        if let Some(event) = parse_command(&json) {
            bus.publish(event);
        }
    }
}

fn auth_accepted(packets: &[Packet]) -> Option<bool> {
    let reply = packets.iter().find(|packet| packet.operation == packet::OP_AUTH_REPLY)?;
    let body: serde_json::Value = serde_json::from_slice(&reply.body).ok()?;
    Some(body.get("code").and_then(serde_json::Value::as_i64) == Some(0))
}

async fn open_socket(url: &str, target: &StreamTarget) -> Result<Socket, &'static str> {
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|_| DETAIL_CONNECTION_LOST)?;
    let auth = packet::encode_auth(target.uid, target.room_id, &target.token, 1);
    socket
        .send(Message::Binary(auth.into()))
        .await
        .map_err(|_| DETAIL_CONNECTION_LOST)?;
    loop {
        let message = socket.next().await.ok_or(DETAIL_AUTH_REJECTED)?;
        let Ok(Message::Binary(data)) = message else {
            return Err(DETAIL_AUTH_REJECTED);
        };
        let packets = packet::decode(&data).map_err(|_| DETAIL_AUTH_REJECTED)?;
        match auth_accepted(&packets) {
            Some(true) => return Ok(socket),
            Some(false) => return Err(DETAIL_AUTH_REJECTED),
            None => continue,
        }
    }
}

async fn pump(mut socket: Socket, bus: &EventBus, heartbeat: Duration) -> &'static str {
    let mut ticker = tokio::time::interval(heartbeat);
    let mut sequence = 1u32;
    let mut last_seen = Instant::now();
    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if last_seen.elapsed() > heartbeat * SILENT_INTERVALS_BEFORE_DROP {
                    return DETAIL_CONNECTION_LOST;
                }
                sequence = sequence.wrapping_add(1);
                let beat = Message::Binary(packet::encode_heartbeat(sequence).into());
                if socket.send(beat).await.is_err() {
                    return DETAIL_CONNECTION_LOST;
                }
            }
            message = socket.next() => {
                let Some(Ok(message)) = message else {
                    return DETAIL_CONNECTION_LOST;
                };
                last_seen = Instant::now();
                match message {
                    Message::Binary(data) => match packet::decode(&data) {
                        Ok(packets) => publish_commands(packets, bus),
                        Err(error) => logs::warn(LOG_SCOPE, &format!("message stream packet dropped: {error}")),
                    },
                    Message::Close(_) => return DETAIL_CONNECTION_LOST,
                    _ => {}
                }
            }
        }
    }
}

/// Runs one connection until it fails; it never ends on its own otherwise.
async fn run_session(
    url: &str,
    target: &StreamTarget,
    bus: &EventBus,
    timing: &Timing,
    report: &(dyn Fn(DanmakuStatus) + Send + Sync),
) -> SessionEnd {
    let opened = tokio::time::timeout(timing.handshake_timeout, open_socket(url, target)).await;
    let socket = match opened {
        Ok(Ok(socket)) => socket,
        Ok(Err(reason)) => return SessionEnd { reason, was_connected: false },
        Err(_) => return SessionEnd { reason: DETAIL_CONNECTION_LOST, was_connected: false },
    };
    logs::info(LOG_SCOPE, &format!("message stream connected to room {}", target.room_id));
    report(DanmakuStatus::Connected);
    let reason = pump(socket, bus, timing.heartbeat).await;
    SessionEnd { reason, was_connected: true }
}

fn is_login_problem(error: &CommandError) -> bool {
    matches!(error.code, ErrorCode::NotLoggedIn | ErrorCode::LoginExpired)
}

/// Keeps a connection alive: reconnects with exponential backoff when the
/// socket drops, and gives up only when the login itself is no longer usable.
pub async fn supervise<F, Fut>(
    provider: F,
    bus: Arc<EventBus>,
    timing: Timing,
    report: impl Fn(DanmakuStatus) + Send + Sync,
) where
    F: Fn() -> Fut + Send,
    Fut: Future<Output = Result<StreamTarget, CommandError>> + Send,
{
    let mut backoff = timing.backoff_initial;
    let mut attempt = 0usize;
    loop {
        report(DanmakuStatus::Connecting);
        let reason = match provider().await {
            Ok(target) => {
                let url = target.urls.get(attempt % target.urls.len().max(1)).map_or(FALLBACK_STREAM_URL, String::as_str);
                let end = run_session(url, &target, &bus, &timing, &report).await;
                if end.was_connected {
                    backoff = timing.backoff_initial;
                }
                end.reason
            }
            Err(error) if is_login_problem(&error) => {
                logs::warn(LOG_SCOPE, &format!("message stream stopped: {}", error.code.as_str()));
                report(DanmakuStatus::error(error.code.as_str()));
                return;
            }
            Err(error) => error.code.as_str(),
        };
        attempt += 1;
        logs::warn(LOG_SCOPE, &format!("message stream down ({reason}), retrying in {backoff:?}"));
        report(DanmakuStatus::error(reason));
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(timing.backoff_max);
    }
}

struct ManagerInner {
    status: DanmakuStatus,
    /// Bumped on every connect and disconnect so a task that was just
    /// cancelled cannot overwrite the status of its successor.
    generation: u64,
    task: Option<JoinHandle<()>>,
}

pub struct DanmakuManager {
    inner: Mutex<ManagerInner>,
}

pub type DanmakuState = Arc<DanmakuManager>;

/// The value to hand to `tauri::Builder::manage`.
pub fn new_state() -> DanmakuState {
    Arc::new(DanmakuManager {
        inner: Mutex::new(ManagerInner { status: DanmakuStatus::Disconnected, generation: 0, task: None }),
    })
}

impl DanmakuManager {
    fn lock(&self) -> MutexGuard<'_, ManagerInner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn status(&self) -> DanmakuStatus {
        self.lock().status.clone()
    }

    fn set_status(&self, generation: u64, status: DanmakuStatus, listener: &StatusListener) {
        let mut inner = self.lock();
        if inner.generation != generation || inner.status == status {
            return;
        }
        inner.status = status;
        listener(&inner.status);
    }

    /// Does nothing when a connection is already running or being retried.
    pub fn connect<F, Fut>(self: &Arc<Self>, provider: F, bus: Arc<EventBus>, timing: Timing, listener: StatusListener)
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<StreamTarget, CommandError>> + Send + 'static,
    {
        let mut inner = self.lock();
        if inner.task.as_ref().is_some_and(|task| !task.is_finished()) {
            return;
        }
        inner.generation += 1;
        let generation = inner.generation;
        let manager = Arc::clone(self);
        let report = move |status| manager.set_status(generation, status, &listener);
        inner.task = Some(tokio::spawn(supervise(provider, bus, timing, report)));
    }

    pub fn disconnect(&self, listener: &StatusListener) {
        let mut inner = self.lock();
        if let Some(task) = inner.task.take() {
            task.abort();
        }
        inner.generation += 1;
        if inner.status == DanmakuStatus::Disconnected {
            return;
        }
        inner.status = DanmakuStatus::Disconnected;
        listener(&inner.status);
    }
}

fn status_emitter(app: AppHandle) -> StatusListener {
    Arc::new(move |status| {
        let _ = app.emit(STATUS_EVENT_NAME, status);
    })
}

async fn stored_login_target() -> Result<StreamTarget, CommandError> {
    fetch_stream_target(&ApiClient::from_keychain()?).await
}

#[tauri::command]
pub async fn danmaku_connect(
    app: AppHandle,
    state: State<'_, DanmakuState>,
    bus: State<'_, Arc<EventBus>>,
) -> Result<(), CommandError> {
    ApiClient::from_keychain()?;
    state.connect(stored_login_target, Arc::clone(bus.inner()), Timing::default(), status_emitter(app));
    Ok(())
}

#[tauri::command]
pub async fn danmaku_disconnect(app: AppHandle, state: State<'_, DanmakuState>) -> Result<(), CommandError> {
    state.disconnect(&status_emitter(app));
    logs::info(LOG_SCOPE, "message stream disconnected");
    Ok(())
}

#[tauri::command]
pub async fn danmaku_status(state: State<'_, DanmakuState>) -> Result<DanmakuStatus, CommandError> {
    Ok(state.status())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::json;
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;
    use wiremock::matchers::{header, method, path, query_param};
    use wiremock::{Mock, MockServer};

    use super::*;
    use crate::events::LiveEvent;
    use crate::unofficial::api::test_support::{test_client, TEST_UID};
    use crate::unofficial::packet::test_support::{brotli_packet, command_packet, zlib_packet};
    use crate::unofficial::room::test_support::{mount_nav, mount_own_room, ok, TEST_ROOM_ID};

    const TEST_TOKEN: &str = "stream-token-for-tests";
    const WAIT: Duration = Duration::from_secs(5);
    const CHAT: &str = r#"{"cmd":"DANMU_MSG","info":[[0,1,25],"hello stream",[7,"viewer",0]]}"#;
    const GIFT: &str = r#"{"cmd":"SEND_GIFT","data":{"uid":8,"uname":"fan","giftName":"flower","num":2,"coin_type":"gold","total_coin":200}}"#;

    type ServerSocket = WebSocketStream<TcpStream>;

    fn fast_timing() -> Timing {
        Timing {
            heartbeat: Duration::from_millis(50),
            handshake_timeout: Duration::from_secs(2),
            backoff_initial: Duration::from_millis(20),
            backoff_max: Duration::from_millis(80),
        }
    }

    fn target_for(address: std::net::SocketAddr) -> StreamTarget {
        StreamTarget {
            urls: vec![format!("ws://{address}/sub")],
            token: TEST_TOKEN.into(),
            room_id: TEST_ROOM_ID,
            uid: TEST_UID,
        }
    }

    fn recording_listener() -> (StatusListener, mpsc::UnboundedReceiver<DanmakuStatus>) {
        let (sender, receiver) = mpsc::unbounded_channel();
        let listener: StatusListener = Arc::new(move |status| {
            let _ = sender.send(status.clone());
        });
        (listener, receiver)
    }

    async fn next_status(receiver: &mut mpsc::UnboundedReceiver<DanmakuStatus>) -> DanmakuStatus {
        tokio::time::timeout(WAIT, receiver.recv()).await.unwrap().unwrap()
    }

    async fn accept(listener: &TcpListener) -> ServerSocket {
        let (stream, _) = tokio::time::timeout(WAIT, listener.accept()).await.unwrap().unwrap();
        tokio_tungstenite::accept_async(stream).await.unwrap()
    }

    async fn read_packet(socket: &mut ServerSocket) -> Packet {
        let message = tokio::time::timeout(WAIT, socket.next()).await.unwrap().unwrap().unwrap();
        packet::decode(&message.into_data()).unwrap().remove(0)
    }

    async fn send(socket: &mut ServerSocket, bytes: Vec<u8>) {
        socket.send(Message::Binary(bytes.into())).await.unwrap();
    }

    /// Checks the auth packet and answers it the way the real server does.
    async fn accept_and_authenticate(listener: &TcpListener, reply_code: i64) -> ServerSocket {
        let mut socket = accept(listener).await;
        let auth = read_packet(&mut socket).await;
        assert_eq!(auth.operation, packet::OP_AUTH);
        let body: serde_json::Value = serde_json::from_slice(&auth.body).unwrap();
        assert_eq!(body["uid"], TEST_UID);
        assert_eq!(body["roomid"], TEST_ROOM_ID);
        assert_eq!(body["key"], TEST_TOKEN);
        assert_eq!(body["protover"], 3);
        let reply = json!({ "code": reply_code }).to_string();
        send(&mut socket, packet::encode(packet::PROTOCOL_CONTROL, packet::OP_AUTH_REPLY, 1, reply.as_bytes())).await;
        socket
    }

    #[test]
    fn status_serializes_as_state_with_optional_detail() {
        assert_eq!(serde_json::to_value(DanmakuStatus::Connected).unwrap(), json!({ "state": "connected" }));
        assert_eq!(
            serde_json::to_value(DanmakuStatus::error("connectionLost")).unwrap(),
            json!({ "state": "error", "detail": "connectionLost" })
        );
    }

    #[tokio::test]
    async fn fetches_signed_connection_info_for_own_room() {
        let server = MockServer::start().await;
        mount_nav(&server).await;
        mount_own_room(&server).await;
        Mock::given(method("GET")).and(path(BUVID_PATH)).respond_with(ok(json!({ "buvid": "TEST-BUVID" }))).mount(&server).await;
        let info = json!({
            "group": "live",
            "token": TEST_TOKEN,
            "host_list": [
                { "host": "one.chat.example.test", "port": 2243, "wss_port": 443, "ws_port": 2244 },
                { "host": "two.chat.example.test", "port": 2243, "wss_port": 2245, "ws_port": 2244 }
            ]
        });
        Mock::given(method("GET"))
            .and(path(STREAM_INFO_PATH))
            .and(query_param("id", TEST_ROOM_ID.to_string()))
            .and(query_param("type", "0"))
            .and(header("cookie", "SESSDATA=sessdata-for-tests; bili_jct=csrf-token-for-tests; DedeUserID=42; buvid3=TEST-BUVID"))
            .respond_with(ok(info))
            .expect(1)
            .mount(&server)
            .await;
        let target = fetch_stream_target(&test_client(&server.uri())).await.unwrap();
        assert_eq!(
            target,
            StreamTarget {
                urls: vec!["wss://one.chat.example.test:443/sub".into(), "wss://two.chat.example.test:2245/sub".into()],
                token: TEST_TOKEN.into(),
                room_id: TEST_ROOM_ID,
                uid: TEST_UID,
            }
        );
        let requests = server.received_requests().await.unwrap();
        let request = requests.iter().find(|request| request.url.path() == STREAM_INFO_PATH).unwrap();
        let query = request.url.query().unwrap();
        let (unsigned, signature) = query.rsplit_once("&w_rid=").unwrap();
        assert!(unsigned.contains("&wts="));
        assert_eq!(signature, wbi::md5_hex(&format!("{unsigned}ea1db124af3c7062474693fa704f4ff8")));
    }

    #[test]
    fn falls_back_to_documented_host_when_list_is_empty() {
        assert_eq!(stream_urls(&[]), [FALLBACK_STREAM_URL]);
    }

    #[tokio::test]
    async fn publishes_chat_from_stream_and_reconnects_after_drop() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target = target_for(listener.local_addr().unwrap());
        let bus = Arc::new(EventBus::default());
        let mut events = bus.subscribe();
        let (status_listener, mut statuses) = recording_listener();
        let manager = new_state();
        manager.connect(move || std::future::ready(Ok(target.clone())), bus, fast_timing(), status_listener.clone());

        let mut socket = accept_and_authenticate(&listener, 0).await;
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connecting);
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connected);
        assert_eq!(manager.status(), DanmakuStatus::Connected);

        send(&mut socket, brotli_packet(&[command_packet(CHAT), command_packet(GIFT)].concat())).await;
        let chat = tokio::time::timeout(WAIT, events.recv()).await.unwrap().unwrap();
        assert_eq!(chat.event, LiveEvent::Chat { user: "viewer".into(), uid: 7, text: "hello stream".into() });
        let gift = tokio::time::timeout(WAIT, events.recv()).await.unwrap().unwrap();
        assert_eq!(
            gift.event,
            LiveEvent::Gift { user: "fan".into(), uid: 8, gift_name: "flower".into(), count: 2, price_cny: 0.2 }
        );

        assert_eq!(read_packet(&mut socket).await.operation, packet::OP_HEARTBEAT);
        drop(socket);
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::error(DETAIL_CONNECTION_LOST));
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connecting);

        let mut second = accept_and_authenticate(&listener, 0).await;
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connected);
        send(&mut second, zlib_packet(&command_packet(CHAT))).await;
        let again = tokio::time::timeout(WAIT, events.recv()).await.unwrap().unwrap();
        assert!(matches!(again.event, LiveEvent::Chat { .. }));

        manager.disconnect(&status_listener);
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Disconnected);
        assert_eq!(manager.status(), DanmakuStatus::Disconnected);
    }

    #[tokio::test]
    async fn connect_is_idempotent_while_running() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target = target_for(listener.local_addr().unwrap());
        let calls = Arc::new(AtomicUsize::new(0));
        let (status_listener, mut statuses) = recording_listener();
        let manager = new_state();
        for _ in 0..3 {
            let (target, calls) = (target.clone(), Arc::clone(&calls));
            let provider = move || {
                calls.fetch_add(1, Ordering::SeqCst);
                std::future::ready(Ok(target.clone()))
            };
            manager.connect(provider, Arc::new(EventBus::default()), fast_timing(), status_listener.clone());
        }
        let _socket = accept_and_authenticate(&listener, 0).await;
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connecting);
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connected);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        manager.disconnect(&status_listener);
    }

    #[tokio::test]
    async fn rejected_auth_is_reported_and_retried() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target = target_for(listener.local_addr().unwrap());
        let (status_listener, mut statuses) = recording_listener();
        let manager = new_state();
        manager.connect(
            move || std::future::ready(Ok(target.clone())),
            Arc::new(EventBus::default()),
            fast_timing(),
            status_listener.clone(),
        );
        let _rejected = accept_and_authenticate(&listener, -101).await;
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connecting);
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::error(DETAIL_AUTH_REJECTED));
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connecting);
        manager.disconnect(&status_listener);
    }

    #[tokio::test]
    async fn expired_login_stops_without_retrying() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let provider = move || {
            counter.fetch_add(1, Ordering::SeqCst);
            std::future::ready(Err(CommandError::new(ErrorCode::LoginExpired)))
        };
        let (status_listener, mut statuses) = recording_listener();
        let manager = new_state();
        manager.connect(provider, Arc::new(EventBus::default()), fast_timing(), status_listener);
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connecting);
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::error("loginExpired"));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(manager.status(), DanmakuStatus::error("loginExpired"));
    }

    #[tokio::test]
    async fn network_failure_while_fetching_info_is_retried() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let provider = move || {
            counter.fetch_add(1, Ordering::SeqCst);
            std::future::ready(Err(CommandError::new(ErrorCode::Network)))
        };
        let (status_listener, mut statuses) = recording_listener();
        let manager = new_state();
        manager.connect(provider, Arc::new(EventBus::default()), fast_timing(), status_listener.clone());
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connecting);
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::error("network"));
        assert_eq!(next_status(&mut statuses).await, DanmakuStatus::Connecting);
        manager.disconnect(&status_listener);
        assert!(calls.load(Ordering::SeqCst) >= 2);
    }

    #[tokio::test]
    async fn disconnect_when_idle_emits_nothing() {
        let (status_listener, mut statuses) = recording_listener();
        new_state().disconnect(&status_listener);
        assert!(statuses.try_recv().is_err());
    }
}
