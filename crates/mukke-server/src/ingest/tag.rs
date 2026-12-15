use std::path::Path;

use anyhow::anyhow;
use lofty::config::WriteOptions;
use lofty::file::TaggedFileExt;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{ItemKey, ItemValue, Tag, TagExt, TagItem};

#[derive(Clone, Debug, Default)]
pub struct TrackTags {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<i64>,
    pub disc_no: i64,
    pub track_no: Option<i64>,
    pub track_total: Option<i64>,
    pub release_type: Option<String>,
    pub recording_mbid: Option<String>,
    pub release_mbid: Option<String>,
    pub artist_mbid: Option<String>,
    pub isrc: Option<String>,
    pub genre: Option<String>,
    pub duration_ms: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GainValues {
    pub track_gain: Option<f64>,
    pub track_peak: Option<f64>,
    pub album_gain: Option<f64>,
    pub album_peak: Option<f64>,
}

impl GainValues {
    pub fn is_empty(&self) -> bool {
        self.track_gain.is_none()
            && self.track_peak.is_none()
            && self.album_gain.is_none()
            && self.album_peak.is_none()
    }
}

fn parse_number(value: &str) -> Option<f64> {
    value.split_whitespace().next()?.parse().ok()
}

fn gain_text(value: f64) -> String {
    format!("{value:.2} dB")
}

fn peak_text(value: f64) -> String {
    format!("{value:.6}")
}

fn open_primary_tag(path: &Path) -> anyhow::Result<Tag> {
    crate::library::probe::allow_large_tags();
    let tagged = lofty::read_from_path(path)
        .map_err(|error| anyhow!("read tags {}: {error}", path.display()))?;
    let tag = tagged
        .primary_tag()
        .cloned()
        .unwrap_or_else(|| Tag::new(tagged.primary_tag_type()));
    Ok(tag)
}

fn save_tag(path: &Path, tag: &Tag) -> anyhow::Result<()> {
    tag.save_to_path(path, WriteOptions::default())
        .map_err(|error| anyhow!("write tags {}: {error}", path.display()))?;
    Ok(())
}

fn set_text(tag: &mut Tag, key: ItemKey, value: Option<&str>) {
    if let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) {
        tag.insert_text(key, value.to_owned());
    } else {
        tag.remove_key(key);
    }
}

fn set_owned(tag: &mut Tag, key: ItemKey, value: Option<String>) {
    set_text(tag, key, value.as_deref());
}

fn insert_picture(tag: &mut Tag, bytes: &[u8], mime: Option<&str>) {
    let mime_type = mime.map_or_else(|| guess_mime(bytes), MimeType::from_str);
    let picture = Picture::unchecked(bytes.to_vec())
        .pic_type(PictureType::CoverFront)
        .mime_type(mime_type)
        .description("Cover")
        .build();
    tag.remove_picture_type(PictureType::CoverFront);
    tag.push_picture(picture);
}

fn guess_mime(bytes: &[u8]) -> MimeType {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        MimeType::Png
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        MimeType::Jpeg
    } else if bytes.starts_with(b"GIF8") {
        MimeType::Gif
    } else {
        MimeType::Jpeg
    }
}

