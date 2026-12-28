//! Finding, checking and installing a newer version of the desktop app. Nothing
//! is trusted before its signature fits. See docs/app/updates.md.

use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig};

/// What each system downloads, both the first time and as an update.
pub const FILE: &str = if cfg!(target_os = "windows") {
    "fishsticks-windows.exe"
} else if cfg!(target_os = "macos") {
    "fishsticks-mac.tar.gz"
} else {
    "fishsticks-linux.tar.gz"
};

/// The first line of a list starts with this, so that nothing else that was
/// signed with the same key can pass for one.
const LIST: &str = "fishsticks ";
const LONGEST_LIST: u64 = 64 << 10;
const LARGEST_FILE: u64 = 1 << 30;

/// The folder beside the app where a new one is made ready. It has to be beside
/// it, because only a move within one disk happens all at once.
const WORK: &str = ".fishsticks-update";

/// Three numbers, compared from the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub [u32; 3]);

impl Version {
    pub fn read(text: &str) -> Option<Self> {
        let parts: Option<Vec<u32>> = text.split('.').map(|n| n.parse().ok()).collect();
        Some(Self(parts?.try_into().ok()?))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a}.{b}.{c}")
    }
}

/// A newer version that was signed by us.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    /// Bytes to download.
    pub size: u64,
    /// What is new, for the person to read.
    pub news: String,
    sha256: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The download stopped or never began.
    Network,
    /// What came is not what was signed.
    Damaged,
    /// The app may not change the folder it is in.
    Folder,
}

/// Where releases are, and the key that signs them.
#[derive(Clone)]
pub struct Source {
    pub home: String,
    pub key: String,
}

impl Source {
    /// The version to offer, if there is one newer than `now` for this system.
    /// Being offline and having the newest version look the same.
    ///
    /// GitHub's latest release may be something else, such as the search model.
    /// That one has no list, so nothing is offered.
    pub fn newer_than(&self, now: Version) -> Option<Update> {
        let get = |name| {
            let url = format!("{}/latest/download/{name}", self.home);
            let mut answer = ask(&url, Duration::from_secs(30)).ok()?;
            answer.body_mut().with_config().limit(LONGEST_LIST).read_to_string().ok()
        };
        let list = get("update.txt")?;
        let signature = get("update.txt.minisig")?;
        let key = PublicKey::decode(&self.key).ok()?;
        key.verify(list.as_bytes(), &Signature::decode(&signature).ok()?, false).ok()?;
        read_list(&list, FILE).filter(|u| u.version > now)
    }

    /// Download the update and put it where `app` is. The app that runs goes on
    /// running as it was. `got` hears how many bytes came.
    pub fn install(&self, update: &Update, app: &Path, got: impl FnMut(u64)) -> Result<(), Failure> {
        let work = work(app).ok_or(Failure::Folder)?;
        // First, so that nobody waits for a download that cannot be used.
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir(&work).map_err(|_| Failure::Folder)?;
        let done = self.download(update, got).and_then(|file| {
            let new = unpack(&file, &work)?;
            swap(app, &new, &work.join("old")).map_err(|_| Failure::Folder)
        });
        // Windows keeps the old one while it runs. `tidy` takes it later. If neither
        // app could be put in place, this folder holds the only ones.
        if app.exists() {
            let _ = std::fs::remove_dir_all(&work);
        }
        done
    }

    fn download(&self, update: &Update, mut got: impl FnMut(u64)) -> Result<Vec<u8>, Failure> {
        let url = format!("{}/download/v{}/{FILE}", self.home, update.version);
        let answer = ask(&url, Duration::from_secs(60 * 60)).map_err(|_| Failure::Network)?;
        let mut body = answer.into_body().into_reader().take(update.size + 1);
        let mut file = Vec::new();
        let mut piece = vec![0; 64 << 10];
        loop {
            match body.read(&mut piece).map_err(|_| Failure::Network)? {
                0 => break,
                n => {
                    file.extend_from_slice(&piece[..n]);
                    got(n as u64);
                }
            }
        }
        if (file.len() as u64) < update.size {
            return Err(Failure::Network);
        }
        if hex(&Sha256::digest(&file)) == update.sha256 { Ok(file) } else { Err(Failure::Damaged) }
    }
}

