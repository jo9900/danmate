//! MeloTTS, a Chinese voice that runs on this computer. The app keeps its
//! speech program running while that voice is wanted: started in the background,
//! restarted a few times when it crashes, and gone together with the app.

mod package;
mod process;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::async_runtime::{self, JoinHandle};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{mpsc, oneshot};

use crate::logs;
use crate::platform::CommandError;
use package::{DOWNLOAD_BYTES, InstallProblem, Package};
use process::Line;

const LOG_SCOPE: &str = "melotts";
const STATUS_EVENT: &str = "melotts-status";
const PROGRAM: &str = if cfg!(windows) { "melotts-bridge.exe" } else { "melotts-bridge" };
/// One pause per restart. After the last one it stays off until the user starts it again.
const RESTART_PAUSES: [Duration; 3] = [Duration::from_secs(1), Duration::from_secs(5), Duration::from_secs(20)];
/// After running this long, earlier crashes no longer count.
const STABLE_AFTER: Duration = Duration::from_secs(10 * 60);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(300);
const WAITING_LINES: usize = 8;
const REMOVE_TRIES: u32 = 20;
const REMOVE_PAUSE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Status {
    /// This build comes without the speech program.
    Unavailable,
    /// The voice files are not here yet.
    Missing { problem: Option<InstallProblem> },
    Downloading { received: u64, total: u64 },
    /// Checking and unpacking.
    Unpacking,
    /// Installed, but another voice is in use.
    Off,
    Starting,
    Running,
    /// It kept crashing.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeakError {
    NotRunning,
    TooSlow,
    Refused,
}

#[derive(Default)]
struct Inner {
    is_wanted: bool,
    is_installed: bool,
    problem: Option<InstallProblem>,
    /// `Downloading` or `Unpacking` while files are on their way.
    install: Option<Status>,
    download: Option<JoinHandle<()>>,
    /// `Starting`, `Running` or `Failed`; none when it is off.
    process: Option<Status>,
    supervisor: Option<(JoinHandle<()>, mpsc::Sender<Line>)>,
    /// Goes up at every start and stop, so a task that was just ended cannot report any more.
    run: u64,
}

struct Shared {
    program: Option<PathBuf>,
    package: Package,
    inner: Mutex<Inner>,
    notify: Box<dyn Fn(Status) + Send + Sync>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn status_of(&self, inner: &Inner) -> Status {
        if self.program.is_none() {
            return Status::Unavailable;
        }
        if let Some(install) = inner.install {
            return install;
        }
        if !inner.is_installed {
            return Status::Missing { problem: inner.problem };
        }
        inner.process.unwrap_or(Status::Off)
    }

    /// Changes the state and tells the page, in the order the changes happen.
    fn update(&self, change: impl FnOnce(&mut Inner)) {
        let mut inner = self.lock();
        let before = self.status_of(&inner);
        change(&mut inner);
        let after = self.status_of(&inner);
        if after != before {
            (self.notify)(after);
        }
    }

    fn report(&self, run: u64, status: Status) {
        self.update(|inner| {
            if inner.run == run {
                inner.process = Some(status);
            }
        });
    }
}

/// Keeps the program running until this task is aborted or it crashed too often.
async fn supervise(shared: Arc<Shared>, program: PathBuf, run: u64, mut lines: mpsc::Receiver<Line>) {
    let mut restarts = 0;
    loop {
        let started = Instant::now();
        let on_ready = || {
            logs::info(LOG_SCOPE, &format!("ready after {} ms", started.elapsed().as_millis()));
            shared.report(run, Status::Running);
        };
        let reason = process::run(&program, shared.package.root(), &mut lines, on_ready).await;
        logs::warn(LOG_SCOPE, &format!("stopped after {} s: {reason}", started.elapsed().as_secs()));
        if started.elapsed() > STABLE_AFTER {
            restarts = 0;
        }
        let Some(pause) = RESTART_PAUSES.get(restarts) else {
            logs::error(LOG_SCOPE, "crashed too often, left off");
            shared.report(run, Status::Failed);
            return;
        };
        shared.report(run, Status::Starting);
        tokio::time::sleep(*pause).await;
        restarts += 1;
    }
}

pub struct MeloTts {
    shared: Arc<Shared>,
}

