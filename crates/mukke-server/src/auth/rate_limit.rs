use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, Once};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use mukke_api::Id;

use crate::app::AppState;

const WINDOW: Duration = Duration::from_secs(60);
const FORWARDED_FOR: &str = "x-forwarded-for";

type Attempts = HashMap<(PathBuf, Client), VecDeque<Instant>>;

#[derive(PartialEq, Eq, Hash)]
enum Client {
    Network(IpAddr),
    User(Id),
}

static ATTEMPTS: LazyLock<Mutex<Attempts>> = LazyLock::new(Mutex::default);
static UNTRUSTED_PROXY_WARNING: Once = Once::new();

pub fn check(state: &AppState, peer: SocketAddr, headers: &HeaderMap) -> Result<(), u64> {
    let network = network(client_ip(state, peer, headers));
    attempt(state, Client::Network(network))
}

pub fn check_user(state: &AppState, user_id: Id) -> Result<(), u64> {
    attempt(state, Client::User(user_id))
}

fn attempt(state: &AppState, client: Client) -> Result<(), u64> {
    let now = Instant::now();
    let mut attempts = ATTEMPTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    attempts.retain(|_, queue| {
        prune(queue, now);
        !queue.is_empty()
    });
    let queue = attempts
        .entry((state.paths.data.clone(), client))
        .or_default();
    if queue.len() >= state.config.login_limit {
        return Err(retry_after(queue, now));
    }
    queue.push_back(now);
    Ok(())
}

fn prune(queue: &mut VecDeque<Instant>, now: Instant) {
    while queue
        .front()
        .is_some_and(|time| now.duration_since(*time) >= WINDOW)
    {
        queue.pop_front();
    }
}

fn retry_after(queue: &VecDeque<Instant>, now: Instant) -> u64 {
    queue.front().map_or(1, |oldest| {
        let remaining = WINDOW.saturating_sub(now.duration_since(*oldest));
        let seconds = u64::try_from(remaining.as_millis().div_ceil(1000)).unwrap_or(1);
        seconds.max(1)
    })
}

fn network(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() & !u128::from(u64::MAX)).into(),
        ip @ IpAddr::V4(_) => ip,
    }
}

fn client_ip(state: &AppState, peer: SocketAddr, headers: &HeaderMap) -> IpAddr {
    if !state.config.is_trusted_proxy(peer.ip()) {
        if is_local(peer.ip()) && headers.contains_key(FORWARDED_FOR) {
            UNTRUSTED_PROXY_WARNING.call_once(|| warn_about_untrusted_proxy(peer.ip()));
        }
        return peer.ip();
    }
    headers
        .get_all(FORWARDED_FOR)
        .iter()
        .rev()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.rsplit(','))
        .filter_map(|part| part.trim().parse::<IpAddr>().ok())
        .find(|ip| !state.config.is_trusted_proxy(*ip))
        .unwrap_or_else(|| peer.ip())
}

fn is_local(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_loopback(),
    }
}

fn warn_about_untrusted_proxy(peer: IpAddr) {
    tracing::warn!(
        "{peer} looks like a reverse proxy but is not in MUKKE_TRUSTED_PROXIES, \
         so everyone behind it shares one login limit"
    );
}
