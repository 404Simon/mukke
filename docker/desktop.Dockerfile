# syntax=docker/dockerfile:1

FROM rust:1.100.1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS build
RUN apt-get update \
    && apt-get install -y --no-install-recommends cmake libasound2-dev \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml ./
COPY crates crates
COPY apps/desktop apps/desktop
RUN cargo build --release --locked --manifest-path apps/desktop/Cargo.toml

FROM scratch
COPY --from=build /src/apps/desktop/target/release/mukke /src/apps/desktop/target/release/mukke-desktop /
COPY apps/desktop/linux /
COPY apps/web/public/icon.svg /mukke.svg
