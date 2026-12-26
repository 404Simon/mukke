# syntax=docker/dockerfile:1

FROM ghcr.io/astral-sh/uv:0.14.0@sha256:63f073253f2826c7776cfd6072c08003422c4ada0ed87c7edc734ad2358f2c7f AS uv

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979 AS base
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libgomp1 python3 \
    && rm -rf /var/lib/apt/lists/*

FROM base AS venv
COPY --from=uv /uv /usr/local/bin/
WORKDIR /src
COPY tools/analyser/pyproject.toml tools/analyser/uv.lock ./
RUN UV_PROJECT_ENVIRONMENT=/opt/venv uv sync --frozen --no-cache --compile-bytecode --python /usr/bin/python3

FROM base
RUN useradd --uid 1000 --create-home --shell /usr/sbin/nologin mukke \
    && install -d -o mukke -g mukke /models
COPY --from=venv /opt/venv /opt/venv
COPY tools/analyser/analyser.py /opt/
ARG MUKKE_COMMIT=unknown
ENV MUKKE_COMMIT=$MUKKE_COMMIT
USER mukke
VOLUME /models
EXPOSE 8000
HEALTHCHECK --interval=30s --timeout=5s --start-period=10m --retries=3 \
    CMD ["python3", "-c", "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8000/health')"]
CMD ["/opt/venv/bin/python3", "/opt/analyser.py"]
