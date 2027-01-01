# Deployment

## Server

You need Docker with Compose, and a reverse proxy that serves HTTPS and shares a Docker network with mukke.

1. Create a folder with two subfolders. The container runs as user 1000 and must own both:

   ```sh
   mkdir -p mukke/data mukke/music && cd mukke
   sudo chown 1000:1000 data music
   ```

2. Download [compose.yml](../docker/compose.yml):

   ```sh
   curl -fLO https://raw.githubusercontent.com/404Simon/mukke/main/docker/compose.yml
   ```

3. Write the settings to `.env`, with your own domain and the name of your proxy's Docker network:

   ```sh
   cat > .env <<END
   MUKKE_PUBLIC_URL=https://music.example.org
   MUKKE_PROXY_NETWORK=pangolin
   MUKKE_ADMIN_USERNAME=admin
   MUKKE_ADMIN_PASSWORD=$(openssl rand -hex 16)
   END
   chmod 600 .env
   ```

4. Start mukke:

   ```sh
   docker compose up -d
   ```

5. Point your proxy at `http://mukke:4747`, open your domain and log in with the username and password from `.env`. Login needs HTTPS.

The server reads the admin login only while the database has no users. Changing `.env` later does not change the password.

The apps can send custom HTTP headers, so you don't have to disable authentication in a reverse proxy like Pangolin. Add them on the login screen or with `mukke login -H 'Name: value'`.

## Storage limits

Songs a user adds count towards their quota of 25 GB. Admins have no quota. Uploads and imports stop for everyone when less than 5 GB of disk space is free. To change the limits, run:

```sh
cat >> .env <<END
MUKKE_USER_QUOTA_GB=50
MUKKE_MIN_FREE_DISK_GB=10
END
docker compose up -d
```

## Update

```sh
docker compose pull && docker compose up -d
```

The `latest` tag is the newest release and `edge` is the newest commit on `main`. Tags such as `0.4` and `0.4.0` pin a version.

## Back up

Back up `music` and `data/backup/mukke.db`. The server writes that database copy every night at 03:30.

## Similar songs

Radios, autoplay, similar songs and Discover need the analyser, a second container that listens to every track once. On the CPU it takes about 15 seconds per track.

```sh
mkdir models && sudo chown 1000:1000 models
cat >> .env <<END
COMPOSE_PROFILES=similar
MUKKE_ANALYSER_URL=http://analyser:8000
END
docker compose up -d
```

To run the analyser on an NVIDIA GPU with at least 4 GB, install the [NVIDIA Container Toolkit](https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/install-guide.html), then add [compose.gpu.yml](../docker/compose.gpu.yml):

```sh
curl -fLO https://raw.githubusercontent.com/404Simon/mukke/main/docker/compose.gpu.yml
echo COMPOSE_FILE=compose.yml:compose.gpu.yml >> .env
docker compose up -d
```

The first start downloads the 1.3 GB [MuQ-MuLan](https://huggingface.co/OpenMuQ/MuQ-MuLan-large) model. mukke starts after the download. The model's license allows non-commercial use only.

Discover suggests new songs once a day based on likes and plays. Candidates come from YouTube Music, and mukke listens to a preview of each one before suggesting it.

## Monitoring

mukke can export Prometheus metrics on a separate port. It is off by default and has no login, so don't publish the port or point your proxy at it. To turn it on, run:

```sh
echo MUKKE_METRICS_BIND=0.0.0.0:4748 >> .env
docker compose up -d
```

Put Prometheus in the same Docker network as mukke and add:

```yaml
scrape_configs:
  - job_name: mukke
    static_configs:
      - targets: [mukke:4748]
```

Then import [mukke.json](../docker/monitoring/dashboards/mukke.json) into Grafana.

## Linux desktop app

`mukke` plays music in the background and `mukke-desktop` is its window. Closing the window does not stop the music.

The packages are for x86_64. mukke updates together with your system. On Arch, that needs an AUR helper such as `yay`.

### Debian 12, Ubuntu 24.04 or newer

```sh
sudo curl -fsSLo /usr/share/keyrings/mukke-archive-keyring.gpg https://404simon.github.io/mukke/mukke-archive-keyring.gpg
sudo curl -fsSLo /etc/apt/sources.list.d/mukke.sources https://404simon.github.io/mukke/mukke.sources
sudo apt update && sudo apt install mukke
```

### Fedora 44 or newer

```sh
sudo dnf config-manager addrepo --from-repofile=https://404simon.github.io/mukke/mukke.repo
sudo dnf install mukke
```

### Arch

Install [mukke-bin](https://aur.archlinux.org/packages/mukke-bin) from the AUR:

```sh
yay -S mukke-bin
```

### Nix

Add the flake to your inputs:

```nix
inputs.mukke.url = "github:404Simon/mukke";
```

Then import `mukke.nixosModules.default` in NixOS or `mukke.homeModules.default` in Home Manager. The module installs both programs and starts the player when you log in. `nix flake update mukke` gets the newest release.

Without either:

```sh
nix profile install github:404Simon/mukke
```

### Other distributions

Download the archive from the [latest release](https://github.com/404Simon/mukke/releases/latest). It needs ALSA, Vulkan and PipeWire or PulseAudio. In the unpacked folder, run:

```sh
sudo install -Dt /usr/local/bin mukke mukke-desktop
sudo install -Dm644 -t /usr/local/share/applications mukke.desktop
sudo install -Dm644 -t /usr/local/share/icons/hicolor/scalable/apps mukke.svg
sudo install -Dm644 -t /usr/local/lib/systemd/user mukke.service
```

### Start with your session

Both programs start the player when it isn't running. To start it when you log in, run:

```sh
systemctl --user enable --now mukke
```
