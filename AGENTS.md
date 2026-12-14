# AGENTS.md

mukke is a self-hosted music server with its own web, desktop and Android clients. One person runs it for a small group of users on a home server (16 cores, 31 GB RAM, RTX 3060, Debian, Docker behind a Pangolin reverse proxy).

Read these before you change anything:

1. [docs/v1/README.md](docs/v1/README.md) for scope, phases and the list of workpackages.
2. [docs/v1/architecture.md](docs/v1/architecture.md) for the data model, sync, auth, media and Connect.
3. [docs/v1/api.md](docs/v1/api.md) for the HTTP and WebSocket contract.
4. [docs/v1/web-ui.md](docs/v1/web-ui.md) if you touch `apps/web`.
5. Your workpackage file in [docs/v1/wp](docs/v1/wp).

## Working on a workpackage

- Work on the branch `wp/<id>-<slug>`, for example `wp/s3-media`.
- Edit only the paths your workpackage file lists under "Owns". Parallel agents own the other paths.
- The contract is the set of files that WP0 creates: `crates/mukke-api`, the migration `0001_init.sql`, the route table and the event bus enum. If your workpackage needs a contract change, keep it additive. Never rename or remove a field, route or enum variant. List the change under a "Contract changes" heading in the pull request description.
- A new migration takes the next free number in your workpackage's reserved range. The ranges are in [docs/v1/README.md](docs/v1/README.md).
- Generated files are never committed. `just gen-api` writes `apps/web/src/api/schema.d.ts` from the server's OpenAPI output.
- A workpackage is done when every item under "Acceptance" holds and `just check` passes.

## Commands

| Command | What it does |
| --- | --- |
| `just dev` | Server on :4747 with the fixture library, Vite on :5173 proxying `/api` |
| `just check` | fmt, clippy, cargo test, sqlx offline check, oxlint, tsc, vitest |
| `just test-e2e` | Playwright against a server built with the web app embedded |
| `just gen-api` | Regenerates the TypeScript API types |
| `just sqlx-prepare` | Refreshes `.sqlx/` after a query changes |

## Rust rules

- Handlers return `Result<_, ApiError>`. No `unwrap` or `expect` outside tests and startup.
- Use `sqlx::query!` and `query_as!` so queries are checked at compile time. Commit the `.sqlx/` files.
- Any write to a synced entity calls `changes::record` in the same transaction. The synced entities are artist, album, track, playlist, playlistItem and like.
- Timestamps are `i64` unix milliseconds. IDs are the `Id` type (UUIDv7, a 16-byte BLOB in SQLite, a string in JSON).
- Blocking work (file IO in loops, image resizing, tag parsing, hashing) runs in `spawn_blocking` or a dedicated worker, never on the async executor.
- External programs (ffmpeg, yt-dlp, rsgain, fpcalc) run through `tokio::process` with a timeout and kill on drop.

## TypeScript rules

- `strict` mode, no `any`, no non-null assertions on API data.
- API types come only from the generated `schema.d.ts`.
- A feature lives in `apps/web/src/features/<name>`. Shared primitives live in `apps/web/src/ui`. A phase 2 workpackage may add new files to `src/ui` but does not edit existing ones.
- State that changes faster than once per second (playback position, levels) never goes through React state. Write it to the DOM from a `requestAnimationFrame` loop or a store that only the leaf component subscribes to.

## Performance

Performance is a feature here. The budgets in [docs/v1/README.md](docs/v1/README.md) are acceptance criteria. Check that your change keeps WebSocket payloads small, avoids CSS animations that keep the GPU busy, virtualizes every list longer than 100 rows and adds no dependency over 30 KB gzipped without a note in the pull request.

## Commits

Conventional commits: `feat(server): ...`, `fix(web): ...`, `chore: ...`, `docs: ...`.
- No `Co-Authored-By` trailers and no "Generated with" lines in commits or pull requests. The author is the repo owner.
