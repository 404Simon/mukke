const ALPHABET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const BLOCK_DIGITS = 8;
const BLOCK_BASE = 62 ** 8;
const MID = BLOCK_BASE / 2;

function digitIndex(byte: string): number {
  const index = ALPHABET.indexOf(byte);
  if (index < 0) throw new Error("invalid base-62 digit");
  return index;
}

function encode(blocks: readonly number[]): string {
  let out = "";
  for (const block of blocks) {
    let value = block;
    let digits = "";
    for (let slot = 0; slot < BLOCK_DIGITS; slot += 1) {
      digits = (ALPHABET[value % 62] ?? "0") + digits;
      value = Math.floor(value / 62);
    }
    out += digits;
  }
  return out;
}

function decode(key: string): number[] {
  if (key.length === 0 || key.length % BLOCK_DIGITS !== 0) {
    throw new Error("invalid key length");
  }
  const blocks: number[] = [];
  for (let offset = 0; offset < key.length; offset += BLOCK_DIGITS) {
    let value = 0;
    for (const byte of key.slice(offset, offset + BLOCK_DIGITS)) {
      value = value * 62 + digitIndex(byte);
    }
    blocks.push(value);
  }
  return blocks;
}

function increment(blocks: readonly number[]): number[] {
  for (let i = blocks.length - 1; i >= 0; i -= 1) {
    if ((blocks[i] ?? 0) < BLOCK_BASE - 1) {
      const out = blocks.slice(0, i);
      out.push((blocks[i] ?? 0) + 1);
      return out;
    }
  }
  return [...blocks, MID];
}

function decrementBefore(blocks: readonly number[]): number[] {
  const last = blocks[blocks.length - 1];
  if (last === undefined) throw new Error("cannot key before empty");
  const prefix = blocks.slice(0, -1);
  if (last > 1) return [...prefix, last - 1];
  if (last === 1) return [...prefix, 0, MID];
  if (prefix.length > 0) return prefix;
  throw new Error("cannot key before minimum key");
}

function midFromEmpty(rest: readonly number[]): number[] {
  const first = rest[0];
  if (first === undefined) return [MID];
  if (first >= 2) return [first - 1];
  if (first === 1) return [0, MID];
  return [0, ...midFromEmpty(rest.slice(1))];
}

function compareBlocks(a: readonly number[], b: readonly number[]): number {
  const length = Math.max(a.length, b.length);
  for (let i = 0; i < length; i += 1) {
    const x = a[i] ?? 0;
    const y = b[i] ?? 0;
    if (x !== y) return x < y ? -1 : 1;
  }
  return 0;
}

function betweenBlocks(a: readonly number[], b: readonly number[]): number[] {
  let prefix = 0;
  while (prefix < a.length && prefix < b.length && a[prefix] === b[prefix]) {
    prefix += 1;
  }
  if (prefix === a.length) {
    return [...a.slice(0, prefix), ...midFromEmpty(b.slice(prefix))];
  }
  const da = a[prefix];
  const db = b[prefix];
  if (da === undefined || db === undefined || da >= db) throw new Error("keys out of order");
  if (db - da >= 2) {
    return [...a.slice(0, prefix), da + Math.floor((db - da) / 2)];
  }
  const candidate = increment(a);
  if (compareBlocks(candidate, a) > 0 && compareBlocks(candidate, b) < 0) return candidate;
  return [...a, MID];
}

export function fractionalBetween(a: string | null, b: string | null): string {
  let blocks: number[];
  if (a === null && b === null) {
    blocks = [MID];
  } else if (a !== null && b === null) {
    blocks = increment(decode(a));
  } else if (a === null && b !== null) {
    blocks = decrementBefore(decode(b));
  } else if (a !== null && b !== null) {
    if (!(a < b)) throw new Error("keys out of order");
    blocks = betweenBlocks(decode(a), decode(b));
  } else {
    blocks = [MID];
  }
  return encode(blocks);
}

export function positionsAfter(
  items: readonly { id: string; position: string }[],
  afterItemId: string | null | undefined,
  count: number,
): string[] {
  let previous: string | null;
  let next: string | null;
  if (afterItemId === undefined) {
    previous = items.at(-1)?.position ?? null;
    next = null;
  } else if (afterItemId === null) {
    previous = null;
    next = items[0]?.position ?? null;
  } else {
    const index = items.findIndex((item) => item.id === afterItemId);
    if (index < 0) {
      previous = items.at(-1)?.position ?? null;
      next = null;
    } else {
      previous = items[index]?.position ?? null;
      next = items[index + 1]?.position ?? null;
    }
  }
  const result: string[] = [];
  for (let i = 0; i < count; i += 1) {
    const key = fractionalBetween(previous, next);
    result.push(key);
    previous = key;
  }
  return result;
}
