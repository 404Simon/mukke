The planned phone shell does exist — mobile drawer, bottom tab bar, mini player and right-panel-as-sheet are all implemented in `layout.tsx` — but every transition between those modes is width-only, with no pointer, height, posture or hinge awareness.
Biggest sluggishness culprits in the shell: invisible `display:none` copies of the desktop sidebar and the full PlayerBar (whose SeekBar runs a perpetual `requestAnimationFrame` loop) stay mounted on phones, all feature extensions are eager-loaded at startup, and first paint waits for the session request.
Foldables get nothing special: zero `viewport-segment`/`horizontal-viewport-segments` code, so content, the search box and the player seek bar can sit under the hinge, and folding across the 64rem breakpoint remounts the right panel from scratch.
Touch foundations are incomplete: many shell controls are 28–36px (plan promises 44px), inputs are 14px (iOS zooms), there is no safe-area/`viewport-fit`, no `dvh`/`interactive-widget`, and no overscroll/tap-highlight/touch-action hygiene anywhere in `src`.
There is no PWA at all — no manifest, icons, `theme-color`, standalone tags or service worker (`public/` contains only `theme.js`) — so no installability, a white browser chrome in dark mode, and no offline cache for repeat phone visits.

## SHELL-01 No safe-area handling; viewport does not opt into cover
- **ID**: SHELL-01
- **Title**: No `viewport-fit=cover` or `env(safe-area-inset-*)` anywhere — chrome hides under notch, home indicator and gesture bar
- **Severity**: high
- **Where**: `apps/web/index.html:5`, `apps/web/src/shell/layout.tsx:398-401,507-511,688-695`, `apps/web/src/ui/sheet.tsx:11`, `apps/web/src/ui/toast.tsx:40` (grep: no `safe-area`/`viewport-fit` match anywhere under `apps/web/src`)
- **Problem**: Viewport is just `width=device-width, initial-scale=1.0`. The bottom tab bar ends with `py-1.5` (`layout.tsx:510`), the mini player is `min-h-14` flush to the bottom edge, the topbar header is flush left/right — on notched/gesture-nav phones the tab labels sit under the home indicator/gesture pill, landscape content sits under the camera cutout, and side sheets (`inset-y-0`, `sheet.tsx:11`) start under rounded corners/notch. Without `viewport-fit=cover`, `env(safe-area-inset-*)` would be 0 anyway, so both halves are missing.
- **Fix**: In `index.html:5` add `viewport-fit=cover`. Then pad: topbar `pt-[env(safe-area-inset-top)] pl-[max(0.75rem,env(safe-area-inset-left))] pr-[max(0.75rem,env(safe-area-inset-right))]` (extend `h-[var(--topbar-height)]` with `box-border` height calc or use `min-h` + padding), bottom tab bar `pb-[max(0.375rem,env(safe-area-inset-bottom))]`, sheets `pl/pr` with left/right insets, toast viewport bottom/right with `max(1rem,env(...))`.
- **Effort**: S
- **Desktop benefit**: no — invisible on desktop, fixes notched laptops only trivially

## SHELL-02 Foldable viewport segments completely unsupported — content can cross the hinge
- **ID**: SHELL-02
- **Title**: No `@media (horizontal-viewport-segments: 2)` / `env(viewport-segment-*)` — missing feature
- **Severity**: high
- **Where**: `apps/web/src/index.css:77-132` (whole base layer, no segment rules), `apps/web/src/shell/layout.tsx:398-401` (full-width topbar), `layout.tsx:673-695` (full-width player bar / mini player), `apps/web/src/index.css:82-86` (`height: 100%` chain, no segment offsets); grep finds no `viewport-segment` under `apps/web/src`
- **Problem**: On a Pixel 10 Pro Fold unfolded, the vertical hinge is at the horizontal centre of the near-square inner screen: the topbar's centred search trigger (`layout.tsx:446`, `flex-1 max-w-md`), the player seek bar (`PlayerBar` centred column) and any centred dialog text are drawn across the crease. In half-folded book/tabletop posture with a horizontal hinge, the fixed topbar/bottom chrome straddles the hinge, and the ideal split (cover/lyrics on the top segment, transport on the bottom) never happens. Segment-aware layout is simply absent.
- **Fix**: Progressive enhancement in `index.css`: `@media (horizontal-viewport-segments: 2) { :root { --hinge-x: env(viewport-segment-width 0 0); } }` and give the shell root a centre gutter (`padding-left/right: max(env(safe-area-inset-*), calc(env(viewport-segment-width 0 0)/2))` on the player bar/topbar) so nothing legible crosses the crease; for `vertical-viewport-segments: 2` stack the player controls into the lower segment on the now-playing route. Gate everything behind the media queries — non-foldables are unaffected.
- **Effort**: M
- **Desktop benefit**: no

