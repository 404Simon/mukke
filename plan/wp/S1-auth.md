# S1: Auth, users, devices, guest PINs

## Owns

`crates/mukke-server/src/auth/**` except `extract.rs`, `crates/mukke-server/tests/it/auth.rs`, migrations 0100 to 0199.

## Depends on

WP0. It uses the token helpers in `auth/extract.rs`.

## Decisions

- 2026-12-14: Startup work runs from `auth::start(state)`, called by `app::start` in `main.rs` and `TestApp::spawn`; handlers get the direct peer through `ConnectInfo<SocketAddr>` for the trusted-proxy check.

## Tasks

1. Admin bootstrap: on start, if `users` is empty and `MUKKE_ADMIN_USERNAME` and `MUKKE_ADMIN_PASSWORD` are set, create that admin. Log a warning if the table is empty and the variables are missing.
2. Password hashing with argon2id using the defaults of the `argon2` crate. Run it in `spawn_blocking`. Minimum password length 10.
3. `POST /auth/login`: check the credentials, create a device, return the token in the body or in the cookie for `client: "web"`. The cookie has `Max-Age` of 400 days, `Path=/`, `HttpOnly`, `SameSite=Lax`, and `Secure` unless `MUKKE_COOKIE_SECURE=false`. A wrong username and a wrong password take the same time and return the same error.
4. `POST /auth/guest`: find the PIN through `pin_lookup` (HMAC-SHA256 with a server secret stored in `settings` under `pin_secret`, created on first use), check it against `pin_hash`, reject revoked or expired PINs, create a guest device whose `expires_at` equals the PIN's.
5. Rate limits from architecture.md for both login routes, keyed by the client IP. Respect `MUKKE_TRUSTED_PROXIES`. Answer 429 with `Retry-After`.
6. `POST /auth/logout`, `GET /auth/me`, `GET /auth/devices`, `DELETE /auth/devices/{id}`, `POST /auth/password`.
7. Admin routes for users and guest PINs from api.md. PINs are 8 random digits, generated from the OS random source. Never store or log the PIN in clear text.
8. Publish `Event::DeviceRevoked` when a device is deleted and `Event::GuestPinRevoked` when a PIN is revoked, so S7 can close their sockets.
9. An hourly task deletes expired guest devices.

## Acceptance

- Integration tests cover: login with the cookie and with the token, wrong password, rate limit, guest login, guest calling a user route (403), PIN revocation logging out its devices, deleting the last admin (409), password change.
- No route in this module leaks whether a username exists.

## Verify

`scripts/wp-check S1` passes.
