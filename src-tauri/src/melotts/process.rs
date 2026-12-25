//! One run of the speech program. It is reached only through its own standard
//! input and output: there is no port that could be taken or reached by others.
//! When this app ends for any reason, the system closes that input and the
//! program quits by itself.

use std::io;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot};

const MANAGED_FLAG: &str = "--managed";
const START_TIMEOUT: Duration = Duration::from_secs(90);
/// Far longer than anyone waits for a line: past this the program is stuck.
const LINE_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_AUDIO_BYTES: usize = 16 * 1024 * 1024;

/// The program had nothing to say for this text.
#[derive(Debug)]
pub struct Refused;

pub struct Line {
    pub text: String,
    pub speed: f64,
    pub reply: oneshot::Sender<Result<Vec<u8>, Refused>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    #[serde(default)]
    ready: bool,
    audio_bytes: Option<usize>,
    error: Option<String>,
}

struct Pipes {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

fn broken(reason: &str) -> io::Error {
    io::Error::other(reason)
}

impl Pipes {
    async fn read_answer(&mut self) -> io::Result<Answer> {
        let mut line = String::new();
        if self.output.read_line(&mut line).await? == 0 {
            return Err(broken("it ended"));
        }
        serde_json::from_str(&line).map_err(|_| broken("unexpected output"))
    }

    async fn speak(&mut self, text: &str, speed: f64) -> io::Result<Result<Vec<u8>, Refused>> {
        let request = format!("{}\n", json!({ "input": text, "speed": speed }));
        self.input.write_all(request.as_bytes()).await?;
        self.input.flush().await?;
        let answer = self.read_answer().await?;
        if answer.error.is_some() {
            return Ok(Err(Refused));
        }
        let bytes = answer.audio_bytes.filter(|bytes| *bytes <= MAX_AUDIO_BYTES).ok_or_else(|| broken("unexpected output"))?;
        let mut audio = vec![0; bytes];
        self.output.read_exact(&mut audio).await?;
        Ok(Ok(audio))
    }
}

/// No window, and behind the game whenever the processor is busy.
#[cfg(windows)]
fn stay_in_background(command: &mut Command) {
    use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};
    command.creation_flags(CREATE_NO_WINDOW.0 | BELOW_NORMAL_PRIORITY_CLASS.0);
}

#[cfg(not(windows))]
fn stay_in_background(_command: &mut Command) {}

fn start(program: &Path, folder: &Path) -> io::Result<(Child, Pipes)> {
    let mut command = Command::new(program);
    command
        .arg(MANAGED_FLAG)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // Dropping the future that holds the child, to stop reading, ends the program.
        .kill_on_drop(true);
    stay_in_background(&mut command);
    let mut child = command.spawn()?;
    let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(broken("no pipes"));
    };
    Ok((child, Pipes { input, output: BufReader::new(output) }))
}

/// Runs until the program ends or misbehaves, and says why. Never returns otherwise.
pub async fn run(program: &Path, folder: &Path, lines: &mut mpsc::Receiver<Line>, on_ready: impl FnOnce()) -> io::Error {
    match serve(program, folder, lines, on_ready).await {
        Ok(()) => broken("nobody asks any more"),
        Err(error) => error,
    }
}

async fn serve(program: &Path, folder: &Path, lines: &mut mpsc::Receiver<Line>, on_ready: impl FnOnce()) -> io::Result<()> {
    let (mut child, mut pipes) = start(program, folder)?;
    let first = tokio::time::timeout(START_TIMEOUT, pipes.read_answer()).await.map_err(|_| broken("it never got ready"))??;
    if !first.ready {
        return Err(broken("unexpected output"));
    }
    on_ready();
    loop {
        let line = tokio::select! {
            line = lines.recv() => line,
            _ = child.wait() => return Err(broken("it ended")),
        };
        let Some(line) = line else {
            return Ok(());
        };
        // Whoever asked has given up already.
        if line.reply.is_closed() {
            continue;
        }
        let answer = tokio::time::timeout(LINE_TIMEOUT, pipes.speak(&line.text, line.speed))
            .await
            .map_err(|_| broken("it is stuck"))??;
        let _ = line.reply.send(answer);
    }
}
