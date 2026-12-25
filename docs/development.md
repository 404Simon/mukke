# Development

```sh
just setup
just dev
```

Open http://localhost:5173 and log in as `dev` with password `dev`. Run `just check` before you push, and `just` to list the other commands.

## Android

`just android` tests the app and builds `apps/android/app/build/outputs/apk/release/app-release.apk`. It needs:

- JDK 21
- the Android SDK with NDK 28.2.13676358
- `cargo-ndk`
- the Rust targets `aarch64-linux-android`, `armv7-linux-androideabi` and `x86_64-linux-android`

Builds are signed with the debug key unless `apps/android/keystore.properties` sets `storeFile`, `storePassword`, `keyAlias` and `keyPassword`.

## Desktop

`just desktop` tests the app and builds it in `apps/desktop/target/release`. It needs `pkg-config`, `cmake` and the ALSA headers.

To run a second player with its own login, set `MUKKE_SOCKET`, `MUKKE_DATA_DIR` and `MUKKE_CACHE_DIR`.
