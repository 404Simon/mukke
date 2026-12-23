use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;
use wiremock::matchers::{method, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MUSICBRAINZ: &str = r#"{
  "created": "2026-01-01T00:00:00.000Z",
  "count": 1,
  "offset": 0,
  "recordings": [
    {
      "id": "6f1a7d64-6c1f-4f0a-9d0b-1f2a3b4c5d6e",
      "title": "Morning",
      "length": 2000,
      "score": 100,
      "artist-credit": [
        {
          "name": "The Testers",
          "artist": {
            "id": "1c2d3e4f-5a6b-4c7d-8e9f-0a1b2c3d4e5f",
            "name": "The Testers",
            "sort-name": "Testers, The"
          }
        }
      ],
      "releases": [
        {
          "id": "2d3e4f5a-6b7c-4d8e-9f0a-1b2c3d4e5f60",
          "title": "First Light",
          "date": "2024",
          "status": "Official",
          "release-group": {
            "id": "3e4f5a6b-7c8d-4e9f-8a0b-1c2d3e4f5a60",
            "primary-type": "Album"
          },
          "media": [
            {
              "position": 1,
              "track-count": 3,
              "track": [{ "number": "1", "title": "Morning", "length": 2000 }]
            }
          ]
        }
      ]
    }
  ]
}"#;

const LRCLIB: &str = r#"{
  "id": 1,
  "trackName": "Morning",
  "artistName": "The Testers",
  "albumName": "First Light",
  "duration": 2.0,
  "instrumental": false,
  "plainLyrics": "Morning light\nTesters rise",
  "syncedLyrics": "[00:00.00]Morning light\n[00:01.00]Testers rise"
}"#;

const COVER: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

pub struct Fakes {
    pub musicbrainz: String,
    pub cover_art: String,
    pub lrclib: String,
    bin: TempDir,
    servers: Vec<MockServer>,
}

impl Fakes {
    pub async fn start() -> Self {
        let musicbrainz = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex("^/ws/2/.*"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("content-type", "application/json")
                    .set_body_string(MUSICBRAINZ),
            )
            .mount(&musicbrainz)
            .await;
        let cover_art = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex("^/(release|release-group)/.*"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("content-type", "image/png")
                    .set_body_bytes(COVER),
            )
            .mount(&cover_art)
            .await;
        let lrclib = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex("^/api/(get|search)$"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("content-type", "application/json")
                    .set_body_string(LRCLIB),
            )
            .mount(&lrclib)
            .await;
        let bin = tempfile::tempdir().expect("fake bin dir");
        let sample = bin.path().join("sample.opus");
        std::fs::copy(
            super::fixture("The Testers/First Light (2024)/03 - Evening.opus"),
            &sample,
        )
        .expect("sample fixture");
        for (name, body) in scripts() {
            write_script(bin.path(), name, body);
        }
        Self {
            musicbrainz: musicbrainz.uri(),
            cover_art: cover_art.uri(),
            lrclib: lrclib.uri(),
            bin,
            servers: vec![musicbrainz, cover_art, lrclib],
        }
    }

    pub fn bin_dir(&self) -> &Path {
        self.bin.path()
    }

    pub fn write_script(&self, name: &str, body: &str) {
        write_script(self.bin.path(), name, body);
    }

    pub fn command(&self, name: &str) -> Command {
        Command::new(self.bin.path().join(name))
    }

    pub fn server_count(&self) -> usize {
        self.servers.len()
    }
}

fn write_script(dir: &Path, name: &str, body: &str) {
    let path: PathBuf = dir.join(name);
    std::fs::write(&path, body).expect("write fake script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&path)
            .expect("script metadata")
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).expect("script mode");
    }
}

fn scripts() -> [(&'static str, &'static str); 4] {
    [
        (
            "yt-dlp",
            r#"#!/usr/bin/env bash
set -euo pipefail
out=""
dump=0
while [ $# -gt 0 ]; do
  case "$1" in
    -o|--output) out="$2"; shift 2 ;;
    -J|--dump-json) dump=1; shift ;;
    *) shift ;;
  esac
done
if [ "$dump" = "1" ]; then
  echo '{"id":"fake-song","title":"Morning","duration":2,"artist":"The Testers","album":"First Light"}'
fi
if [ -n "$out" ]; then
  out="${out//%(ext)s/opus}"
  mkdir -p "$(dirname "$out")"
  cp "$(dirname "$0")/sample.opus" "$out"
fi
"#,
        ),
        (
            "ytm-search",
            r#"#!/usr/bin/env bash
set -euo pipefail
if [ "$1" = "song" ]; then
  echo '{"title":"Morning","artists":["The Testers"]}'
  exit 0
fi
echo '[{"kind":"song","sourceId":"fake-song","title":"Morning","artists":["The Testers"],"album":"First Light","year":2024,"durationMs":2000}]'
"#,
        ),
        (
            "rsgain",
            r#"#!/usr/bin/env bash
set -euo pipefail
echo "Analyzing 1 file"
echo "  sample.opus: -3.21 dB"
"#,
        ),
        (
            "fpcalc",
            r#"#!/usr/bin/env bash
set -euo pipefail
echo '{"duration": 2, "fingerprint": "FAKEFINGERPRINT"}'
"#,
        ),
    ]
}
