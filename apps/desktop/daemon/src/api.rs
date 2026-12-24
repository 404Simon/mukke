use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use futures_util::StreamExt;
use mukke_api::Id;
use mukke_api::auth::{GuestLoginRequest, LoginRequest, LoginResponse};
use mukke_api::entities::{DeviceClient, ErrorBody};
use mukke_api::ops::VersionInfo;
use mukke_desktop_core::protocol::{Account, Credentials, Method};
use reqwest::multipart::{Form, Part};
use reqwest::{Body, Client, RequestBuilder, Response, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::fs::File;
use tokio_util::io::ReaderStream;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const STALL_TIMEOUT: Duration = Duration::from_secs(30);
const PATIENCE: Duration = Duration::from_mins(15);
const UPLOAD_CHUNK: usize = 256 * 1024;
const DEFAULT_PORT: u16 = 4747;
const LOCAL_SUFFIXES: [&str; 5] = [".local", ".lan", ".home", ".internal", ".home.arpa"];

#[derive(Debug)]
pub enum Error {
    Unreachable,
    Unauthorized,
    Rejected { status: u16, message: String },
    Local(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable => formatter.write_str("The server can't be reached"),
            Self::Unauthorized => formatter.write_str("Wrong username, password or PIN"),
            Self::Rejected { message, .. } | Self::Local(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        tracing::debug!(%error, "request failed");
        if error.is_decode() {
            Self::Local("The server sent an unexpected answer".to_owned())
        } else {
            Self::Unreachable
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Local(error.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Serialize, Deserialize)]
pub struct Login {
    pub account: Account,
    pub device_id: Id,
    pub token: String,
}

pub struct Api {
    http: Client,
    patient_http: Client,
    login: Mutex<Option<Login>>,
}

impl Api {
    pub fn new(login: Option<Login>) -> anyhow::Result<Self> {
        Ok(Self {
            http: Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(STALL_TIMEOUT)
                .build()?,
            patient_http: Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .timeout(PATIENCE)
                .build()?,
            login: Mutex::new(login),
        })
    }

    pub fn login(&self) -> Option<Login> {
        self.login
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set_login(&self, login: Option<Login>) {
        *self.login.lock().unwrap_or_else(PoisonError::into_inner) = login;
    }

    pub async fn sign_in(
        &self,
        address: &str,
        credentials: Credentials,
        device_name: String,
    ) -> Result<Login> {
        let server = self.find_server(address).await?;
        let client = DeviceClient::Desktop;
        let request = match credentials {
            Credentials::Password { username, password } => self
                .http
                .post(endpoint(&server, "auth/login")?)
                .json(&LoginRequest {
                    username,
                    password,
                    device_name,
                    client,
                }),
            Credentials::Guest { pin } => {
                self.http
                    .post(endpoint(&server, "auth/guest")?)
                    .json(&GuestLoginRequest {
                        pin,
                        device_name,
                        client,
                    })
            }
        };
        let response: LoginResponse = accept(request).await?.json().await?;
        let token = response
            .token
            .ok_or_else(|| Error::Local("The server sent no token".to_owned()))?;
        Ok(Login {
            account: Account {
                server: server.to_string(),
                user: response.user.into(),
            },
            device_id: response.device.id,
            token,
        })
    }

    async fn find_server(&self, address: &str) -> Result<Url> {
        let server = parse_address(address)
            .ok_or_else(|| Error::Local("That is not a valid address".to_owned()))?;
        let response = accept(self.http.get(endpoint(&server, "version")?)).await?;
        let mut reached = response.url().clone();
        let _: VersionInfo = response.json().await?;
        let path = reached.path().trim_end_matches("api/v1/version").to_owned();
        reached.set_path(&path);
        Ok(reached)
    }

    fn request(&self, method: Method, path: &str) -> Result<RequestBuilder> {
        self.request_over(&self.http, method, path)
    }

    fn request_over(&self, http: &Client, method: Method, path: &str) -> Result<RequestBuilder> {
        let login = self.login().ok_or(Error::Unauthorized)?;
        let server =
            Url::parse(&login.account.server).map_err(|error| Error::Local(error.to_string()))?;
        let method = match method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Put => reqwest::Method::PUT,
            Method::Patch => reqwest::Method::PATCH,
            Method::Delete => reqwest::Method::DELETE,
        };
        let url = endpoint(&server, path)?;
        Ok(http.request(method, url).bearer_auth(login.token))
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let response = accept(self.request(Method::Get, path)?).await?;
        Ok(response.json().await?)
    }

    pub async fn download(&self, path: &str) -> Result<Response> {
        accept(self.request(Method::Get, path)?).await
    }

    pub async fn download_patiently(&self, path: &str) -> Result<Response> {
        accept(self.request_over(&self.patient_http, Method::Get, path)?).await
    }

    pub async fn picture(&self, url: &str) -> Result<Response> {
        accept(self.http.get(url)).await
    }

    pub async fn call(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Value> {
        let mut request = self.request(method, path)?;
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = accept(request).await?;
        if response.status() == StatusCode::NO_CONTENT {
            return Ok(Value::Null);
        }
        Ok(response.json().await?)
    }

    #[allow(clippy::cast_precision_loss)]
    pub async fn upload(
        &self,
        path: &Path,
        playlist_id: Option<Id>,
        on_progress: impl Fn(f32) + Send + Sync + 'static,
    ) -> Result<Value> {
        let file = File::open(path).await?;
        let size = file.metadata().await?.len();
        let sent = AtomicU64::new(0);
        let chunks = ReaderStream::with_capacity(file, UPLOAD_CHUNK).inspect(move |chunk| {
            let length = chunk.as_ref().map_or(0, |chunk| chunk.len() as u64);
            let sent = sent.fetch_add(length, Ordering::Relaxed) + length;
            on_progress(sent as f32 / size.max(1) as f32);
        });
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let part =
            Part::stream_with_length(Body::wrap_stream(chunks), size).file_name(name.into_owned());
        let mut form = Form::new();
        if let Some(playlist_id) = playlist_id {
            form = form.text("playlistId", playlist_id.to_string());
        }
        let request = self
            .request_over(&self.patient_http, Method::Post, "ingest/uploads")?
            .multipart(form.part("files[]", part));
        Ok(accept(request).await?.json().await?)
    }

    pub fn socket(&self) -> Option<(Url, Login)> {
        let login = self.login()?;
        let server = Url::parse(&login.account.server).ok()?;
        let mut url = endpoint(&server, "ws").ok()?;
        let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
        url.set_scheme(scheme).ok()?;
        Some((url, login))
    }
}

async fn accept(request: RequestBuilder) -> Result<Response> {
    let response = request.send().await?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    if status == StatusCode::UNAUTHORIZED {
        return Err(Error::Unauthorized);
    }
    let message = response.json().await.map_or_else(
        |_| format!("The server answered with {status}"),
        |body: ErrorBody| body.error.message,
    );
    Err(Error::Rejected {
        status: status.as_u16(),
        message,
    })
}

fn endpoint(server: &Url, path: &str) -> Result<Url> {
    server
        .join(&format!("api/v1/{path}"))
        .map_err(|error| Error::Local(error.to_string()))
}

fn parse_address(input: &str) -> Option<Url> {
    let address = input.trim();
    let mut url = if address.contains("://") {
        Url::parse(address).ok()?
    } else {
        guess_scheme(address)?
    };
    url.host_str()?;
    url.set_query(None);
    url.set_fragment(None);
    url.set_username("").ok()?;
    url.set_password(None).ok()?;
    let path = format!("{}/", url.path().trim_end_matches('/'));
    url.set_path(&path);
    Some(url)
}

fn guess_scheme(address: &str) -> Option<Url> {
    let mut plain = Url::parse(&format!("http://{address}")).ok()?;
    let host = plain.host_str()?;
    let is_name = host.parse::<std::net::IpAddr>().is_err() && !host.starts_with('[');
    let is_local = !is_name
        || !host.contains('.')
        || LOCAL_SUFFIXES.iter().any(|suffix| host.ends_with(suffix));
    if !is_local {
        return Url::parse(&format!("https://{address}")).ok();
    }
    let authority = address.split('/').next().unwrap_or_default();
    let after_host = authority.rsplit(']').next().unwrap_or_default();
    if !after_host.contains(':') {
        plain.set_port(Some(DEFAULT_PORT)).ok()?;
    }
    Some(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_get_the_likely_scheme_and_port() {
        for (input, expected) in [
            ("music.example.org", "https://music.example.org/"),
            ("example.org/mukke/", "https://example.org/mukke/"),
            ("192.168.1.5", "http://192.168.1.5:4747/"),
            ("nas.local:8080", "http://nas.local:8080/"),
            ("localhost", "http://localhost:4747/"),
            ("[::1]", "http://[::1]:4747/"),
            ("http://music.example.org?x=1", "http://music.example.org/"),
        ] {
            let parsed = parse_address(input).expect(input);
            assert_eq!(parsed.as_str(), expected);
        }
        assert!(parse_address("").is_none());
    }
}
