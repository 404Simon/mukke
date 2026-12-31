use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::{Context, bail};
use ipnet::IpNet;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub metrics_bind: Option<SocketAddr>,
    pub data_dir: PathBuf,
    pub music_dir: PathBuf,
    pub public_url: Option<String>,
    pub admin_username: Option<String>,
    pub admin_password: Option<String>,
    pub trusted_proxies: Vec<IpNet>,
    pub cookie_secure: bool,
    pub transcode_cache_gb: u64,
    pub ingest_workers: usize,
    pub user_quota_gb: u64,
    pub min_free_disk_gb: u64,
    pub ytdlp_auto_update: bool,
    pub log: String,
    pub login_limit: usize,
    pub analyser_url: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bind: "0.0.0.0:4747".parse().expect("valid default bind address"),
            metrics_bind: None,
            data_dir: PathBuf::from("/data"),
            music_dir: PathBuf::from("/music"),
            public_url: None,
            admin_username: None,
            admin_password: None,
            trusted_proxies: vec!["172.16.0.0/12".parse().expect("valid default CIDR")],
            cookie_secure: true,
            transcode_cache_gb: 20,
            ingest_workers: 2,
            user_quota_gb: 25,
            min_free_disk_gb: 5,
            ytdlp_auto_update: true,
            log: "info".to_owned(),
            login_limit: 5,
            analyser_url: None,
        }
    }
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let default = Self::default();
        let trusted_proxies = match env("MUKKE_TRUSTED_PROXIES") {
            Some(raw) => raw
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .map(|s| {
                    s.trim()
                        .parse()
                        .with_context(|| format!("invalid CIDR: {s}"))
                })
                .collect::<anyhow::Result<Vec<IpNet>>>()?,
            None => default.trusted_proxies,
        };
        let config = Self {
            bind: parse_address("MUKKE_BIND")?.unwrap_or(default.bind),
            metrics_bind: parse_address("MUKKE_METRICS_BIND")?,
            data_dir: std::path::absolute(
                env("MUKKE_DATA_DIR").map_or(default.data_dir, PathBuf::from),
            )?,
            music_dir: std::path::absolute(
                env("MUKKE_MUSIC_DIR").map_or(default.music_dir, PathBuf::from),
            )?,
            public_url: env("MUKKE_PUBLIC_URL"),
            admin_username: env("MUKKE_ADMIN_USERNAME"),
            admin_password: env("MUKKE_ADMIN_PASSWORD"),
            trusted_proxies,
            cookie_secure: parse_bool("MUKKE_COOKIE_SECURE", default.cookie_secure)?,
            transcode_cache_gb: parse_num("MUKKE_TRANSCODE_CACHE_GB", default.transcode_cache_gb)?,
            ingest_workers: parse_num("MUKKE_INGEST_WORKERS", default.ingest_workers)?,
            user_quota_gb: parse_num("MUKKE_USER_QUOTA_GB", default.user_quota_gb)?,
            min_free_disk_gb: parse_num("MUKKE_MIN_FREE_DISK_GB", default.min_free_disk_gb)?,
            ytdlp_auto_update: parse_bool("MUKKE_YTDLP_AUTO_UPDATE", default.ytdlp_auto_update)?,
            log: env("MUKKE_LOG").unwrap_or(default.log),
            login_limit: parse_num("MUKKE_LOGIN_LIMIT", default.login_limit)?,
            analyser_url: env("MUKKE_ANALYSER_URL"),
        };
        if config.ingest_workers == 0 {
            bail!("MUKKE_INGEST_WORKERS must be at least 1");
        }
        Ok(config)
    }

    pub fn is_trusted_proxy(&self, ip: std::net::IpAddr) -> bool {
        self.trusted_proxies.iter().any(|net| net.contains(&ip))
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn parse_address(name: &str) -> anyhow::Result<Option<SocketAddr>> {
    env(name)
        .map(|v| v.parse().with_context(|| format!("invalid {name}: {v}")))
        .transpose()
}

fn parse_bool(name: &str, default: bool) -> anyhow::Result<bool> {
    match env(name) {
        Some(v) => match v.as_str() {
            "1" | "true" | "TRUE" => Ok(true),
            "0" | "false" | "FALSE" => Ok(false),
            _ => bail!("invalid {name}: {v}"),
        },
        None => Ok(default),
    }
}

fn parse_num<T: std::str::FromStr>(name: &str, default: T) -> anyhow::Result<T>
where
    T::Err: std::fmt::Display,
{
    match env(name) {
        Some(v) => v
            .parse()
            .map_err(|e| anyhow::anyhow!("invalid {name}: {e}")),
        None => Ok(default),
    }
}
