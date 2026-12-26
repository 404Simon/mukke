# mukke

Self-hosted music server with a web app, an Android app and a Linux desktop app.

![Home screen of the desktop app](docs/images/desktop.webp)

<p align="center">
  <img src="docs/images/android-home.webp" width="30%" alt="Home screen of the Android app">
  <img src="docs/images/android-album.webp" width="30%" alt="Album in the Android app">
  <img src="docs/images/android-player.webp" width="30%" alt="Player in the Android app">
</p>

- Imports audio from URLs through yt-dlp, and accepts uploads.
- Keeps your public SoundCloud likes in sync.
- Tags files from MusicBrainz and adds cover art, synced lyrics and ReplayGain.
- Plays gapless, and can loop a song endlessly in Eternal Jukebox mode.
- Mixes songs like a DJ in the web player: beat matched blends, filters, echoes and drops, or take the crossfader yourself.
- Moves playback between your devices.
- Plays radios of songs that sound alike, judged by the audio itself.
- Downloads songs to your phone or computer for offline play.

Only download music you have the right to copy.

## Install

1. Set up the server with Docker: [docs/deployment.md](docs/deployment.md).
2. Open your domain in a browser, or get an app:
   - **Android 8 or newer:** install the APK from the [latest release](https://github.com/404Simon/mukke/releases/latest).
   - **Linux:** [packages](docs/deployment.md#linux-desktop-app) for Debian, Ubuntu, Fedora and Nix, and an archive for other distributions.

## Command line

The desktop app includes the `mukke` command. It controls whichever device is playing.

```sh
mukke login https://music.example.org
mukke play --album first light
mukke toggle
mukke queue --next harbor lights
mukke volume +5
mukke transfer                  # move playback to this computer
mukke download --playlist gym   # keep it for offline play
mukke status --json --follow    # for status bars
```

`mukke help` lists all commands. Media keys and `playerctl` work too.

## Develop

See [docs/development.md](docs/development.md).

## License

[MIT](LICENSE)
