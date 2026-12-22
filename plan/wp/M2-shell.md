# M2: Shell, navigation and PWA

## Owns

`apps/web/index.html`, `apps/web/public/**`, `apps/web/src/main.tsx`, `apps/web/src/routes/**`, `apps/web/src/shell/**` except `auth-pages.tsx` and `dev-ui.tsx` (M7), `apps/web/e2e/shell*`.

## Depends on

M0. Runs next to M3, which makes `PlayerBar` adapt to its width and stops registering `MiniPlayer`.

## Tasks

1. **Mount by layout mode** (SHELL-03, PLAYER-03). In `layout.tsx` use `useLayoutMode()` from `shell/media.ts` and delete the local `useMediaQuery`. Render only what the mode shows; remove the `hidden md:flex` / `md:hidden` pairs:
   - `full`: `ResizableSidebar` (as today).
   - `rail`: new `NavRail`: 64 px wide, `bg-sidebar border-r`, a menu button at the top that opens the drawer, then one button per nav item (icon `size-(--icon)`, label `text-[11px]` below, height `calc(var(--control-h)+16px)`). No sidebar slots (playlists live in the drawer).
   - `phone`: `BottomTabBar` with the first four nav items plus "More" (`Ellipsis` icon) which opens the drawer. Items `min-w-0 flex-1`. Hidden in short landscape via a `useMediaQuery("(max-height: 30rem)")` check (SHELL-18, SHELL-09).
   - Extract one `NavLink` component (active state, `aria-current`, `router.history.push`, `onNavigate`) used by sidebar, rail, tab bar and drawer. `MobileDrawer` stays the `Sheet side="left"` with `SidebarContent` and is used by `rail` and `phone`.
2. **Footer** (contract with M3). Render the `playerBar` registry slots in one footer at every width, `@container` on the footer element, height `var(--player-height)` from `md` and `auto` (min 56 px) below. Remove the `miniPlayer` slot from `registry.ts` and `layout.tsx`. Hide the footer on `/now-playing` at every width.
3. **Immersive full player on phones.** In `phone` mode on `/now-playing`, also hide the topbar and the tab bar.
4. **Right panel** (decision 7, SHELL-10). Docked `<aside>` (`w-72`) in `rail` and `full`; not rendered in `phone`. Remove the `Sheet` branch and the `(width < 64rem)` query. The topbar right-panel button shows only in `rail` and `full`.
5. **Topbar** (SHELL-11, UI-18, decision 6). Remove the Forward button. Back shows only when `router.history.canGoBack()`. The sidebar toggle shows only in `full`; in `rail` the rail has the menu button; in `phone` a menu button shows only while the tab bar is hidden (short landscape). Search trigger label: "Search" below `sm`, full text from `sm`, height `h-(--control-h)`. Move the theme choice into `AccountMenu` as a radio group (Light, Dark, System) and delete `ThemeMenu`. Keep `topbarRight` slots (M3 puts the device picker there).
6. **Safe areas and viewport** (SHELL-01, UI-09, SHELL-05). `index.html` viewport: `width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content`. Topbar `pt-[env(safe-area-inset-top)]` and horizontal `max(0.75rem, env(safe-area-inset-left/right))` padding (height grows by the top inset). Tab bar `pb-[max(0.375rem,env(safe-area-inset-bottom))]`. The footer pads the bottom inset only when it is the last bar (phone with tab bar hidden, or `md+`). Rail and sidebar pad the left inset.
7. **Hand-rolled controls** (SHELL-06). Every `<a>`/`<button>` in `shell/` that is not a `Button` gets `min-h-(--control-h)` and, where visually smaller, the same centred `after:` hit area M1 puts on `Button` (`after:min-h-(--hit) after:min-w-(--hit)`). Right-panel tab buttons `h-(--control-h)`, close button `size-(--control-h)`. Hide the sidebar resize handle under `@media (pointer: coarse)` (SHELL-20).
8. **Command palette** (UI-06, SHELL-12, SHELL-16). Row height `cssPx("--row-h", 48) - 16` for items (32 px fine, 40 px coarse), headers stay 28; `estimateSize` and the row style use it. List `h-[min(340px,55dvh)]`. Key-hint footer only under `@media (hover: hover) and (pointer: fine)`. A close button (`X`) next to the input. Ignore `onPointerMove` unless `event.pointerType === "mouse"`. Start `import("./command-palette")` on `pointerdown` and `focus` of the search trigger.
9. **Shortcut help** (UI-22, SHELL-24). Add "Keyboard shortcuts" to `AccountMenu`, shown only under `(hover: hover) and (pointer: fine)` via `useMediaQuery`. Close button `size-(--control-h)`.
10. **Preloading** (PERF-13, SHELL-15). `createRouter({ routeTree, defaultPreload: "intent" })`. `NavLink` calls `router.preloadRoute({ to })` on `pointerdown` and `focus`. Route fallbacks: replace the bare `Spinner` in every `routes/_app/*` file with one shared `RouteSkeleton` component (header bar plus eight `Skeleton` rows) in `shell/`.
11. **Splash** (SHELL-15). `index.html` `#root` contains a static splash: full-screen `background` colour of the current theme (set by `theme.js`) and the app glyph centred; React replaces it on render.
12. **PWA** (SHELL-07, decision 3).
    - `public/manifest.webmanifest`: name and short_name "mukke", `display: "standalone"`, `start_url: "/"`, `background_color` and `theme_color` from the dark `--background`, icons: `icon.svg` (any) and `icon-maskable.svg` (maskable) plus `icon-192.png`, `icon-512.png`. Draw the SVGs yourself (the `Music2` glyph on the primary colour); render the PNGs with any installed rasteriser (`rsvg-convert`, `magick`, or a one-off Playwright screenshot) and commit them.
    - `index.html`: manifest link, `apple-touch-icon` (the 192 PNG), `<meta name="theme-color">` twice with `media="(prefers-color-scheme: light|dark)"`, `mobile-web-app-capable`, `apple-mobile-web-app-capable`, `apple-mobile-web-app-status-bar-style="black-translucent"`.
    - `public/sw.js`, hand-written, no dependency: navigation requests serve the cached `/` at once and revalidate it in the background (network only when nothing is cached); `/assets/*` cache-first (hashed files); `GET /api/v1/media/artwork/*` cache-first in a separate cache capped at 400 entries, trimmed every 50 puts; cache writes never delay the response; everything else, including audio and all other `/api/`, bypasses the worker. Version the cache names and delete old caches on `activate`.
    - `main.tsx`: register `/sw.js` after `load` in production builds only (`import.meta.env.PROD`).

## Acceptance

- Phone viewport: tab bar shows four items plus More; More opens the drawer with all nav items and playlists; Back closes the drawer (M1's primitive); no sidebar, rail or right-panel button is in the DOM; on `/now-playing` neither topbar, tab bar nor footer is in the DOM.
- Fold inner viewport (840 × 880): the rail and a docked right panel show, no tab bar.
- Desktop viewport: sidebar as before, no Forward button, theme switch works from the account menu.
- `grep -rn "pointer-coarse" apps/web/src/shell` finds nothing (except `auth-pages.tsx` and `dev-ui.tsx`, owned by M7).
- Production build: `manifest.webmanifest` and `sw.js` are served, and the worker is registered.
- Existing `e2e/shell` tests pass or are updated for decision 6.

## Verify

`python3 scripts/wp-check M2` passes.
