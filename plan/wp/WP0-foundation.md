# WP0: Foundation and contract

One agent does this before anything else. Every other workpackage builds on it, so it defines the full contract and leaves stubs for the rest.

## Owns

Everything that exists when WP0 merges. After WP0, the shared files are: `Cargo.toml`, `crates/mukke-api/**`, `crates/mukke-server/src/{main,app,mock,config,db,id,time,error,changes,bus}.rs`, `crates/mukke-server/src/auth/extract.rs`, `crates/mukke-server/migrations/0001_init.sql`, `crates/mukke-server/tests/it/{main,mock,openapi,budgets}.rs`, `crates/mukke-server/tests/it/common/**`, `justfile`, `.github/**`, `apps/web/{package.json,vite.config.ts,tsconfig*.json,index.html}`. Later workpackages change shared files only through the contract change rule in AGENTS.md.

## Tasks

### Repository

1. Cargo workspace with `mukke-api` and `mukke-server`, edition 2024, `rust-toolchain.toml` with the current stable release, workspace lints (`clippy::pedantic` as warn, `unsafe_code` forbidden).
2. Pin every crate listed in [architecture.md](../architecture.md) in `[workspace.dependencies]`.
3. `justfile` with the commands from the README.
4. GitHub Actions: one job for Rust (fmt, clippy with `-D warnings`, test, `cargo sqlx prepare --check`), one for web (oxlint, tsc, vitest, build). Cache cargo and pnpm.
5. `.gitignore` for `target/`, `node_modules/`, `apps/web/dist/`, `apps/web/src/api/schema.d.ts`, `apps/web/src/audio/eternal/pkg/`, `/dev-data/`.

### Server core

6. `config.rs`: the variables from architecture.md, parsed once into a `Config` struct.
7. `db.rs`: pool setup with the pragmas from architecture.md, one writer connection behind a `tokio::sync::Mutex`, `sqlx::migrate!` at start.
8. `id.rs`: `Id` newtype over `uuid::Uuid` with v7 generation, sqlx encode and decode as BLOB, serde as string, utoipa schema.
9. `time.rs`: `now_ms() -> i64`.
10. `error.rs`: `ApiError` with the codes from api.md, `IntoResponse` with the JSON body, conversions from `sqlx::Error`, `std::io::Error`, `anyhow::Error`.
11. `changes.rs`: `record(tx, entity, entity_id, op, user_id) -> seq`. It deletes the previous row of the entity and inserts the new one. Unit tests for the replacement and for seq order.
12. `bus.rs`: `Bus` over `tokio::sync::broadcast` with capacity 1024. Every event that v1 needs:
    ```rust
    pub enum Event {
        Changed { seq: i64, user_id: Option<Id> },
        Job { user_id: Id, job: IngestJob },
        Scan { status: ScanStatus },
        DeviceRevoked { device_id: Id },
        GuestPinRevoked { pin_id: Id },
    }
    ```
    `changes::record` callers publish `Changed` after their transaction commits, through a helper `Bus::changed(seq, user_id)`.
13. `app.rs`: `AppState { config, db, bus, paths }`, router assembly that nests each module's `router()` under `/api/v1`, tower-http compression, tracing and request IDs, a 2 GiB body limit on the upload route and 1 MiB elsewhere.
14. `main.rs`: subcommands `serve` and `openapi`. `openapi` prints the OpenAPI JSON to stdout.

### Contract