impl MeloTts {
    fn new(program: Option<PathBuf>, folder: PathBuf, notify: impl Fn(Status) + Send + Sync + 'static) -> Self {
        let package = Package::new(folder);
        let inner = Inner { is_installed: package.is_installed(), ..Inner::default() };
        Self { shared: Arc::new(Shared { program, package, inner: Mutex::new(inner), notify: Box::new(notify) }) }
    }

    fn status(&self) -> Status {
        self.shared.status_of(&self.shared.lock())
    }

    fn set_wanted(&self, is_wanted: bool) {
        self.shared.update(|inner| {
            inner.is_wanted = is_wanted;
            if is_wanted { start_if_ready(&self.shared, inner) } else { stop(inner) }
        });
    }

    /// `limit` is how long the listener is willing to wait.
    pub async fn speak(&self, text: &str, speed: f64, limit: Duration) -> Result<Vec<u8>, SpeakError> {
        let sender = {
            let inner = self.shared.lock();
            match (&inner.supervisor, inner.process) {
                (Some((_, sender)), Some(Status::Running)) => sender.clone(),
                _ => return Err(SpeakError::NotRunning),
            }
        };
        let (reply, answer) = oneshot::channel();
        sender.try_send(Line { text: text.to_owned(), speed, reply }).map_err(|_| SpeakError::TooSlow)?;
        match tokio::time::timeout(limit, answer).await {
            Err(_) => Err(SpeakError::TooSlow),
            Ok(Err(_)) => Err(SpeakError::NotRunning),
            Ok(Ok(Err(_))) => Err(SpeakError::Refused),
            Ok(Ok(Ok(audio))) => Ok(audio),
        }
    }

    fn download(&self) {
        let task_shared = self.shared.clone();
        self.shared.update(|inner| {
            if inner.install.is_some() || inner.is_installed {
                return;
            }
            inner.problem = None;
            inner.install = Some(Status::Downloading { received: 0, total: DOWNLOAD_BYTES });
            inner.download = Some(async_runtime::spawn(async move { download_and_install(task_shared).await }));
        });
    }

    /// Only a download can be cancelled; what arrived is kept for the next try.
    fn cancel(&self) {
        self.shared.update(|inner| {
            if !is_downloading(inner) {
                return;
            }
            if let Some(download) = inner.download.take() {
                download.abort();
            }
            inner.install = None;
        });
    }

    fn install_from(&self, source: PathBuf) {
        let task_shared = self.shared.clone();
        self.shared.update(|inner| {
            if inner.install.is_some() || inner.is_installed {
                return;
            }
            inner.problem = None;
            inner.install = Some(Status::Unpacking);
            async_runtime::spawn(async move {
                unpack(&task_shared, move |package| package.install_from(&source)).await;
            });
        });
    }

    async fn remove(&self) -> std::io::Result<()> {
        self.shared.update(|inner| {
            stop(inner);
            // Nothing may start it while its files are being deleted.
            inner.is_installed = false;
        });
        // Windows keeps the files locked until the program is really gone.
        let mut result = self.shared.package.remove();
        for _ in 0..REMOVE_TRIES {
            if result.is_ok() {
                break;
            }
            tokio::time::sleep(REMOVE_PAUSE).await;
            result = self.shared.package.remove();
        }
        self.shared.update(|inner| inner.is_installed = self.shared.package.is_installed());
        result
    }
}

fn start_if_ready(shared: &Arc<Shared>, inner: &mut Inner) {
    let is_going = matches!(inner.process, Some(Status::Starting | Status::Running));
    let Some(program) = shared.program.clone() else {
        return;
    };
    if is_going || !inner.is_wanted || !inner.is_installed {
        return;
    }
    stop(inner);
    let (sender, lines) = mpsc::channel(WAITING_LINES);
    let supervisor = async_runtime::spawn(supervise(shared.clone(), program, inner.run, lines));
    inner.supervisor = Some((supervisor, sender));
    inner.process = Some(Status::Starting);
}

fn stop(inner: &mut Inner) {
    inner.run += 1;
    inner.process = None;
    if let Some((supervisor, _)) = inner.supervisor.take() {
        supervisor.abort();
        logs::info(LOG_SCOPE, "turned off");
    }
}

fn is_downloading(inner: &Inner) -> bool {
    matches!(inner.install, Some(Status::Downloading { .. }))
}

