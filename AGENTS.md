# AGENTS.md

Your task is one workpackage issue on GitHub. Read it, issue #1 (the plan), and the issues it links: #2 architecture, #3 API contract, #4 web UI.

## Rules

- Work on the branch `wp/<id>-<slug>`, for example `wp/s3-media`.
- Change only the paths that `.github/wp.toml` lists for your workpackage. `scripts/wp-check` fails on any other path.
- After WP0, the contract is `crates/mukke-api`, `migrations/0001_init.sql`, the route table and the bus events. Changes to it may only add. List them in the pull request.
- New migrations use your workpackage's number range from issue #1.
- Do not commit generated files.
- When the issue leaves a choice open, pick the option closest to #2 and #3, note it under "Assumptions" in the pull request, and keep going. Stop only when the contract itself is wrong, and say so in a comment on the issue.
- Done means `scripts/wp-check <id>` passes and the pull request shows the evidence for every acceptance item.

## Code

- Write the least code that passes the acceptance items. Delete code instead of adding options for later.
- Comments are at most one line, and only where the code cannot say it. `wp-check` rejects longer comment blocks.
- Write no docs. The only Markdown files are this one, `README.md` and the pull request template. Facts go into the README, which stays under 100 lines. Decisions go into the issue.
- Rust: handlers return `Result<_, ApiError>`, use `sqlx::query!` with committed `.sqlx/` files, call `changes::record` in the same transaction as any write to a synced entity, and move blocking work off the async executor.
- TypeScript: strict, no `any`, API types only from the generated schema. Playback position and other values that change faster than once per second never go through React state.
- Every list longer than 100 rows is virtualized. A new dependency over 30 KB gzipped needs a reason in the pull request.

## Commits

Conventional commits: `feat(server): ...`, `fix(web): ...`. No `Co-Authored-By` trailers and no "Generated with" lines in commits or pull requests.