15. `crates/mukke-server/migrations/0001_init.sql` with the full schema from architecture.md.
16. `crates/mukke-api`: every DTO and enum from api.md, with `serde(rename_all = "camelCase")` and `utoipa::ToSchema`. One file per area: `entities.rs`, `auth.rs`, `library.rs`, `catalog.rs`, `media.rs`, `sync.rs`, `playlists.rs`, `ingest.rs`, `realtime.rs`, `ops.rs`.
17. One module per workpackage (`auth`, `library`, `media`, `catalog`, `sync`, `playlists`, `realtime`, `ingest`, `ops`), each with `mod.rs` exporting `router() -> OpenApiRouter<AppState>` and `start(state) -> anyhow::Result<()>`, which `app::start` calls once at startup (and the test harness on spawn) for background tasks and bootstrap. Handlers can read the peer address through `ConnectInfo<SocketAddr>`. Every route from api.md is registered with its real path, method, extractor, request type and response type, and a body that returns `ApiError::NotImplemented`. The owning workpackage only replaces bodies and adds private functions.
18. Stubs for the cross-module functions, each with a doc comment that names the owner. The search index functions are no-ops that return `Ok(())`, so S2 can run before S4 merges. The others use `todo!()`:
    - `library::import_file(state, path) -> Result<Id>`, owned by S2, used by S8.
    - `playlists::append_tracks(tx, user_id, playlist_id, track_ids) -> Result<Vec<PlaylistItem>>`, owned by S6, used by S8.
    - `catalog::search::index_entity(tx, kind, id, text)` and `remove_entity`, owned by S4, used by S2.
    - `sync::load_entities(db, entity, ids) -> Result<Vec<Change>>`, owned by S5.

### Auth extractors

19. `auth/extract.rs`: read the token from the `mukke_session` cookie or the `Authorization: Bearer` header, look up `devices.token_hash`, reject expired devices and revoked or expired guest PINs, update `last_seen_at` at most once per minute. Provide `Viewer`, `UserAuth` and `AdminAuth`. Enforce the `X-Mukke: 1` header on non-GET cookie requests. Token generation and hashing helpers live here too, so S1 and the test harness use the same code.

### Test harness and fixtures

20. `crates/mukke-server/tests/it/common`: `TestApp::spawn()` starts the router on a random port with temporary data and music folders. Helpers: `create_user(role) -> (User, token)`, `create_guest() -> token`, `client(token)` returning a reqwest client with the auth header, `copy_fixture(name, dest)`.
21. `scripts/make-fixtures.sh` uses ffmpeg to generate 2-second sine tones as mp3, opus, flac and m4a, with tags for two albums of three tracks, one disc 2 track, one track with embedded art and one `.lrc` sidecar. Commit the output. It should stay under 300 KB.
22. A seed command `mukke-server dev-seed` that creates the user `dev` with the password `dev`, copies the fixtures into the music folder and scans them once S2 exists. Before S2 is merged it creates only the user.

### Web scaffold

23. `apps/web`: Vite, React 19, TypeScript strict, TanStack Router with file-based routes, Tailwind v4 with `@tailwindcss/vite`, `@base-ui/react`, `class-variance-authority`, `tailwind-merge`, `lucide-react`, `zustand`, `dexie`, `@tanstack/react-virtual`, `openapi-fetch`, `openapi-typescript`, oxlint, Vitest, Playwright. pnpm.
24. Vite dev server on 5173 proxies `/api` with WebSocket upgrade to `localhost:4747`.
25. `index.css` with the tokens from [web-ui.md](../web-ui.md), in light and dark.
26. The folders `src/{api,data,audio,ui,shell,features,routes}`.
27. `pnpm gen:api` runs `cargo run -q -p mukke-server -- openapi` and pipes the result into `openapi-typescript`.

### Verification for later workpackages

28. Fakes for every external program and service, selected by `MUKKE_FAKES=1`: wiremock servers with recorded responses for MusicBrainz, Cover Art Archive and lrclib, and stand-in scripts for `yt-dlp`, `ytm-search`, `rsgain` and `fpcalc` that copy fixture files and print recorded output. S8 runs its whole pipeline offline with them.
29. `mukke-server serve --mock`: the stub routes answer with seeded data generated from the OpenAPI examples instead of 501, so web workpackages can build and test before their server workpackage merges.
30. Budget tests: a `budgets` test target with the server budgets as assertions against a generated library, and a bundle size limit in the web build. Both fail CI when a budget is missed.
31. cargo-nextest, mold and sccache in `just check`, and `just watch` to rerun affected tests.

## Acceptance

- `just check` passes on a fresh clone.
- `just dev` starts both servers. `curl localhost:4747/api/v1/tracks/<any id>` returns 501 with the JSON error body after login. Unauthenticated, it returns 401.
- `mukke-server openapi` lists every route in api.md, and `pnpm gen:api` produces types for every DTO.
- The test harness has a passing example test for each extractor: anonymous, guest, user and admin.

## Verify

`scripts/wp-check WP0` passes.
