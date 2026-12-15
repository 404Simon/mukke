# Web UI

The web app takes its look and its techniques from T3 Code (github.com/pingdotgg/t3code, `apps/web`). Copy the approach, not the branding: no T3 names, logos or colors that identify T3.

## Visual language

- **Density.** The UI is compact, like a desktop app. Sizes come from tokens on `:root` in `index.css`: `--control-h` (32 px, 40 px on coarse pointers), `--row-h` (48 px, 56 px), `--hit` (minimum hit area, 32 px, 44 px) and `--icon` (16 px, 18 px). Only `index.css` switches them under `@media (pointer: coarse)`. Body and input text is 16 px below `sm`, 14 px above.
- **Color.** Neutral zinc grays and one accent color in oklch. All colors are semantic CSS variables (`--background`, `--foreground`, `--card`, `--muted`, `--muted-foreground`, `--accent`, `--primary`, `--border`, `--ring`, `--sidebar`), mapped into Tailwind v4 with `@theme inline`. Dark mode uses a `.dark` class on `<html>` and follows the system unless the user picks a mode. Album art is the main source of color, so the chrome stays gray.
- **Geometry.** Semantic tokens on `:root` keep controls consistent: `--radius: 0.5rem`, `--control-radius`, `--sidebar-content-inset`, `--topbar-height: 52px`, `--player-height`. Radius steps derive from `--radius` (`--radius-sm` is `--radius` minus 4 px).
- **Type.** System UI font first, then Inter Variable (`@fontsource-variable/inter`): `-apple-system, BlinkMacSystemFont, "Inter Variable", "Segoe UI", system-ui, sans-serif`. Times and counters use `tabular-nums`.
- **Surfaces.** Thin 1 px borders and small shadows. Floating surfaces (player bar, popovers, menus, command palette) use a glass effect: a translucent background with `backdrop-filter: blur(var(--glass-blur)) saturate(var(--glass-saturation))`, with `--glass-blur: 12px`.
- **Feedback.** Buttons scale to 0.97 while pressed, using `transition-[box-shadow,scale]` and `will-change` only on enabled buttons. Focus rings show only for `:focus-visible`. Disabled controls use `opacity-64`. Every animation respects `prefers-reduced-motion`.
- **Icons.** lucide-react, 16 px on desktop and 18 px on touch.

## Layout

```
┌───────────┬──────────────────────────────────────┬──────────────┐
│ sidebar   │ topbar: back/forward, search trigger │              │
│ nav       ├──────────────────────────────────────┤ right panel  │
│ playlists │ route content (virtualized)          │ queue/lyrics │
│           │                                      │              │
├───────────┴──────────────────────────────────────┴──────────────┤
│ player bar: art, title, transport, seek, volume, eternal, device │
└──────────────────────────────────────────────────────────────────┘
```

- Three layout modes from `useLayoutMode()` in `shell/media.ts`: `phone` below 48rem, `rail` from 48rem to 64rem (small tablets, the unfolded Pixel Fold), `full` from 64rem. The shell mounts only what the mode shows; nothing is hidden with CSS while mounted.
- `full`: the resizable, collapsible sidebar. Resizing writes one CSS variable, `--resizable-width`, which is registered with `@property` and `inherits: false`.
- `rail`: a 64 px icon rail with labels; the menu button opens the full sidebar as a drawer.
- `phone`: a bottom tab bar with the first four nav items and "More", which opens the drawer. The tab bar hides in short landscape (`max-height: 30rem`), and the topbar then shows the menu button.
- The right panel (queue, lyrics, eternal) docks from `rail` up. On phones the same tabs live inside the full player.
- One player bar at every width. It switches to a compact layout by its own width, not the screen's.
- The full player at `/now-playing` has its own transport and seek bar at every width, so the player bar hides there. On phones it is full screen, without topbar and tab bar. In tabletop posture (`vertical-viewport-segments: 2`) the cover sits above the hinge and the controls below.
- Opening the full player animates the cover from the player bar with the View Transitions API (`view-transition-name` on the cover).

## One app for every screen

- One component per job. A separate phone and desktop version is allowed only where the plan names it (the nav forms above, the compact player bar).
- Components adapt to their own size with container queries (`@container`) where they live in panels or bars, and to the layout mode where the shell decides.
- No `pointer-coarse:` classes outside `index.css`. Sizes use the tokens.
- One interaction model for mouse, touch and keyboard, built on pointer events. Hover styles only under `@media (hover: hover)`, which is Tailwind's default for `hover:`.
- Every gesture (swipe, long-press, drag) also has a visible button.
- A click or tap on a track row plays it. Ctrl or Cmd click toggles selection, Shift click selects a range, the row checkbox toggles too.
- Overlays (dialog, sheet, drawer, palette) close on the browser or Android Back button. Each open overlay owns one history entry; closing it goes back once, and navigation issued while that back is in flight is replayed after it (`ui/use-back-dismiss.ts`), so code can close an overlay and navigate in any order.
- Heights use `dvh`. Bars at screen edges pad with `env(safe-area-inset-*)`; the viewport sets `viewport-fit=cover` and `interactive-widget=resizes-content`.
- Large surfaces (dialogs, sheets) have no backdrop blur; small floating surfaces (menus, popovers, toasts) keep the glass effect.

## Components

- Primitives come from `@base-ui/react` and live in `apps/web/src/ui` in the shadcn style: each primitive has `cva` variants, merges classes with `cn()` (clsx and tailwind-merge) and sets `data-slot` attributes. W1 builds button, input, dialog, sheet, menu, context menu, popover, tooltip, select, slider, switch, tabs, scroll area, toast, kbd, skeleton, spinner, empty state and command.
- Every list longer than 100 rows is virtualized with TanStack Virtual: tracks, albums (grid with lanes), artists, queue, history, jobs.
- Track rows have a fixed height, so the virtualizer never measures them. Album grid cells have a fixed aspect ratio.
- Artwork uses `srcset` with the 96, 256, 512 and 1024 sizes, `loading="lazy"`, `decoding="async"`, and the average color of the image as a placeholder.

## Keyboard and command palette

- `Ctrl+K` or `Cmd+K` opens the command palette. It searches the library (local index), playlists and commands in one list.
- One dispatcher handles shortcuts with scopes (global, list, player, dialog). Features register commands and keys in their own `extension.ts` file, which the shell collects with `import.meta.glob`.
- Default keys follow the user's rmpc setup: `p` play or pause, `>` and `<` next and previous, `f` and `b` seek 5 s, `z` repeat, `x` shuffle, `j` and `k` move in lists, `Enter` play, `a` add to queue, `/` search, `?` shortcut help, `e` toggle eternal.
- Every action reachable by mouse is reachable by keyboard and listed in the palette.

## Rendering techniques

- **State.** Zustand stores for UI state, and a hand-written external store with `useSyncExternalStore` for the library data. Components select the smallest slice they need.
- **High-frequency values.** Playback position, buffered ranges and eternal beat highlights never pass through React state. A `requestAnimationFrame` loop in the leaf component writes them to the DOM, through a CSS variable or a transform.
- **Animations.** Use `transform` and `opacity` only. No infinite CSS animations on screen while idle. Pause the visualizer when the tab is hidden.
- **WebSocket.** Small frames: `changed` carries only a sequence number, and the client then fetches the data.
- **Code splitting.** Routes load lazily. The eternal WASM module and its worker load the first time eternal mode starts.
- **Tooling.** Vite, TypeScript strict, oxlint, Vitest, Playwright, pnpm.
