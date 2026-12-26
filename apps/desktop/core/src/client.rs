use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};

use crate::paths;
use crate::protocol::{Envelope, Event, Frame, Request, Response, version};

#[cfg(unix)]
pub type Stream = std::os::unix::net::UnixStream;

const START_TIMEOUT: Duration = Duration::from_secs(5);
const START_POLL: Duration = Duration::from_millis(10);

pub type Answer = Result<Response, String>;
type Callback = Box<dyn FnOnce(Answer) + Send>;
type Waiting = Arc<Mutex<HashMap<u64, Callback>>>;

pub struct Client {
    stream: Mutex<Stream>,
    waiting: Waiting,
    next_id: AtomicU64,
}

impl Client {
    pub fn connect(on_event: impl FnMut(Event) + Send + 'static) -> Result<Self> {
        Self::over(agree(open()?)?, on_event)
    }

    pub fn connect_or_start(on_event: impl FnMut(Event) + Send + 'static) -> Result<Self> {
        let stream = match open() {
            Ok(stream) => stream,
            Err(_) => start()?,
        };
        Self::over(agree(stream)?, on_event)
    }

    pub fn over(stream: Stream, mut on_event: impl FnMut(Event) + Send + 'static) -> Result<Self> {
        let reader = BufReader::new(stream.try_clone()?);
        let waiting = Waiting::default();
        let replies = Arc::clone(&waiting);
        thread::spawn(move || {
            for line in reader.lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(Frame::Reply { id, result }) => {
                        let callback = lock(&replies).remove(&id);
                        if let Some(callback) = callback {
                            callback(result);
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
        let (sender, receiver) = mpsc::channel();
        self.send(request, move |answer| {
            let _ = sender.send(answer);
        })?;
        receiver
            .recv()
            .context("the daemon closed the connection")?
            .map_err(|message| anyhow!(message))
    }

    pub fn send(
        &self,
        request: Request,
        on_answer: impl FnOnce(Answer) + Send + 'static,
    ) -> Result<()> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        lock(&self.waiting).insert(id, Box::new(on_answer));
        write(&lock(&self.stream), id, request)
    }
}

fn write(mut stream: &Stream, id: u64, request: Request) -> Result<()> {
    let mut line = serde_json::to_vec(&Envelope { id, request })?;
    line.push(b'\n');
    stream.write_all(&line)?;
    Ok(())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn open() -> Result<Stream> {
    Ok(Stream::connect(paths::socket()?)?)
}

fn agree(stream: Stream) -> Result<Stream> {
    if is_welcome(&stream)? {
        return Ok(stream);
    }
    let updated = wait_for_daemon()?;
    if is_welcome(&updated)? {
        return Ok(updated);
    }
    bail!("an older mukke daemon is still running, stop it with: pkill -x mukke");
}

fn is_welcome(stream: &Stream) -> Result<bool> {
    let hello = Request::Hello {
        version: version(),
        program: daemon_program()?,
    };
    write(stream, 0, hello)?;
    let mut line = String::new();
    if BufReader::new(stream).read_line(&mut line)? == 0 {
        return Ok(false);
    }
    match serde_json::from_str(&line)? {
        Frame::Reply { result, .. } => result.map(|_| true).map_err(|message| anyhow!(message)),
        Frame::Event(_) => bail!("unexpected answer from the daemon"),
    }
}

fn daemon_program() -> Result<PathBuf> {
    let sibling = std::env::current_exe()?.with_file_name("mukke");
    Ok(if sibling.exists() {
        sibling
    } else {
        "mukke".into()
    })
}

fn start() -> Result<Stream> {
    let mut command = Command::new(daemon_program()?);
    command
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command.spawn().context("could not start the daemon")?;
    wait_for_daemon()
}

fn wait_for_daemon() -> Result<Stream> {
    let deadline = Instant::now() + START_TIMEOUT;
    while Instant::now() < deadline {
        if let Ok(stream) = open() {
            return Ok(stream);
        }
        thread::sleep(START_POLL);
    }
    bail!("the daemon did not start")
}