pub fn write_tags(
    path: &Path,
    tags: &TrackTags,
    cover: Option<(&[u8], Option<&str>)>,
    gains: Option<&GainValues>,
) -> anyhow::Result<()> {
    let mut tag = open_primary_tag(path)?;
    set_text(&mut tag, ItemKey::TrackTitle, Some(&tags.title));
    let artist = if tags.artists.is_empty() {
        None
    } else {
        Some(tags.artists.join(", "))
    };
    set_text(&mut tag, ItemKey::TrackArtist, artist.as_deref());
    tag.remove_key(ItemKey::TrackArtists);
    for name in &tags.artists {
        tag.push(TagItem::new(
            ItemKey::TrackArtists,
            ItemValue::Text(name.clone()),
        ));
    }
    let album_artist = tags
        .album_artist
        .as_deref()
        .or_else(|| tags.artists.first().map(String::as_str));
    set_text(&mut tag, ItemKey::AlbumArtist, album_artist);
    set_text(&mut tag, ItemKey::AlbumTitle, tags.album.as_deref());
    set_owned(
        &mut tag,
        ItemKey::RecordingDate,
        tags.year.map(|year| year.to_string()),
    );
    set_owned(
        &mut tag,
        ItemKey::TrackNumber,
        tags.track_no.map(|value| value.to_string()),
    );
    set_owned(
        &mut tag,
        ItemKey::TrackTotal,
        tags.track_total.map(|value| value.to_string()),
    );
    set_owned(
        &mut tag,
        ItemKey::DiscNumber,
        Some(tags.disc_no.max(1).to_string()),
    );
    set_text(&mut tag, ItemKey::Genre, tags.genre.as_deref());
    set_text(&mut tag, ItemKey::Isrc, tags.isrc.as_deref());
    set_text(
        &mut tag,
        ItemKey::MusicBrainzRecordingId,
        tags.recording_mbid.as_deref(),
    );
    set_text(
        &mut tag,
        ItemKey::MusicBrainzReleaseId,
        tags.release_mbid.as_deref(),
    );
    set_text(
        &mut tag,
        ItemKey::MusicBrainzArtistId,
        tags.artist_mbid.as_deref(),
    );
    set_text(
        &mut tag,
        ItemKey::MusicBrainzReleaseArtistId,
        tags.artist_mbid.as_deref(),
    );
    set_text(
        &mut tag,
        ItemKey::MusicBrainzReleaseType,
        tags.release_type.as_deref(),
    );
    if let Some(gains) = gains {
        set_gains_on_tag(&mut tag, gains);
    }
    if let Some((bytes, mime)) = cover {
        insert_picture(&mut tag, bytes, mime);
    }
    save_tag(path, &tag)
}

fn set_gains_on_tag(tag: &mut Tag, gains: &GainValues) {
    set_owned(
        tag,
        ItemKey::ReplayGainTrackGain,
        gains.track_gain.map(gain_text),
    );
    set_owned(
        tag,
        ItemKey::ReplayGainTrackPeak,
        gains.track_peak.map(peak_text),
    );
    set_owned(
        tag,
        ItemKey::ReplayGainAlbumGain,
        gains.album_gain.map(gain_text),
    );
    set_owned(
        tag,
        ItemKey::ReplayGainAlbumPeak,
        gains.album_peak.map(peak_text),
    );
}

pub fn read_gains(path: &Path) -> GainValues {
    crate::library::probe::allow_large_tags();
    let Ok(tagged) = lofty::read_from_path(path) else {
        return GainValues::default();
    };
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.tags().first()) else {
        return GainValues::default();
    };
    GainValues {
        track_gain: tag
            .get_string(ItemKey::ReplayGainTrackGain)
            .and_then(parse_number),
        track_peak: tag
            .get_string(ItemKey::ReplayGainTrackPeak)
            .and_then(parse_number),
        album_gain: tag
            .get_string(ItemKey::ReplayGainAlbumGain)
            .and_then(parse_number),
        album_peak: tag
            .get_string(ItemKey::ReplayGainAlbumPeak)
            .and_then(parse_number),
    }
}

pub fn write_gains(path: &Path, gains: &GainValues) -> anyhow::Result<()> {
    if gains.is_empty() {
        return Ok(());
    }
    let mut tag = open_primary_tag(path)?;
    if gains.track_gain.is_some() {
        set_owned(
            &mut tag,
            ItemKey::ReplayGainTrackGain,
            gains.track_gain.map(gain_text),
        );
    }
    if gains.track_peak.is_some() {
        set_owned(
            &mut tag,
            ItemKey::ReplayGainTrackPeak,
            gains.track_peak.map(peak_text),
        );
    }
    if gains.album_gain.is_some() {
        set_owned(
            &mut tag,
            ItemKey::ReplayGainAlbumGain,
            gains.album_gain.map(gain_text),
        );
    }
    if gains.album_peak.is_some() {
        set_owned(
            &mut tag,
            ItemKey::ReplayGainAlbumPeak,
            gains.album_peak.map(peak_text),
        );
    }
    save_tag(path, &tag)
}
