# AGENTS.md

Your task is one workpackage in `plan/wp`. Read it, `plan/README.md`, and the files it links: `plan/architecture.md`, `plan/api.md` and, for web work, `plan/web-ui.md`.

## Rules

- Work on the branch `wp/<id>-<slug>`, for example `wp/s3-media`.
- Change only the paths that `.github/wp.toml` lists for your workpackage. `scripts/wp-check` fails on any other path.
- After WP0, the contract is `crates/mukke-api`, `crates/mukke-server/migrations/0001_init.sql`, the route table and the bus events. Changes to it may only add.
- New migrations use your workpackage's number range from `plan/README.md`.
- Do not commit generated files.
- When something is unclear, ask the user. Then implement the answer completely. Do not guess, do not leave a stub, and do not cut scope without asking.
- Write the user's answer into the plan file it concerns.
- Done means `scripts/wp-check <id>` passes and every acceptance item in your workpackage holds.

## Code

- Write the least code that passes the acceptance items. Delete code instead of adding options for later.
- Comments are at most one line, and only where the code cannot say it. `wp-check` rejects longer comment blocks.
- Write no docs. The only Markdown files are this one, `README.md`, the pull request template and `plan/`, which gets deleted when v1 ships. The README stays under 100 lines.
- Rust: handlers return `Result<_, ApiError>`, use `sqlx::query!` with committed `.sqlx/` files, call `changes::record` in the same transaction as any write to a synced entity, and move blocking work off the async executor.
- TypeScript: strict, no `any`, API types only from the generated schema. Playback position and other values that change faster than once per second never go through React state.
- Every list longer than 100 rows is virtualized. A new dependency over 30 KB gzipped needs the user's approval.

## Commits

Conventional commits: `feat(server): ...`, `fix(web): ...`. No `Co-Authored-By` trailers and no "Generated with" lines in commits or pull requests.

A workpackage is done when its pull request is open on a branch rebased onto main and `python3 scripts/wp-check <id>` prints `<id> ok`; paste that output into the pull request. GitHub Actions CI is off to save budget, so this local run is the gate. Work in your own checkout on your own branch. Never commit to main.
Timing assertions live only in budget tests: Rust tests whose name contains `budget`, web tests written as `test.skipIf(!import.meta.env.MUKKE_BUDGETS)("budget: ...")`. `just budgets` runs them alone, because parallel agents load the machine.
