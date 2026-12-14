use unicode_normalization::UnicodeNormalization;

pub fn normalize_name(name: &str) -> String {
    let normalized: String = name.nfkc().flat_map(char::to_lowercase).collect();
    normalized.split_whitespace().collect::<Vec<_>>().join(" ")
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
    fn prefers_mbid_for_keys() {
        assert_eq!(artist_key("A", Some(" ABC-123 ")), "abc-123");
        assert_eq!(album_key("a", "Title", Some("Rel-1")), "rel-1");
        assert_eq!(album_key("a", " My  Album ", None), "a\u{1f}my album");
    }
}
