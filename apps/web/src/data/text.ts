const FOLD_CACHE_LIMIT = 50_000;

const foldCache = new Map<string, string>();

export function foldText(text: string): string {
  const cached = foldCache.get(text);
  if (cached !== undefined) return cached;
  const folded = text
    .normalize("NFKD")
    .replace(/\p{M}+/gu, "")
    .toLowerCase()
    .replace(/ß/g, "ss");
  if (foldCache.size < FOLD_CACHE_LIMIT) foldCache.set(text, folded);
  return folded;
}

export function tokenize(text: string): string[] {
  return foldText(text)
    .split(/[^\p{L}\p{N}]+/u)
    .filter((token) => token.length > 0);
}
