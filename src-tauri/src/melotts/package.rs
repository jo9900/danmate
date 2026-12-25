//! The MeloTTS voice files: which ones, how to download them, and how they get
//! from an archive or a folder into place. Every file is checked against a
//! known hash first, so nothing else is ever loaded.

use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::RANGE;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

pub const DOWNLOAD_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-melo-tts-zh_en.tar.bz2";
pub const DOWNLOAD_BYTES: u64 = 167_218_472;
const DOWNLOAD_SHA256: &str = "826530766943389dad1512371db97997f51676922039268178105d79b5db8217";

struct VoiceFile {
    name: &'static str,
    bytes: u64,
    sha256: &'static str,
}

const fn file(name: &'static str, bytes: u64, sha256: &'static str) -> VoiceFile {
    VoiceFile { name, bytes, sha256 }
}

const MODEL: &str = "model.onnx";
const FILES: [VoiceFile; 7] = [
    file(MODEL, 170_429_550, "bf30582eb1b012250a35b1a4a80e7dfbcf8485e7bb9de0d95efbbeef0e4ad86d"),
    file("lexicon.txt", 6_837_671, "7236884b02435ac5d10cf69b4be40a61b45aa676b5300f0e412f185748fee528"),
    file("tokens.txt", 655, "d18664a7e12bd7ea1022ddaf951e534e136815016c5a809d6b64156bffb4369d"),
    file("phone.fst", 88_630, "1ac2b6fa56b1442320c4de7db08353bab8963a2b57f365eebcdd3a2d3562f8d7"),
    file("date.fst", 59_154, "eb8aa079ae3cb81d8f4404992f39d61a0cb990947512b5b8d1e54d1f6980e718"),
    file("number.fst", 64_482, "743f402181fcfebf76cc2f0546b71fa26476e626fbe4e460fb7b4c3a7a8bd5bd"),
    file("new_heteronym.fst", 21_974, "ca14b2127e27baa571664e4bb791e143e7425f56a6bc29db08d74f97e6aa4e29"),
];

/// Where the files may lie inside a folder the user chose: the folder itself,
/// or the layouts of the archives they come in.
const PLACES_IN_FOLDER: [&str; 4] = ["", "model", "MeloTTS/model", "vits-melo-tts-zh_en"];
const ZIP_START: &[u8] = b"PK";
const BZIP2_START: &[u8] = b"BZh";
const COPY_BUFFER_BYTES: usize = 256 * 1024;

/// Nothing at all arrived for this long: the connection is dead, not slow.
const SILENCE_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const TRIES_WITHOUT_PROGRESS: u32 = 4;
const PAUSE_BETWEEN_TRIES: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallProblem {
    /// The download stopped; what arrived is kept for the next try.
    Download,
    /// The contents are not what they should be.
    Damaged,
    /// The chosen file or folder does not hold the voice.
    WrongFile,
    /// Reading or writing on this computer failed, usually for lack of space.
    Disk,
}

/// The app's own folder for the voice.
#[derive(Clone)]
pub struct Package {
    root: PathBuf,
}

impl Package {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// The working directory for the speech program, which expects `model/` in it.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn model(&self) -> PathBuf {
        self.root.join("model")
    }

    fn partial_download(&self) -> PathBuf {
        self.root.join("download.part")
    }

    /// Files are checked before they are moved here, so their presence is enough.
    pub fn is_installed(&self) -> bool {
        FILES.iter().all(|file| fs::metadata(self.model().join(file.name)).is_ok_and(|found| found.len() == file.bytes))
    }

    pub fn remove(&self) -> std::io::Result<()> {
        match fs::remove_dir_all(&self.root) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Continues where an earlier download stopped.
    pub async fn download(&self, on_progress: impl Fn(u64)) -> Result<(), InstallProblem> {
        fs::create_dir_all(&self.root).map_err(|_| InstallProblem::Disk)?;
        download_file(DOWNLOAD_URL, &self.partial_download(), DOWNLOAD_BYTES, on_progress).await
    }

    /// Unpacks the finished download, then deletes it.
    pub fn install_download(&self) -> Result<(), InstallProblem> {
        let archive = self.partial_download();
        let is_genuine = File::open(&archive).and_then(hash_of).is_ok_and(|hash| hash == DOWNLOAD_SHA256);
        let result = if is_genuine { self.install_from(&archive) } else { Err(InstallProblem::Damaged) };
        if result != Err(InstallProblem::Disk) {
            let _ = fs::remove_file(&archive);
        }
        result
    }

    /// Takes the voice from an archive, an unpacked folder, or the folder that holds the chosen file.
    pub fn install_from(&self, source: &Path) -> Result<(), InstallProblem> {
        let incoming = self.root.join("incoming");
        let _ = fs::remove_dir_all(&incoming);
        let result = self.collect_and_move(source, &incoming);
        let _ = fs::remove_dir_all(&incoming);
        result
    }

    fn collect_and_move(&self, source: &Path, incoming: &Path) -> Result<(), InstallProblem> {
        fs::create_dir_all(incoming).map_err(|_| InstallProblem::Disk)?;
        let mut collector = Collector::new(incoming, &FILES);
        read_source(source, &mut collector)?;
        collector.finish()?;
        let _ = fs::remove_dir_all(self.model());
        fs::rename(incoming, self.model()).map_err(|_| InstallProblem::Disk)
    }
}

