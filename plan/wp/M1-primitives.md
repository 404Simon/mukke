# M1: Base CSS, primitives and overlays

## Owns

`apps/web/src/index.css`, `apps/web/src/ui/**`, `apps/web/e2e/a11y*`, `apps/web/e2e/mobile-ui*`.

## Depends on

M0.

## Tasks

1. **Token sizing.** In every primitive under `ui/`, replace fixed heights and every `pointer-coarse:` class with the tokens:
   - `button.tsx`: `default` → `h-(--control-h) px-3`, `sm` → `h-[calc(var(--control-h)-4px)] px-2.5 text-xs`, `lg` → `h-[calc(var(--control-h)+4px)] px-4`, `icon` → `size-(--control-h) p-0`. SVG icons `[&_svg]:size-(--icon)` unless the caller sets a size.
   - Hit area: replace the `pointer-coarse:after:*` classes with a centred pseudo-element on every button: `after:absolute after:left-1/2 after:top-1/2 after:-translate-1/2 after:min-h-(--hit) after:min-w-(--hit) after:size-full after:content-['']` (UI-08).
   - `input.tsx`: `h-(--control-h)`, `text-base sm:text-sm` (UI-01, SHELL-05).
   - `command.tsx`: input `text-base sm:text-sm`; `CommandItem` `h-(--control-h)`.
   - `menu.tsx`, `context-menu.tsx`, `select.tsx`: items `min-h-(--control-h)` (UI-05).
   - `tabs.tsx`: `TabsList` `h-[calc(var(--control-h)+8px)] p-1`, `TabsTab` `h-(--control-h)` (UI-05).
   - `switch.tsx`: track `h-[calc(var(--control-h)*0.6)] w-[calc(var(--control-h)*1.1)]`, thumb scaled to match, and the same centred hit area (UI-08).
   - `slider.tsx`: control `h-(--hit)`, thumb `size-[calc(var(--icon)+2px)]`, visible thumb while dragging (`data-dragging:` state) (UI-19).
   - `scroll-area.tsx`: under `@media (pointer: coarse)` in `index.css` hide `[data-slot="scroll-area-scrollbar"]` (SHELL-23).
2. **Base CSS** in `index.css` `@layer base` (SHELL-17, SHELL-05):
   - `html, body, #root { height: 100dvh }`.
   - `html { overscroll-behavior: none }`; `* { -webkit-tap-highlight-color: transparent }`; `button, a, [role="button"] { touch-action: manipulation }`.
   - Remove the global `button:enabled:active { scale }` rule. In `buttonVariants` add `transition-[scale,background-color] duration-100 active:enabled:scale-[0.97]` (UI-20).
   - Reduced motion: keep the blanket rule, then restore `.animate-spin { animation: spin 1.6s linear infinite !important }` (UI-24).
   - `@media (prefers-reduced-transparency: reduce) { :root { --glass-blur: 0px; --glass-saturation: 1 } }`.
3. **No blur on large surfaces** (UI-17, SHELL-08). Remove `glass` from `dialog.tsx` and `sheet.tsx` (solid `bg-card`). Menus, popovers, selects, context menus and toasts keep `glass`.
4. **Back closes overlays** (UI-03, SHELL-04). New `ui/use-back-dismiss.ts`: `useBackDismiss(open: boolean, close: () => void)`. On open it calls `history.pushState({ ...history.state, mukkeOverlay: id }, "")` with a unique id; on `popstate` whose state lacks that id it calls `close()`; when `open` turns false while its entry is still current, it calls `history.back()` once and ignores the resulting `popstate`. A module-level stack makes only the topmost overlay react. Wrap `Dialog` and `Sheet` roots: export `Dialog` and `Sheet` as components that track open state (controlled via `open`/`onOpenChange`, or uncontrolled by mirroring `onOpenChange`) and call `useBackDismiss`. TanStack Router must not navigate: verify that the route path is unchanged after Back closes an overlay and after Esc closes one.
5. **Dialog layout** (UI-02, UI-09). `DialogContent`: below `sm` a bottom sheet (viewport `items-end p-0`, popup `w-full max-w-none rounded-t-[var(--radius-xl)] rounded-b-none max-h-[90dvh] pb-[max(1.25rem,env(safe-area-inset-bottom))]` with a 4 × 36 px drag handle bar at the top); from `sm` the centred dialog with `max-h-[85dvh]`. Swipe down on the handle or the top 48 px closes (pointer events, close when dragged > 80 px or flung > 0.5 px/ms, follow the finger with `translate-y` while dragging).
6. **Sheet** (UI-10, SHELL-13). Add `side: "bottom"` (`inset-x-0 bottom-0 max-h-[90dvh] rounded-t-[var(--radius-xl)] border-t` plus the same handle and swipe-down as task 5). Side variants use `h-dvh`, safe-area padding on the outer edge, and slide in and out with `transition-transform duration-200` and `data-[starting-style]`/`data-[ending-style]` translate classes. Left and right sheets close on a horizontal swipe towards their edge (same thresholds).
7. **Toasts** (UI-07, SHELL-19). Viewport below `md`: top centre, `top-[calc(env(safe-area-inset-top)+0.5rem)] left-1/2 -translate-x-1/2 w-[min(24rem,calc(100vw-1rem))]`. From `md`: `right-4 bottom-[calc(var(--player-height)+1rem)] w-full max-w-sm`. Close and action buttons `min-h-(--hit) min-w-(--hit)`. Timeout stays 4000 ms, 8000 ms for toasts with an action.
8. **Popups bounded** (UI-21). Menu, popover, select and context-menu popups get `max-w-[calc(100dvw-1rem)]`; select `max-h-[min(18rem,60dvh)]`.
9. **Context menu trigger** (UI-23). `ContextMenuTrigger` wrapper adds `select-none [-webkit-touch-callout:none]`. Base UI already opens it on long-press; do not add a timer.

## Acceptance

- `grep -rn "pointer-coarse" apps/web/src/ui` finds nothing.
- Playwright phone viewport (`e2e/mobile-ui.spec.ts`, using the dev UI page `/dev-ui` or any page with a dialog): a dialog opens as a bottom sheet; Back closes it and the URL is unchanged; Esc closes it and the route did not go back; swipe down on its handle closes it; buttons measure at least 44 px tall via `boundingBox()` of the hit area (check `getComputedStyle(el, "::after")` height); inputs compute to 16 px font size.
- Desktop viewport: dialogs are centred, buttons are 32 px, toasts sit above the player bar.
- Existing `e2e/a11y` passes.

## Verify

`python3 scripts/wp-check M1` passes.
