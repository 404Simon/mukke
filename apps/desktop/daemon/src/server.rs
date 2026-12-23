use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use mukke_desktop_core::protocol::{Envelope, Event, Frame, Request, Response};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::task::spawn_local;

use crate::daemon::Input;

pub struct Subscriber(UnboundedSender<Vec<u8>>);

impl Subscriber {
    pub fn send(&self, event: &Event) -> bool {
        self.0.send(encode(&Frame::Event(event.clone()))).is_ok()
    }
}

fn encode(frame: &Frame) -> Vec<u8> {
    let mut line = serde_json::to_vec(frame).expect("frames are serializable");
    line.push(b'\n');
    line
}

pub async fn bind(path: &Path) -> Result<UnixListener> {
    if UnixStream::connect(path).await.is_ok() {
        bail!("the daemon is already running");
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    if path.exists() {
        fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)
        .with_context(|| format!("could not listen on {}", path.display()))?;
    fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(listener)
}

pub async fn serve(listener: UnixListener, inputs: UnboundedSender<Input>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                spawn_local(converse(stream, inputs.clone()));
            }
            Err(error) => tracing::warn!(%error, "could not accept a client"),
        }
    }
}

async fn converse(stream: UnixStream, inputs: UnboundedSender<Input>) {
    let (reader, mut writer) = stream.into_split();
    let (lines, mut outgoing) = unbounded_channel::<Vec<u8>>();
    spawn_local(async move {
        while let Some(line) = outgoing.recv().await {
            if writer.write_all(&line).await.is_err() {
                return;
            }
        }
    });
    let mut incoming = BufReader::new(reader).lines();
    while let Ok(Some(line)) = incoming.next_line().await {
        let Envelope { id, request } = match serde_json::from_str(&line) {
            Ok(envelope) => envelope,
            Err(error) => {
                tracing::warn!(%error, "unreadable request");
                return;
            }
        };
        let replies = lines.clone();
        let reply = move |result| {
            let _ = replies.send(encode(&Frame::Reply { id, result }));
        };
        let input = if matches!(request, Request::Subscribe) {
            reply(Ok(Response::Done));
            Input::Subscribe(Subscriber(lines.clone()))
        } else {
            Input::Request {
                request,
                reply: Box::new(reply),
            }
        };
        if inputs.send(input).is_err() {
            return;
        }
    }
}
