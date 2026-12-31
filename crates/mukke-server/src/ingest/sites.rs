use anyhow::{Context, ensure};
use reqwest::Url;

pub const EXTRACTORS: &str = r"youtube.*,soundcloud.*,bandcamp.*,mixcloud.*,archive\.org";

const HOSTS: [&str; 6] = [
    "youtube.com",
    "youtu.be",
    "soundcloud.com",
    "bandcamp.com",
    "mixcloud.com",
    "archive.org",
];
const SOUNDCLOUD_SHARE_HOST: &str = "on.soundcloud.com";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteUrl(Url);

impl SiteUrl {
    pub fn parse(input: &str) -> anyhow::Result<Self> {
        let input = input.trim();
        let url = if input.contains("://") {
            Url::parse(input)
        } else {
            Url::parse(&format!("https://{input}"))
        }
        .context("This is not a valid link")?;
        let supported = matches!(url.scheme(), "http" | "https")
            && url
                .host_str()
                .is_some_and(|host| HOSTS.iter().any(|site| belongs_to(host, site)));
        ensure!(
            supported,
            "Only links from YouTube, SoundCloud, Bandcamp, Mixcloud and the Internet Archive work"
        );
        Ok(Self(url))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub fn soundcloud_share_path(&self) -> Option<&str> {
        (self.0.host_str() == Some(SOUNDCLOUD_SHARE_HOST)).then(|| self.0.path())
    }
}

fn belongs_to(host: &str, site: &str) -> bool {
    host.strip_suffix(site)
        .is_some_and(|subdomain| subdomain.is_empty() || subdomain.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_sites_are_accepted() {
        for link in [
            "https://music.youtube.com/watch?v=abc",
            "www.youtube.com/watch?v=abc",
            "https://youtu.be/abc",
            "https://soundcloud.com/artist/song",
            "http://artist.bandcamp.com/album/first",
            "https://www.mixcloud.com/host/show/",
            " https://archive.org/details/concert ",
        ] {
            assert!(SiteUrl::parse(link).is_ok(), "{link}");
        }
    }

    #[test]
    fn other_addresses_are_rejected() {
        for link in [
            "",
            "http://127.0.0.1:8000/a.mp3",
            "http://analyser:8000",
            "http://127.0.0.1:8000?x.bandcamp.com/track/1",
            "http://127.0.0.1#.bandcamp.com/track/1",
            r"http://127.0.0.1\.bandcamp.com/track/1",
            "http://bandcamp.com@127.0.0.1/track/1",
            "https://notyoutube.com/watch?v=abc",
            "https://youtube.com.example.org/watch?v=abc",
            "file://youtube.com/etc/passwd",
            "ytsearch:song",
        ] {
            assert!(SiteUrl::parse(link).is_err(), "{link}");
        }
    }
}
