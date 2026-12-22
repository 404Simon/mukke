# mukke

Self-hosted music server with a web app.

- Downloads from YouTube Music or any URL yt-dlp supports, and accepts uploads.
- Tags files from MusicBrainz and adds cover art, synced lyrics and ReplayGain.
- Plays gapless, and can loop a song endlessly in Eternal Jukebox mode.
- Moves playback between your devices with Connect.

## Run

Copy [docker/compose.example.yml](docker/compose.example.yml), then set the public URL, the admin login and the network. The server listens on port 4747. It reads the admin login only while the database has no users.

Back up `/music` and `/data/backup/mukke.db`. The server writes that database copy every night at 03:30.

## Develop

```sh
just setup
just dev
```

Open http://localhost:5173 and log in as `dev` with password `dev`. Run `just check` before you push, and `just` to list the other commands.
