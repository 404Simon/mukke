#![expect(clippy::panic, reason = "a failing test helper should panic")]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::process::{Child, Command, Output};
use std::thread::{self, sleep};
use std::time::Duration;

use tempfile::TempDir;

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const DONE: &str = r#"{"Reply":{"id":0,"result":{"Ok":"Done"}}}"#;

fn mukke(folder: &Path, command: &str) -> Command {
    let mut mukke = Command::new(env!("CARGO_BIN_EXE_mukke"));
    mukke
        .arg(command)
        .env("MUKKE_SOCKET", folder.join("daemon.sock"))
        .env("MUKKE_DATA_DIR", folder.join("data"))
        .env("MUKKE_CACHE_DIR", folder.join("cache"))
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent");
    mukke
}

struct Daemon {
    folder: TempDir,
    process: Child,
}

impl Daemon {
    fn start() -> Self {
        let folder = tempfile::tempdir().expect("folder");
        let process = mukke(folder.path(), "daemon").spawn().expect("daemon");
        Self { folder, process }
    }

    fn greet(&self, version: &str, program: &Path) -> String {
        let mut stream = self.connect();
        let program = program.display();
        writeln!(
            stream,
            r#"{{"id":0,"request":{{"Hello":{{"version":"{version}","program":"{program}"}}}}}}"#
        )
        .expect("hello");
        let mut answer = String::new();
        BufReader::new(stream)
            .read_line(&mut answer)
            .expect("answer");
        answer.trim_end().to_owned()
    }

    fn connect(&self) -> UnixStream {
        let socket = self.folder.path().join("daemon.sock");
        for _ in 0..500 {
            if let Ok(stream) = UnixStream::connect(&socket) {
                return stream;
            }
            sleep(Duration::from_millis(10));
        }
        panic!("the daemon did not start");
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.process.kill().ok();
        self.process.wait().ok();
    }
}

fn status_from(answers: [Option<&'static str>; 2]) -> (Output, Option<String>) {
    let folder = tempfile::tempdir().expect("folder");
    let listener = UnixListener::bind(folder.path().join("daemon.sock")).expect("socket");
    let daemon = thread::spawn(move || {
        let mut request = None;
        for answer in answers {
            let (stream, _) = listener.accept().expect("client");
            let mut lines = BufReader::new(&stream).lines();
            let hello = lines.next().expect("hello").expect("text");
            assert!(hello.contains(CURRENT), "{hello}");
            if let Some(answer) = answer {
                writeln!(&stream, "{answer}").expect("answer");
                request = lines.next().transpose().expect("text");
            }
        }
        request
    });
    let output = mukke(folder.path(), "status").output().expect("status");
    (output, daemon.join().expect("daemon"))
}

#[test]
fn welcomes_the_same_version() {
    let daemon = Daemon::start();
    assert_eq!(daemon.greet(CURRENT, Path::new("mukke")), DONE);
}

#[test]
fn turns_an_older_client_away() {
    let mut daemon = Daemon::start();
    let answer = daemon.greet("0.0.1", Path::new("mukke"));
    assert!(answer.contains("mukke was updated"), "{answer}");
    assert!(daemon.process.try_wait().expect("status").is_none());
}

#[test]
fn becomes_the_newer_program() {
    let mut daemon = Daemon::start();
    let program = daemon.folder.path().join("newer");
    let ran = daemon.folder.path().join("ran");
    let script = format!("#!/bin/sh\necho \"$$ $1\" > {}\n", ran.display());
    fs::write(&program, script).expect("script");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");

    assert_eq!(daemon.greet("999.0.0", &program), "");
    assert!(daemon.process.wait().expect("exit").success());
    let expected = format!("{} daemon\n", daemon.process.id());
    assert_eq!(fs::read_to_string(ran).expect("ran"), expected);
}

#[test]
fn reconnects_after_the_daemon_updates() {
    let (_, request) = status_from([None, Some(DONE)]);
    assert_eq!(request.as_deref(), Some(r#"{"id":1,"request":"Status"}"#));
}

#[test]
fn reports_a_daemon_that_cannot_update() {
    let (output, _) = status_from([None, None]);
    let error = String::from_utf8(output.stderr).expect("text");
    assert!(error.contains("older mukke daemon"), "{error}");
}