fn ask(url: &str, patience: Duration) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    // Trust what the computer trusts: schools often put their own certificate
    // between it and the internet.
    let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
    let config = ureq::get(url).config().tls_config(tls);
    config.timeout_connect(Some(Duration::from_secs(20))).timeout_global(Some(patience)).build().call()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The version, a line for each file with its SHA-256, size and name, an empty
/// line, and what is new. `tools/release/list.sh` writes it.
fn read_list(text: &str, file: &str) -> Option<Update> {
    let (head, news) = text.split_once("\n\n")?;
    let mut lines = head.lines();
    let version = Version::read(lines.next()?.strip_prefix(LIST)?)?;
    let (sha256, size) = lines.find_map(|line| match *line.split(' ').collect::<Vec<_>>() {
        [sha256, size, name] if name == file => Some((sha256.to_owned(), size.parse().ok()?)),
        _ => None,
    })?;
    (size <= LARGEST_FILE).then(|| Update { version, size, news: news.trim().to_owned(), sha256 })
}

fn work(app: &Path) -> Option<PathBuf> {
    Some(app.parent()?.join(WORK))
}

/// The new app, ready to be moved.
#[cfg(windows)]
fn unpack(file: &[u8], work: &Path) -> Result<PathBuf, Failure> {
    let new = work.join("new.exe");
    std::fs::write(&new, file).map_err(|_| Failure::Folder)?;
    Ok(new)
}

/// The new app, ready to be moved. The archive holds it and nothing else.
#[cfg(unix)]
fn unpack(file: &[u8], work: &Path) -> Result<PathBuf, Failure> {
    let folder = work.join("new");
    tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(&folder).map_err(|_| Failure::Folder)?;
    let mut inside = std::fs::read_dir(folder).map_err(|_| Failure::Damaged)?;
    match (inside.next(), inside.next()) {
        (Some(Ok(app)), None) => Ok(app.path()),
        _ => Err(Failure::Damaged),
    }
}

/// Every system lets a program that runs be moved, though not overwritten.
fn swap(app: &Path, new: &Path, old: &Path) -> std::io::Result<()> {
    std::fs::rename(app, old)?;
    std::fs::rename(new, app).inspect_err(|_| {
        let _ = std::fs::rename(old, app);
    })
}

/// The app that runs: one file, or on a Mac the folder that ends in `.app`.
/// Call it before an update, because afterwards the system may name the old one.
pub fn this_app() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    if cfg!(target_os = "macos") {
        return program.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_owned);
    }
    Some(program)
}

/// A Mac runs a downloaded app from a hidden read-only copy until the person
/// moves it to another folder.
pub fn must_be_moved(app: &Path) -> bool {
    cfg!(target_os = "macos") && app.components().any(|c| c.as_os_str() == "AppTranslocation")
}

/// Remove what the last update left behind. The old app may take a moment to end.
pub fn tidy(app: &Path) {
    let Some(work) = work(app) else { return };
    for _ in 0..20 {
        if !work.exists() || std::fs::remove_dir_all(&work).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Start the app that is now at this place.
pub fn start(app: &Path, words: &[String]) -> std::io::Result<()> {
    let mut command = if cfg!(target_os = "macos") {
        let mut open = std::process::Command::new("open");
        open.arg("-n").arg(app).arg("--args");
        open
    } else {
        std::process::Command::new(app)
    };
    command.args(words).spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str =
        "fishsticks 0.10.2\nabc 12 fishsticks-linux.tar.gz\ndef 34 fishsticks-windows.exe\n\nNew scenes.\n";

    #[test]
    fn a_list_names_the_file_for_each_system() {
        let u = read_list(GOOD, "fishsticks-windows.exe").unwrap();
        assert_eq!((u.version, u.size, u.sha256.as_str()), (Version([0, 10, 2]), 34, "def"));
        assert_eq!(u.news, "New scenes.");
        assert_eq!(read_list(GOOD, "fishsticks-mac.tar.gz"), None);
    }

    #[test]
    fn other_texts_are_no_list() {
        for bad in ["", "0.2.0\n\n", "fishsticks 0.2\nabc 12 a\n\n", "fishsticks 0.2.0\nabc x a\n\n"] {
            assert_eq!(read_list(bad, "a"), None, "{bad}");
        }
    }

    #[test]
    fn ten_is_newer_than_nine() {
        assert!(Version::read("0.10.0") > Version::read("0.9.9"));
        assert_eq!(Version::read("1.2.3-beta"), None);
    }
}