## SHELL-03 Hidden desktop chrome stays mounted on phones — perpetual rAF loop in the invisible PlayerBar
- **ID**: SHELL-03
- **Title**: `display:none` copies of sidebar, PlayerBar, mini player and tab bar are all mounted at once
- **Severity**: high
- **Where**: `apps/web/src/shell/layout.tsx:266-302,673-695,501-536`, `apps/web/src/features/player/SeekBar.tsx:101-112`
- **Problem**: Mobile hiding is pure CSS: the resizable sidebar renders `<SidebarContent/>` inside `hidden ... md:flex` (`layout.tsx:272-274,279-283`), the desktop player footer renders every `playerBar` slot inside `hidden ... md:flex` (`layout.tsx:673-687`), and the mini-player slot + bottom tab bar render inside `md:hidden` wrappers (`layout.tsx:688-695,510`). On a phone the invisible PlayerBar's SeekBar still runs `frame = requestAnimationFrame(tick)` forever (`SeekBar.tsx:110-112`), measuring and writing transforms to `display:none` nodes every frame; the hidden sidebar mounts a second copy of the playlist list (each item subscribing via `SidebarPlaylists.tsx:29,152-154`) whenever the drawer opens. This is a direct, always-on CPU/battery cost on exactly the devices reported as sluggish.
- **Fix**: Render conditionally with the existing `useMediaQuery` helper (`layout.tsx:53-66`, already used for the right panel at `:349`): only mount `ResizableSidebar` content at `(width >= 48rem)`, only mount player-bar slots there and mini-player/tab-bar slots below it. CSS classes stay as the layout fallback during the switch.
- **Effort**: S
- **Desktop benefit**: yes — desktop stops mounting the mini player/tab bar too

## SHELL-04 Android back / browser back does not close drawer, sheets or palette
- **ID**: SHELL-04
- **Title**: Sheets are pure Zustand booleans with no history integration
- **Severity**: high
- **Where**: `apps/web/src/shell/ui-state.ts:50-56`, `apps/web/src/shell/layout.tsx:351-385`, `apps/web/src/shell/command-palette.tsx:237`, `apps/web/src/shell/shortcut-help.tsx:31` (grep: no `popstate`/`pushState` anywhere under `apps/web/src`)
- **Problem**: `mobileDrawerOpen`, `rightPanelOpen`, `paletteOpen`, `helpOpen` are plain booleans. Pressing Android's back gesture (or the topbar Back button, `layout.tsx:421-430`) with the drawer/sheet/palette open navigates the route history instead of closing the sheet — the user lands on the previous page, or exits the app, with the sheet state still set. This breaks the single most-learned mobile dismissal gesture for every overlay in the shell.
- **Fix**: In `ui-state.ts`, when the topmost overlay opens, `history.pushState({mukkeOverlay: id}, "")`; on `popstate`, close the topmost overlay instead of navigating. Programmatic closes must consume the sentinel via `history.back()` with a guard flag so the popstate handler does not double-close. Apply to palette → drawer → right-panel sheet → help in that priority order.
- **Effort**: M
- **Desktop benefit**: yes — browser-back closing dialogs matches desktop expectations too

## SHELL-05 Viewport units and keyboard handling: `100%`/`100vh`, no `interactive-widget`, 14px inputs
- **ID**: SHELL-05
- **Title**: Mobile browser chrome and on-screen keyboard break heights; iOS auto-zooms on every shell input
- **Severity**: high
- **Where**: `apps/web/index.html:5`, `apps/web/src/index.css:82-86,92-95`, `apps/web/src/ui/dialog.tsx:24`, `apps/web/src/routes/__root.tsx:53,71`, `apps/web/src/shell/auth-pages.tsx:25`, `apps/web/src/ui/input.tsx:15`, `apps/web/src/ui/command.tsx:34`, `apps/web/src/shell/command-palette.tsx:251` (grep: no `dvh`/`svh`/`interactive-widget` anywhere under `apps/web`)
- **Problem**: The app frames itself with `html,body,#root { height: 100% }` (`index.css:82-86`) and dialogs/auth pages use `85vh`/`min-h-screen` — i.e. `100vh`, which includes the area under mobile URL bars, so the bottom player/tab bar jumps and clips as chrome shows/hides, and centred dialogs overflow. The viewport meta lacks `interactive-widget=resizes-content`, so on Android the keyboard overlays the fixed palette instead of shrinking it. Separately, `Input` and `CommandInput` are `text-sm` (14px) at `input.tsx:15` / `command.tsx:34`: iOS Safari auto-zooms on focus for any input under 16px, and the palette `autoFocus` (`command-palette.tsx:251`) triggers that zoom plus keyboard on every phone search tap.
- **Fix**: Viewport meta: add `interactive-widget=resizes-content`. CSS: `#root { height: 100dvh }`, dialog `max-h-[85dvh]`, loading/auth containers `min-h-dvh`. Inputs: `pointer-coarse:text-base` (16px) on `Input`/`CommandInput` so coarse pointers never trigger the iOS zoom.
- **Effort**: S
- **Desktop benefit**: no

