use std::collections::HashMap;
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
use reqwest::header::{AUTHORIZATION, HeaderMap};
use reqwest::multipart::{Form, Part};
use reqwest::redirect::{Action, Attempt, Policy};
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
const MAX_REDIRECTS: usize = 10;
const DEFAULT_PORT: u16 = 4747;
const GATEWAY_REFUSED: &str =
    "The proxy in front of the server refused access. Check the HTTP headers.";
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
    #[serde(default)]
    headers: HashMap<String, String>,
}

impl Login {
    pub fn headers(&self) -> Result<HeaderMap> {
        header_map(&self.headers)
    }
}

pub struct Api {
    http: Client,
    patient_http: Client,
    public_http: Client,
    login: Mutex<Option<Login>>,
}

impl Api {
    pub fn new(login: Option<Login>) -> anyhow::Result<Self> {
        Ok(Self {
            http: Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(STALL_TIMEOUT)
                .redirect(Policy::custom(stay_on_host))
                .build()?,
            patient_http: Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .timeout(PATIENCE)
                .redirect(Policy::custom(stay_on_host))
                .build()?,
            public_http: Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(STALL_TIMEOUT)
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
        headers: HashMap<String, String>,
        credentials: Credentials,
        device_name: String,
    ) -> Result<Login> {
        let header_map = header_map(&headers)?;
        let server = self.find_server(address, &header_map).await?;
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
        let response: LoginResponse = accept(request.headers(header_map)).await?.json().await?;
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
            headers,
        })
    }

    async fn find_server(&self, address: &str, headers: &HeaderMap) -> Result<Url> {
        let server = parse_address(address)
            .ok_or_else(|| Error::Local("That is not a valid address".to_owned()))?;
        let http = if headers.is_empty() {
            &self.public_http
        } else {
            &self.http
        };
        let request = http.get(endpoint(&server, "version")?);
        let response =
            accept(request.headers(headers.clone()))
                .await
                .map_err(|error| match error {
                    Error::Unauthorized
                    | Error::Rejected {
                        status: 302 | 403, ..
                    } => Error::Local(GATEWAY_REFUSED.to_owned()),
                    error => error,
                })?;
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
        Ok(http
            .request(method, url)
            .headers(login.headers()?)
            .bearer_auth(login.token))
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
        accept(self.public_http.get(url)).await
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

fn header_map(headers: &HashMap<String, String>) -> Result<HeaderMap> {
    let map = HeaderMap::try_from(headers)
        .map_err(|_| Error::Local("A header has an invalid name or value".to_owned()))?;
    if map.contains_key(AUTHORIZATION) {
        return Err(Error::Local(
            "mukke already uses the Authorization header".to_owned(),
        ));
    }
    Ok(map)
}

fn stay_on_host(attempt: Attempt) -> Action {
    let previous = attempt.previous();
    if previous.len() > MAX_REDIRECTS {
        attempt.error("too many redirects")
    } else if previous.last().and_then(Url::host_str) == attempt.url().host_str() {
        attempt.follow()
    } else {
        attempt.stop()
    }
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
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;

    const TOKEN: &str = "p-access-token: secret";

    fn token_header() -> HashMap<String, String> {
        HashMap::from([("P-Access-Token".to_owned(), "secret".to_owned())])
    }

    async fn gateway(answers: Vec<String>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
        let address = format!("http://{}", listener.local_addr().expect("address"));
        let requests = tokio::spawn(async move {
            let mut requests = Vec::new();
            for answer in answers {
                let (stream, _) = listener.accept().await.expect("connection");
                let mut stream = BufReader::new(stream);
                let mut request = String::new();
                while !request.ends_with("\r\n\r\n") {
                    stream.read_line(&mut request).await.expect("request");
                }
                let length = request
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: "))
                    .map_or(0, |length| length.parse().expect("length"));
                let mut body = vec![0; length];
                stream.read_exact(&mut body).await.expect("body");
                stream.write_all(answer.as_bytes()).await.expect("answer");
                requests.push(request);
            }
            requests
        });
        (address, requests)
    }

    fn answer(status: &str, body: &str) -> String {
        let length = body.len();
        format!("HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: {length}\r\n\r\n{body}")
    }

    fn login(server: String) -> Login {
        let account = serde_json::json!({
            "account": {
                "server": server,
                "user": {"id": Id::new(), "name": "dev", "guest": false, "admin": false},
            },
            "device_id": Id::new(),
            "token": "session",
            "headers": token_header(),
        });
        serde_json::from_value(account).expect("login")
    }

    async fn sign_in(address: &str) -> Result<Login> {
        let pin = "12345678".to_owned();
        Api::new(None)
            .expect("api")
            .sign_in(
                address,
                token_header(),
                Credentials::Guest { pin },
                String::new(),
            )
            .await
    }

    #[tokio::test]
    async fn every_request_carries_the_headers() {
        let (address, requests) = gateway(vec![answer("200 OK", "[]"); 2]).await;
        let api = Api::new(Some(login(address))).expect("api");
        api.download("library").await.expect("answer");
        api.download_patiently("library").await.expect("answer");
        for request in requests.await.expect("requests") {
            assert!(request.contains(TOKEN), "{request}");
            assert!(
                request.contains("authorization: Bearer session"),
                "{request}"
            );
        }
    }

    #[tokio::test]
    async fn the_socket_carries_the_headers() {
        let (address, requests) = gateway(vec![answer("401 Unauthorized", "")]).await;
        let api = Api::new(Some(login(address))).expect("api");
        let local = tokio::task::LocalSet::new();
        let requests = local
            .run_until(async {
                let _socket = crate::socket::Socket::open(api.into(), |_| {});
                requests.await.expect("requests")
            })
            .await;
        assert!(requests[0].contains(TOKEN), "{}", requests[0]);
    }

    #[tokio::test]
    async fn a_refusing_gateway_is_not_a_wrong_password() {
        let (address, requests) = gateway(vec![answer("401 Unauthorized", "Unauthorized")]).await;
        let error = sign_in(&address).await.err().expect("refusal");
        assert_eq!(error.to_string(), GATEWAY_REFUSED);
        assert!(requests.await.expect("requests")[0].contains(TOKEN));
    }

    #[tokio::test]
    async fn headers_stay_on_their_host() {
        let redirect = answer("302 Found\r\nlocation: http://localhost:1/", "");
        let (address, _requests) = gateway(vec![redirect]).await;
        let error = sign_in(&address).await.err().expect("refusal");
        assert_eq!(error.to_string(), GATEWAY_REFUSED);
    }

    #[test]
    fn the_authorization_header_is_reserved() {
        let headers = HashMap::from([("authorization".to_owned(), "Basic x".to_owned())]);
        assert!(header_map(&headers).is_err());
    }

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
