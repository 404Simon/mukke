use std::io::{self, Read};

pub struct Edit {
    pub start_ms: f64,
    pub end_ms: f64,
}

pub fn edit(mut source: impl Read) -> Option<Edit> {
    let (kind, length) = header(&mut source)?;
    if &kind != b"ftyp" {
        return None;
    }
    skip(&mut source, length)?;
    loop {
        let (kind, length) = header(&mut source)?;
        if &kind == b"moov" {
            let mut movie = Vec::new();
            source.take(length).read_to_end(&mut movie).ok()?;
            return audio_edit(&movie);
        }
        skip(&mut source, length)?;
    }
}

fn header(source: &mut impl Read) -> Option<([u8; 4], u64)> {
    let mut start = [0; 8];
    source.read_exact(&mut start).ok()?;
    let kind = start[4..].try_into().ok()?;
    match number(&start[..4])? {
        1 => {
            let mut size = [0; 8];
            source.read_exact(&mut size).ok()?;
            Some((kind, u64::from_be_bytes(size).checked_sub(16)?))
        }
        size => Some((kind, size.checked_sub(8)?)),
    }
}

fn skip(source: &mut impl Read, length: u64) -> Option<()> {
    let skipped = io::copy(&mut source.take(length), &mut io::sink()).ok()?;
    (skipped == length).then_some(())
}

fn number(bytes: &[u8]) -> Option<u64> {
    match bytes.len() {
        4 => Some(u32::from_be_bytes(bytes.try_into().ok()?).into()),
        8 => Some(u64::from_be_bytes(bytes.try_into().ok()?)),
        _ => None,
    }
}

fn children(mut parent: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    std::iter::from_fn(move || {
        let (kind, length) = header(&mut parent)?;
        let (body, rest) = parent.split_at_checked(usize::try_from(length).ok()?)?;
        parent = rest;
        Some((kind, body))
    })
}

fn child<'a>(parent: &'a [u8], wanted: &[u8]) -> Option<&'a [u8]> {
    children(parent).find_map(|(kind, body)| (kind == wanted).then_some(body))
}

#[expect(clippy::cast_precision_loss)]
fn seconds_and_scale(header: &[u8]) -> Option<(f64, f64)> {
    let (scale, duration) = if header.first() == Some(&0) {
        (header.get(12..16)?, header.get(16..20)?)
    } else {
        (header.get(20..24)?, header.get(24..32)?)
    };
    let scale = number(scale).filter(|scale| *scale > 0)? as f64;
    Some((number(duration)? as f64 / scale, scale))
}

#[expect(clippy::cast_precision_loss)]
fn audio_edit(movie: &[u8]) -> Option<Edit> {
    let (_, movie_scale) = seconds_and_scale(child(movie, b"mvhd")?)?;
    let (track, media) = children(movie)
        .filter(|(kind, _)| kind == b"trak")
        .filter_map(|(_, track)| Some((track, child(track, b"mdia")?)))
        .find(|(_, media)| {
            child(media, b"hdlr").and_then(|handler| handler.get(8..12)) == Some(b"soun")
        })?;
    let (media_seconds, media_scale) = seconds_and_scale(child(media, b"mdhd")?)?;
    let list = child(child(track, b"edts")?, b"elst")?;
    let width = if list.first() == Some(&0) { 4 } else { 8 };
    let empty = if width == 4 {
        u64::from(u32::MAX)
    } else {
        u64::MAX
    };
    let (length, start) = list
        .get(8..)?
        .chunks_exact(width * 2 + 4)
        .find_map(|entry| {
            let (length, rest) = entry.split_at_checked(width)?;
            let start = number(rest.get(..width)?)?;
            (start != empty).then_some((number(length)?, start))
        })?;
    let start = start as f64 / media_scale;
    let end = (start + length as f64 / movie_scale).min(media_seconds);
    (end > start).then_some(Edit {
        start_ms: start * 1000.0,
        end_ms: end * 1000.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(kind: &[u8], body: &[u8]) -> Vec<u8> {
        let size = u32::try_from(body.len() + 8).unwrap();
        [&size.to_be_bytes(), kind, body].concat()
    }

    fn words(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|word| word.to_be_bytes()).collect()
    }

    fn track(handler: &[u8], edits: &[u32]) -> Vec<u8> {
        let media = [
            boxed(b"mdhd", &words(&[0, 0, 0, 48_000, 73_024])),
            boxed(b"hdlr", &[&[0; 8], handler].concat()),
        ];
        let edits = boxed(b"edts", &boxed(b"elst", &words(edits)));
        boxed(b"trak", &[edits, boxed(b"mdia", &media.concat())].concat())
    }

    fn file(tracks: &[Vec<u8>]) -> Vec<u8> {
        let movie = [
            boxed(b"mvhd", &words(&[0, 0, 0, 1000, 1500])),
            tracks.concat(),
        ];
        [
            boxed(b"ftyp", b"M4A "),
            boxed(b"mdat", &[0; 100]),
            boxed(b"moov", &movie.concat()),
        ]
        .concat()
    }

    #[test]
    fn the_edit_list_of_the_audio_track_is_read() {
        let cover = track(b"vide", &[0, 1, 9000, 0, 0]);
        let audio = track(b"soun", &[0, 2, 0, u32::MAX, 0, 1501, 1024, 0]);
        let edit = edit(file(&[cover, audio]).as_slice()).unwrap();
        assert!((edit.start_ms * 48.0 - 1024.0).abs() < 1e-6);
        assert!((edit.end_ms * 48.0 - 73_024.0).abs() < 1e-6);
    }

    #[test]
    fn damaged_and_foreign_files_have_no_edit() {
        let whole = file(&[track(b"soun", &[0, 1, 1500, 1024, 0])]);
        assert!(edit(whole.as_slice()).is_some());
        for length in 0..whole.len() - 80 {
            assert!(edit(&whole[..length]).is_none());
        }
        assert!(edit(b"OggS plus some more bytes".as_slice()).is_none());
    }
}