## SHELL-06 Shell touch targets of 28–36px despite the plan's 44px rule
- **ID**: SHELL-06
- **Title**: Non-`Button` shell controls bypass the coarse-pointer hit-area treatment
- **Severity**: high
- **Where**: `apps/web/src/shell/layout.tsx:192,324,333,446`, `apps/web/src/shell/command-palette.tsx:41-42,293`, `apps/web/src/shell/shortcut-help.tsx:40`, `apps/web/src/shell/layout.tsx:289`, `apps/web/src/ui/button.tsx:7,19-22` (the compliant reference)
- **Problem**: `plan/web-ui.md:7` promises 44px hit areas on coarse pointers. `Button` does this via `pointer-coarse:after:min-h-11` (`button.tsx:7`), but most shell chrome is hand-rolled: sidebar nav links end at `pointer-coarse:h-9` = 36px with no `::after` (`layout.tsx:192`), the search trigger is 36px (`:446`), right-panel tabs are 36px (`:324`) and their close button is an unadorned `size-7` = 28px (`:333`), the shortcut-help close is `size-8` = 32px (`shortcut-help.tsx:40`), palette rows are a fixed 32px virtualizer row (`command-palette.tsx:42,293` — note the shared `CommandItem` in `ui/command.tsx:108` does get `pointer-coarse:h-9`, the palette's own rows don't), and the sidebar resize handle is `w-1` (`layout.tsx:289`). On phones these are the primary tap surfaces and the primary source of mis-taps.
- **Fix**: Give every shell `<a>`/`<button>` the same treatment: `pointer-coarse:min-h-11` plus the `:after` expansion where height is constrained; close buttons `size-7` → `pointer-coarse:size-11`. For the palette, make `ITEM_HEIGHT` pointer-aware (44 on coarse) and the row class `h-8 pointer-coarse:h-11` to match the virtualizer estimate.
- **Effort**: M
- **Desktop benefit**: no

## SHELL-07 No PWA: no manifest, icons, theme-color, standalone or service worker
- **ID**: SHELL-07
- **Title**: Installability and offline support entirely missing
- **Severity**: high
- **Where**: `apps/web/index.html:1-14`, `apps/web/public/` (contains only `theme.js`); grep finds no `manifest`, `theme-color`, `serviceWorker`, `apple-mobile-web-app` anywhere under `apps/web`
- **Problem**: `index.html` has only the pre-paint `theme.js` script — no `<link rel="manifest">`, no icon (not even a favicon), no `theme-color` despite the app having a full light/dark theme system (`public/theme.js:1-7`, `index.css:56,74`), no `apple-mobile-web-app-capable`/`mobile-web-app-capable`, and no service worker is registered (`main.tsx:1-38` registers nothing). Result on phones: not installable, no splash screen, browser chrome stays default-white in dark mode, the URL bar permanently eats viewport height, and every revisit re-downloads and re-parses the JS with no cache.
- **Fix**: Add `public/manifest.webmanifest` (`display: "standalone"`, theme/background colors mirroring `--background`, 192/512 + maskable icons), link it plus `theme-color` metas with `media="(prefers-color-scheme: light|dark)"` in `index.html`, add the apple-mobile tags and an `apple-touch-icon`. Register a service worker (e.g. `vite-plugin-pwa` or a small hand-written cache-first-for-hashed-assets worker) from `main.tsx`.
- **Effort**: M
- **Desktop benefit**: yes — installable desktop PWA, themed window chrome