/// Picks the wanted files out of whatever it is offered. Files are written
/// under their known names only, so an archive cannot place anything elsewhere.
struct Collector<'a> {
    folder: &'a Path,
    missing: Vec<&'a VoiceFile>,
    has_damaged: bool,
}

impl<'a> Collector<'a> {
    fn new(folder: &'a Path, wanted: &'a [VoiceFile]) -> Self {
        Self { folder, missing: wanted.iter().collect(), has_damaged: false }
    }

    fn offer(&mut self, path: &Path, contents: impl Read) -> Result<(), InstallProblem> {
        let Some(index) = self.missing.iter().position(|file| path.file_name().is_some_and(|name| name == file.name)) else {
            return Ok(());
        };
        let wanted = self.missing[index];
        let mut output = File::create(self.folder.join(wanted.name)).map_err(|_| InstallProblem::Disk)?;
        let mut hasher = Sha256::new();
        let mut bytes = 0;
        let mut buffer = vec![0; COPY_BUFFER_BYTES];
        // One byte more than expected shows that a file is too long without reading all of it.
        let mut contents = contents.take(wanted.bytes + 1);
        loop {
            let read = contents.read(&mut buffer).map_err(|_| InstallProblem::Damaged)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            output.write_all(&buffer[..read]).map_err(|_| InstallProblem::Disk)?;
            bytes += read as u64;
        }
        if bytes == wanted.bytes && to_hex(&hasher.finalize()) == wanted.sha256 {
            self.missing.remove(index);
        } else {
            self.has_damaged = true;
        }
        Ok(())
    }

    fn finish(self) -> Result<(), InstallProblem> {
        match (self.missing.is_empty(), self.has_damaged) {
            (true, _) => Ok(()),
            (false, true) => Err(InstallProblem::Damaged),
            (false, false) => Err(InstallProblem::WrongFile),
        }
    }
}

fn read_source(source: &Path, collector: &mut Collector) -> Result<(), InstallProblem> {
    if source.is_dir() {
        return read_folder(source, collector);
    }
    let mut start = [0; 3];
    let mut file = File::open(source).map_err(|_| InstallProblem::Disk)?;
    file.read_exact(&mut start).map_err(|_| InstallProblem::WrongFile)?;
    let file = File::open(source).map_err(|_| InstallProblem::Disk)?;
    if start.starts_with(ZIP_START) {
        read_zip(file, collector)
    } else if start.starts_with(BZIP2_START) {
        read_tar(bzip2::read::BzDecoder::new(file), collector)
    } else {
        // People pick a file they recognize in the unpacked folder, such as its program. It is never run.
        read_folder(source.parent().ok_or(InstallProblem::WrongFile)?, collector)
    }
}

fn read_folder(folder: &Path, collector: &mut Collector) -> Result<(), InstallProblem> {
    let place = PLACES_IN_FOLDER.iter().map(|place| folder.join(place)).find(|place| place.join(MODEL).is_file());
    let Some(place) = place else {
        return Err(InstallProblem::WrongFile);
    };
    for file in &FILES {
        let path = place.join(file.name);
        if let Ok(contents) = File::open(&path) {
            collector.offer(&path, contents)?;
        }
    }
    Ok(())
}

