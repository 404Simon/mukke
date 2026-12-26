use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use mukke_api::Id;
use mukke_api::entities::DeviceClient;
use mukke_api::realtime::{ClientMessage, ServerMessage};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::AbortHandle;
use tokio::time::{Instant, interval_at, sleep, timeout};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderValue, StatusCode, header};
use tokio_tungstenite::tungstenite::{Error, Message};

use crate::api::Api;

const PING_INTERVAL: Duration = Duration::from_secs(20);
const SILENCE_LIMIT: Duration = Duration::from_secs(35);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const FIRST_RETRY: Duration = Duration::from_millis(500);
const LAST_RETRY: Duration = Duration::from_secs(15);

pub enum Signal {
    Up,
    Down,
    Message(ServerMessage),
    Unauthorized,
}

pub struct Socket {
    outgoing: UnboundedSender<ClientMessage>,
    task: AbortHandle,
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Socket {
    pub fn open(api: Arc<Api>, on_signal: impl Fn(Signal) + 'static) -> Self {
        let (outgoing, receiver) = unbounded_channel();
        let task = tokio::task::spawn_local(run(api, receiver, on_signal)).abort_handle();
        Self { outgoing, task }
    }

    pub fn send(&self, message: ClientMessage) {
        let _ = self.outgoing.send(message);
    }
}

async fn run(
    api: Arc<Api>,
    mut outgoing: UnboundedReceiver<ClientMessage>,
    on_signal: impl Fn(Signal),
) {
    let mut retry = FIRST_RETRY;
    loop {
        match converse(&api, &mut outgoing, &on_signal).await {
            Ok(()) => retry = FIRST_RETRY,
            Err(Error::Http(response)) if response.status() == StatusCode::UNAUTHORIZED => {
                return on_signal(Signal::Unauthorized);
            }
            Err(error) => tracing::debug!(%error, "socket"),
        }
        sleep(retry).await;
        retry = (retry * 2).min(LAST_RETRY);
    }
}

async fn converse(
    api: &Api,
    outgoing: &mut UnboundedReceiver<ClientMessage>,
    on_signal: &impl Fn(Signal),
) -> Result<(), Error> {
    let Some((url, login)) = api.socket() else {
        return Ok(());
    };
    let mut request = url.as_str().into_client_request()?;
    let headers = login
        .headers()
        .map_err(|error| Error::Io(std::io::Error::other(error)))?;
    request.headers_mut().extend(headers);
    let bearer = HeaderValue::from_str(&format!("Bearer {}", login.token))
        .map_err(|error| Error::HttpFormat(error.into()))?;
    request.headers_mut().insert(header::AUTHORIZATION, bearer);
    let (stream, _) = timeout(CONNECT_TIMEOUT, connect_async(request))
        .await
        .map_err(|_| Error::Io(std::io::ErrorKind::TimedOut.into()))??;
    let (mut writer, mut reader) = stream.split();
    writer.send(encode(&hello(login.device_id))).await?;
    while outgoing.try_recv().is_ok() {}
    on_signal(Signal::Up);
    let mut ping = interval_at(Instant::now() + PING_INTERVAL, PING_INTERVAL);
    let mut ping_id = 0;
    let ended = loop {
        let sent = tokio::select! {
            incoming = timeout(SILENCE_LIMIT, reader.next()) => match incoming {
                Ok(Some(Ok(Message::Text(text)))) => {
                    match serde_json::from_str(text.as_str()) {
                        Ok(message) => on_signal(Signal::Message(message)),
                        Err(error) => tracing::warn!(%error, "unreadable message"),
                    }
                    Ok(())
                }
                Ok(Some(Ok(Message::Close(_))) | None) | Err(_) => break Ok(()),
                Ok(Some(Ok(_))) => Ok(()),
                Ok(Some(Err(error))) => Err(error),
            },
            _ = ping.tick() => {
                ping_id += 1;
                writer.send(encode(&ClientMessage::Ping { id: ping_id })).await
            }
            message = outgoing.recv() => match message {
                Some(message) => writer.send(encode(&message)).await,
                None => break Ok(()),
            },
        };
        if let Err(error) = sent {
            break Err(error);
        }
    };
    on_signal(Signal::Down);
    ended.or_else(|error| {
        tracing::debug!(%error, "socket closed");
        Ok(())
    })
}

fn hello(device_id: Id) -> ClientMessage {
    ClientMessage::Hello {
        device_id,
        client: DeviceClient::Desktop,
        can_play: true,
    }
}

fn encode(message: &ClientMessage) -> Message {
    Message::text(serde_json::to_string(message).expect("messages are serializable"))
}
