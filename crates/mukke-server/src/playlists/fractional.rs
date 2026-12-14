const ALPHABET: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const BLOCK_DIGITS: usize = 8;
const BLOCK_BASE: u64 = 62_u64.pow(8);
const MID: u64 = BLOCK_BASE / 2;
pub const MAX_KEY_LEN: usize = 60;

fn digit_index(byte: u8) -> u64 {
    match byte {
        b'0'..=b'9' => u64::from(byte - b'0'),
        b'A'..=b'Z' => u64::from(byte - b'A') + 10,
        b'a'..=b'z' => u64::from(byte - b'a') + 36,
        _ => panic!("invalid base-62 digit"),
    }
}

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

fn decode(key: &str) -> Vec<u64> {
    assert!(
        !key.is_empty() && key.len().is_multiple_of(BLOCK_DIGITS),
        "invalid key length"
    );
    key.as_bytes()
        .chunks(BLOCK_DIGITS)
        .map(|chunk| {
            chunk
                .iter()
                .fold(0_u64, |acc, &byte| acc * 62 + digit_index(byte))
        })
        .collect()
}

fn increment(blocks: &[u64]) -> Vec<u64> {
    for i in (0..blocks.len()).rev() {
        if blocks[i] < BLOCK_BASE - 1 {
            let mut out = blocks[..i].to_vec();
            out.push(blocks[i] + 1);
            return out;
        }
    }
    let mut out = blocks.to_vec();
    out.push(MID);
    out
}

fn decrement_before(blocks: &[u64]) -> Vec<u64> {
    let Some(&last) = blocks.last() else {
        panic!("cannot key before empty");
    };
    let prefix = &blocks[..blocks.len() - 1];
    if last > 1 {
        let mut out = prefix.to_vec();
        out.push(last - 1);
        out
    } else if last == 1 {
        let mut out = prefix.to_vec();
        out.push(0);
        out.push(MID);
        out
    } else if !prefix.is_empty() {
        prefix.to_vec()
    } else {
        panic!("cannot key before minimum key");
    }
}

fn mid_from_empty(rest: &[u64]) -> Vec<u64> {
    let &first = rest.first().expect("non-empty upper key");
    if first >= 2 {
        vec![first - 1]
    } else if first == 1 {
        vec![0, MID]
    } else {
        let mut out = vec![0];
        out.extend(mid_from_empty(&rest[1..]));
        out
    }
}

fn between_blocks(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut prefix = 0;
    while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
        prefix += 1;
    }
    if prefix == a.len() {
        let mut out = a[..prefix].to_vec();
        out.extend(mid_from_empty(&b[prefix..]));
        return out;
    }
    assert!(prefix < b.len(), "keys out of order");
    let da = a[prefix];
    let db = b[prefix];
    assert!(da < db, "keys out of order");
    if db - da >= 2 {
        let mut out = a[..prefix].to_vec();
        out.push(da + (db - da) / 2);
        return out;
    }
    let candidate = increment(a);
    if candidate.as_slice() > a && candidate.as_slice() < b {
        return candidate;
    }
    let mut out = a.to_vec();
    out.push(MID);
    out
}

pub fn between(a: Option<&str>, b: Option<&str>) -> String {
    let blocks = match (a, b) {
        (None, None) => vec![MID],
        (Some(a), None) => increment(&decode(a)),
        (None, Some(b)) => decrement_before(&decode(b)),
        (Some(a), Some(b)) => {
            assert!(a < b, "keys out of order: {a} >= {b}");
            between_blocks(&decode(a), &decode(b))
        }
    };
    encode(&blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_end_and_between() {
        let first = between(None, None);
        let start = between(None, Some(&first));
        let end = between(Some(&first), None);
        assert!(start < first);
        assert!(first < end);
        let middle = between(Some(&start), Some(&end));
        assert!(start < middle && middle < end);
    }

    #[test]
    fn many_inserts_at_same_spot_stay_short() {
        let mut first = between(None, None);
        for _ in 0..10_000 {
            let next = between(None, Some(&first));
            assert!(next < first);
            assert!(next.len() <= MAX_KEY_LEN);
            first = next;
        }
        let mut last = between(None, None);
        for _ in 0..10_000 {
            let next = between(Some(&last), None);
            assert!(next > last);
            assert!(next.len() <= MAX_KEY_LEN);
            last = next;
        }
        let anchor = between(None, None);
        let upper = between(Some(&anchor), None);
        let mut right = upper;
        for _ in 0..10_000 {
            let next = between(Some(&anchor), Some(&right));
            assert!(anchor < next && next < right);
            assert!(next.len() <= MAX_KEY_LEN);
            right = next;
        }
    }
}
