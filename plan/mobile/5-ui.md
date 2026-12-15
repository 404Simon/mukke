# Audit 5 — UI primitives, overlays, forms and secondary pages (mobile / touch / foldable)

1. The primitives mostly implement the plan's coarse-pointer sizes, but only for `Button`/`Switch`; menu, select, command, tab and palette rows stop at 36px and icon-button hit areas stay 28–36px wide, extending only downward.
2. Every text input renders at 14px (`text-sm`), so iOS Safari zooms on every focus — login, search, settings — and autocapitalize/autocorrect are never disabled, corrupting usernames and pasted URLs.
3. Dialogs, sheets and the command palette are fixed, vertically centred, `vh`-sized, with `autoFocus` fields and no `interactive-widget` viewport setting: on phones the on-screen keyboard covers their submit buttons and lists.
4. No overlay pushes a history entry, so Android Back (the Pixel Fold's primary dismiss gesture) leaves the page instead of closing the dialog, losing half-typed forms; there is also no swipe-down anywhere.
5. Toasts sit on top of the mini-player/bottom-tab-bar and overflow narrow screens; safe-area insets are handled nowhere; secondary pages (admin, ingest, settings) cramp or truncate their main content on phones, and device transfer is unreachable on phones entirely.

---

### UI-01 — All text inputs are 14px, triggering iOS focus zoom on every field

- **ID**: UI-01
- **Title**: Input primitive (and CommandInput) use `text-sm` (14px) at all widths
- **Severity**: high
- **Where**: `apps/web/src/ui/input.tsx:15`, `apps/web/src/ui/command.tsx:34`; contrast `apps/web/src/index.css:92,97-101` (body is 16px below 40rem, 14px above), `plan/web-ui.md:7`
- **Problem**: `Input` is `"… text-sm … pointer-coarse:h-9"` and `CommandInput` is `"h-full w-full bg-transparent text-sm …"`. The plan sets body text to 16px on phones precisely to avoid iOS zoom, but every input overrides it to 14px, below iOS Safari's 16px auto-zoom threshold. The login username field even has `autoFocus` (`shell/auth-pages.tsx:94`), so opening the app on iPhone immediately zooms and jumps the layout. Affects login, guest PIN (that one overrides to `text-lg`, `auth-pages.tsx:202`), settings, admin dialogs, ingest search and the command palette.
- **Fix**: In `ui/input.tsx:15` and `ui/command.tsx:34` change `text-sm` to `text-base sm:text-sm` (16px below the 40rem breakpoint where body text drops to 14px, matching `index.css:97`). No call-site changes needed.
- **Effort**: S
- **Desktop benefit**: yes — desktop ≥40rem unchanged, only the phone size changes.

### UI-02 — Dialogs, sheets and palette are hidden behind the on-screen keyboard

- **ID**: UI-02
- **Title**: Fixed centred dialogs with `vh` heights, `autoFocus` fields and no `interactive-widget` viewport meta
- **Severity**: high
- **Where**: `apps/web/src/ui/dialog.tsx:20-24` (`fixed inset-0 flex items-center justify-center p-4`, popup `max-h-[85vh] … overflow-auto`), `apps/web/src/ui/sheet.tsx:11` (`fixed inset-y-0 … h-full`), `apps/web/index.html:5` (viewport meta has no `interactive-widget`), `apps/web/src/shell/command-palette.tsx:238-258` (`overflow-hidden` dialog, fixed `h-[340px]` list), `apps/web/src/features/ingest/SearchPanel.tsx:344,466` (`max-h-[42vh]`, `max-h-[50vh]`), autoFocus at `shell/auth-pages.tsx:94,198`, `features/admin/UsersPage.tsx:76,195`, `features/admin/GuestPinsPage.tsx:102`
- **Problem**: With the default `interactive-widget=resizes-visual`, opening the keyboard shrinks only the visual viewport; the layout viewport — and therefore every `fixed inset-0` centred dialog — stays put, so the bottom of the dialog (form submit buttons, palette results, dialog footers) is behind the keyboard. `85vh`/`h-full` sizes are computed against the layout viewport including the area the keyboard covers. `autoFocus` on dialog fields (create-user, reset-password, new-PIN label, login, guest PIN) opens the keyboard the moment the dialog appears, guaranteeing the covered state. On the Pixel Fold outer screen and in landscape/short viewports the same dialogs overflow.
- **Fix**: (1) Viewport meta → `width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content` so the layout viewport shrinks with the keyboard on Chrome/Android. (2) `dialog.tsx:24`: `max-h-[85dvh]`; `sheet.tsx:11`: `h-dvh`. (3) Drop `autoFocus` on coarse pointers in the form dialogs (guard with `matchMedia("(pointer: coarse)")`) or scroll the focused field into view; login can keep focus since the card is short. (4) On small screens make `DialogContent` a bottom sheet (see UI-10) so it anchors above the keyboard.
- **Effort**: M
- **Desktop benefit**: yes — split-screen, foldable-unfold resize and small windows stop clipping dialogs too.

### UI-03 — Android Back navigates away instead of closing dialogs/sheets; no swipe-down dismiss

- **ID**: UI-03
- **Title**: No history integration for any overlay; dismissal is Esc/backdrop tap only
- **Severity**: high
- **Where**: `apps/web/src/ui/dialog.tsx:5-34`, `apps/web/src/ui/sheet.tsx:6-43` (thin re-exports of Base Dialog, no history code anywhere — no `pushState`/`popstate` listener exists in `apps/web/src`), local open state in `features/admin/UsersPage.tsx:229-233`, `features/admin/GuestPinsPage.tsx:226-229`, `features/ingest/SearchPanel.tsx:86,440-446`, shell state in `shell/ui-state.ts:43-56` (palette, drawer, right panel, help)
- **Problem**: Opening a dialog pushes no history entry, so pressing Android Back (button or gesture — the main dismiss affordance on Pixel devices, including the Fold) pops the router's previous entry and leaves the page, losing the half-typed create-user/reset-password/PIN forms, instead of dismissing the overlay first. There is likewise no swipe-down/side-swipe dismiss on sheets or dialogs (no swipe/pointer-drag handling in `ui/sheet.tsx` / `ui/dialog.tsx` at all), so the only touch dismissals are the backdrop strip (16px around the dialog, `dialog.tsx:20` `p-4`) and footer Cancel buttons that may require scrolling (UI-02).
- **Fix**: Add a small wrapper in `ui/dialog.tsx` and `ui/sheet.tsx` (both are Base `Dialog.Root`): when `open` becomes true, `history.pushState({mukkeOverlay:true}, "")`; on `popstate`, close via `onOpenChange(false)`; when closed programmatically, clear the sentinel with `history.back()` guarded so router state isn't disturbed (or consume-and-replace). Add a drag handle + pointer-drag translation on the bottom-sheet variant from UI-10 for swipe-down.
- **Effort**: M
- **Desktop benefit**: no — browser-back behaviour on desktop is already handled by closing the tab/route the user expects; this only changes Android.

### UI-04 — Login/guest pages cannot scroll; guest PIN shows both keyboards and tiny keypad keys

- **ID**: UI-04
- **Title**: Auth pages sit outside the scrollable shell under `body { overflow: hidden }`; PIN keypad duplicates the OS keyboard at 36px rows
- **Severity**: high
- **Where**: `apps/web/src/index.css:82-95` (`html,body,#root{height:100%}`, `body{overflow:hidden}`), `apps/web/src/routes/__root.tsx:60-66` (auth routes render `<Outlet/>` with no scroll container), `apps/web/src/shell/auth-pages.tsx:25` (`min-h-screen grid place-items-center`), `:198` (`autoFocus` on PIN), `:207-232` (custom keypad of default `Button`s = `h-8`/`pointer-coarse:h-9`, `ui/button.tsx:19`), same pattern in `shell/dev-ui.tsx:62`
- **Problem**: The app shell scrolls internally (`layout.tsx` main `overflow-auto`), but `/login` and `/guest` bypass it, so their `min-h-screen` card has no scrollable ancestor: when the card is taller than the visible area — guest page is input + 4 keypad rows + 2 buttons ≈ 500px, trivially exceeded once the keyboard (≈300px) opens, or in landscape — the bottom (Continue buttons) is clipped by `body`'s hidden overflow and unreachable. Worse, the PIN field's `autoFocus` opens the OS numeric keyboard *and* the page renders its own on-screen keypad below the input, so both compete for the same space and the custom keypad mostly sits behind the OS keyboard. The custom keys themselves are 36px tall on coarse pointers — small for a keypad whose whole job is fat-finger accuracy.
- **Fix**: `auth-pages.tsx:25`: `min-h-dvh` + `overflow-y-auto` on the page and `py-6` on the card wrapper so it can scroll when short. Guest page: drop `autoFocus` when `(pointer: coarse)` (the custom keypad is the intended touch input; keep `inputMode="numeric"` for taps on the field), and give keypad buttons `h-12 text-lg` (or `min-h-12`). Apply the same scroll fix to `dev-ui.tsx:62` (`min-h-screen` → `min-h-dvh` wrapper with `overflow-y-auto`, `h-full`).
- **Effort**: S
- **Desktop benefit**: no — auth pages are rarely tall on desktop; behaviour there is unchanged.

### UI-05 — Menu/select/command/tab rows are 36px on touch, with no 44px hit-area expansion

- **ID**: UI-05
- **Title**: `pointer-coarse:h-9` (36px) rows in MenuItem, ContextMenuItem, SelectItem, CommandItem, TabsTab — no `::after` expansion like Button
- **Severity**: high
- **Where**: `apps/web/src/ui/menu.tsx:55`, `apps/web/src/ui/context-menu.tsx:36`, `apps/web/src/ui/select.tsx:65`, `apps/web/src/ui/command.tsx:108`, `apps/web/src/ui/tabs.tsx:12,25`; the 44px pattern that exists only on Button/Switch: `ui/button.tsx:7`, `ui/switch.tsx:13`; plan requirement `plan/web-ui.md:7`
- **Problem**: The plan promises 36px visuals with a 44px hit area on coarse pointers, but that expansion is implemented only on `Button` and `Switch`. Every row in menus (theme menu `layout.tsx:107-116`, account menu `:139-151`, device picker `connect/DevicePicker.tsx:65-114`), every select option (settings, admin role selects, playlist select) and every command-list item is a bare 36px-tall row stacked directly against its neighbours — mis-taps land on the row above/below, which for destructive menu items (delete user, log out, revoke) is a real hazard. `TabsTab` is worse: `TabsList` is fixed `h-9` with `p-1` (28px content box, `tabs.tsx:12`) while the tab grows to `h-9` on coarse (`tabs.tsx:25`), overflowing the pill container by 4px top and bottom. The same mismatch exists in the ingest segmented controls (`SearchPanel.tsx:246,269` containers `h-8` vs buttons `pointer-coarse:h-9` at `:66`).
- **Fix**: Rows: change `pointer-coarse:h-9` → `pointer-coarse:h-11` in `menu.tsx:55`, `context-menu.tsx:36`, `select.tsx:65`, `command.tsx:108`. Tabs: `TabsList` → `pointer-coarse:h-11`, `TabsTab` → `pointer-coarse:h-9`→`h-11` content stays centred. Segmented containers in `SearchPanel.tsx:246,269`: `pointer-coarse:h-11`. Menus get taller on touch only; desktop rows unchanged.
- **Effort**: S
- **Desktop benefit**: no — coarse-pointer-only classes; fine pointers keep 32px rows.

### UI-06 — Command palette is built for keyboards: 32px touch rows, fixed-height list, Esc-hint footer

- **ID**: UI-06
- **Title**: Palette rows fixed at `ITEM_HEIGHT = 32`, list `h-[340px]`, keyboard-hint footer, no close button
- **Severity**: high
- **Where**: `apps/web/src/shell/command-palette.tsx:41-42,189-194` (virtualizer estimates 28/32px), `:253-300` (list `h-[340px]`; row button `h-8` with inline `height: virtualRow.size` overriding any class), `:245-252` (`autoFocus` search), `:316-330` (↑↓/Enter/Esc `Kbd` footer), `:238-243` (no `DialogClose`); touch entry point does exist: `shell/layout.tsx:440-454` topbar search trigger
- **Problem**: The palette *is* reachable by touch (topbar search button), but once open every row is exactly 32px tall regardless of pointer type — the virtualizer's inline height wins over the `pointer-coarse:h-9` in the shared `CommandItem` (which this component doesn't even use). 32px rows with truncate-only subtitles are the hardest targets in the app. The list is a fixed 340px inside an `overflow-hidden` dialog (`:239`), so on short viewports (landscape phone, foldable outer in landscape, keyboard open per UI-02) results are unreachable. The footer teaches ↑↓/Enter/Esc — meaningless and space-consuming on touch — and there is no visible close (×) button, only Esc/backdrop.
- **Fix**: Make row heights pointer-aware: `const ITEM_HEIGHT = matchMedia("(pointer: coarse)").matches ? 44 : 32` (headers stay 28) and feed it to `estimateSize` at `:192`; row button keeps `height: virtualRow.size`. List: `h-[min(340px,55dvh)]`. Footer: hide on coarse (`hidden pointer-fine:flex`). Add a `DialogClose` × button (44px on coarse) next to the input. `onPointerMove` at `:299` also fires during touch scroll — guard with `event.pointerType === "mouse"`.
- **Effort**: M
- **Desktop benefit**: no — all changes are coarse-pointer or small-height guards; mouse/keyboard flow identical.

