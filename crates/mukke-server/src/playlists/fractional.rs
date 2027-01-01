use sqlx::Error;

const ALPHABET: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const BLOCK_DIGITS: usize = 8;
const BLOCK_BASE: u64 = 62_u64.pow(8);
const MID: u64 = BLOCK_BASE / 2;
pub const MAX_KEY_LEN: usize = 60;

fn digit_index(byte: u8) -> Result<u64, Error> {
    match byte {
        b'0'..=b'9' => Ok(u64::from(byte - b'0')),
        b'A'..=b'Z' => Ok(u64::from(byte - b'A') + 10),
        b'a'..=b'z' => Ok(u64::from(byte - b'a') + 36),
        _ => Err(Error::Decode("a position has an invalid digit".into())),
    }
}

fn out_of_order() -> Error {
    Error::Decode("positions are out of order".into())
}

#[expect(
    clippy::indexing_slicing,
    reason = "a remainder of 62 is inside the alphabet"
)]
fn encode(blocks: &[u64]) -> String {
    let mut out = String::with_capacity(blocks.len() * BLOCK_DIGITS);
    for block in blocks {
        let mut value = *block;
        let mut buf = [0_u8; BLOCK_DIGITS];
        for slot in buf.iter_mut().rev() {
            let digit = usize::try_from(value % 62).unwrap_or(0);
            *slot = ALPHABET[digit];
            value /= 62;
        }
        out.push_str(std::str::from_utf8(&buf).expect("ascii"));
    }
    out
}

fn decode(key: &str) -> Result<Vec<u64>, Error> {
    if key.is_empty() || !key.len().is_multiple_of(BLOCK_DIGITS) {
        return Err(Error::Decode("a position has an invalid length".into()));
    }
    key.as_bytes()
        .chunks(BLOCK_DIGITS)
        .map(|chunk| {
            chunk
                .iter()
                .try_fold(0_u64, |acc, &byte| Ok(acc * 62 + digit_index(byte)?))
        })
        .collect()
}

fn increment(blocks: &[u64]) -> Vec<u64> {
    let Some(at) = blocks.iter().rposition(|block| *block < BLOCK_BASE - 1) else {
        return [blocks, &[MID]].concat();
    };
    let mut out: Vec<u64> = blocks.iter().copied().take(at + 1).collect();
    if let Some(last) = out.last_mut() {
        *last += 1;
    }
    out
}

fn decrement_before(blocks: &[u64]) -> Result<Vec<u64>, Error> {
    let (&last, prefix) = blocks.split_last().ok_or_else(out_of_order)?;
    match last {
        0 if prefix.is_empty() => Err(out_of_order()),
        0 => Ok(prefix.to_vec()),
        1 => Ok([prefix, &[0, MID]].concat()),
        _ => Ok([prefix, &[last - 1]].concat()),
    }
}

fn mid_from_empty(rest: &[u64]) -> Result<Vec<u64>, Error> {
    let (&first, rest) = rest.split_first().ok_or_else(out_of_order)?;
    match first {
        0 => Ok([vec![0], mid_from_empty(rest)?].concat()),
        1 => Ok(vec![0, MID]),
        _ => Ok(vec![first - 1]),
    }
}

fn between_blocks(a: &[u64], b: &[u64]) -> Result<Vec<u64>, Error> {
    let shared = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let ((prefix, a_rest), (_, b_rest)) = (a.split_at(shared), b.split_at(shared));
    let Some(low) = a_rest.first() else {
        return Ok([prefix, &mid_from_empty(b_rest)?].concat());
    };
    let high = b_rest
        .first()
        .filter(|high| low < *high)
        .ok_or_else(out_of_order)?;
    if high - low >= 2 {
        return Ok([prefix, &[low + (high - low) / 2]].concat());
    }
    let candidate = increment(a);
    if candidate.as_slice() > a && candidate.as_slice() < b {
        return Ok(candidate);
    }
    Ok([a, &[MID]].concat())
}

pub fn between(a: Option<&str>, b: Option<&str>) -> Result<String, Error> {
    let blocks = match (a, b) {
        (None, None) => vec![MID],
        (Some(a), None) => increment(&decode(a)?),
        (None, Some(b)) => decrement_before(&decode(b)?)?,
        (Some(a), Some(b)) => between_blocks(&decode(a)?, &decode(b)?)?,
    };
    Ok(encode(&blocks))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(a: Option<&str>, b: Option<&str>) -> String {
        between(a, b).expect("a position")
    }

    #[test]
    fn invalid_positions_are_errors() {
        let first = key(None, None);
        assert!(between(Some("temp:1"), None).is_err());
        assert!(between(Some("temp:123"), None).is_err());
        assert!(between(Some(&first), Some(&first)).is_err());
        assert!(between(None, Some("00000000")).is_err());
    }

    #[test]
    fn start_end_and_between() {
        let first = key(None, None);
        let start = key(None, Some(&first));
        let end = key(Some(&first), None);
        assert!(start < first);
        assert!(first < end);
        let middle = key(Some(&start), Some(&end));
        assert!(start < middle && middle < end);
    }

    #[test]
    fn many_inserts_at_same_spot_stay_short() {
        let mut first = key(None, None);
        for _ in 0..10_000 {
            let next = key(None, Some(&first));
            assert!(next < first);
            assert!(next.len() <= MAX_KEY_LEN);
            first = next;
        }
        let mut last = key(None, None);
        for _ in 0..10_000 {
            let next = key(Some(&last), None);
            assert!(next > last);
            assert!(next.len() <= MAX_KEY_LEN);
            last = next;
        }
        let anchor = key(None, None);
        let upper = key(Some(&anchor), None);
        let mut right = upper;
        for _ in 0..10_000 {
            let next = key(Some(&anchor), Some(&right));
            assert!(anchor < next && next < right);
            assert!(next.len() <= MAX_KEY_LEN);
            right = next;
        }
    }
}
