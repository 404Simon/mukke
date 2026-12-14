#!/usr/bin/env bash
set -euo pipefail
if [ "$#" -ne 1 ]; then
  echo "usage: MUKKE_SMOKE_USERNAME=... MUKKE_SMOKE_PASSWORD=... $0 <base-url>" >&2
  exit 2
fi
base="${1%/}"
user="${MUKKE_SMOKE_USERNAME:-${MUKKE_ADMIN_USERNAME:-}}"
pass="${MUKKE_SMOKE_PASSWORD:-${MUKKE_ADMIN_PASSWORD:-}}"
source_id="${MUKKE_SMOKE_SOURCE_ID:-${MUKKE_LIVE_YTM_ID:-K4DyBUG242c}}"
if [ -z "$user" ] || [ -z "$pass" ]; then
  echo "set MUKKE_SMOKE_USERNAME/MUKKE_ADMIN_USERNAME and MUKKE_SMOKE_PASSWORD/MUKKE_ADMIN_PASSWORD" >&2
  exit 2
fi
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

echo "health $base"
health="$(curl -fsS "$base/api/v1/healthz")"
if [ "$health" != "ok" ]; then
  echo "health check returned: $health" >&2
  exit 1
fi

echo "login $user"
node -e 'const [u,p]=process.argv.slice(1);process.stdout.write(JSON.stringify({username:u,password:p,deviceName:"smoke",client:"desktop"}))' "$user" "$pass" > "$work/login.json"
status="$(curl -sS -o "$work/login-response.json" -w '%{http_code}' \
  -H 'Content-Type: application/json' -H 'X-Mukke: 1' \
  --data-binary @"$work/login.json" "$base/api/v1/auth/login")"
if [ "$status" != "200" ]; then
  echo "login failed ($status): $(cat "$work/login-response.json")" >&2
  exit 1
fi
token="$(node -e 'const b=require(process.argv[1]);if(!b.token)process.exit(1);process.stdout.write(b.token)' "$work/login-response.json")"

auth=(-H "Authorization: Bearer $token")
echo "fetch library"
curl -fsS "${auth[@]}" "$base/api/v1/sync?since=0&limit=5000" > "$work/sync.json"
track_id="$(node -e 'const b=require(process.argv[1]);const t=b.changes.find(c=>c.entity==="track"&&c.op==="upsert");if(!t)process.exit(1);process.stdout.write(t.id)' "$work/sync.json")"
echo "play track $track_id"
play_status="$(curl -sS -o "$work/audio.bin" -w '%{http_code}' \
  "${auth[@]}" -H 'Range: bytes=0-4095' \
  "$base/api/v1/media/tracks/$track_id/original")"
if [ "$play_status" != "206" ] && [ "$play_status" != "200" ]; then
  echo "media request failed ($play_status)" >&2
  exit 1
fi
if [ ! -s "$work/audio.bin" ]; then
  echo "media response was empty" >&2
  exit 1
fi
echo "streamed $(wc -c < "$work/audio.bin") bytes"

echo "real download $source_id"
node -e 'const s=process.argv[1];process.stdout.write(JSON.stringify({source:{type:"ytmusic",kind:"song",sourceId:s}}))' "$source_id" > "$work/job.json"
job_status="$(curl -sS -o "$work/job-response.json" -w '%{http_code}' \
  "${auth[@]}" -H 'Content-Type: application/json' -H 'X-Mukke: 1' \
  --data-binary @"$work/job.json" "$base/api/v1/ingest/jobs")"
if [ "$job_status" != "200" ]; then
  echo "job create failed ($job_status): $(cat "$work/job-response.json")" >&2
  exit 1
fi
job_id="$(node -e 'const b=require(process.argv[1]);process.stdout.write(b.id)' "$work/job-response.json")"
deadline=$((SECONDS + 300))
while [ "$SECONDS" -lt "$deadline" ]; do
  curl -fsS "${auth[@]}" "$base/api/v1/ingest/jobs/$job_id" > "$work/job-state.json"
  progress="$(node -e 'const b=require(process.argv[1]);process.stdout.write(`${b.status} ${b.stage??"-"}`)' "$work/job-state.json")"
  state="${progress%% *}"
  echo "  $progress"
  case "$state" in
    done)
      node -e 'const b=require(process.argv[1]);const t=b.items[0]?.trackId;if(!t)process.exit(1);console.log(`downloaded track ${t}`)' "$work/job-state.json"
      echo "smoke ok"
      exit 0
      ;;
    failed|duplicate|cancelled)
      echo "download ended with status $state: $(node -e 'const b=require(process.argv[1]);process.stdout.write(b.error??"")' "$work/job-state.json")" >&2
      exit 1
      ;;
  esac
  sleep 2
done
echo "download timed out after 300 s" >&2
exit 1
