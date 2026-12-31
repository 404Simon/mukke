use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use mukke_api::Id;

use crate::app::AppState;

const WINDOW: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Bucket {
    global: VecDeque<Instant>,
    per_ip: HashMap<IpAddr, VecDeque<Instant>>,
}

static BUCKETS: LazyLock<Mutex<HashMap<PathBuf, Bucket>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn check(state: &AppState, peer: SocketAddr, headers: &HeaderMap) -> Result<(), u64> {
    let ip = network(client_ip(state, peer, headers));
    let now = Instant::now();
    let mut buckets = BUCKETS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let bucket = buckets.entry(state.paths.data.clone()).or_default();
    prune(&mut bucket.global, now);
    bucket.per_ip.retain(|_, queue| {
        prune(queue, now);
        !queue.is_empty()
    });
    let ip_retry = bucket
        .per_ip
        .get(&ip)
        .filter(|queue| queue.len() >= state.config.login_limit)
        .map(|queue| retry_after(queue, now));
    let global_retry = (bucket.global.len() >= state.config.login_limit * 6)
        .then(|| retry_after(&bucket.global, now));
    match (ip_retry, global_retry) {
        (Some(per_ip), Some(global)) => return Err(per_ip.max(global)),
        (Some(retry), None) | (None, Some(retry)) => return Err(retry),
        (None, None) => {}
    }
    bucket.global.push_back(now);
    bucket.per_ip.entry(ip).or_default().push_back(now);
    Ok(())
}

pub fn check_user(state: &AppState, user_id: Id) -> Result<(), u64> {
    static ATTEMPTS: LazyLock<Mutex<HashMap<Id, VecDeque<Instant>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let now = Instant::now();
    let mut attempts = ATTEMPTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    attempts.retain(|_, queue| {
        prune(queue, now);
        !queue.is_empty()
    });
    let queue = attempts.entry(user_id).or_default();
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
        return peer.ip();
    }
    headers
        .get_all("x-forwarded-for")
        .iter()
        .rev()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.rsplit(','))
        .filter_map(|part| part.trim().parse::<IpAddr>().ok())
        .find(|ip| !state.config.is_trusted_proxy(*ip))
        .unwrap_or_else(|| peer.ip())
}
