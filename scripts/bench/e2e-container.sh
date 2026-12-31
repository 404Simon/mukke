#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
api="${MUKKE_API_PORT:-4820}"
fake_port="${MUKKE_FAKE_PORT:-$((api + 101))}"
host_port="${MUKKE_E2E_PORT:-4920}"
data="${MUKKE_E2E_DATA_DIR:-$root/dev-data/e2e-$api}"
name="mukke-e2e-$api"
image="${MUKKE_E2E_IMAGE:-mukke:e2e}"
cd "$root"
docker rm -f "$name" >/dev/null 2>&1 || true
docker build -q -f docker/Dockerfile --build-arg "MUKKE_COMMIT=$(git rev-parse --short HEAD)" -t "$image" .
rm -rf "$data"
mkdir -p "$data/data" "$data/music" "$data/fake-state"
cp -a crates/mukke-server/fixtures/. "$data/music/"
cleanup() {
  docker rm -f "$name" >/dev/null 2>&1 || true
}
trap cleanup EXIT INT TERM
docker run --rm --name "$name" \
  --network host \
  -e "MUKKE_BIND=127.0.0.1:${host_port}" \
  -e MUKKE_DATA_DIR=/data \
  -e MUKKE_MUSIC_DIR=/music \
  -e MUKKE_COOKIE_SECURE=false \
  -e MUKKE_LOGIN_LIMIT=1000 \
  -e MUKKE_MIN_FREE_DISK_GB=0 \
  -e MUKKE_ADMIN_USERNAME=dev \
  -e MUKKE_ADMIN_PASSWORD=dev-password-123 \
  -e MUKKE_FAKE_BIN_DIR=/fakes/bin \
  -e MUKKE_FAKE_STATE_DIR=/tmp/fake-state \
  -e "MUKKE_MUSICBRAINZ_URL=http://127.0.0.1:${fake_port}" \
  -e "MUKKE_COVER_ART_URL=http://127.0.0.1:${fake_port}" \
  -e "MUKKE_LRCLIB_URL=http://127.0.0.1:${fake_port}" \
  -v "$data/data:/data" \
  -v "$data/music:/music" \
  -v "$root/apps/web/e2e/fakes:/fakes:ro" \
  "$image" >/dev/null &
pid=$!
jar="$(mktemp)"
cleanup_jar() { rm -f "$jar"; cleanup; }
trap cleanup_jar EXIT INT TERM
until curl -fsS "http://127.0.0.1:${host_port}/api/v1/healthz" >/dev/null 2>&1; do
  kill -0 "$pid" 2>/dev/null || exit 1
  sleep 0.2
done
until curl -fsS -c "$jar" -H 'Content-Type: application/json' -H 'X-Mukke: 1' \
  -d '{"username":"dev","password":"dev-password-123","deviceName":"e2e ready","client":"web"}' \
  "http://127.0.0.1:${host_port}/api/v1/auth/login" >/dev/null 2>&1 \
  && curl -fsS -b "$jar" "http://127.0.0.1:${host_port}/api/v1/admin/scan" \
    | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const x=JSON.parse(s);process.exit(!x.running&&x.filesSeen>=5?0:1)})'; do
  kill -0 "$pid" 2>/dev/null || exit 1
  sleep 0.2
done
rm -f "$jar"
wait "$pid" || true