fn read_zip(file: File, collector: &mut Collector) -> Result<(), InstallProblem> {
    let mut archive = zip::ZipArchive::new(file).map_err(|_| InstallProblem::Damaged)?;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|_| InstallProblem::Damaged)?;
        // Windows PowerShell writes backslashes between folders.
        let path = PathBuf::from(entry.name().map_err(|_| InstallProblem::Damaged)?.replace('\\', "/"));
        collector.offer(&path, entry)?;
    }
    Ok(())
}

fn read_tar(contents: impl Read, collector: &mut Collector) -> Result<(), InstallProblem> {
    let mut archive = tar::Archive::new(contents);
    for entry in archive.entries().map_err(|_| InstallProblem::Damaged)? {
        let entry = entry.map_err(|_| InstallProblem::Damaged)?;
        let path = entry.path().map_err(|_| InstallProblem::Damaged)?.into_owned();
        collector.offer(&path, entry)?;
    }
    Ok(())
}

fn hash_of(mut file: File) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; COPY_BUFFER_BYTES];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(to_hex(&hasher.finalize()));
        }
        hasher.update(&buffer[..read]);
    }
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn size_of(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |found| found.len())
}

async fn download_file(url: &str, target: &Path, total: u64, on_progress: impl Fn(u64)) -> Result<(), InstallProblem> {
    let client = reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(SILENCE_TIMEOUT)
        .build()
        .map_err(|_| InstallProblem::Download)?;
    let mut tries_left = TRIES_WITHOUT_PROGRESS;
    loop {
        let before = size_of(target);
        let result = download_rest(&client, url, target, total, &on_progress).await;
        let after = size_of(target);
        if after == total {
            return Ok(());
        }
        if result == Err(InstallProblem::Disk) {
            return Err(InstallProblem::Disk);
        }
        if after > total {
            let _ = fs::remove_file(target);
            return Err(InstallProblem::Damaged);
        }
        tries_left = if after > before { TRIES_WITHOUT_PROGRESS } else { tries_left - 1 };
        if tries_left == 0 {
            return Err(InstallProblem::Download);
        }
        tokio::time::sleep(PAUSE_BETWEEN_TRIES).await;
    }
}

