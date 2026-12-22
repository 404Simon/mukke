# mukke

Self-hosted music server with a web app and an Android app.

- Downloads from YouTube Music or any URL yt-dlp supports, and accepts uploads.
- Tags files from MusicBrainz and adds cover art, synced lyrics and ReplayGain.
- Plays gapless, and can loop a song endlessly in Eternal Jukebox mode.
- Moves playback between your devices with Connect.
- Keeps tracks, albums and playlists on your phone for offline play in the [Android app](apps/android).

## Run

Copy [docker/compose.example.yml](docker/compose.example.yml), then set the public URL, the admin login and the network. The server listens on port 4747. It reads the admin login only while the database has no users.

Back up `/music` and `/data/backup/mukke.db`. The server writes that database copy every night at 03:30.

## Develop

```sh
just setup
just dev
```

Open http://localhost:5173 and log in as `dev` with password `dev`. Run `just check` before you push, and `just` to list the other commands.

`just android` tests the Android app and builds `apps/android/app/build/outputs/apk/release/app-release.apk`. It needs JDK 21, the Android SDK with NDK 28.2.13676358, `cargo-ndk` and the Rust targets `aarch64-linux-android`, `armv7-linux-androideabi` and `x86_64-linux-android`. Builds are signed with the debug key unless `apps/android/keystore.properties` sets `storeFile`, `storePassword`, `keyAlias` and `keyPassword`.
