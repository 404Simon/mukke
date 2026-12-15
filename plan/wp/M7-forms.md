# M7: Forms, admin, settings, downloads, auth

## Owns

`apps/web/src/features/admin/**`, `apps/web/src/features/settings/**`, `apps/web/src/features/ingest/**`, `apps/web/src/shell/auth-pages.tsx`, `apps/web/src/shell/dev-ui.tsx`, `apps/web/e2e/admin*`, `apps/web/e2e/ingest*`.

## Depends on

M0. M1 changes the primitives these pages use (sizes, bottom-sheet dialogs); do not restyle primitives locally.

## Tasks

1. **Remove local size overrides** (UI-08, UI-14). Delete `size-5`/`size-6`/`size-7`/`h-6` and every `pointer-coarse:` class on `Button`s and native buttons in owned files, so the primitive sizes apply. Native buttons that stay native get `min-h-(--control-h)` and the centred `after:min-h-(--hit) after:min-w-(--hit)` hit area. Segmented controls in `SearchPanel.tsx`: container `h-[calc(var(--control-h)+8px)]`, buttons `h-(--control-h)`.
2. **Auth pages** (UI-04). `auth-pages.tsx` and `dev-ui.tsx`: page wrapper `min-h-dvh overflow-y-auto py-6` instead of `min-h-screen`. Guest page: the PIN input keeps `inputMode="numeric"` and `autoComplete="one-time-code"` but loses `autoFocus`; keypad buttons `h-14 text-lg`.
3. **Keyboard attributes** (UI-11). Login username `autoCapitalize="none" autoCorrect="off" spellCheck={false} enterKeyHint="next"`, password `enterKeyHint="go"`. Ingest search `type="search" enterKeyHint="search" autoCapitalize="none" autoComplete="off"`; URL field `type="url" inputMode="url" enterKeyHint="go" autoCapitalize="none" autoCorrect="off"`. Usernames, device names and PIN labels `autoCapitalize="none" enterKeyHint="done"`. Eternal threshold `type="text" inputMode="decimal"`.
4. **Autofocus in dialogs** (UI-02). Remove `autoFocus` from inputs in dialogs (create user, reset password, new PIN). Base UI focuses the popup.
5. **Passwords** (UI-12). New `features/settings/PasswordInput.tsx` wrapping `Input` with an Eye/EyeOff toggle button inside the field (`aria-label` "Show password"/"Hide password", `aria-pressed`). Use it for login, change password and reset password (export from settings, import in `auth-pages.tsx` and `UsersPage.tsx`). Settings change-password form and admin reset dialog get a hidden `<input type="text" autoComplete="username" value={name} readOnly hidden>`.
6. **Admin and settings rows** (UI-13). Below `sm` rows become two-line cards: Users: name on the first line, role select (`w-full`) and actions on the second, `gap-2`; Guest PINs: date line wraps (`whitespace-normal`, no `truncate`), active-device count shown on phones. Row heights for their `VirtualList`: `cssPx("--row-h", 48) + 48` below `sm` (read once via `useMediaQuery("(width < 40rem)")`), today's values above.
7. **No information only in `title`** (UI-15). Library scan errors: `break-all whitespace-normal` instead of `truncate`. Disabled role select and delete button for the last admin: a visible `text-xs text-muted-foreground` reason under the row, drop the dead `title`.
8. **Ingest layout** (UI-14). Results list `max-h-[42dvh] overscroll-contain`. Download and Preview labels visible at every width. "In library" badge `min-h-(--control-h) inline-flex items-center px-2.5`. `PlaylistSelect` `w-full sm:w-48`.
9. **Upload progress** (PERF-20). One `set` per progress event updating all files of that XHR, throttled to one per 100 ms.

## Acceptance

- Phone viewport: login page scrolls with the keyboard-sized viewport (set height 500); guest keypad buttons ≥ 56 px; reset-password dialog opens as a bottom sheet and its submit button is visible; a user row shows the full username and the role select on its own line.
- `grep -rn "pointer-coarse\|autoFocus" ` over owned files finds only the login username `autoFocus`.
- Existing `e2e/admin` and `e2e/ingest` pass.

## Verify

`python3 scripts/wp-check M7` passes.
