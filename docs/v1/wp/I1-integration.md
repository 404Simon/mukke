# I1: End-to-end tests, performance budgets, release

## Owns

`apps/web/e2e/**`, `scripts/bench/**`, `docs/v1/results.md`.

## Depends on

All other workpackages.

## Tasks

1. `scripts/bench/generate-library.ts`: create a database with 20,000 tracks, 2,000 albums and 800 artists, plus a music folder of copied fixture files for the scan budget.
2. Measure every budget from [README.md](../README.md#performance-budgets) with a script or a Playwright trace. Record the numbers in `docs/v1/results.md`. Fix regressions or open issues for the owning area.
3. Playwright end-to-end suite against the release container: login, guest PIN flow, download through the mocked ingest clients, play an album gaplessly, eternal mode, playlists, Connect between two browser contexts, admin rescan.
4. Accessibility pass: keyboard-only use of every page, focus order, labels on icon buttons, contrast in both themes.
5. Smoke test against the deployed instance on xmg: health, login, play one track, one real download.
6. Tag `v1.0.0` and let the release workflow publish the image.

## Acceptance

- Every budget is met, or the gap is written down in `results.md` with an issue.
- The full Playwright suite passes three times in a row without retries.
