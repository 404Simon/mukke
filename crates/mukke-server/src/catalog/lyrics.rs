use mukke_api::catalog::LyricLine;

pub fn parse(body: &str, synced: bool) -> Vec<LyricLine> {
    if !synced {
        return body
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|text| LyricLine {
                time_ms: None,
                text: text.to_owned(),
            })
            .collect();
    }
    let mut offset = 0i64;
    let mut entries: Vec<(i64, String)> = Vec::new();
    for raw in body.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (tags, rest) = leading_tags(trimmed);
        if tags.is_empty() {
            continue;
        }
        let mut times = Vec::new();
        for tag in tags {
            let tag = tag.trim();
            if let Some(value) = tag.strip_prefix("offset:") {
                if let Ok(value) = value.trim().parse::<i64>() {
                    offset = value;
                }
            } else if let Some(ms) = parse_timestamp(tag) {
                times.push(ms);
            }
        }
        let text = rest.trim();
        if times.is_empty() || text.is_empty() {
            continue;
        }
        for time in times {
            entries.push((time, text.to_owned()));
        }
    }
    entries.sort_by_key(|(time, _)| *time);
    entries
        .into_iter()
        .map(|(time, text)| LyricLine {
            time_ms: Some((time - offset).max(0)),
            text,
        })
        .collect()
}

fn leading_tags(line: &str) -> (Vec<&str>, &str) {
    let mut tags = Vec::new();
    let mut pos = 0;
    while line[pos..].starts_with('[') {
        let Some(end) = line[pos + 1..].find(']') else {
            break;
        };
        tags.push(&line[pos + 1..pos + 1 + end]);
        pos += end + 2;
    }
    (tags, &line[pos..])
}

fn parse_timestamp(tag: &str) -> Option<i64> {
    let (minutes, rest) = tag.split_once(':')?;
    if minutes.is_empty() || !minutes.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let minutes = minutes.parse::<i64>().ok()?;
    let (seconds, fraction) = match rest.split_once(['.', ':']) {
        Some((seconds, fraction)) => (seconds, Some(fraction)),
        None => (rest, None),
    };
    if seconds.is_empty() || seconds.len() > 2 || !seconds.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let seconds = seconds.parse::<i64>().ok()?;
    if seconds >= 60 {
        return None;
    }
    let millis = match fraction {
        None => 0,
        Some(fraction) => {
            if fraction.is_empty()
                || fraction.len() > 3
                || !fraction.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            let value = fraction.parse::<i64>().ok()?;
            match fraction.len() {
                1 => value * 100,
                2 => value * 10,
                _ => value,
            }
        }
    };
    Some(minutes * 60_000 + seconds * 1000 + millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(lines: &[LyricLine]) -> Vec<Option<i64>> {
        lines.iter().map(|line| line.time_ms).collect()
    }

    #[test]
    fn applies_offset() {
        let lines = parse("[offset:500]\n[00:01.00]hello\n[00:02.50]world", true);
        assert_eq!(times(&lines), vec![Some(500), Some(2000)]);
        assert_eq!(lines[0].text, "hello");
    }

    #[test]
    fn expands_multiple_time_tags() {
        let lines = parse("[00:10.00][00:05.00]chorus\n[00:07.50]verse", true);
        assert_eq!(times(&lines), vec![Some(5000), Some(7500), Some(10_000)]);
        assert_eq!(lines[0].text, "chorus");
        assert_eq!(lines[2].text, "chorus");
    }

    #[test]
    fn skips_empty_and_metadata_lines() {
        let lines = parse("[ti:Song]\n[00:01.00]one\n\n   \n[00:02.00]", true);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "one");
    }

    #[test]
    fn skips_broken_tags() {
        let lines = parse(
            "[00:xx.00]bad\n[00:60.00]also bad\n[00:01.5]half\n[00:03.000]good",
            true,
        );
        assert_eq!(times(&lines), vec![Some(1500), Some(3000)]);
        assert_eq!(lines[1].text, "good");
    }

    #[test]
    fn parses_plain_lyrics_without_times() {
        let lines = parse("first line\r\n\r\nsecond line\n", false);
        assert_eq!(times(&lines), vec![None, None]);
        assert_eq!(lines[0].text, "first line");
        assert_eq!(lines[1].text, "second line");
    }
}