## SHELL-08 `backdrop-filter` blur on full-height sheets and dialogs, no coarse-pointer fallback
- **ID**: SHELL-08
- **Title**: 12px blur + saturate over large surfaces on mobile GPUs
- **Severity**: medium
- **Where**: `apps/web/src/index.css:53-54,117-120`, `apps/web/src/ui/sheet.tsx:11`, `apps/web/src/ui/dialog.tsx:24`
- **Problem**: The `glass` utility applies `backdrop-filter: blur(12px) saturate(1.4)` unconditionally (`index.css:119`). It is used on `SheetContent` which is `fixed inset-y-0 h-full w-full max-w-sm` (`sheet.tsx:11`) — a full-height layer — and on every dialog (`dialog.tsx:24`). On phone/foldable GPUs, especially the high-resolution unfolded inner screen, compositing a blurred full-height backdrop while the sheet animates or content behind it scrolls is a classic jank source, and there is no `@media (pointer: coarse)` or `prefers-reduced-transparency` reduction.
- **Fix**: In `index.css`, reduce the cost on coarse pointers: `@media (pointer: coarse) { :root { --glass-blur: 0px; } }` (the translucent 72% background in `@utility glass` still reads as glass) or scope blur removal to `sheet.tsx` only. Add `@media (prefers-reduced-transparency: reduce)` disabling `backdrop-filter` entirely.
- **Effort**: S
- **Desktop benefit**: no — desktop keeps the blur

## SHELL-09 Width-only breakpoints: no intermediate rail for 768–1023px, desktop chrome on coarse foldable inner screens
- **ID**: SHELL-09
- **Title**: `md` (768px) flips phone→desktop in one step; landscape height ignored
- **Severity**: medium
- **Where**: `apps/web/src/shell/layout.tsx:271-275,405,414,507-511,673-690`, `apps/web/src/shell/layout.tsx:48-51` (sidebar 180–420px, default 256)
- **Problem**: Below 768px the shell is phone chrome (drawer, mini player, tab bar); at ≥768px it is full desktop chrome (256px sidebar by default, 72px player bar, mouse-oriented topbar buttons) regardless of pointer type or height. A foldable's unfolded inner screen (near-square, ~800 CSS px wide, coarse pointer) lands in this band: the 256px sidebar takes a third of the width, the 4px resize handle (SHELL-20) is the only way to shrink it, and there is no icon-rail collapse. A short landscape phone under 768px wide keeps topbar 52px + mini 56px + tab bar ≈48px ≈ 156px of fixed chrome on a ~360–430px tall screen, leaving barely half for content — no height-based media query exists anywhere in the shell.
- **Fix**: Add an intermediate state: between 48rem and 64rem render the sidebar collapsed to an icon rail (or auto-collapse when `(pointer: coarse)`), and add a `@media (max-height: 30rem)` rule that hides the bottom tab bar in landscape (the drawer remains). Keep the thresholds in the existing Tailwind `md:`/`lg:` classes plus one `useMediaQuery` for the rail.
- **Effort**: M
- **Desktop benefit**: yes — small laptop windows get the rail too

## SHELL-10 Right panel remounts when folding/rotating across the 64rem breakpoint
- **ID**: SHELL-10
- **Title**: `<64rem` sheet vs `≥64rem` docked aside swaps component trees via JS media query
- **Severity**: medium
- **Where**: `apps/web/src/shell/layout.tsx:345-371`
- **Problem**: `RightPanel` chooses between a `Sheet` (`:351-360`) and a docked `<aside className="... lg:flex">` (`:362-370`) via `useMediaQuery("(width < 64rem)")` (`:349`). Folding/unfolding or rotating across 1024px (exactly what a Pixel Fold does between outer and inner screens) unmounts one subtree and mounts the other: `RightPanelBody` and the active panel (queue/lyrics/eternal) lose scroll position, internal state and focus, and the eternal canvas re-initialises. The duplicated narrow/desktop logic also means the two modes can drift apart.
- **Fix**: Render `RightPanelBody` once and switch only its wrapper presentation with CSS (fixed sheet styling below `lg:`, static aside at `lg:`), or at minimum key-preserve the body across the swap by hoisting it outside the conditional. Simplest: always render the body, toggle `Sheet` portal usage purely by class.
- **Effort**: M
- **Desktop benefit**: yes — resizing a desktop window across 1024px stops resetting the queue panel