/// One connection's worth of the file, appended to what is already there.
async fn download_rest(
    client: &reqwest::Client,
    url: &str,
    target: &Path,
    total: u64,
    on_progress: &impl Fn(u64),
) -> Result<(), InstallProblem> {
    let mut received = size_of(target);
    if received >= total {
        return Ok(());
    }
    let request = client.get(url).header(RANGE, format!("bytes={received}-"));
    let mut response = request.send().await.map_err(|_| InstallProblem::Download)?;
    let is_rest = response.status() == StatusCode::PARTIAL_CONTENT;
    if !is_rest && response.status() != StatusCode::OK {
        return Err(InstallProblem::Download);
    }
    if !is_rest {
        received = 0;
    }
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(is_rest)
        .truncate(!is_rest)
        .open(target)
        .await
        .map_err(|_| InstallProblem::Disk)?;
    while let Some(chunk) = response.chunk().await.map_err(|_| InstallProblem::Download)? {
        file.write_all(&chunk).await.map_err(|_| InstallProblem::Disk)?;
        received += chunk.len() as u64;
        on_progress(received);
        if received > total {
            break;
        }
    }
    file.flush().await.map_err(|_| InstallProblem::Disk)
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{header, method};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    /// A folder of its own for each test, removed at the end.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("melotts-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const HELLO_SHA256: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
    const HELLO: [VoiceFile; 1] = [file("a.txt", 5, HELLO_SHA256)];

    fn collect(folder: &Path, offers: &[(&str, &[u8])]) -> Result<(), InstallProblem> {
        let mut collector = Collector::new(folder, &HELLO);
        for (path, contents) in offers {
            collector.offer(Path::new(path), *contents)?;
        }
        collector.finish()
    }

    #[test]
    fn takes_only_files_with_the_known_contents() {
        let folder = TempFolder::new("collect");
        assert_eq!(collect(&folder.0, &[("x/b.txt", b"other"), ("x/a.txt", b"hello")]), Ok(()));
        assert_eq!(fs::read(folder.0.join("a.txt")).unwrap(), b"hello");
        assert!(!folder.0.join("b.txt").exists());
        assert_eq!(collect(&folder.0, &[("a.txt", b"hellO")]), Err(InstallProblem::Damaged));
        assert_eq!(collect(&folder.0, &[("a.txt", b"hello and more")]), Err(InstallProblem::Damaged));
        assert_eq!(collect(&folder.0, &[("b.txt", b"hello")]), Err(InstallProblem::WrongFile));
        assert_eq!(collect(&folder.0, &[("a.txt", b"wrong"), ("model/a.txt", b"hello")]), Ok(()));
    }

    #[test]
    fn an_archive_cannot_write_outside_the_folder() {
        let folder = TempFolder::new("outside");
        let inside = folder.0.join("in");
        fs::create_dir_all(&inside).unwrap();
        assert_eq!(collect(&inside, &[("../../a.txt", b"hello")]), Ok(()));
        assert!(inside.join("a.txt").exists());
        assert!(!folder.0.join("a.txt").exists());
    }

    #[test]
    fn something_else_is_refused_and_leaves_nothing_behind() {
        let folder = TempFolder::new("refuse");
        let package = Package::new(folder.0.join("melotts"));
        let photo = folder.0.join("photo.jpg");
        fs::write(&photo, b"not an archive").unwrap();
        assert_eq!(package.install_from(&photo), Err(InstallProblem::WrongFile));
        assert_eq!(package.install_from(&folder.0), Err(InstallProblem::WrongFile));
        let cut = folder.0.join("cut.tar.bz2");
        fs::write(&cut, b"BZh91AY&SY cut short").unwrap();
        assert_eq!(package.install_from(&cut), Err(InstallProblem::Damaged));
        assert!(!package.is_installed());
        assert!(!package.root.join("incoming").exists());
    }

    /// Damaged means that the voice next to the chosen file was found and checked.
    #[test]
    fn a_file_in_the_unpacked_folder_stands_for_that_folder() {
        let folder = TempFolder::new("program");
        let package = Package::new(folder.0.join("melotts"));
        let unpacked = folder.0.join("MeloTTS");
        let program = unpacked.join("MeloTTS.exe");
        let model = unpacked.join("model").join(MODEL);
        fs::create_dir_all(unpacked.join("model")).unwrap();
        fs::write(&program, b"MZ program").unwrap();
        assert_eq!(package.install_from(&program), Err(InstallProblem::WrongFile));
        fs::write(&model, b"not the voice").unwrap();
        assert_eq!(package.install_from(&program), Err(InstallProblem::Damaged));
        assert_eq!(package.install_from(&model), Err(InstallProblem::Damaged));
    }

    #[tokio::test]
    async fn a_download_continues_where_it_stopped() {
        let folder = TempFolder::new("resume");
        let target = folder.0.join("part");
        fs::write(&target, b"hel").unwrap();
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(header("range", "bytes=3-"))
            .respond_with(ResponseTemplate::new(206).set_body_bytes(b"lo"))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(download_file(&server.uri(), &target, 5, |_| ()).await, Ok(()));
        assert_eq!(fs::read(&target).unwrap(), b"hello");
    }

    #[tokio::test]
    async fn a_server_that_cannot_continue_sends_everything_again() {
        let folder = TempFolder::new("again");
        let target = folder.0.join("part");
        fs::write(&target, b"hel").unwrap();
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(200).set_body_bytes(b"hello")).mount(&server).await;
        assert_eq!(download_file(&server.uri(), &target, 5, |_| ()).await, Ok(()));
        assert_eq!(fs::read(&target).unwrap(), b"hello");
    }

    /// Needs the real files: `VOICE_SOURCES=<archive or folder>:<another> cargo test installs_the_real_voice -- --ignored`.
    #[test]
    #[ignore = "needs a copy of the voice"]
    fn installs_the_real_voice() {
        for source in std::env::split_paths(&std::env::var_os("VOICE_SOURCES").unwrap()) {
            let folder = TempFolder::new("real");
            let package = Package::new(folder.0.join("melotts"));
            assert_eq!(package.install_from(&source), Ok(()), "{}", source.display());
            assert!(package.is_installed());
            package.remove().unwrap();
        }
    }
}