async fn download_and_install(shared: Arc<Shared>) {
    let last_report = Mutex::new(Instant::now());
    let on_progress = |received| {
        let mut last_report = last_report.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if last_report.elapsed() < PROGRESS_INTERVAL {
            return;
        }
        *last_report = Instant::now();
        shared.update(|inner| {
            if is_downloading(inner) {
                inner.install = Some(Status::Downloading { received, total: DOWNLOAD_BYTES });
            }
        });
    };
    if let Err(problem) = shared.package.download(on_progress).await {
        return finish_install(&shared, Err(problem));
    }
    let mut is_cancelled = false;
    shared.update(|inner| {
        is_cancelled = !is_downloading(inner);
        if !is_cancelled {
            inner.install = Some(Status::Unpacking);
        }
    });
    if !is_cancelled {
        unpack(&shared, Package::install_download).await;
    }
}

async fn unpack(shared: &Arc<Shared>, install: impl FnOnce(&Package) -> Result<(), InstallProblem> + Send + 'static) {
    let package = shared.package.clone();
    let result = async_runtime::spawn_blocking(move || install(&package)).await;
    finish_install(shared, result.unwrap_or(Err(InstallProblem::Damaged)));
}

fn finish_install(shared: &Arc<Shared>, result: Result<(), InstallProblem>) {
    match result {
        Ok(()) => logs::info(LOG_SCOPE, "voice installed"),
        Err(problem) => logs::warn(LOG_SCOPE, &format!("voice not installed: {problem:?}")),
    }
    shared.update(|inner| {
        inner.install = None;
        inner.download = None;
        inner.problem = result.err();
        inner.is_installed = result.is_ok();
        start_if_ready(shared, inner);
    });
}

/// The speech program lies next to the app; a development build uses the one built from `tools/`.
fn find_program() -> Option<PathBuf> {
    let next_to_app = std::env::current_exe().ok()?.with_file_name(PROGRAM);
    let from_source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tools/melotts-bridge/target/release").join(PROGRAM);
    let candidates = if cfg!(debug_assertions) { vec![next_to_app, from_source] } else { vec![next_to_app] };
    candidates.into_iter().find(|program| program.is_file())
}

/// Call once from the Tauri `setup` hook.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let folder = app.path().app_local_data_dir()?.join("melotts");
    let target = app.clone();
    app.manage(MeloTts::new(find_program(), folder, move |status| {
        let _ = target.emit_to("main", STATUS_EVENT, status);
    }));
    Ok(())
}

#[tauri::command]
pub fn melotts_status(melotts: State<'_, MeloTts>) -> Status {
    melotts.status()
}

/// True keeps the program running, also after a crash; false ends it and frees its memory.
#[tauri::command]
pub fn melotts_set_wanted(melotts: State<'_, MeloTts>, is_wanted: bool) {
    melotts.set_wanted(is_wanted);
}

#[tauri::command]
pub fn melotts_download(melotts: State<'_, MeloTts>) {
    melotts.download();
}

#[tauri::command]
pub fn melotts_cancel_download(melotts: State<'_, MeloTts>) {
    melotts.cancel();
}

#[tauri::command]
pub fn melotts_install_from(melotts: State<'_, MeloTts>, path: PathBuf) {
    melotts.install_from(path);
}

#[tauri::command]
pub async fn melotts_remove(melotts: State<'_, MeloTts>) -> Result<(), CommandError> {
    melotts.remove().await.map_err(CommandError::unexpected)
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// Stands in for the speech program: refuses, dies or answers "mp3", depending on the text.
    const FAKE_PROGRAM: &str = r#"#!/bin/sh
echo $$ >> pids
echo '{"ready":true}'
while read -r line; do
  case "$line" in
    *crash*) exit 1 ;;
    *slow*) sleep 1; printf '{"audioBytes":4}\nslow' ;;
    *emoji*) echo '{"error":"nothing to read"}' ;;
    *) printf '{"audioBytes":3}\nmp3' ;;
  esac
