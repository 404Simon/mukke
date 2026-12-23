# mukke

Self-hosted music server with a web app and an Android app.

- Downloads from YouTube Music or any URL yt-dlp supports, and accepts uploads.
- Keeps your public SoundCloud likes in sync.
- Tags files from MusicBrainz and adds cover art, synced lyrics and ReplayGain.
- Plays gapless, and can loop a song endlessly in Eternal Jukebox mode.
- Moves playback between your devices with Connect.
- Plays radios of songs that sound alike, judged by the audio itself.
- Keeps tracks, albums and playlists on your phone for offline play in the [Android app](apps/android).

## Run

You need Docker with Compose, and a reverse proxy that serves HTTPS and shares a Docker network with mukke.

1. Create a folder with two subfolders. The container runs as user 1000 and must own both:

   ```sh
   mkdir -p mukke/data mukke/music && cd mukke
   sudo chown 1000:1000 data music
   ```

2. Copy [docker/compose.yml](docker/compose.yml) into the folder. If your proxy's network is not called `pangolin`, change the name in both places.

3. Write the settings to `.env`, with your own domain:

   ```sh
   cat > .env <<END
   MUKKE_PUBLIC_URL=https://music.example.org
   MUKKE_ADMIN_USERNAME=admin
   MUKKE_ADMIN_PASSWORD=$(openssl rand -hex 16)
   END
   chmod 600 .env
   ```

4. Start mukke:

   ```sh
   docker compose up -d
   ```

5. Point your proxy at `http://mukke:4747`. Open your domain and log in with the username and password from `.env`. Login needs HTTPS.

The server reads the admin login only while the database has no users. Changing `.env` later does not change the password.

To update, run `docker compose pull && docker compose up -d`. The `latest` tag is the newest release and `edge` is the newest commit on `main`. Tags such as `0.1` and `0.1.0` pin a version.

Back up `/music` and `/data/backup/mukke.db`. The server writes that database copy every night at 03:30.

## Android

Download the APK from the [latest release](https://github.com/404Simon/mukke/releases/latest). It needs Android 8 or newer.

## Similar songs

Radios, autoplay and the similar songs list need the analyser, a second container that listens to every track once. It uses an NVIDIA GPU with at least 4 GB through the [NVIDIA Container Toolkit](https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/install-guide.html). Without a GPU, remove `deploy` from the service: it then takes about 15 seconds per track.

```sh
mkdir models && sudo chown 1000:1000 models
cat >> .env <<END
COMPOSE_PROFILES=similar
MUKKE_ANALYSER_URL=http://analyser:8000
END
docker compose up -d
```

The first start downloads the 1.3 GB [MuQ-MuLan](https://huggingface.co/OpenMuQ/MuQ-MuLan-large) model. Its license allows non-commercial use only.

The analyser also powers Discover, which suggests new songs once a day based on likes and plays. Candidates come from YouTube Music, and mukke listens to a preview of each one before suggesting it. For more candidates, create a [Last.fm API key](https://www.last.fm/api/account/create) and set it as `MUKKE_LASTFM_API_KEY` in `.env`.

## Develop

```sh
just setup
just dev
```

Open http://localhost:5173 and log in as `dev` with password `dev`. Run `just check` before you push, and `just` to list the other commands.

`just android` tests the Android app and builds `apps/android/app/build/outputs/apk/release/app-release.apk`. It needs JDK 21, the Android SDK with NDK 28.2.13676358, `cargo-ndk` and the Rust targets `aarch64-linux-android`, `armv7-linux-androideabi` and `x86_64-linux-android`. Builds are signed with the debug key unless `apps/android/keystore.properties` sets `storeFile`, `storePassword`, `keyAlias` and `keyPassword`.

## Release

The server, the web app and the Android app share the version in `Cargo.toml`. [release-please](https://github.com/googleapis/release-please) derives the next version from the commit messages and keeps a release pull request open. Before 1.0, `feat` and breaking changes bump the minor version and `fix` bumps the patch version.

Merging the release pull request tags the commit, publishes the Docker images and attaches the signed APK to the GitHub release.

## License

[MIT](LICENSE)