### UI-07 — Toasts cover the mini-player/tab-bar, overflow narrow screens, and vanish in 4s

- **ID**: UI-07
- **Title**: Toast viewport `fixed right-4 bottom-4 w-full max-w-sm` with 24px buttons and 4000ms timeout
- **Severity**: high
- **Where**: `apps/web/src/ui/toast.tsx:38-60,77`; the chrome they cover: `apps/web/src/shell/layout.tsx:688-698` (mini-player slot `min-h-14` + `BottomTabBar`), desktop player bar `:673-687` (`--player-height: 72px`, `index.css:52`)
- **Problem**: On phones the viewport bottom is occupied by the mini-player and bottom tab bar, so a toast anchored `bottom-4` paints over the tab labels and mini-player controls for its full 4 seconds — and multiple toasts stack upward covering much of a phone screen. On screens ≤400 CSS px wide the geometry breaks outright: `w-full` resolves to the full viewport width (≤400px < `max-w-sm` 384px cap on many phones), then `right-4` pushes the left edge off-screen by 16px, clipping text. The dismiss × is `size-6` (24px, `toast.tsx:57`) and the action button is `px-2 py-1 text-xs` (~24px tall, `:29,54`) with no coarse expansion — the two targets a touch user must hit fastest are the smallest in the app, and they auto-dismiss after 4000ms (`:77`) with no pause-on-hover equivalent for touch.
- **Fix**: Viewport: `left-4 right-4 bottom-[calc(env(safe-area-inset-bottom)+0.75rem)] sm:left-auto sm:right-4 sm:bottom-4 w-auto sm:w-full` — or simpler and safer on phones: put toasts at the *top* below the topbar on `<md` (`top-[calc(var(--topbar-height)+env(safe-area-inset-top))] bottom-auto`, restore bottom-anchoring at `sm:` where the player bar is 72px, use `bottom-[calc(var(--player-height)+1rem)]` there too so volume/device controls aren't covered on desktop either). Buttons: `pointer-coarse:size-9` on Close, `pointer-coarse:min-h-9 px-2.5` on Action. Raise timeout to 6000ms when an action is present.
- **Effort**: S
- **Desktop benefit**: yes — toasts stop covering the player bar's right-side controls on desktop too.

### UI-08 — The 44px hit-area pseudo-element only extends downward; icon buttons stay 36px wide

- **ID**: UI-08
- **Title**: Button/Switch `::after` uses `inset-0 + min-h-11`: height grows past the bottom edge, width unchanged, nothing above
- **Severity**: high
- **Where**: `apps/web/src/ui/button.tsx:7,19-22` (`pointer-coarse:after:inset-0 pointer-coarse:after:min-h-11`, icon size `pointer-coarse:size-9`), `apps/web/src/ui/switch.tsx:13,20` (`h-5 w-9` track, 16px thumb), overrides that shrink it further: `features/ingest/JobsPanel.tsx:221` (`size-7` dismiss), `features/ingest/UploadList.tsx:41` (`size-6`), close buttons `shell/shortcut-help.tsx:40` and `shell/layout.tsx:329-336` (`size-7`/`size-8` native buttons with no expansion at all)
- **Problem**: With `top:0;bottom:0` plus `min-height:44px` on a 36px button, the over-constrained box anchors at the top and extends *below* the visual button — the hit area is offset from what the user sees, taps just above the button miss, and taps in the gap below hit the button above. Horizontally nothing changes: icon buttons are 36px wide (28px inside the button for `size-7` overrides on fine pointers), and in dense clusters — topbar icon row (`layout.tsx:455-472`, 6px gaps), admin user-row actions (`UsersPage.tsx:377`, 4px gaps), job-card actions — neighbouring hit areas overlap with the *upper* button winning the overlap zone. The switch is 36×20px visually with a 16px thumb; its hit area is 36 wide × 44 tall, anchored at the top of the track.
- **Fix**: Centre the expansion: replace `pointer-coarse:after:inset-0` with `pointer-coarse:after:-inset-x-1 pointer-coarse:after:-inset-y-1 pointer-coarse:after:min-w-11 pointer-coarse:after:min-h-11` in `button.tsx:7` (36px button → 44×44 centred). For `Switch` (`switch.tsx:13,20`) enlarge the visual on coarse instead of pseudo-tricks: `pointer-coarse:h-7 pointer-coarse:w-12`, thumb `pointer-coarse:size-6` with `data-checked:translate-x-5`. Remove the `size-7`/`size-6` overrides (`JobsPanel.tsx:221`, `UploadList.tsx:41`) so the primitive's sizing applies, and add `pointer-coarse:size-9` to the native close buttons in `shortcut-help.tsx:40` / `layout.tsx:333`.
- **Effort**: S
- **Desktop benefit**: no — `pointer-coarse:` variants only; mouse layouts pixel-identical.

### UI-09 — Safe-area insets are handled nowhere (notch, gesture bar, foldable landscape)

- **ID**: UI-09
- **Title**: No `viewport-fit=cover`, no `env(safe-area-inset-*)` anywhere in the app
- **Severity**: high
- **Where**: `apps/web/index.html:5` (meta is only `width=device-width, initial-scale=1.0`); zero matches for `safe-area`/`env(` in `apps/web/src`; flush-to-edge surfaces: bottom tab bar `shell/layout.tsx:510` (`py-1.5`), mini-player slot `:688-695`, topbar `:400` (`px-3`), `ui/sheet.tsx:11` (`p-5`), `ui/dialog.tsx:20,24` (`p-4`/`p-5`), `ui/toast.tsx:40` (`bottom-4`)
- **Problem**: With no `viewport-fit=cover` the page viewport excludes display cutouts (so on the Fold's inner screen and landscape phones there is simply dead space), and with no `env()` padding anywhere, bars that do reach the edges sit flush against the Android gesture pill / iOS home indicator: the bottom tab bar's labels (`layout.tsx:523-530`, 11px text) are the first thing the gesture area overlaps on gesture-navigation Pixels, and the sheet/dialog/toast paddings provide no inset compensation. This compounds UI-02/UI-07 fixes — `interactive-widget` and toast repositioning need the insets to be correct.
- **Fix**: Meta → add `viewport-fit=cover`. Add `pb-[env(safe-area-inset-bottom)]` to `BottomTabBar` (`layout.tsx:510`) and the mini-player slot (`:690`), `pt-[env(safe-area-inset-top)]`/`px-[max(0.75rem,env(safe-area-inset-left))]`-style padding on the topbar (`:400`), and `pb-[env(safe-area-inset-bottom)]` to `SheetContent` (`sheet.tsx:11`) and toast viewport (`toast.tsx:40`); dialog viewport padding `p-4` → `p-[max(1rem,env(safe-area-inset-left))]` equivalents in `dialog.tsx:20`.
- **Effort**: S
- **Desktop benefit**: no — `env()` resolves to 0 on desktop.

### UI-10 — Sheets have no bottom variant; right sheets take the full phone width

- **ID**: UI-10
- **Title**: `Sheet` variants are only `left`/`right`, `h-full w-full max-w-sm`; used full-width for queue/help on phones
- **Severity**: medium
- **Where**: `apps/web/src/ui/sheet.tsx:11-21`; usages `shell/layout.tsx:345-361` (right panel is a `Sheet` below 64rem, `max-w-md` override on `:354`), `shell/layout.tsx:373-385` (mobile drawer), `shell/shortcut-help.tsx:31-32`
- **Problem**: On a phone the right-panel sheet is `w-full max-w-sm`/`max-w-md` — most of the screen — appearing from the right edge with no peek of the underlying page and no bottom-anchored variant for thumb-friendly dismissal; the shortcut-help sheet is the same. `h-full` (100% of the layout viewport) also resizes abruptly when mobile browser chrome shows/hides during scroll. On the Fold unfolded (inner CSS width ≳1024px) the right panel docks as an aside (`layout.tsx:362-369`), so this is specifically the phone/outer-screen experience. There is also no drag handle or swipe affordance on any sheet (see UI-03).
- **Fix**: Add a `bottom` variant to `sheetVariants` (`sheet.tsx:14-17`): `inset-x-0 bottom-0 top-auto h-auto max-h-[85dvh] w-full max-w-none rounded-t-[var(--radius-xl)] border-t` with a centre drag-handle bar; switch `h-full` → `h-dvh` for side variants. Use `side="bottom"` for `ShortcutHelp` (`shortcut-help.tsx:32`) and for the right panel under `sm` in `layout.tsx:354` (keep side sheet for `sm`–`lg` tablets/Fold outer-landscape). Pair with the swipe-down handler from UI-03.
- **Effort**: M
- **Desktop benefit**: no — bottom variant only applies where invoked on small screens.

### UI-11 — Mobile keyboard attributes are missing almost everywhere (autocapitalize corrupts usernames and URLs)

- **ID**: UI-11
- **Title**: No `autoCapitalize`, `enterKeyHint`, `autoCorrect` or `type="search"/"url"` on any field in the audited area; only 11 `inputMode`/`autoComplete` usages exist app-wide
- **Severity**: medium
- **Where**: login `shell/auth-pages.tsx:90-112`, guest PIN `:193-205` (has `inputMode="numeric"` + `autoComplete="one-time-code"` — the good example), palette `ui/command.tsx:28-38` (only `autoComplete="off"`), ingest search/URL `features/ingest/SearchPanel.tsx:295-304,324-331`, settings device name `features/settings/SettingsPage.tsx:454-462` and eternal threshold `:380-391` (`type="number"` + `inputMode="decimal"`), admin forms `features/admin/UsersPage.tsx:74-94`, `features/admin/GuestPinsPage.tsx:100-107`
- **Problem**: Verified by grep: zero `enterKeyHint`, `autoCapitalize`, `autoCorrect` attributes in `apps/web/src`. Consequences on phones: the login username field (no `autoCapitalize="none"`) gets its first letter capitalised by iOS/Android — usernames are typically lowercase, so sign-in fails mysteriously; the ingest URL field (plain text input, `:324-331`) gets autocapitalised/autocorrected, mangling pasted `yt-dlp` URLs (host/path casing, `=`/`&` corrections); search fields use `type="text"` (the `Input` default, `ui/input.tsx:7`) so the keyboard shows no Search key and no `enterKeyHint="search"`; the settings threshold's `type="number"` shows tiny native steppers on some Android keyboards and behaves inconsistently vs its `inputMode="decimal"`. Enter-key labels (next/go/search/done) are never hinted, forcing extra taps.
- **Fix**: Per field, one line each: login username `autoCapitalize="none" autoCorrect="off" enterKeyHint="next"`, password `enterKeyHint="go"` (`auth-pages.tsx:90-112`); palette input `type="search" enterKeyHint="search" autoCapitalize="none"` (set defaults in `ui/command.tsx:28-32` so all callers inherit); ingest search `type="search" enterKeyHint="search" autoCapitalize="none" autoComplete="off"` (`SearchPanel.tsx:295`), URL field `type="url" inputMode="url" enterKeyHint="go" autoCapitalize="none" autoCorrect="off"` (`:324`); device-name/label/username fields `autoCapitalize="none" enterKeyHint="done"` (`SettingsPage.tsx:454`, `GuestPinsPage.tsx:100`, `UsersPage.tsx:74`); eternal threshold `type="text" inputMode="decimal"` (`SettingsPage.tsx:382`).
- **Effort**: S
- **Desktop benefit**: yes — password managers and desktop IME/autocorrect also behave better with explicit attributes.

### UI-12 — Password fields: no visibility toggle, and change/reset forms lack the username field password managers need

- **ID**: UI-12
- **Title**: Blind password typing on touch keyboards; `current-password`/`new-password` forms without an associated username input
- **Severity**: medium
- **Where**: `shell/auth-pages.tsx:104-112` (login password, `autoComplete="current-password"` ✓ but no show/hide), `features/settings/SettingsPage.tsx:142-160` (change-password form contains only the two password inputs), `features/admin/UsersPage.tsx:191-199` (reset-password dialog: password only), `:87-94` (create-user has username but `autoComplete="off"` at `:78`)
- **Problem**: There is no show/hide-password affordance anywhere (no Eye/EyeOff import in any audited form), so a mistyped character — easy with autocapitalize (UI-11), caps-lock invisibility on iOS, or a shifted finger — means a failed login with no way to verify what was typed, the single most common phone-login failure. Separately, mobile password managers (iOS Passwords, Google Password Manager, Bitwarden) key autofill/save off a username field *in the same form*: the settings change-password form and the admin reset dialog have none, so managers often refuse to offer the current password or save the new one against the wrong account; the create-user username's `autoComplete="off"` has the same effect for generated passwords.
- **Fix**: Add a trailing Eye/EyeOff toggle button inside each password field (wrap `Input` in a relative div like `SearchPanel.tsx:293-317` already does for its clear button; toggle `type` password/text state, 36px→44px hit area per UI-08). Add a visually-hidden `<input autoComplete="username" readOnly>` carrying the account username to the settings form (`SettingsPage.tsx:137`) and reset dialog (`UsersPage.tsx:186`, value = target user's name); change create-user username to `autoComplete="username"` is *wrong* (that would autofill the admin) — instead give it `autoComplete="off"` (keep) but add the hidden-username trick with the *new* username once typed… simplest: leave create-user, add hidden username only to settings/reset forms.
- **Effort**: M
- **Desktop benefit**: yes — visibility toggles and manager association help desktop password entry too.

### UI-13 — Admin/settings list rows crush or truncate their content on phones

- **ID**: UI-13
- **Title**: Users row (fixed `w-28` select + icon buttons + username in ~296px), Guest PIN rows (single-line truncated dates, device count hidden on phones), Library stat cards
- **Severity**: medium
- **Where**: `features/admin/UsersPage.tsx:330-402` (row `h-16` via `rowHeight={64}` `:333`; select `w-28 shrink-0` `:355`; actions `gap-1` `:377`; reset label `hidden sm:inline` `:386`), `features/admin/GuestPinsPage.tsx:311-371` (`rowHeight={80}` `:314`, date line `truncate` `:338-343`, active-devices block `hidden sm:flex` `:345-351`), `features/admin/LibraryPage.tsx:127-135` (stats `grid-cols-2`, `text-lg` date values), `features/settings/SettingsPage.tsx:254-294` (device rows `rowHeight={56}` `:256`, `h-14` `:263`, last-seen line truncates `:277-279`)
- **Problem**: At 360px the users card content box is ~296px (page `p-4` + card `px-4`): 112px role select + ~36px reset (icon-only on phones) + 36px delete + gaps leaves ≈90px for the username, which truncates mid-name while the 4px gap between Reset-password and Delete invites mis-taps. Guest PIN rows truncate the entire created/expires sentence to one line on phones (the middle — expiry — is exactly what an admin checks) and simply *omit* the active-device count below `sm`. `VirtualList` (`settings/VirtualList.tsx:23-28,40-64`) positions rows at a *fixed* `rowHeight`, so rows cannot grow/wrap on narrow screens without changing the estimate — the truncation is forced by the fixed heights. Library stat values (`formatDateTime` long strings at `text-lg`) wrap awkwardly in half-width cards.
- **Fix**: Make admin rows two-line cards on coarse/small: in `UsersPage.tsx:339-399` stack controls under the name (`flex-col items-stretch` below `sm`, select `w-full sm:w-32`, actions `gap-2`), raise `VirtualList rowHeight` when coarse (e.g. 64→104 via a `matchMedia("(pointer: coarse)")` const, rendered row `min-h-16`→ matching). Guest pins: allow the date line to wrap to two lines (`whitespace-normal` instead of `truncate` `:338`) and render the device count inline under the label on `<sm` (duplicate the `:345-351` block as `sm:hidden`). Show last-seen dates in short form on phones (`SettingsPage.tsx:278`).
- **Effort**: M
- **Desktop benefit**: no — responsive/coarse variants only; desktop rows keep current density.

### UI-14 — Ingest controls: 20px clear button, 24px "Clear finished", overflowing segmented pill, hidden affordance labels

- **ID**: UI-14
- **Title**: Small/overflowing targets and `hidden sm:` affordance text throughout SearchPanel/JobsPanel
- **Severity**: medium
- **Where**: clear-search × `features/ingest/SearchPanel.tsx:306-317` (`size-5` = 20px, no coarse class), segmented containers `:243-288` vs `:64-71`, results list `max-h-[42vh]` nested scroll `:344`, Download/Preview labels `hidden sm:inline-flex` `:421-431`, In-library badge link `:38-61` (~20px tall pill), `features/ingest/JobsPanel.tsx:336-344` (Clear finished `h-6` = 24px), `:215-226` (dismiss `size-7`), `:56-66` (duplicate-item inline link, ~16px tall), `features/ingest/PlaylistSelect.tsx:31` (fixed `w-48`)
- **Problem**: The clear-search button is a 20px target inside the input — on touch it is nearly impossible to hit without also focusing the field. "Clear finished" is 24px tall. The In-library badge is a ~20px-tall link sitting *beside* the full-row download button, so intending to navigate to the album instead queues a download. On phones the Download/Preview word is `hidden sm:inline-flex`, leaving a bare row whose tap behaviour (download immediately for songs) is invisible. The results pane is a nested `max-h-[42vh]` scroll region inside the page column (`DownloadsPage.tsx:135-139`: search section `shrink-0` + jobs `flex-1`), so on short screens the jobs list is squeezed and touch-scroll direction ambiguity (paginate results vs page) is constant. JobsPanel job cards themselves are fine (labelled `size="sm"` buttons).
- **Fix**: Clear button: `size-5` → `pointer-coarse:size-9` and `right-2`→`right-1` (`SearchPanel.tsx:309`). Badge: `min-h-9 inline-flex items-center px-2.5` (`:39`). Labels: drop `hidden` below `sm` (keep icon+word, shorten to “Get” if width-pressed) (`:422,427`). Segmented: `pointer-coarse:h-11` on containers `:246,269`. Clear finished: remove `h-6`, use `min-h-9` (`JobsPanel.tsx:339`). Dismiss: drop `size-7` override (`:221`, see UI-08). Results: `max-h-[42dvh]` and `overscroll-contain`.
- **Effort**: S
- **Desktop benefit**: no — coarse/small-screen classes only.

### UI-15 — Information that exists only in `title`/tooltip attributes is invisible on touch

- **ID**: UI-15
- **Title**: Scan-error paths/messages, disabled-button reasons, and icon-button meanings rely on hover titles
- **Severity**: medium
- **Where**: `features/admin/LibraryPage.tsx:163-166` (`truncate` + `title={item.path}` / `title={item.message}` — the only way to read a truncated scan error), `features/admin/UsersPage.tsx:366,393` (`title` on disabled select/button), `ui/button.tsx:7` (`disabled:pointer-events-none` — the title can never fire, even on desktop), topbar icon buttons `shell/layout.tsx:101,131,416,425,435,464` (`title=` + `aria-label`, username hidden below `sm` at `:137`); the real Tooltip primitive (`ui/tooltip.tsx:9-30`) is used in production nowhere in the audited area except the demo (`shell/dev-ui.tsx:121-124`, literally labelled “Hover tooltip”)
- **Problem**: On touch there is no hover: a truncated scan-error path on a phone can never be read or copied, the reason a role select/delete button is disabled (“Promote another admin first”, “Cannot delete the last admin”) is undiscoverable, and sighted touch users get icon-only Theme/Account/Right-panel buttons whose only text explanation is the native `title` (the `aria-label` serves screen readers, not sighted users). Disabled `Button`s additionally carry `disabled:pointer-events-none`, so their `title` is dead even with a mouse. The `Tooltip` wrapper itself sets no touch policy: Base tooltips open on focus, so tapping a trigger can leave a tooltip stuck over content until the next tap elsewhere.
- **Fix**: Library errors: on coarse/`max-sm` render `break-all whitespace-normal` instead of `truncate` (or tap-to-expand row) and remove reliance on `title` (`LibraryPage.tsx:163-166`). Disabled reasons: render visible microcopy under the control when `lastAdmin` (e.g. a `text-xs text-muted-foreground` line in the user row, `UsersPage.tsx:355-376`) and drop the dead titles. Account trigger: show the username on coarse pointers too instead of `hidden sm:inline` (`layout.tsx:137`), or keep icon + chevron pattern with a visible label in the menu (already in `MenuLabel` `:140-145`). Tooltip wrapper: pass `delay={0}`-safe defaults is not the issue — explicitly disable on coarse by not rendering `TooltipContent` under `(pointer: coarse)` in `tooltip.tsx` callers, and require an `aria-label` as the accessible name everywhere `title` is used today.
- **Effort**: M
- **Desktop benefit**: yes — visible disabled-reasons and readable scan errors help desktop too.

### UI-16 — Device transfer (Connect picker) is unreachable on phones

- **ID**: UI-16
- **Title**: `DevicePicker` is registered only in the desktop `playerBar` slot, which is `hidden` below `md`
- **Severity**: medium
- **Where**: `features/connect/extension.ts:12-14` (`playerBar: ConnectPlayerBarSlot` only), `features/connect/DevicePicker.tsx:26-118` (the picker itself, menu-based), `shell/layout.tsx:673-687` (player-bar footer `hidden … md:flex`), `:688-695` (mini-player slot contains only the player's `MiniPlayer` — no picker, no command; `grep DevicePicker` finds no other mount, and connect registers no palette command)
- **Problem**: The primary phone use case — send playback from your phone to the speaker/desktop — has no touch path: below 768px (`md`) the whole player-bar footer including the picker is hidden, the mini-player has no device button, and there is no “Transfer playback…” command in the palette (connect registers neither commands nor keybindings). The Fold unfolded inner screen (≳768 CSS px) shows it, so the feature appears/disappears with unfolding. Keyboard users on desktop have the picker; touch users on the outer screen have nothing.
- **Fix**: Smallest complete change: register a palette command in `features/connect/extension.ts` (or `install.ts`) — “Transfer playback to device…” — that opens a `Dialog` (bottom-sheet on small screens per UI-10) listing devices and reusing the `sendFrame({t:"transfer",…})` logic from `DevicePicker.tsx:84-93`. Better long-term: extend the registry with a `miniPlayer`/`nowPlaying` slot for the picker (coordinated with the player owner), keeping the desktop menu as-is.
- **Effort**: M
- **Desktop benefit**: yes — a palette command for transfer is useful with keyboard-only workflows too.

### UI-17 — `backdrop-filter: blur(12px) saturate(1.4)` on every overlay fights scrolling on phones

- **ID**: UI-17
- **Title**: Global `.glass` utility blurs behind dialogs/menus/popovers/toasts/selects/sheets
- **Severity**: medium
- **Where**: `apps/web/src/index.css:53-54` (`--glass-blur: 12px`, `--glass-saturation: 1.4`), `:117-120` (`.glass` utility); applied at `ui/dialog.tsx:24`, `ui/sheet.tsx:11`, `ui/menu.tsx:37`, `ui/popover.tsx:22`, `ui/select.tsx:44`, `ui/context-menu.tsx:18`, `ui/toast.tsx:47`
- **Problem**: Every floating surface re-blurs whatever is behind it on every repaint. A dialog's popup is itself the scroll container (`dialog.tsx:24` `overflow-auto`), so scrolling a form or the album-preview track list forces a full-screen 12px blur+saturate recompute per frame on the phone GPU — a direct contributor to the reported “sluggish” feel, worst on the Fold's high-density inner screen (2152×2076 physical px) and on low-end Android. The translucency also reduces text contrast over busy album art.
- **Fix**: In `index.css` add `@media (pointer: coarse), (width < 40rem) { :root { --glass-blur: 0px; --glass-saturation: 1; } }` (the `glass` background already mixes 72% background colour, so surfaces stay slightly translucent without the filter), or scope the blur to `pointer-fine` only. Keep desktop glass unchanged.
- **Effort**: S
- **Desktop benefit**: yes — removes the most expensive paint effect from all touch laptops/tablets; desktop unchanged.

### UI-18 — Topbar wastes phone width on an always-enabled Forward button, crushing the search trigger

- **ID**: UI-18
- **Title**: Back/Forward are both permanent icon buttons; Forward is never disabled
- **Severity**: medium
- **Where**: `shell/layout.tsx:398-473` (topbar), `:421-439` (back has `disabled={!router.history.canGoBack()}` at `:426`; forward at `:431-439` has no disabled state and no responsive hiding), search trigger `:440-454` (`flex-1 min-w-0 max-w-md`, label truncates), icon cluster `:455-472`
- **Problem**: On a 360px phone the topbar carries hamburger + back + forward + search + right-panel toggle + theme + account: six ~36px icon buttons plus gaps consume ≈255px, leaving the primary search/com­mand entry point ~80px wide showing “Search li…” — users report the app feels cramped before they touch anything. The Forward button is dead weight on touch (Android back gesture replaces Back; there is no forward gesture) and it is enabled-looking even with an empty forward stack, unlike Back.
- **Fix**: Hide Forward on coarse pointers (`pointer-coarse:hidden` on `layout.tsx:431-439`) and disable it properly on fine pointers (`disabled={!router.history.canGoForward()}` if the router exposes it, else track via `useRouterState` history index). Optionally also hide Back on coarse behind the system gesture — keep Back visible: it is the more discoverable affordance. Reclaimed ~42px goes to the search trigger.
- **Effort**: S
- **Desktop benefit**: no — hiding is coarse-only; disabling Forward correctly is a small desktop correctness win.

### UI-19 — Slider touch band is 28px and the thumb 20px — fine adjustments are guesswork under the finger

- **ID**: UI-19
- **Title**: Slider root `py-1.5` + `h-4` control = 28px hit height; thumb `size-3.5`/`pointer-coarse:size-5`
- **Severity**: medium
- **Where**: `apps/web/src/ui/slider.tsx:32,44-48`; in-area usage `features/settings/SettingsPage.tsx:355-374` (crossfade, `step={0.5}`, value label shows only beside the track)
- **Problem**: Total touch height is 6+16+6 = 28px (below the 44px plan target and below the row it sits in), and on coarse pointers the thumb grows only to 20px while staying centred in a 16px control — the user's finger covers the thumb and the track position it is adjusting, with feedback only from the value label up to a thumb-width away. Precise 0.5s crossfade steps over the full row width are effectively hit-or-miss. (The same primitive drives volume/seek elsewhere — fixing it here fixes those too.)
- **Fix**: `slider.tsx:44`: control `pointer-coarse:h-11` (keeps track centred, hit band 44px+ via root padding) and `:48` thumb `pointer-coarse:size-7`. Root `touch-none` (`:32`) already prevents scroll hijacking during drags; keep it.
- **Effort**: S
- **Desktop benefit**: no — coarse-only sizing; mouse precision unchanged.

### UI-20 — Press feedback is an instantaneous global `scale` snap; the planned transition was never added

- **ID**: UI-20
- **Title**: `button:enabled:active { scale: 0.97 }` with no transition anywhere on Button; applies to every native `<button>`
- **Severity**: low
- **Where**: `apps/web/src/index.css:103-105`; `ui/button.tsx:7-23` (no `transition-[box-shadow,scale]`, no `will-change` despite `plan/web-ui.md:12`); also hits native buttons such as palette rows `shell/command-palette.tsx:286-310`, right-panel tabs `shell/layout.tsx:319-336`
- **Problem**: The plan specifies pressed-scale “using `transition-[box-shadow,scale]` and `will-change` only on enabled buttons”, but no transition property exists on the primitive — the global rule snaps every button (including virtualized palette rows, which combine `transform: translateY` with the independent `scale` property) to 97% on pointer-down and back on release with zero easing. On touch this reads as a flicker/jump rather than press feedback, contributing to the “not touch-friendly” feel; there is no `active:` background/dim state on ghost buttons either (only `hover:`, which touch rarely shows).
- **Fix**: In `button.tsx:7` add `transition-[box-shadow,scale] duration-100 active:scale-[0.97]` and remove/neutralise the global rule in `index.css:103-105` (or add `transition: scale 100ms` there — but scoping to the primitive also stops palette/tab buttons from scaling unexpectedly). Keep `prefers-reduced-motion` behaviour (already handled globally, `index.css:126-132`).
- **Effort**: S
- **Desktop benefit**: yes — press feedback becomes smooth for mouse users too.

### UI-21 — Popover/Select/Menu popups set minimums but no viewport maximums

- **ID**: UI-21
- **Title**: `min-w-44`/`min-w-40` with no `max-w-[calc(100dvw-…)]` and select `max-h-72` in `px`, not `dvh`
- **Severity**: low
- **Where**: `ui/menu.tsx:33-40`, `ui/popover.tsx:18-25`, `ui/select.tsx:40-47` (`max-h-72 min-w-40`), `ui/context-menu.tsx:14-21`; long-content callers `features/ingest/PlaylistSelect.tsx:34-41` (playlist names), `features/connect/DevicePicker.tsx:65-114` (device names, `truncate` at `:96` relies on a constrained popup width)
- **Problem**: The wrappers constrain nothing against the viewport: popup width comes from content (`min-w-*` only), so a long playlist/device name either stretches the popup toward the screen edge or relies entirely on Base UI's collision handling keeping it usable; `truncate` inside a shrink-to-fit popup has no definite width to truncate against. `SelectContent`'s `max-h-72` (288px) is also a large fraction of a landscape phone's height, and with the keyboard open (UI-02) the popup can extend behind it. Verified absence in code; actual overflow depends on Base's built-in shifting, which the wrappers neither configure nor bound.
- **Fix**: Add to the three popups: `max-w-[calc(100dvw-1rem)]`; select popup `max-h-[min(18rem,55dvh)]` instead of `max-h-72`; menu item text spans already `min-w-0 truncate` — with the max-width bound they will finally truncate predictably.
- **Effort**: S
- **Desktop benefit**: yes — popups stop exceeding small/zoomed desktop windows too.

### UI-22 — Shortcut help has no touch entry point except through the palette

- **ID**: UI-22
- **Title**: “Show keyboard shortcuts” is bound to `?` and a palette command only; no visible button anywhere
- **Severity**: low
- **Where**: `shell/layout.tsx:583-591,638-644` (command `shell.shortcuts` + `?` keybinding are the only `setHelpOpen(true)` callers — grep-verified), `shell/shortcut-help.tsx:24-77` (the sheet), account menu `shell/layout.tsx:121-154` (contains only “Log out”)
- **Problem**: On touch there is no `?` key: the help sheet is reachable only by opening search and typing “keyboard shortcuts” — undiscoverable for the exact users (new, on phones) who need to learn what the gestures/buttons do. This is the one keyboard-only feature in the audited area without a visible equivalent: palette (`Ctrl+K`/`/`) has the topbar search button (`layout.tsx:440-454`), downloads (`d`, `IngestHost.tsx:70-76`) has its nav item, settings/admin commands have sidebar/drawer links. Conversely, the help sheet lists player keys (`p`, `>`, `f`, `b`, `x`, `z`, `e`) that are meaningless on touch-only devices and crowd out the genuinely useful global entries.
- **Fix**: Add a “Keyboard shortcuts” `MenuItem` (with `Kbd` `?` hint on fine pointers) to `AccountMenu` (`layout.tsx:147-150` area) calling `setHelpOpen(true)`; on coarse pointers the help sheet can additionally surface a short “gestures & buttons” section… minimal version: the menu item alone restores parity.
- **Effort**: S
- **Desktop benefit**: yes — discoverable help entry benefits keyboard-first desktop users too.

### UI-23 — ContextMenu wrapper/demo assumes a right mouse button; no long-press affordance

- **ID**: UI-23
- **Title**: `ContextMenuTrigger` is a bare re-export; the only in-area usage is the dev demo labelled “Right click here”
- **Severity**: low
- **Where**: `ui/context-menu.tsx:5-6,8-26`, `shell/dev-ui.tsx:104-113` (`h-8` trigger, text “Right click here”)
- **Problem**: The wrapper adds no touch handling of its own — opening depends entirely on the platform firing `contextmenu`. Android Chrome usually does on long-press; iOS Safari long-press instead shows selection/callout behaviour unless the page opts in, so any future/iOS usage of this primitive silently has no trigger, and there is no visual affordance (hint, “…” button pattern) teaching the gesture. (Confirmed callers elsewhere compensate with visible Actions buttons — e.g. the library's `showContextMenuAt` helper dispatches a synthetic `contextmenu` — but the primitive itself neither provides nor documents that pattern, and its demo is desktop-only copy.)
- **Fix**: In `ui/context-menu.tsx`, wrap `ContextMenuTrigger` with a 500ms long-press `pointerdown` timer (pointerType touch only, cancel on move/up/leave) that dispatches the same synthetic `contextmenu` MouseEvent the library helper uses, and set `[-webkit-touch-callout:none]`+`select-none` on the trigger. Update the dev-ui demo label to “Right-click or long-press here” and give the demo trigger `pointer-coarse:h-9`.
- **Effort**: M
- **Desktop benefit**: no — touch-trigger addition only; right-click unchanged.

### UI-24 — `prefers-reduced-motion` globally kills the spinner and skeleton animations

- **ID**: UI-24
- **Title**: Blanket `animation-iteration-count: 1 !important` stops `animate-spin`/`animate-pulse` after one frame
- **Severity**: low
- **Where**: `apps/web/src/index.css:126-132`; `ui/spinner.tsx:14` (`animate-spin`), `ui/skeleton.tsx:8` (`animate-pulse`); spinners are the loading affordance throughout admin/settings/ingest (e.g. `SettingsPage.tsx:247`, `UsersPage.tsx:322`)
- **Problem**: The reduced-motion block sets every animation to `0.01ms × 1 iteration`. For `animate-spin` that freezes `Loader2` at its final keyframe — a static partial arc indistinguishable from a decorative icon — and for `animate-pulse` the skeleton ends at full opacity, looking like a solid placeholder card. Users who enabled reduced motion (disproportionately touch/vestibular-sensitive users) lose all progress indication on exactly the slow networks where phones need it most. Everything else (sheet/dialog transitions — there are barely any, see UI-20) is correctly neutralised.
- **Fix**: Exempt loading indicators in `index.css:126-132`: after the blanket rule, re-assert `@keyframes`-driven but gentle motion for `[data-slot="spinner"]` (slow 2s linear spin) and reduce skeleton pulse to a static muted block *plus* `aria-busy`… simplest: `.animate-spin { animation: spin 1.6s linear infinite; }` inside the reduced-motion block and leave skeleton static-but-labelled; spinners already carry `role="status"`/`aria-label="Loading"` (`spinner.tsx:13-14`).
- **Effort**: S
- **Desktop benefit**: yes — reduced-motion desktop users keep loading feedback too.

---

Verified in code but *not* findings (checked and OK): palette Ctrl+K has a visible topbar touch trigger (`layout.tsx:440-454`); guest PIN field has `inputMode="numeric"` + `one-time-code` (`auth-pages.tsx:196-197`); login/settings password fields carry correct `autoComplete` tokens (`auth-pages.tsx:93,108`, `SettingsPage.tsx:145,157`); body text is 16px on phones (`index.css:92`); reduced-motion is respected globally (`index.css:126-132`); the Fold inner screen (≳1024 CSS px) correctly gets the docked right panel and desktop player bar via existing breakpoints (`layout.tsx:349,362-369,673-687`).