done
"#;
    const LIMIT: Duration = Duration::from_secs(5);

    struct Fixture {
        folder: PathBuf,
        melotts: MeloTts,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("melotts-run-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            let program = folder.join("fake");
            fs::write(&program, FAKE_PROGRAM).unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
            let melotts = MeloTts::new(Some(program), folder.join("voice"), |_| ());
            Self { folder, melotts }
        }

        fn installed(name: &str) -> Self {
            let fixture = Self::new(name);
            fs::create_dir_all(fixture.folder.join("voice")).unwrap();
            fixture.melotts.shared.update(|inner| inner.is_installed = true);
            fixture
        }

        async fn wait_for(&self, status: Status) {
            for _ in 0..100 {
                if self.melotts.status() == status {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            panic!("still {:?}, not {status:?}", self.melotts.status());
        }

        fn pids(&self) -> Vec<String> {
            fs::read_to_string(self.folder.join("voice/pids")).unwrap_or_default().lines().map(str::to_owned).collect()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.melotts.set_wanted(false);
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    async fn is_gone(pid: &str) -> bool {
        for _ in 0..40 {
            let is_alive = std::process::Command::new("kill").args(["-0", pid]).output().unwrap().status.success();
            if !is_alive {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }

    #[tokio::test]
    async fn speaks_while_wanted_and_ends_when_not() {
        let fixture = Fixture::installed("wanted");
        assert_eq!(fixture.melotts.status(), Status::Off);
        assert_eq!(fixture.melotts.speak("hi", 1.0, LIMIT).await, Err(SpeakError::NotRunning));
        fixture.melotts.set_wanted(true);
        fixture.wait_for(Status::Running).await;
        assert_eq!(fixture.melotts.speak("hi", 1.0, LIMIT).await, Ok(b"mp3".to_vec()));
        assert_eq!(fixture.melotts.speak("emoji", 1.0, LIMIT).await, Err(SpeakError::Refused));
        fixture.melotts.set_wanted(true);
        assert_eq!(fixture.pids().len(), 1);
        fixture.melotts.set_wanted(false);
        assert_eq!(fixture.melotts.status(), Status::Off);
        assert!(is_gone(&fixture.pids()[0]).await);
    }

    #[tokio::test]
    async fn an_answer_nobody_waited_for_is_not_given_to_the_next_line() {
        let fixture = Fixture::installed("late");
        fixture.melotts.set_wanted(true);
        fixture.wait_for(Status::Running).await;
        let hurried = fixture.melotts.speak("slow", 1.0, Duration::from_millis(100)).await;
        assert_eq!(hurried, Err(SpeakError::TooSlow));
        assert_eq!(fixture.melotts.speak("hi", 1.0, LIMIT).await, Ok(b"mp3".to_vec()));
    }

    #[tokio::test]
    async fn starts_again_after_a_crash() {
        let fixture = Fixture::installed("crash");
        fixture.melotts.set_wanted(true);
        fixture.wait_for(Status::Running).await;
        assert_eq!(fixture.melotts.speak("crash", 1.0, LIMIT).await, Err(SpeakError::NotRunning));
        fixture.wait_for(Status::Starting).await;
        fixture.wait_for(Status::Running).await;
        assert_eq!(fixture.melotts.speak("hi", 1.0, LIMIT).await, Ok(b"mp3".to_vec()));
        assert_eq!(fixture.pids().len(), 2);
    }

    #[tokio::test]
    async fn a_wrong_file_is_reported_and_nothing_starts() {
        let fixture = Fixture::new("wrong");
        fixture.melotts.set_wanted(true);
        assert_eq!(fixture.melotts.status(), Status::Missing { problem: None });
        fixture.melotts.install_from(fixture.folder.join("fake"));
        fixture.wait_for(Status::Missing { problem: Some(InstallProblem::WrongFile) }).await;
    }

    #[tokio::test]
    async fn starts_again_when_its_files_come_back_after_removing_them() {
        let fixture = Fixture::installed("back");
        fixture.melotts.set_wanted(true);
        fixture.wait_for(Status::Running).await;
        fixture.melotts.remove().await.unwrap();
        assert_eq!(fixture.melotts.status(), Status::Missing { problem: None });
        fs::create_dir_all(fixture.folder.join("voice")).unwrap();
        finish_install(&fixture.melotts.shared, Ok(()));
        fixture.wait_for(Status::Running).await;
    }

    #[test]
    fn status_serializes_with_its_state() {
        let status = serde_json::to_value(Status::Missing { problem: Some(InstallProblem::WrongFile) }).unwrap();
        assert_eq!(status, serde_json::json!({ "state": "missing", "problem": "wrongFile" }));
        assert_eq!(serde_json::to_value(Status::Running).unwrap(), serde_json::json!({ "state": "running" }));
    }
}
