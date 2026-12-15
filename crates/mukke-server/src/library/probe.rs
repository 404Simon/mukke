use std::fs::File;
use std::path::Path;

use anyhow::{Context, anyhow};
use lofty::config::{ParseOptions, ParsingMode};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::id3::v2::{Frame, SyncTextContentType, SynchronizedTextFrame, TimestampFormat};
use lofty::mpeg::MpegFile;
use lofty::picture::PictureType;
use lofty::tag::{ItemKey, Tag};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;

#[derive(Clone, Debug)]
pub struct EmbeddedLyrics {
    pub synced: bool,
    pub body: String,
}

#[derive(Clone, Debug, Default)]
pub struct Probed {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<i64>,
    pub disc_no: i64,
    pub track_no: Option<i64>,
    pub mbid: Option<String>,
    pub album_mbid: Option<String>,
    pub artist_mbid: Option<String>,
    pub album_artist_mbid: Option<String>,
    pub isrc: Option<String>,
    pub genre: Option<String>,
    pub release_type: Option<String>,
    pub rg_track_gain: Option<f64>,
    pub rg_track_peak: Option<f64>,
    pub rg_album_gain: Option<f64>,
    pub rg_album_peak: Option<f64>,
    pub embedded_lyrics: Option<EmbeddedLyrics>,
    pub picture: Option<Vec<u8>>,
    pub format: String,
    pub sample_rate: i64,
    pub channels: i64,
    pub bitrate: Option<i64>,
    pub duration_ms: i64,
}

fn first_text(tag: Option<&Tag>, key: ItemKey) -> Option<String> {
    tag.and_then(|tag| tag.get_string(key))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn list_texts(tag: Option<&Tag>, keys: &[ItemKey]) -> Vec<String> {
    let Some(tag) = tag else {
        return Vec::new();
    };
    let mut values = Vec::new();
    for key in keys {
        for raw in tag.get_strings(*key) {
            for part in raw.split('\0') {
                let part = part.trim();
                if !part.is_empty() && !values.iter().any(|value| value == part) {
                    values.push(part.to_owned());
                }
            }
        }
    }
    values
}

fn parse_leading_u32(value: &str) -> Option<u32> {
    let digits: String = value
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

fn parse_year(value: &str) -> Option<i64> {
    let mut digits = String::new();
    for ch in value.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
            if digits.len() == 4 {
                return digits.parse().ok();
            }
        } else if !digits.is_empty() {
            digits.clear();
        }
    }
    None
}

fn parse_number(value: Option<&str>) -> Option<f64> {
    let value = value?.trim();
    let first = value.split_whitespace().next()?;
    first.parse::<f64>().ok()
}

fn has_time_tag(body: &str) -> bool {
    body.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with('[')
            && line.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
            && line.contains(':')
    })
}

fn format_lrc_line(ms: i64, text: &str) -> String {
    let minutes = ms / 60_000;
    let seconds = (ms % 60_000) / 1_000;
    let hundredths = (ms % 1_000) / 10;
    format!("[{minutes:02}:{seconds:02}.{hundredths:02}]{text}")
}

fn read_mpeg_sylt(path: &Path, sample_rate: i64) -> Option<EmbeddedLyrics> {
    let mut file = File::open(path).ok()?;
    let mpeg = MpegFile::read_from(&mut file, ParseOptions::new()).ok()?;
    let tag = mpeg.id3v2()?;
    for frame in tag {
        let Frame::Binary(binary) = frame else {
            continue;
        };
        if binary.id().as_str() != "SYLT" {
            continue;
        }
        let Ok(parsed) =
            SynchronizedTextFrame::parse(&binary.data, ParsingMode::BestAttempt, binary.flags())
        else {
            continue;
        };
        if parsed.content_type != SyncTextContentType::Lyrics || parsed.content.is_empty() {
            continue;
        }
        let mut body = String::new();
        for (timestamp, text) in &parsed.content {
            let ms = match parsed.timestamp_format {
                TimestampFormat::MS => i64::from(*timestamp),
                TimestampFormat::MPEG => {
                    let rate = if sample_rate > 0 { sample_rate } else { 44_100 };
                    i64::from(*timestamp) * 1152 * 1000 / rate
                }
            };
            body.push_str(&format_lrc_line(ms, text));
            body.push('\n');
        }
        if !body.trim().is_empty() {
            return Some(EmbeddedLyrics { synced: true, body });
        }
    }
    None
}

