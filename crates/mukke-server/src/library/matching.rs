use unicode_normalization::UnicodeNormalization;

pub fn normalize_name(name: &str) -> String {
    let normalized: String = name.nfkc().flat_map(char::to_lowercase).collect();
    normalized.split_whitespace().collect::<Vec<_>>().join(" ")
}

const EDITION_WORDS: [&str; 9] = [
    "remaster", "feat", "ft.", "official", "audio", "video", "lyric", "visuali", "from \"",
];

pub fn song_key(title: &str) -> String {
    let mut rest = normalize_name(title);
    while let Some((start, end)) = rest
        .match_indices(['(', '['])
        .filter_map(|(start, _)| Some((start, start + rest[start..].find([')', ']'])? + 1)))
        .find(|(start, end)| is_edition(&rest[*start..*end]))
    {
        rest.replace_range(start..end, "");
    }
    if let Some((song, note)) = rest.rsplit_once(" - ")
        && is_edition(note)
    {
        rest.truncate(song.len());
    }
    normalize_name(&rest)
}

pub fn readings(title: &str, artists: &[String]) -> Vec<(String, Vec<String>)> {
    let artists: Vec<String> = artists.iter().map(|name| normalize_name(name)).collect();
    let mut readings = vec![(song_key(title), artists.clone())];
    if let Some((artist, song)) = title.split_once(" - ") {
        let credited = artists.into_iter().chain([normalize_name(artist)]);
        readings.push((song_key(song), credited.collect()));
    }
    readings
}

pub fn is_same_song(title: &str, artists: &[String], other: &str, others: &[String]) -> bool {
    let others = readings(other, others);
    readings(title, artists).iter().any(|(song, artists)| {
        others.iter().any(|(other, others)| {
            song == other && artists.iter().any(|artist| others.contains(artist))
        })
    })
}

fn is_edition(note: &str) -> bool {
    !note.contains("remix") && EDITION_WORDS.iter().any(|word| note.contains(word))
}

pub fn clean_mbid(mbid: Option<&str>) -> Option<String> {
    mbid.map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase)
}

pub fn artist_key(name: &str, mbid: Option<&str>) -> String {
    clean_mbid(mbid).unwrap_or_else(|| normalize_name(name))
}

pub fn album_key(album_artist_key: &str, title: &str, mbid: Option<&str>) -> String {
    clean_mbid(mbid).unwrap_or_else(|| format!("{album_artist_key}\u{1f}{}", normalize_name(title)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_names() {
        assert_eq!(normalize_name("  Die   Ärzte  "), "die ärzte");
        assert_eq!(normalize_name("The Testers"), "the testers");
    }

    #[test]
    fn song_keys_ignore_editions_but_keep_versions() {
        for title in [
            "In the Air Tonight",
            "In The Air Tonight (2015 Remaster)",
            "In the Air Tonight - 2015 Remastered",
            "In the Air Tonight [Official Video] (feat. Nobody)",
        ] {
            assert_eq!(song_key(title), "in the air tonight");
        }
        assert_eq!(
            song_key("Six Days (Remix) (feat. Mos Def)"),
            "six days (remix)"
        );
        assert_eq!(
            song_key("Six Days (Machinedrum Remix)"),
            "six days (machinedrum remix)"
        );
        assert_eq!(song_key("Hurt (Live)"), "hurt (live)");
        assert_eq!(song_key("Open (bracket"), "open (bracket");
    }

    #[test]
    fn uploads_named_after_their_artist_are_recognised() {
        let names = |artist: &str| vec![artist.to_owned()];
        let upload = "10cc - I'm Not In Love (Official Video)";
        assert!(is_same_song(
            upload,
            &names("10ccVEVO"),
            "I'm Not in Love",
            &names("10cc")
        ));
        assert!(is_same_song(
            "Stay Alive",
            &names("José González"),
            "Stay Alive (From \"Mitty\")",
            &names("José González")
        ));
        assert!(!is_same_song(
            "Hurt",
            &names("Johnny Cash"),
            "Hurt",
            &names("Nine Inch Nails")
        ));
        assert!(!is_same_song(
            "Hurt - Live",
            &names("Johnny Cash"),
            "Hurt",
            &names("Johnny Cash")
        ));
    }

    #[test]
    fn prefers_mbid_for_keys() {
        assert_eq!(artist_key("A", Some(" ABC-123 ")), "abc-123");
        assert_eq!(album_key("a", "Title", Some("Rel-1")), "rel-1");
        assert_eq!(album_key("a", " My  Album ", None), "a\u{1f}my album");
    }
}
