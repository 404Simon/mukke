use std::sync::{Arc, OnceLock};

use mukke_desktop_core::client::{Answer, Client};
use mukke_desktop_core::protocol::{Control, Event, Method, Request, Response};
use rune::{AppHandle, Tx};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::state::State;

#[derive(Clone)]
pub struct Link {
    client: Arc<OnceLock<Client>>,
    handle: AppHandle<State>,
}

impl Link {
    pub fn start(handle: AppHandle<State>) -> Self {
        let link = Self {
            client: Arc::default(),
            handle,
        };
        let connecting = link.clone();
        std::thread::spawn(move || connecting.connect());
        link
    }

    fn connect(&self) {
        let events = self.handle.clone();
        let connected = Client::connect_or_start(move |event: Event| {
            events.update(move |state, tx| state.receive(event, tx));
        });
        match connected {
            Ok(client) => {
                let subscribed = client.send(Request::Subscribe, |_| {});
                let _ = self.client.set(client);
                if let Err(error) = subscribed {
                    self.report(error.to_string());
                }
            }
            Err(error) => self.report(error.to_string()),
        }
    }

    fn report(&self, message: String) {
        self.handle
            .update(move |state, tx| state.lost_daemon(message, tx));
    }

    pub fn send(
        &self,
        request: Request,
        on_answer: impl FnOnce(&mut State, Answer, &mut Tx) + Send + 'static,
    ) {
        let handle = self.handle.clone();
        let sent = self.client.get().map(|client| {
            client.send(request, move |answer| {
                handle.update(move |state, tx| on_answer(state, answer, tx));
            })
        });
        if let Some(Err(error)) = sent {
            self.report(error.to_string());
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
