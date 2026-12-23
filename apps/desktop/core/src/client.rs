use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};

use crate::paths;
use crate::protocol::{Envelope, Event, Frame, Request, Response};

#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;

const START_TIMEOUT: Duration = Duration::from_secs(5);
const START_POLL: Duration = Duration::from_millis(10);

type Answer = Result<Response, String>;
type Waiting = Arc<Mutex<HashMap<u64, mpsc::Sender<Answer>>>>;

pub struct Client {
    stream: Mutex<Stream>,
    waiting: Waiting,
    next_id: AtomicU64,
}

impl Client {
    pub fn connect(on_event: impl FnMut(Event) + Send + 'static) -> Result<Self> {
        Self::over(open()?, on_event)
    }

    pub fn connect_or_start(on_event: impl FnMut(Event) + Send + 'static) -> Result<Self> {
        let stream = match open() {
            Ok(stream) => stream,
            Err(_) => start()?,
        };
        Self::over(stream, on_event)
    }

    fn over(stream: Stream, mut on_event: impl FnMut(Event) + Send + 'static) -> Result<Self> {
        let reader = BufReader::new(stream.try_clone()?);
        let waiting = Waiting::default();
        let replies = Arc::clone(&waiting);
        thread::spawn(move || {
            for line in reader.lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(Frame::Reply { id, result }) => {
                        if let Some(sender) = lock(&replies).remove(&id) {
                            let _ = sender.send(result);
                        }
                    }
                    Ok(Frame::Event(event)) => on_event(event),
                    Err(error) => eprintln!("mukke: unreadable frame: {error}"),
                }
            }
            lock(&replies).clear();
        });
        Ok(Self {
            stream: Mutex::new(stream),
            waiting,
            next_id: AtomicU64::new(1),
        })
    }

    pub fn request(&self, request: Request) -> Result<Response> {
        self.send(request)?
            .recv()
            .context("the daemon closed the connection")?
            .map_err(|message| anyhow!(message))
    }

    pub fn send(&self, request: Request) -> Result<mpsc::Receiver<Answer>> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut line = serde_json::to_vec(&Envelope { id, request })?;
        line.push(b'\n');
        let (sender, receiver) = mpsc::channel();
        lock(&self.waiting).insert(id, sender);
        lock(&self.stream).write_all(&line)?;
        Ok(receiver)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn open() -> Result<Stream> {
    Ok(Stream::connect(paths::socket()?)?)
}

fn start() -> Result<Stream> {
    let sibling = std::env::current_exe()?.with_file_name("mukke");
    let program = if sibling.exists() {
        sibling
    } else {
        "mukke".into()
    };
    let mut command = Command::new(program);
    command
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command.spawn().context("could not start the daemon")?;
    let deadline = Instant::now() + START_TIMEOUT;
    while Instant::now() < deadline {
        if let Ok(stream) = open() {
            return Ok(stream);
        }
        thread::sleep(START_POLL);
    }
    bail!("the daemon did not start")
}