## SHELL-11 Topbar is overcrowded at phone widths; Forward button wastes scarce space
- **ID**: SHELL-11
- **Title**: Menu + Back + Forward + search + panel + theme + account compete for ~360px
- **Severity**: medium
- **Where**: `apps/web/src/shell/layout.tsx:398-473` (buttons at `:402-410,:421-430,:431-439,:459-469`, search trigger `:440-454`)
- **Problem**: At 360px the topbar renders five 36px icon buttons (menu, back, forward, right-panel, theme) plus the account button before the search trigger gets anything — the trigger collapses to roughly 120px showing a truncated “Search libra…”, with its `Ctrl K` hints already hidden below `sm` (`:450`). Forward (`:431-439`) is never disabled and does nothing on touch (no forward gesture exists); Back duplicates Android's system back. All primary actions sit in the top corners, the hardest reach zone for one-handed phone use, while the thumb-friendly bottom tab bar carries only nav destinations.
- **Fix**: Hide Forward (and optionally Back) on coarse pointers: `pointer-coarse:hidden` on `:431-439` (keep Back visible only ≥sm or rely on gesture + tab bar). Shorten the search label on small screens (`Search` instead of the full sentence, full text at `sm:`), and move theme/account into the drawer on phones.
- **Effort**: S
- **Desktop benefit**: yes — calmer topbar, search gets room at small window widths

## SHELL-12 Command palette fixed 340px list and keyboard-hint footer break in landscape / with keyboard open
- **ID**: SHELL-12
- **Title**: `h-[340px]` list + `↑↓/Enter/Esc` hints + autofocus keyboard on a ~390px tall landscape phone
- **Severity**: medium
- **Where**: `apps/web/src/shell/command-palette.tsx:258,316-330,251`, `apps/web/src/ui/dialog.tsx:20,24`
- **Problem**: The palette list is a hard-coded `h-[340px]` (`:258`) inside a dialog capped at `max-h-[85vh]` (`dialog.tsx:24`): on a landscape phone (≈390px tall) input 40px + list 340px + hint footer ≈33px exceeds the cap, so the whole dialog scrolls instead of the list. With `autoFocus` opening the keyboard, the visible area shrinks by half again and the list/footer disappear under the keyboard. The footer (`:316-330`) spends vertical space on `Kbd` hints meaningless on touch.
- **Fix**: List height `min(340px, 50dvh)` (or `max-h` with flex), hide the hint footer on coarse pointers (`pointer-coarse:hidden`), and on coarse pointers align the dialog to the top (`items-start pt-...` in `dialog.tsx:20` via a coarse variant) so results stay above the keyboard.
- **Effort**: S
- **Desktop benefit**: no

## SHELL-13 Drawer has no swipe-to-close, no visible close button, and no slide transition
- **ID**: SHELL-13
- **Title**: `Sheet` is a static Base UI dialog — instant pop, backdrop-tap dismissal only
- **Severity**: medium
- **Where**: `apps/web/src/ui/sheet.tsx:10-21`, `apps/web/src/shell/layout.tsx:373-385,166-178` (drawer has no close control; `SidebarContent` header is logo + name only)
- **Problem**: `sheetVariants` (`sheet.tsx:11`) defines no `transition-*` and no `data-[starting-style]`/`data-[ending-style]` transform classes, and `index.css` has no sheet animation rules — so the drawer/right sheet pop in instantly instead of sliding, with no swipe gesture to dismiss them (contrast the mini player, which does implement swipe prev/next in `MiniPlayer.tsx:29-42`). The mobile drawer also offers no visible close affordance at all: closing requires tapping the backdrop sliver on the far side or picking a nav item. The right panel's close is a 28px `X` (`layout.tsx:329-336`).
- **Fix**: Add slide transitions to `sheetVariants` (`transition-transform duration-200 data-[starting-style]:-translate-x-full` etc. mirrored per side), a visible close button in `SidebarContent` when used in the drawer (prop-gated), and a minimal pointer-drag-to-dismiss on the sheet edge (track `pointermove` deltaX, close past 80px) — or adopt a drawer primitive if the drag code grows.
- **Effort**: M
- **Desktop benefit**: yes — animated, dismissible sheets everywhere

