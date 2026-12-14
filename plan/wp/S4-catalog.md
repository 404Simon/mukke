# S4: Catalog reads, search, lyrics, eternal store

## Owns

`crates/mukke-server/src/catalog/**`, `crates/mukke-server/tests/it/catalog.rs`, migrations 0400 to 0499.

## Depends on

WP0.

## Tasks

1. `GET /tracks/{id}`, `GET /albums/{id}`, `GET /artists/{id}` with the response shapes from api.md. An album's tracks sort by disc and track number. An artist's `appearsOn` lists albums by other album artists that contain a track by this artist.
2. `catalog::search::index_entity` and `remove_entity`, the functions S2 calls. A track's text is its title, its artists and its album title. An album's text is its title and artist. An artist's text is the name.
3. `GET /search`: FTS5 query built from the user's input, with each token as a prefix (`"tok"*`). Rank with bm25 and boost exact matches on titles. Return at most `limit` per kind, default 20.
4. `GET /tracks/{id}/lyrics`: parse LRC into lines with times, including several time tags per line and the `[offset:]` tag. Plain lyrics return lines without times.
5. Eternal store: `GET` and `PUT /eternal/{contentHash}?key=`. Validate the hash format and that a track with that hash exists. Validate the key format (`eternal-core@<semver>;<options>`, at most 200 characters). Compress with zstd level 9 on write, decompress on read or send as is with `Content-Encoding: zstd` when the client accepts it. Limit 8 MiB uncompressed. A second `PUT` for the same hash and key is a no-op that returns 204.

## Acceptance

- Search finds "Ärzte" for the query "arzte" and "Die Toten" for "toten ho".
- Search over a generated library of 20,000 tracks answers in under 20 ms at p99.
- Detail endpoints answer in under 10 ms at p99 on the same library.
- LRC parsing has unit tests for offsets, multi-time lines, empty lines and broken tags.

## Verify

`scripts/wp-check S4` passes.