fn embedded_lyrics(
    tag: Option<&Tag>,
    path: &Path,
    format: &str,
    sample_rate: i64,
) -> Option<EmbeddedLyrics> {
    if format == "mp3"
        && let Some(sylt) = read_mpeg_sylt(path, sample_rate)
    {
        return Some(sylt);
    }
    let body =
        first_text(tag, ItemKey::Lyrics).or_else(|| first_text(tag, ItemKey::UnsyncLyrics))?;
    let synced = has_time_tag(&body);
    Some(EmbeddedLyrics { synced, body })
}

fn embedded_picture(tags: &[Tag]) -> Option<Vec<u8>> {
    for tag in tags {
        if let Some(picture) = tag.get_picture_type(PictureType::CoverFront) {
            return Some(picture.data().to_vec());
        }
    }
    for tag in tags {
        if let Some(picture) = tag.pictures().first() {
            return Some(picture.data().to_vec());
        }
    }
    None
}

fn format_name(path: &Path, short_name: &str) -> String {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("mp3" | "flac" | "opus" | "m4a" | "ogg") => ext.unwrap_or_default(),
        _ => match short_name {
            "mpa" | "mp3" | "mpeg" => "mp3".to_owned(),
            "ogg" => "ogg".to_owned(),
            "isomp4" | "mp4" | "m4a" => "m4a".to_owned(),
            "flac" => "flac".to_owned(),
            other => other.to_owned(),
        },
    }
}

pub(crate) fn allow_large_tags() {
    lofty::config::apply_global_options(
        lofty::config::GlobalOptions::new().allocation_limit(64 * 1024 * 1024),
    );
}

