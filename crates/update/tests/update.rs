//! A whole update, from a server on this machine, on whatever system runs this.
//! The app that is replaced is a copy of this test, which runs meanwhile.

use fs_update::{FILE, Failure, Source, Version};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

const NOW: Version = Version([0, 1, 0]);

/// A fresh folder, and what the pretended release holds, by path.
struct Stage {
    folder: PathBuf,
    files: HashMap<String, Vec<u8>>,
    keys: minisign::KeyPair,
}

impl Stage {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("fs-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let keys = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
        Self { folder: folder.canonicalize().unwrap(), files: HashMap::new(), keys }
    }

    fn release(&mut self, version: &str, file: Vec<u8>) {
        let sum: String = Sha256::digest(&file).iter().map(|b| format!("{b:02x}")).collect();
        let list = format!("fishsticks {version}\n{sum} {} {FILE}\n\nMore scenes.\n", file.len());
        let signed = minisign::sign(None, &self.keys.sk, list.as_bytes(), None, None).unwrap();
        self.files.insert("/latest/download/update.txt".into(), list.into());
        self.files.insert("/latest/download/update.txt.minisig".into(), signed.into_string().into());
        self.files.insert(format!("/download/v{version}/{FILE}"), file);
    }

    fn serve(&self) -> Source {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let home = format!("http://{}", listener.local_addr().unwrap());
        let files = self.files.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok);
                let path = lines.next().unwrap_or_default().split(' ').nth(1).unwrap_or_default().to_owned();
                lines.find(String::is_empty);
                let (code, body) = files.get(&path).map_or(("404 Not Found", &[][..]), |b| ("200 OK", b));
                let head =
                    format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body));
            }
        });
        Source { home, key: self.keys.pk.to_box().unwrap().into_string() }
    }

    /// An app made of this test, and a second one that says `mark`, packed.
    fn app(&self, mark: &str) -> (PathBuf, Vec<u8>) {
        let this = std::env::current_exe().unwrap();
        let app = self.folder.join(NAME);
        std::fs::create_dir_all(program(&app).parent().unwrap()).unwrap();
        std::fs::copy(&this, program(&app)).unwrap();
        (app, pack(&self.folder, &this, mark))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const NAME: &str = if cfg!(target_os = "macos") {
    "Pretend.app"
} else if cfg!(windows) {
    "pretend.exe"
} else {
    "pretend"
};

fn program(app: &Path) -> PathBuf {
    if cfg!(target_os = "macos") { app.join("Contents/MacOS/pretend") } else { app.to_owned() }
}

/// Bytes after the end of a program do no harm on Windows and Linux.
#[cfg(windows)]
fn pack(_: &Path, this: &Path, mark: &str) -> Vec<u8> {
    let mut file = std::fs::read(this).unwrap();
    file.extend(mark.as_bytes());
    file
}

#[cfg(unix)]
fn pack(folder: &Path, this: &Path, mark: &str) -> Vec<u8> {
    let made = folder.join("made");
    let app = made.join(NAME);
    std::fs::create_dir_all(program(&app).parent().unwrap()).unwrap();
    std::fs::copy(this, program(&app)).unwrap();
    // A Mac checks its programs, so there the mark is in a file beside it.
    let marked = if cfg!(target_os = "macos") { app.join("Contents/mark") } else { program(&app) };
    let mut file = std::fs::OpenOptions::new().append(true).create(true).open(marked).unwrap();
    file.write_all(mark.as_bytes()).unwrap();
    drop(file);
    let packed = folder.join("made.tar.gz");
    let done = Command::new("tar").arg("-czf").arg(&packed).arg("-C").arg(&made).arg(NAME).status();
    assert!(done.unwrap().success());
    std::fs::read(packed).unwrap()
}

fn marked(app: &Path, mark: &str) -> bool {
    let file = if cfg!(target_os = "macos") { app.join("Contents/mark") } else { program(app) };
    std::fs::read(file).is_ok_and(|b| b.ends_with(mark.as_bytes()))
}

/// Not a test of its own: `a_running_app_replaces_itself` runs it in a copy.
#[test]
#[ignore = "runs inside the copy"]
fn inside_the_copy() {
    let Ok(home) = std::env::var("PRETEND_HOME") else { return };
    let source = Source { home, key: std::env::var("PRETEND_KEY").unwrap() };
    let app = fs_update::this_app().unwrap();
    let update = source.newer_than(NOW).unwrap();
    let mut came = 0;
    source.install(&update, &app, |n| came += n).unwrap();
    assert_eq!(came, update.size);
    assert!(marked(&app, "second"));
}

#[test]
fn a_running_app_replaces_itself() {
    let mut stage = Stage::new("whole");
    let (app, second) = stage.app("second");
    stage.release("0.2.0", second);
    let source = stage.serve();
    assert!(!marked(&app, "second"));
    let mut first = Command::new(program(&app));
    first.args(["--exact", "inside_the_copy", "--include-ignored", "--nocapture"]);
    let first = first.env("PRETEND_HOME", &source.home).env("PRETEND_KEY", &source.key).output().unwrap();
    assert!(first.status.success(), "{}", String::from_utf8_lossy(&first.stderr));
    // The new one runs, and nothing of the old one is left.
    assert!(marked(&app, "second"));
    assert!(Command::new(program(&app)).arg("--list").output().unwrap().status.success());
    fs_update::tidy(&app);
    assert!(!stage.folder.join(".fishsticks-update").exists());
}

#[test]
fn only_a_newer_version_is_offered() {
    let mut stage = Stage::new("newer");
    // A release of something else, such as the search model, has no list.
    assert_eq!(stage.serve().newer_than(NOW), None);
    stage.release("0.1.0", vec![1]);
    assert_eq!(stage.serve().newer_than(NOW), None);
    stage.release("0.1.1", vec![1]);
    let update = stage.serve().newer_than(NOW).unwrap();
    assert_eq!((update.version, update.news.as_str()), (Version([0, 1, 1]), "More scenes."));
}

#[test]
fn a_list_that_we_did_not_sign_is_ignored() {
    let mut stage = Stage::new("signed");
    stage.release("0.2.0", vec![1]);
    let mut source = stage.serve();
    assert!(source.newer_than(NOW).is_some());
    source.key = Stage::new("other").serve().key;
    assert_eq!(source.newer_than(NOW), None);
    let list = stage.files.get_mut("/latest/download/update.txt").unwrap();
    *list = String::from_utf8(list.clone()).unwrap().replace("0.2.0", "0.3.0").into();
    assert_eq!(stage.serve().newer_than(NOW), None);
}

#[test]
fn a_file_that_was_changed_is_not_installed() {
    let mut stage = Stage::new("changed");
    let (app, second) = stage.app("second");
    stage.release("0.2.0", second);
    let path = format!("/download/v0.2.0/{FILE}");
    let update = stage.serve().newer_than(NOW).unwrap();
    let before = std::fs::read(program(&app)).unwrap();
    let tries = |stage: &Stage| stage.serve().install(&update, &app, |_| ());

    stage.files.get_mut(&path).unwrap()[1000] ^= 1;
    assert_eq!(tries(&stage), Err(Failure::Damaged));
    stage.files.get_mut(&path).unwrap().truncate(5000);
    assert_eq!(tries(&stage), Err(Failure::Network));
    stage.files.remove(&path);
    assert_eq!(tries(&stage), Err(Failure::Network));
    assert!(std::fs::read(program(&app)).unwrap() == before);
    assert!(!stage.folder.join(".fishsticks-update").exists());
}

#[test]
fn a_folder_that_cannot_be_changed_is_said_at_once() {
    let mut stage = Stage::new("folder");
    stage.release("0.2.0", vec![1]);
    let source = stage.serve();
    let update = source.newer_than(NOW).unwrap();
    let nowhere = stage.folder.join("missing").join(NAME);
    assert_eq!(source.install(&update, &nowhere, |_| panic!("downloaded")), Err(Failure::Folder));
}
