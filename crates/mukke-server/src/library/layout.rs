use std::path::{Path, PathBuf};

const MAX_SEGMENT_BYTES: usize = 120;

#[derive(Clone, Debug, Default)]
pub struct LayoutTags {
    pub title: String,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub first_artist: Option<String>,
    pub year: Option<i64>,
    pub disc_no: i64,
    pub track_no: Option<i64>,
}

fn truncate_bytes(text: &str, max_bytes: usize) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if out.len() + ch.len_utf8() > max_bytes {
            break;
        }
        out.push(ch);
    }
    out.trim_end_matches(['.', ' ']).trim().to_owned()
}

pub fn sanitize_segment(raw: &str) -> String {
    let replaced: String = raw
        .chars()
        .filter(|ch| !ch.is_control())
        .map(|ch| if ch == '/' { '⧸' } else { ch })
        .collect();
    let trimmed = replaced.trim().trim_matches(['.', ' ']);
    let truncated = truncate_bytes(trimmed, MAX_SEGMENT_BYTES);
    if truncated.is_empty() {
        "Unknown".to_owned()
    } else {
        truncated
    }
}

pub fn album_dir_name(tags: &LayoutTags) -> String {
    let album = tags
        .album
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| tags.title.trim());
    let base = if album.is_empty() { "Unknown" } else { album };
    let year_suffix = tags
        .year
        .map(|year| format!(" ({year})"))
        .unwrap_or_default();
    let raw = format!("{base}{year_suffix}");
    sanitize_segment(&raw)
}

pub fn album_artist_dir_name(tags: &LayoutTags) -> String {
    let name = tags
        .album_artist
        .as_deref()
        .or(tags.first_artist.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Unknown Artist");
    sanitize_segment(name)
}

fn track_file_name(
    tags: &LayoutTags,
    ext: &str,
    multi_disc: bool,
    collision: Option<u32>,
) -> String {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    let suffix = if let Some(index) = collision {
        format!(" ({index}).{ext}")
    } else {
        format!(".{ext}")
    };
    let disc_no = tags.disc_no.max(1);
    let track_no = tags.track_no.unwrap_or(1).max(0);
    let prefix = if multi_disc {
        format!("{disc_no}-{track_no:02} - ")
    } else {
        format!("{track_no:02} - ")
    };
    let reserved = prefix.len() + suffix.len();
    let available = MAX_SEGMENT_BYTES.saturating_sub(reserved);
    let title = sanitize_segment(tags.title.trim());
    let title = truncate_bytes(&title, available);
    let title = if title.is_empty() {
        "Unknown".to_owned()
    } else {
        title
    };
    format!("{prefix}{title}{suffix}")
}

pub fn canonical_path(
    tags: &LayoutTags,
    ext: &str,
    multi_disc: bool,
    mut is_taken: impl FnMut(&Path) -> bool,
) -> PathBuf {
    let dir = PathBuf::from(album_artist_dir_name(tags)).join(album_dir_name(tags));
    let mut index = None;
    loop {
        let name = track_file_name(tags, ext, multi_disc, index);
        let candidate = dir.join(name);
        if !is_taken(&candidate) {
            return candidate;
        }
        index = Some(index.map_or(2, |current| current + 1));
    }
}

pub fn lyrics_sidecar_path(path: &Path) -> PathBuf {
    path.with_extension("lrc")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn tags() -> LayoutTags {
        LayoutTags {
            title: "Frühstück".to_owned(),
            album: Some("Übung".to_owned()),
            album_artist: Some("Die Ärzte".to_owned()),
            first_artist: None,
            year: Some(2024),
            disc_no: 1,
            track_no: Some(3),
        }
    }

    #[test]
    fn keeps_umlauts_and_sanitizes_segments() {
        assert_eq!(sanitize_segment("Die Ärzte"), "Die Ärzte");
        assert_eq!(sanitize_segment("AC/DC"), "AC⧸DC");
        assert_eq!(sanitize_segment("Name... "), "Name");
        assert_eq!(sanitize_segment("...But Seriously"), "But Seriously");
        assert_eq!(sanitize_segment(" .38 Special"), "38 Special");
        assert_eq!(sanitize_segment("a\u{0007}b"), "ab");
        assert_eq!(sanitize_segment(""), "Unknown");
    }

    #[test]
    fn canonical_single_disc_path() {
        let path = canonical_path(&tags(), "MP3", false, |_| false);
        assert_eq!(
            path,
            PathBuf::from("Die Ärzte/Übung (2024)/03 - Frühstück.mp3")
        );
    }

    #[test]
    fn canonical_multi_disc_path() {
        let mut tags = tags();
        tags.disc_no = 2;
        tags.track_no = Some(1);
        let path = canonical_path(&tags, "m4a", true, |_| false);
        assert_eq!(
            path,
            PathBuf::from("Die Ärzte/Übung (2024)/2-01 - Frühstück.m4a")
        );
    }

    #[test]
    fn empty_album_uses_title() {
        let mut tags = tags();
        tags.album = None;
        tags.year = None;
        let path = canonical_path(&tags, "flac", false, |_| false);
        assert_eq!(
            path,
            PathBuf::from("Die Ärzte/Frühstück/03 - Frühstück.flac")
        );
        tags.album = Some("   ".to_owned());
        let same = canonical_path(&tags, "flac", false, |_| false);
        assert_eq!(same, path);
    }

    #[test]
    fn long_title_is_cut_at_char_boundary() {
        let mut tags = tags();
        tags.title = "ä".repeat(100);
        let path = canonical_path(&tags, "mp3", false, |_| false);
        let name = path.file_name().unwrap().to_string_lossy();
        assert!(name.len() <= MAX_SEGMENT_BYTES);
        assert!(name.ends_with(".mp3"));
        assert!(name.is_char_boundary(name.len() - 1));
    }

    #[test]
    fn collisions_get_numbered_suffix() {
        let first = canonical_path(&tags(), "mp3", false, |_| false);
        let mut existing = HashSet::new();
        existing.insert(first.clone());
        let second = canonical_path(&tags(), "mp3", false, |path| existing.contains(path));
        assert_eq!(
            second,
            PathBuf::from("Die Ärzte/Übung (2024)/03 - Frühstück (2).mp3")
        );
        existing.insert(second.clone());
        let third = canonical_path(&tags(), "mp3", false, |path| existing.contains(path));
        assert_eq!(
            third,
            PathBuf::from("Die Ärzte/Übung (2024)/03 - Frühstück (3).mp3")
        );
    }
}
