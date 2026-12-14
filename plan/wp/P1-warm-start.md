# P1: Warm start under 300 ms

W3 measured a warm start of about 1,130 ms with 20,000 tracks already in IndexedDB, against the 300 ms budget in [README.md](../README.md). The library routes wait until the whole store is hydrated and the search index is built.

## Owns

`apps/web/src/data/**`, `apps/web/src/shell/**`, `apps/web/src/main.tsx`, `apps/web/src/routes/__root.tsx`, `apps/web/src/routes/_app.tsx`, `apps/web/e2e/perf*`.

## Depends on

W1, W3.

## Tasks

1. Measure first: a Playwright spec `e2e/perf.spec.ts` that fills IndexedDB with 20,000 tracks, 2,000 albums and 800 artists through the app's own persistence code, reloads a production build, and reports the time from navigation start to the home page and the tracks page being interactive (the first rows rendered and a click handled). It fails above 300 ms.
2. Make the library usable before hydration finishes: read what the first screen needs first, hydrate the rest in chunks without blocking input, and let pages render from partial data.
3. Build the search index off the critical path: incrementally after hydration, in idle time or a worker. A search typed before the index is ready still answers correctly.
4. Keep every existing data, shell and library test green, and initial JS under 250 kB gzipped.

## Acceptance

- `e2e/perf.spec.ts` passes on this machine: home and tracks interactive within 300 ms of navigation with 20,000 tracks.
- Search per keystroke stays under 8 ms once the index is ready.

## Verify

`scripts/wp-check P1` passes.