pub fn probe(path: &Path) -> anyhow::Result<Probed> {
    allow_large_tags();
    let source = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
        hint.with_extension(ext);
    }
    let stream = MediaSourceStream::new(Box::new(source), MediaSourceStreamOptions::default());
    let mut reader = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| anyhow!("probe audio format: {error}"))?;
    let track = reader
        .default_track(TrackType::Audio)
        .or_else(|| {
            reader
                .tracks()
                .iter()
                .find(|track| matches!(track.codec_params, Some(CodecParameters::Audio(_))))
        })
        .ok_or_else(|| anyhow!("no audio track"))?;
    let track_id = track.id;
    let audio = track
        .codec_params
        .as_ref()
        .and_then(CodecParameters::audio)
        .ok_or_else(|| anyhow!("missing audio codec parameters"))?;
    let sample_rate = i64::from(audio.sample_rate.unwrap_or(0));
    let channels = audio
        .channels
        .as_ref()
        .map_or(0, |channels| i64::try_from(channels.count()).unwrap_or(0));
    let mut duration_ms = track
        .time_base
        .zip(track.duration)
        .and_then(|(base, duration)| base.calc_duration(duration))
        .map(|time| i64::try_from(time.as_millis()).unwrap_or(i64::MAX));
    if duration_ms.is_none()
        && let (Some(frames), true) = (track.num_frames, sample_rate > 0)
        && let Ok(rate) = u64::try_from(sample_rate)
    {
        duration_ms = Some(i64::try_from(frames * 1000 / rate).unwrap_or(i64::MAX));
    }
    if duration_ms.is_none() {
        let base = track.time_base;
        let mut total = 0u64;
        while let Ok(Some(packet)) = reader.next_packet() {
            if packet.track_id != track_id {
                continue;
            }
            total += packet.dur.get();
        }
        if let Some(base) = base {
            duration_ms = base
                .calc_duration(symphonia::core::units::Duration::new(total))
                .map(|time| i64::try_from(time.as_millis()).unwrap_or(i64::MAX));
        }
    }
    let duration_ms = duration_ms
        .filter(|value| *value > 0)
        .ok_or_else(|| anyhow!("unknown duration"))?;
    let size = std::fs::metadata(path)
        .with_context(|| format!("metadata {}", path.display()))?
        .len();
    let duration_divisor = u64::try_from(duration_ms.max(1)).unwrap_or(1);
    let bitrate =
        Some(i64::try_from(size * 8 / duration_divisor).unwrap_or(0)).filter(|value| *value > 0);
    let format = format_name(path, reader.format_info().short_name);

    let tagged = lofty::read_from_path(path).map_err(|error| anyhow!("read tags: {error}"))?;
    let primary = tagged.primary_tag().or_else(|| tagged.tags().first());
    let title = first_text(primary, ItemKey::TrackTitle).unwrap_or_else(|| {
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Unknown")
            .to_owned()
    });
    let mut artists = list_texts(primary, &[ItemKey::TrackArtists]);
    if artists.is_empty() {
        artists = list_texts(primary, &[ItemKey::TrackArtist]);
    }
    let album_artist = first_text(primary, ItemKey::AlbumArtist).or_else(|| {
        list_texts(primary, &[ItemKey::AlbumArtists])
            .into_iter()
            .next()
    });
    let album = first_text(primary, ItemKey::AlbumTitle);
    let year = first_text(primary, ItemKey::RecordingDate)
        .or_else(|| first_text(primary, ItemKey::Year))
        .or_else(|| first_text(primary, ItemKey::ReleaseDate))
        .or_else(|| first_text(primary, ItemKey::OriginalReleaseDate))
        .and_then(|value| parse_year(&value));
    let disc_no = first_text(primary, ItemKey::DiscNumber)
        .and_then(|value| parse_leading_u32(&value))
        .map_or(1, i64::from);
    let track_no = first_text(primary, ItemKey::TrackNumber)
        .and_then(|value| parse_leading_u32(&value))
        .map(i64::from);
    let mbid = first_text(primary, ItemKey::MusicBrainzRecordingId);
    let album_mbid = first_text(primary, ItemKey::MusicBrainzReleaseId);
    let artist_mbid = first_text(primary, ItemKey::MusicBrainzArtistId);
    let album_artist_mbid = first_text(primary, ItemKey::MusicBrainzReleaseArtistId);
    let isrc = first_text(primary, ItemKey::Isrc);
    let genre = first_text(primary, ItemKey::Genre);
    let release_type = first_text(primary, ItemKey::MusicBrainzReleaseType)
        .map(|value| value.to_ascii_lowercase());
    let rg_track_gain = parse_number(first_text(primary, ItemKey::ReplayGainTrackGain).as_deref());
    let rg_track_peak = parse_number(first_text(primary, ItemKey::ReplayGainTrackPeak).as_deref());
    let rg_album_gain = parse_number(first_text(primary, ItemKey::ReplayGainAlbumGain).as_deref());
    let rg_album_peak = parse_number(first_text(primary, ItemKey::ReplayGainAlbumPeak).as_deref());
    let lyrics = embedded_lyrics(primary, path, &format, sample_rate);
    let picture = embedded_picture(tagged.tags());

    Ok(Probed {
        title,
        artists,
        album,
        album_artist,
        year,
        disc_no,
        track_no,
        mbid,
        album_mbid,
        artist_mbid,
        album_artist_mbid,
        isrc,
        genre,
        release_type,
        rg_track_gain,
        rg_track_peak,
        rg_album_gain,
        rg_album_peak,
        embedded_lyrics: lyrics,
        picture,
        format,
        sample_rate,
        channels,
        bitrate,
        duration_ms,
    })
}
