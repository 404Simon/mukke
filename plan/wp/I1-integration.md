# I1: End-to-end tests, performance budgets, release

## Owns

`apps/web/e2e/**`, `scripts/bench/**`.

## Depends on

All other workpackages.

## Tasks

1. `scripts/bench/generate-library.ts`: create a database with 20,000 tracks, 2,000 albums and 800 artists, plus a music folder of copied fixture files for the scan budget.
2. Measure every budget from [README.md](../README.md) with a script or a Playwright trace. Report the numbers in the pull request. Fix regressions.
3. Playwright end-to-end suite against the release container: login, guest PIN flow, download through the mocked ingest clients, play an album gaplessly, eternal mode, playlists, Connect between two browser contexts, admin rescan.
4. Accessibility pass: keyboard-only use of every page, focus order, labels on icon buttons, contrast in both themes.
5. Smoke test against the deployed instance on xmg: health, login, play one track, one real download. The user deploys and runs this step; the agent writes the smoke script `scripts/bench/smoke.sh <base-url>`.
6. Tagging `v1.0.0` is the user's step, because the release workflow spends GitHub Actions budget.

## Acceptance

- Every budget is met, or the user decided to accept the gap.
- The full Playwright suite passes three times in a row without retries.

## Verify

`scripts/wp-check I1` passes.
