# Mobile, touch and foldable pass

The web app should feel fast and natural on phones and on the Pixel 10 Pro Fold, and desktop should get better through the same changes. Five read-only audits (`plan/mobile/1-shell.md` … `5-ui.md`, 114 findings, each with file:line, problem and fix) were checked against the code and turned into workpackages M1 to M7 in `plan/wp/`. The rules are in `plan/web-ui.md`, sections "Layout" and "One app for every screen".

Target screens: phones (360–430 CSS px), the Fold outer screen (~410 × 920 CSS px) and inner screen (~820–900 CSS px wide, near-square, coarse pointer). The inner screen is `rail` mode.

## Decisions

1. Tap or click on a track row plays it, for every input. Ctrl or Cmd click toggles selection, Shift click selects a range, the checkbox toggles.
2. The current track is decoded only when crossfade is above 0 or eternal mode is on. The prefetched next track is still decoded for gapless. Decoded buffers stay under a byte budget.
3. PWA: manifest plus a hand-written service worker that caches the hashed app shell and artwork. Audio and API requests stay network-only.
4. One component tree. Mobile and desktop branch only where `plan/web-ui.md` names it: the nav forms (sidebar, rail, tab bar with drawer) and the compact player bar.
5. Sizes come from the tokens `--control-h`, `--row-h`, `--hit`, `--icon` in `index.css`. Components carry no `pointer-coarse:` classes.
6. The Forward button goes away at every width; Back stays. The theme menu moves into the account menu.
7. The right panel docks from `rail` up. On phones queue, lyrics and eternal live as tabs in the full player, and the topbar has no right-panel button.
8. The device picker moves from the player bar to the topbar (`topbarRight` slot), and the phone full player shows it in its header.
9. Dialogs become bottom sheets below `sm`. Dialogs and sheets lose the backdrop blur at every width.
10. Queue reordering uses pointer events on the grip for mouse and touch. Playlist reordering keeps HTML5 drag for the mouse (it can drop on sidebar playlists); on coarse pointers the grip hides and Move up and Move down do the job.
11. Hinge support covers the full player only: tabletop and book postures. The rest of the shell does not special-case the hinge.

## Setup (M0)

- Tokens in `apps/web/src/index.css`: `--control-h`, `--row-h`, `--hit`, `--icon`, switched under `@media (pointer: coarse)`.
- `apps/web/src/shell/media.ts`: `useMediaQuery(query)`, `useLayoutMode()` returning `"phone" | "rail" | "full"`, and `cssPx(name, fallback)` to read a px token in JS (virtualizer row sizes).

## Waves

- Wave 1: M1 primitives, M2 shell, M3 player, M4 audio engine, M6 data layer, M7 forms and secondary pages.
- Wave 2: M5 library and playlists. It starts after M1 and M6 are merged, because it uses their primitives and store hooks.
- Merge order inside wave 1: M1, then M2 and M3 together (M2 drops the mini player slot, M3 drops MiniPlayer), then the rest.

## Rules for every M workpackage

- Read `AGENTS.md`, this file, your `plan/wp/M*.md`, `plan/web-ui.md`. For an item ID, read its full entry in `plan/mobile/*.md`. Your WP file overrides the audit where they differ.
- Implement exactly the tasks in your WP file. When a task cannot work as written, or needs a file you do not own, stop and report it in your final message instead of improvising.
- Use the tokens and `shell/media.ts`. Remove `pointer-coarse:` classes in the files you touch.
- Add Playwright tests for your acceptance items at the phone viewport (`{ width: 412, height: 915 }`, `hasTouch: true, isMobile: true`) and, where the WP says so, the Fold inner viewport (`{ width: 840, height: 880 }`, `hasTouch: true`). Existing desktop tests must still pass; update them only where a decision above changes the behaviour they test.
- Playwright runs with the ports from your `wp.toml` check line, so parallel agents do not collide.
- Until M0 is merged, run `python3 scripts/wp-check <ID> origin/wp/M0-mobile-setup`. After that, rebase onto `origin/main` and run `python3 scripts/wp-check <ID>`.
- Commit each finished task (`feat(web): …`, `fix(web): …`, `perf(web): …`), no co-author or "Generated with" lines. Push `wp/<ID>-<slug>` and open a pull request to `main` with the `wp-check` output.
