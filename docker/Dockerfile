# syntax=docker/dockerfile:1

FROM rust:1.100.1-bookworm AS wasm
RUN rustup target add wasm32-unknown-unknown \
    && curl -fsSL https://github.com/rustwasm/wasm-pack/releases/download/v0.15.0/wasm-pack-v0.15.0-x86_64-unknown-linux-musl.tar.gz \
    | tar -xz -C /tmp \
    && mv /tmp/wasm-pack-v0.15.0-x86_64-unknown-linux-musl/wasm-pack /usr/local/bin/
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN wasm-pack build crates/eternal-wasm --release --target web --out-dir /out/pkg

FROM node:22-bookworm-slim AS web
RUN npm install -g pnpm@10.28.0
WORKDIR /src
COPY openapi.json ./
COPY apps/web/package.json apps/web/pnpm-lock.yaml ./apps/web/
RUN pnpm -C apps/web install --frozen-lockfile
COPY apps/web/index.html apps/web/vite.config.ts apps/web/tsconfig.json apps/web/tsconfig.node.json apps/web/vitest.config.ts apps/web/playwright.config.ts ./apps/web/
COPY apps/web/public ./apps/web/public
COPY apps/web/src ./apps/web/src
COPY --from=wasm /out/pkg ./apps/web/src/audio/eternal/pkg
RUN pnpm -C apps/web gen:api && pnpm -C apps/web build

FROM rust:1.100.1-bookworm AS server
RUN apt-get update \
    && apt-get install -y --no-install-recommends cmake \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY .sqlx ./.sqlx
COPY crates ./crates
COPY --from=web /src/apps/web/dist ./apps/web/dist
ENV SQLX_OFFLINE=true
ARG MUKKE_COMMIT=unknown
ENV MUKKE_COMMIT=${MUKKE_COMMIT}
RUN cargo build --release -p mukke-server --bin mukke-server --features embed-web \
    && strip target/release/mukke-server

FROM debian:trixie-slim AS ffmpeg
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        curl \
        libopus-dev \
        pkg-config \
        xz-utils \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /tmp/ffmpeg
RUN curl -fsSL https://ffmpeg.org/releases/ffmpeg-8.0.1.tar.xz | tar -xJ --strip-components=1
RUN ./configure \
        --prefix=/usr/local \
        --pkg-config-flags=--static \
        --disable-debug \
        --disable-doc \
        --disable-ffplay \
        --disable-ffprobe \
        --disable-network \
        --disable-autodetect \
        --disable-asm \
        --enable-static \
        --disable-shared \
        --disable-everything \
        --enable-ffmpeg \
        --enable-libopus \
        --enable-protocol=file,pipe \
        --enable-encoder=libopus \
        --enable-decoder=aac,alac,flac,mp3,mp3float,opus,pcm_f32le,pcm_s16le,pcm_s24le,pcm_s32le,vorbis \
        --enable-demuxer=aac,flac,matroska,mov,mp3,ogg,wav \
        --enable-muxer=ipod,matroska,mov,mp4,ogg,opus,webm \
        --enable-parser=aac,flac,mpegaudio,opus,vorbis \
        --enable-filter=aformat,anull,aresample,format \
    && make -j"$(nproc)" \
    && install -m 755 ffmpeg /usr/local/bin/ffmpeg

FROM ghcr.io/astral-sh/uv:0.9.30 AS uv

FROM debian:trixie-slim AS pydeps
COPY --from=uv /uv /usr/local/bin/uv
RUN apt-get update \
    && apt-get install -y --no-install-recommends python3 \
    && rm -rf /var/lib/apt/lists/* \
    && uv venv /opt/venv --python /usr/bin/python3 \
    && uv pip install --no-cache --python /opt/venv/bin/python yt-dlp ytmusicapi==1.12.1

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        libchromaprint-tools \
        python3 \
        rsgain \
    && rm -rf /var/lib/apt/lists/*
COPY --from=ffmpeg /usr/local/bin/ffmpeg /usr/local/bin/ffmpeg
COPY --from=pydeps /opt/venv /opt/venv
ENV PATH="/opt/venv/bin:${PATH}"
COPY --from=server /src/target/release/mukke-server /usr/local/bin/mukke-server
COPY tools/ytm-search/ytm-search /usr/local/bin/ytm-search
RUN chmod +x /usr/local/bin/ytm-search \
    && groupadd --gid 1000 mukke \
    && useradd --uid 1000 --gid 1000 --create-home --shell /usr/sbin/nologin mukke \
    && mkdir -p /data /music \
    && chown mukke:mukke /data /music
ENV HOME=/home/mukke
USER 1000:1000
EXPOSE 4747
HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS http://127.0.0.1:4747/api/v1/healthz || exit 1
CMD ["mukke-server", "serve"]
