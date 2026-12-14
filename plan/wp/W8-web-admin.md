# W8: Settings and admin UI

## Owns

`apps/web/src/features/{settings,admin}/**`, `apps/web/src/routes/_app/{settings,admin}*`.

## Depends on

W1, S1, S2.

## Decisions

- Browser-only settings live in localStorage: `mukke-theme` (W1), `mukke-replaygain`, `mukke-crossfade`, `mukke-eternal-threshold`, and `mukke-device-name`.
- Audio settings apply through `PlayerController`'s `setReplayGain`, `setCrossfade` and `setEternalOptions` setters on startup, on controller swap and on change.
- The guest PIN QR code encodes `window.location.origin` + `/guest?pin=<pin>`, and is rendered with the `uqr` package inside the lazy guest-PIN chunk.

## Tasks

1. Settings for every user: theme, ReplayGain mode (track, album, auto, off), crossfade length, eternal threshold, the device name for this browser, change password, and the list of devices with "log out" for each.
2. Settings that only affect one browser live in localStorage. Nothing in v1 needs server-side preferences.
3. Admin users page: create, reset password, change role, delete. Prevent deleting the last admin in the UI as well.
4. Admin guest PINs page: create a PIN with a label and an expiry (1 day, 7 days, 30 days, never). Show the new PIN once in large digits with a copy button and a QR code of `<public url>/guest?pin=<pin>`. List PINs with their active devices and a revoke action.
5. Admin library page: scan status from `GET /admin/scan` and `scan` frames, a "rescan" and a "full rescan" button, and the list of scan errors.
6. Admin pages appear only for admins. Guests see only theme and the device name.

## Acceptance

- Playwright: create a user, log in as them in a second context, create a guest PIN, log in with it, revoke it and see the guest logged out.

## Verify

`scripts/wp-check W8` passes.
