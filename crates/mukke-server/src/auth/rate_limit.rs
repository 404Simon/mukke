use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;

use crate::app::AppState;

const WINDOW: Duration = Duration::from_secs(60);
const PER_IP_LIMIT: usize = 5;
const GLOBAL_LIMIT: usize = 30;

#[derive(Default)]
struct Bucket {
    global: VecDeque<Instant>,
    per_ip: HashMap<IpAddr, VecDeque<Instant>>,
}

static BUCKETS: LazyLock<Mutex<HashMap<PathBuf, Bucket>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn check(state: &AppState, peer: SocketAddr, headers: &HeaderMap) -> Result<(), u64> {
    let ip = client_ip(state, peer, headers);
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
        .filter(|queue| queue.len() >= PER_IP_LIMIT)
        .map(|queue| retry_after(queue, now));
    let global_retry =
        (bucket.global.len() >= GLOBAL_LIMIT).then(|| retry_after(&bucket.global, now));
    match (ip_retry, global_retry) {
        (Some(per_ip), Some(global)) => return Err(per_ip.max(global)),
        (Some(retry), None) | (None, Some(retry)) => return Err(retry),
        (None, None) => {}
    }
    bucket.global.push_back(now);
    bucket.per_ip.entry(ip).or_default().push_back(now);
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

fn client_ip(state: &AppState, peer: SocketAddr, headers: &HeaderMap) -> IpAddr {
    if state.config.is_trusted_proxy(peer.ip()) {
        for value in headers.get_all("x-forwarded-for") {
            if let Ok(text) = value.to_str()
                && let Some(ip) = text
                    .split(',')
                    .find_map(|part| part.trim().parse::<IpAddr>().ok())
            {
                return ip;
            }
        }
    }
    peer.ip()
}
