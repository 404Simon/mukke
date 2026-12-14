# Web UI

The web app takes its look and its techniques from T3 Code (github.com/pingdotgg/t3code, `apps/web`). Copy the approach, not the branding: no T3 names, logos or colors that identify T3.

## Visual language

- **Density.** The UI is compact, like a desktop app. Controls are 32 px high on fine pointers (`h-8`) and 36 px on coarse pointers. Touch devices get a 44 px hit area through an `::after` element (`pointer-coarse:after:min-h-11`). Body text is 14 px on desktop (`sm:text-sm`) and 16 px on phones.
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

- The sidebar can be resized and collapsed. Resizing writes one CSS variable, `--resizable-width`, which is registered with `@property` and `inherits: false`. Only the elements that need the width read it, so dragging the edge does not recalculate styles for the whole page.
- The right panel shows the queue, lyrics or the eternal beat map. It becomes a sheet on narrow screens.
- On phones the sidebar becomes a drawer, and the player bar becomes a mini player above a bottom tab bar.
- Opening the full player animates the cover from the player bar with the View Transitions API (`view-transition-name` on the cover).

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
