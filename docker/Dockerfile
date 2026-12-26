# syntax=docker/dockerfile:1

FROM lukemathwalker/cargo-chef:latest-rust-1.100.1-slim-trixie@sha256:155d5eaab858c31da5cb7eb8fcd7f14c9efd084c60f47b46708eb0a13a5b75fe AS rust
WORKDIR /src

FROM rust AS wasm
RUN rustup target add wasm32-unknown-unknown
ADD --checksum=sha256:2de6f571dc0dcaa5e141930310b2ac63be16d93712f74897c110399a16203adf --unpack=true \
    https://github.com/wasm-bindgen/wasm-pack/releases/download/v0.15.2/wasm-pack-v0.15.2-x86_64-unknown-linux-musl.tar.gz /opt
COPY Cargo.toml Cargo.lock ./
COPY crates/auto-dj crates/auto-dj
COPY crates/eternal-wasm crates/eternal-wasm
RUN /opt/wasm-pack-v0.15.2-x86_64-unknown-linux-musl/wasm-pack build crates/eternal-wasm --release --target web --out-dir /out

FROM node:26-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e AS web
RUN npm install -g pnpm@10.28.0
WORKDIR /src/apps/web
COPY apps/web/package.json apps/web/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY openapi.json /src/
COPY apps/web ./
COPY --from=wasm /out src/audio/eternal/pkg
RUN pnpm gen:api && pnpm build

FROM rust AS recipe
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN cargo chef prepare

FROM rust AS server
RUN apt-get update \
    && apt-get install -y --no-install-recommends cmake g++ make \
    && rm -rf /var/lib/apt/lists/*
ENV CARGO_PROFILE_RELEASE_STRIP=true SQLX_OFFLINE=true
COPY --from=recipe /src/recipe.json ./
RUN cargo chef cook --release --locked --package mukke-server --features embed-web
COPY Cargo.toml Cargo.lock ./
COPY .sqlx .sqlx
COPY crates crates
COPY --from=web /src/apps/web/dist apps/web/dist
ARG MUKKE_COMMIT=unknown
RUN MUKKE_COMMIT=$MUKKE_COMMIT cargo build --release --locked --package mukke-server --features embed-web

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979 AS ffmpeg
RUN apt-get update \
    && apt-get install -y --no-install-recommends gcc libc6-dev libopus-dev make nasm pkg-config \
    && rm -rf /var/lib/apt/lists/*
ADD --checksum=sha256:8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac --unpack=true \
    https://ffmpeg.org/releases/ffmpeg-8.1.4.tar.xz /src
WORKDIR /src/ffmpeg-8.1.4
RUN ./configure \
        --disable-autodetect \
        --disable-debug \
        --disable-doc \
        --disable-everything \
        --disable-network \
        --disable-ffplay \
        --disable-ffprobe \
        --enable-libopus \
        --enable-protocol=file,pipe \
        --enable-encoder=libopus,pcm_s16le \
        --enable-decoder=aac,alac,flac,mp3,mp3float,opus,pcm_f32le,pcm_s16le,pcm_s24le,pcm_s32le,vorbis \
        --enable-demuxer=aac,flac,matroska,mov,mp3,ogg,wav \
        --enable-muxer=ipod,matroska,mov,mp4,ogg,opus,pcm_s16le,webm \
        --enable-parser=aac,flac,mpegaudio,opus,vorbis \
        --enable-filter=aformat,anull,aresample,format \
    && make -j"$(nproc)" ffmpeg

FROM scratch AS rsgain
ADD --checksum=sha256:4939de3b2022a50edc0751343b10a791ea8c1c9ca6505012f21413bf8de365a0 --unpack=true \
    https://github.com/complexlogic/rsgain/releases/download/v3.8/rsgain-3.8-Linux.tar.xz /

FROM ghcr.io/astral-sh/uv:0.14.0@sha256:63f073253f2826c7776cfd6072c08003422c4ada0ed87c7edc734ad2358f2c7f AS uv

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979 AS base
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl libopus0 libstdc++6 procps python3 quickjs \
    && rm -rf /var/lib/apt/lists/*

FROM base AS venv
COPY --from=uv /uv /usr/local/bin/
WORKDIR /src
COPY tools/ytm-search/pyproject.toml tools/ytm-search/uv.lock ./
RUN UV_PROJECT_ENVIRONMENT=/opt/venv uv sync --frozen --no-cache --compile-bytecode --python /usr/bin/python3

FROM base
RUN useradd --uid 1000 --create-home --shell /usr/sbin/nologin mukke \
    && install -d -o mukke -g mukke /data /music /opt/yt-dlp \
    && echo '--js-runtimes quickjs' > /etc/yt-dlp.conf
ENV PATH=/opt/venv/bin:$PATH:/opt/yt-dlp
ADD --checksum=sha256:64dc23fcd1838b1c085d20b4e60c63add7d8847f93348f58f28dc91ddf9a07cf --chown=mukke:mukke --chmod=755 \
    https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp /opt/yt-dlp/
COPY --from=venv /opt/venv /opt/venv
COPY --from=rsgain /rsgain-3.8-Linux/rsgain /usr/local/bin/
COPY --from=ffmpeg /src/ffmpeg-8.1.4/ffmpeg /usr/local/bin/
COPY tools/ytm-search/ytm-search /usr/local/bin/
COPY --from=server /src/target/release/mukke-server /usr/local/bin/
USER mukke
EXPOSE 4747
HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD ["curl", "-fsS", "http://127.0.0.1:4747/api/v1/healthz"]
CMD ["mukke-server", "serve"]
