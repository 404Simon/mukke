use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::Duration;

use mukke_desktop_core::client::{Answer, Client};
use mukke_desktop_core::protocol::{Control, Event, Method, Request, Response};
use rune::{AppHandle, Tx};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::state::State;

const RECONNECT_DELAY: Duration = Duration::from_secs(1);
const ATTEMPTS_BEFORE_START: u32 = 3;

#[derive(Clone)]
pub struct Link {
    client: Arc<Mutex<Option<Arc<Client>>>>,
    handle: AppHandle<State>,
}

impl Link {
    pub fn start(handle: AppHandle<State>) -> Self {
        let link = Self {
            client: Arc::default(),
            handle,
        };
        let connecting = link.clone();
        std::thread::spawn(move || connecting.stay_connected());
        link
    }

    #[cfg(test)]
    pub fn over(client: Client, handle: AppHandle<State>) -> Self {
        Self {
            client: Arc::new(Mutex::new(Some(Arc::new(client)))),
            handle,
        }
    }

    fn stay_connected(&self) {
        let mut failures = ATTEMPTS_BEFORE_START;
        loop {
            match self.connect(failures >= ATTEMPTS_BEFORE_START) {
                Ok(closed) => {
                    closed.recv().ok();
                    *self.client() = None;
                    self.handle.update(|state, _| state.disconnected());
                    failures = 0;
                }
                Err(error) => {
                    if failures >= ATTEMPTS_BEFORE_START {
                        self.report(error.to_string());
                    }
                    failures += 1;
                }
            }
            sleep(RECONNECT_DELAY);
        }
    }

    fn connect(&self, may_start: bool) -> anyhow::Result<Receiver<()>> {
        let events = self.handle.clone();
        let (open, closed) = channel::<()>();
        let on_event = move |event: Event| {
            let _ = &open;
            events.update(move |state, tx| state.receive(event, tx));
        };
        let client = Arc::new(if may_start {
            Client::connect_or_start(on_event)?
        } else {
            Client::connect(on_event)?
        });
        *self.client() = Some(Arc::clone(&client));
        client.send(Request::Subscribe, |_| {})?;
        Ok(closed)
    }

    fn client(&self) -> MutexGuard<'_, Option<Arc<Client>>> {
        self.client.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn report(&self, message: String) {
        self.handle
            .update(move |state, _| state.lost_daemon(message));
    }

    pub fn send(
        &self,
        request: Request,
        on_answer: impl FnOnce(&mut State, Answer, &mut Tx) + Send + 'static,
    ) {
        let handle = self.handle.clone();
        let client = self.client().clone();
        if let Some(client) = client {
            client
                .send(request, move |answer| {
                    handle.update(move |state, tx| on_answer(state, answer, tx));
                })
                .ok();
        }
    }

    pub fn control(&self, control: Control) {
        self.tell(Request::Control(control));
    }

    pub fn tell(&self, request: Request) {
        self.send(request, |state, answer, tx| {
            if let Err(message) = answer {
                state.toast(message, tx);
            }
        });
    }

    pub fn call<T: DeserializeOwned + Send + 'static>(
        &self,
        method: Method,
        path: impl Into<String>,
        body: Option<Value>,
        on_answer: impl FnOnce(&mut State, Result<T, String>, &mut Tx) + Send + 'static,
    ) {
        let request = Request::Api {
            method,
            path: path.into(),
            body,
        };
        self.send(request, move |state, answer, tx| {
            let value = answer.and_then(|response: Response| {
                response.into_value().map_err(|error| error.to_string())
            });
            on_answer(state, value, tx);
        });
    }
}
