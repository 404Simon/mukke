# syntax=docker/dockerfile:1

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979 AS build
RUN apt-get update \
    && apt-get install -y --no-install-recommends apt-utils createrepo-c gpg gpg-agent \
    && rm -rf /var/lib/apt/lists/*
ADD --checksum=sha256:494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15 --unpack=true \
    https://github.com/goreleaser/nfpm/releases/download/v2.49.2/nfpm_2.49.2_Linux_x86_64.tar.gz /opt/nfpm
ENV PATH=/opt/nfpm:$PATH SIGNING_KEY=/run/secrets/signing-key
WORKDIR /src
COPY LICENSE ./
COPY packaging packaging
COPY --from=archive / archive
COPY --from=previous / previous
ARG VERSION SOURCE_DATE_EPOCH
RUN --mount=type=secret,id=signing-key --mount=type=tmpfs,target=/tmp packaging/build.sh /site

FROM scratch
COPY --from=build /site /