## SHELL-14 Eager extension glob pulls every feature (including the full PlayerBar) into first load
- **ID**: SHELL-14
- **Title**: `import.meta.glob(..., { eager: true })` + top-level `loadExtensions()` defeat route lazy-loading
- **Severity**: medium
- **Where**: `apps/web/src/shell/extension.ts:24-26`, `apps/web/src/shell/layout.tsx:44`, `apps/web/src/features/player/extension.ts:16-22`, `apps/web/vite.config.ts:7,28-30`
- **Problem**: `layout.tsx` calls `loadExtensions()` at module scope (`:44`), which eagerly imports every `features/*/extension.ts`. The player extension statically imports `PlayerBar`, `MiniPlayer` and the whole `../../audio` module (`player/extension.ts:16-22`), so the desktop player bar (with its rAF SeekBar) parses on first load even on a phone that will never show it — despite every route being `lazy()` and a 250KB gzip initial-JS budget existing (`vite.config.ts:7`). Parse/compile time on a low-end phone CPU is a large part of the perceived sluggishness, and lazy routes cannot help what eager extensions already pulled in.
- **Fix**: Switch the glob to lazy (`eager: false`) and register extensions after first paint (`requestIdleCallback` / dynamic import in `loadExtensions`), keeping only nav/commands registration synchronous. At minimum, lazy-import `PlayerBar`/`MiniPlayer` inside the player extension the way `panels.tsx` already lazy-loads queue/lyrics/eternal.
- **Effort**: M
- **Desktop benefit**: yes — faster time-to-interactive everywhere

## SHELL-15 Blank first paint, spinner-only route fallbacks, no intent preloading
- **ID**: SHELL-15
- **Title**: Nothing renders until `bootSession()` resolves; route chunks load on click with a bare spinner
- **Severity**: medium
- **Where**: `apps/web/src/main.tsx:10,23-31`, `apps/web/index.html:10-12`, `apps/web/src/routes/_app/index.tsx:13-18`, `apps/web/src/shell/preload.ts:39-40`, `apps/web/src/shell/layout.tsx:194-200,524-527`
- **Problem**: `start()` awaits both `preloadRoute` and `bootSession()` before `createRoot(...).render` (`main.tsx:25-31`), and `#root` in `index.html` is empty — so phones stare at a blank (white, even in dark mode) page for the whole session round-trip. After that, every lazy route shows only a centred 16px `Spinner` (`routes/_app/index.tsx:14-18`, same pattern in all route files) replacing all content, and nothing preloads on intent: the router is created bare (`main.tsx:10`, no `defaultPreload`), `preloadRoute` only handles `/` and `/tracks` (`preload.ts:40`), and nav/tab links just `router.history.push` on click. On slow mobile networks each navigation is a visible blank-spinner pause.
- **Fix**: Render the shell immediately (gate only the outlet on session state, which `__root.tsx:50-58` already does with its spinner), add a themed static splash inside `#root` in `index.html`, set `defaultPreload: "intent"` on the router (or call `router.preloadRoute` on `onPointerEnter`/`onPointerDown` in the sidebar/tab links), and replace route spinners with skeleton blocks matching the page frame.
- **Effort**: M
- **Desktop benefit**: yes — instant first paint and preloaded routes on desktop too

## SHELL-16 Command palette chunk loads on first tap with `fallback={null}`
- **ID**: SHELL-16
- **Title**: Search tap appears dead on slow connections
- **Severity**: medium
- **Where**: `apps/web/src/shell/layout.tsx:46,440-454,701-705`
- **Problem**: `CommandPalette` is `lazy()` (`:46`) and mounted under `<Suspense fallback={null}>` (`:701-704`); the search trigger only calls `openPalette()` on click (`:445`). On a phone's first search tap, nothing visible happens until the chunk arrives and parses — the dialog, input and list all wait (and with SHELL-05, the keyboard autofocus starts late too). There is no preload on hover/focus/pointer-down of the trigger.
- **Fix**: Kick off the import when the trigger is first hovered/focused/pointer-pressed (`onPointerDown={() => void import("./command-palette")}` on the search button), or render the dialog+input shell instantly with the list as the only lazy part.
- **Effort**: S
- **Desktop benefit**: yes — palette opens instantly on desktop as well

## SHELL-17 No overscroll, tap-highlight, touch-action or user-select hygiene in base CSS
- **ID**: SHELL-17
- **Title**: Scroll chaining, grey tap flashes, double-tap zoom and text selection on chrome
- **Severity**: medium
- **Where**: `apps/web/src/index.css:77-115`, `apps/web/src/shell/layout.tsx:170-214,398-401,507-511,669-670`, `apps/web/src/shell/command-palette.tsx:258`; grep finds no `overscroll`/`tap-highlight`/`touch-manipulation` under `apps/web/src` (the `select-none` pattern exists only on `MiniPlayer.tsx:52` and menu items)
- **Problem**: Base CSS sets none of: `overscroll-behavior` (main, sidebar slot list `:209` and palette list `:258` are nested `overflow-auto` scrollers inside a `body { overflow: hidden }` app — flinging any of them chains/bounces to the outer shell and can trigger pull-to-refresh style gestures), `-webkit-tap-highlight-color` (every shell `<a>`/`<button>` flashes the default grey/blue box on tap), `touch-action: manipulation` (buttons/links keep `auto`, so rapid double-taps such as play/pause or tab switching can be eaten by double-tap zoom handling on some browsers), or `user-select: none` on chrome (long-pressing the topbar, nav labels or tab bar selects text / raises the iOS callout).
- **Fix**: In the `@layer base` block (`index.css:77-115`): `html { overscroll-behavior: none }`, scrollers `overscroll-behavior: contain`, `* { -webkit-tap-highlight-color: transparent }`, `button, a { touch-action: manipulation }`, and `select-none` on header/nav/bottom-tab-bar/drawer chrome. Keep `touch-none` only where dragging needs it (sliders, drag handles, mini-player swipe).
- **Effort**: S
- **Desktop benefit**: no

## SHELL-18 Bottom tab bar silently drops nav items beyond five; no "More" destination
- **ID**: SHELL-18
- **Title**: `navItems.slice(0, 5)` with six registered items today
- **Severity**: medium
- **Where**: `apps/web/src/shell/layout.tsx:156-164,501-536`, `apps/web/src/features/library/extension.ts:76-81`, `apps/web/src/features/ingest/nav.tsx:26-32`
- **Problem**: `BottomTabBar` renders `navItems.slice(0, 5)` (`layout.tsx:505`) with no overflow affordance. The registered set is already six items — Home (`layout.tsx:159`), Downloads (order −900, `ingest/nav.tsx:31`), Albums, Artists, Tracks, Search (`library/extension.ts:77-80`) — so Search is silently absent from the thumb zone and reachable only via the top-left drawer; any future extension nav item shifts the cut arbitrarily based on `order`. Items are also `min-w-16` (`layout.tsx:523`): five tabs need 320px + padding, overflowing a 320px-wide foldable outer screen instead of shrinking.
- **Fix**: When items exceed four, reserve the fifth slot as “More” opening the mobile drawer; switch items to `min-w-0 flex-1` so they shrink, and truncate labels (already done at `:530`).
- **Effort**: S
- **Desktop benefit**: no

## SHELL-19 Toasts overlay the mini player and bottom tab bar on phones
- **ID**: SHELL-19
- **Title**: `fixed right-4 bottom-4` viewport sits on top of mobile chrome
- **Severity**: low
- **Where**: `apps/web/src/ui/toast.tsx:38-41`, `apps/web/src/shell/layout.tsx:688-698`
- **Problem**: The toast viewport is `fixed right-4 bottom-4 z-[100] max-w-sm` (`toast.tsx:40`). On phones that corner is exactly where the mini player (56px) and bottom tab bar stack (`layout.tsx:688-698`), so toasts cover playback controls and tab targets, and their action/close buttons (28–32px, `toast.tsx:54-60`) land in the hardest-to-tap area under the gesture bar.
- **Fix**: Offset the viewport above the mobile chrome, e.g. `bottom-[calc(7.5rem+env(safe-area-inset-bottom))]` below `md:` and `bottom-4` above it, or anchor toasts under the topbar on coarse pointers.
- **Effort**: S
- **Desktop benefit**: no

## SHELL-20 Sidebar resize handle is a 4px mouse-only target, shown on coarse devices
- **ID**: SHELL-20
- **Title**: `w-1 cursor-col-resize` divider reachable only by precise mouse
- **Severity**: low
- **Where**: `apps/web/src/shell/layout.tsx:284-300`
- **Problem**: The drag handle is `absolute inset-y-0 right-0 w-1` (4px) with only a `hover:bg-ring/40` affordance (`layout.tsx:289`) and no `touch-none`. On foldable inner screens and tablets (≥768px, coarse pointer — see SHELL-09) the desktop sidebar is shown but its resize affordance cannot be grabbed by touch, and a touch-drag starting there scrolls/selects instead of resizing.
- **Fix**: Hide the handle on coarse pointers (`pointer-coarse:hidden` — touch users collapse via the topbar toggle) or widen it to `w-2.5` with a `pointer-coarse:after:min-w-11` expansion and `touch-none`.
- **Effort**: S
- **Desktop benefit**: no

## SHELL-21 Pressed-button scale has no transition — snap instead of the planned animation
- **ID**: SHELL-21
- **Title**: `button:enabled:active { scale: 0.97 }` with no `transition` anywhere on buttons
- **Severity**: low
- **Where**: `apps/web/src/index.css:103-105`, `apps/web/src/ui/button.tsx:6-7`
- **Problem**: `plan/web-ui.md:12` specifies scale feedback via `transition-[box-shadow,scale]`, but the implementation is a bare global `button:enabled:active { scale: 0.97 }` (`index.css:103-105`) and `buttonVariants` contains no transition class (`button.tsx:7`) — so every press snaps instantly (and custom shell `<a>`/`<button>` elements get no press feedback at all since the rule only covers `<button>`). On touch, where `:active` is the primary tap confirmation, the snap reads as jank next to the animated view transitions and sheet pops.
- **Fix**: Add `transition-[box-shadow,scale] duration-100 motion-safe:active:scale-[0.97]` (or a base-layer `button { transition: scale .1s }`) to `buttonVariants` and move the global rule into that; the existing reduced-motion block (`index.css:126-132`) already neutralises durations.
- **Effort**: S
- **Desktop benefit**: yes — press feedback matches the plan on desktop too

## SHELL-22 View Transition to now-playing ignores `prefers-reduced-motion` and forces sync render
- **ID**: SHELL-22
- **Title**: `startViewTransition(() => flushSync(update))` on every cover tap
- **Severity**: low
- **Where**: `apps/web/src/features/player/navigation.ts:3-11`, `apps/web/src/features/player/MiniPlayer.tsx:44-47`, `apps/web/src/index.css:126-132`
- **Problem**: Opening the full player runs `flushSync` inside `startViewTransition` (`navigation.ts:5-7`), forcing a synchronous render/layout of the large now-playing page on the tap path — the most expensive possible moment on a phone. The reduced-motion block (`index.css:126-132`) only zeroes CSS `animation/transition` durations; it does not cover `::view-transition-old/new` cross-fades, so reduced-motion users still get the cover-flight animation, and there is no coarse-pointer opt-out where the snapshot compositing of a full-screen cover is costly.
- **Fix**: Skip the transition when `matchMedia("(prefers-reduced-motion: reduce)")` matches; optionally skip under a coarse pointer at phone widths, falling back to the plain `update()`.
- **Effort**: S
- **Desktop benefit**: yes — respects reduced-motion on desktop too

## SHELL-23 `ScrollArea` custom scrollbar is a thin mouse-only strip (currently dev-UI only)
- **ID**: SHELL-23
- **Title**: 8px `touch-none` thumb with low-contrast border color
- **Severity**: low
- **Where**: `apps/web/src/ui/scroll-area.tsx:17-31`; only usage is `apps/web/src/shell/dev-ui.tsx:160-166` (grep: no app feature imports it)
- **Problem**: The scrollbar is `w-2` (8px) with `touch-none` and a `bg-border` thumb (`scroll-area.tsx:25-29`) — ungrabbable by touch and near-invisible (border gray on card background). It is currently unused outside the dev UI page, but `ui/index.ts:60` exports it as the standard primitive, so the first feature to adopt it on a phone list inherits a broken touch scrollbar instead of the native overlay one. The shell itself uses raw `overflow-auto` divs instead (`layout.tsx:209,670`), an inconsistency waiting to bite.
- **Fix**: On coarse pointers hide the custom scrollbar entirely (`@media (pointer: coarse) { [data-slot="scroll-area-scrollbar"] { display: none } }`, keep native overlay scrolling) or widen the hit area to 44px while painting an 8px thumb. Decide before the component gets adopted.
- **Effort**: S
- **Desktop benefit**: no

## SHELL-24 Shortcut help is a keyboard-only surface presented unchanged on touch devices
- **ID**: SHELL-24
- **Title**: `?`-driven sheet lists shortcuts a phone user cannot press; close button is 32px
- **Severity**: low
- **Where**: `apps/web/src/shell/shortcut-help.tsx:24-44,54-65`, `apps/web/src/shell/layout.tsx:583-591`
- **Problem**: `ShortcutHelp` renders every registered keybinding with `Kbd` chips (`shortcut-help.tsx:54-65`) and nothing else — no touch gestures (mini-player swipe, pull gestures, long-press) are listed. On a phone it is reachable via the palette command “Show keyboard shortcuts” (`layout.tsx:583-591`), and its close button is `size-8` = 32px with no coarse expansion (`shortcut-help.tsx:40`), inside a right-side sheet that — per SHELL-04/13 — neither closes on back nor swipes away.
- **Fix**: Hide the `shell.shortcuts` command on coarse pointers, enlarge the close button (`pointer-coarse:size-11`), and if the sheet stays reachable on touch, add a short “Touch” section (swipe mini player for next/previous, tap cover for full player).
- **Effort**: S
- **Desktop benefit**: no
