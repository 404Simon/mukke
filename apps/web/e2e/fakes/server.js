import http from "node:http";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const port = Number(process.env.MUKKE_FAKE_PORT ?? "4847");
const host = process.env.MUKKE_FAKE_HOST ?? "127.0.0.1";
const cover = readFileSync(fileURLToPath(new URL("./cover.png", import.meta.url)));

function queryTitle(query) {
  const match = query.match(/recording:"([^"]*)"/);
  return match?.[1]?.trim() || "Midnight";
}

function uuidFor(title) {
  let hash = 0;
  for (const ch of title) hash = (hash * 31 + ch.codePointAt(0)) >>> 0;
  const hex = hash.toString(16).padStart(8, "0");
  return `6f1a7d64-6c1f-4f0a-9d0b-${hex}${hex.slice(0, 4)}`;
}

function musicbrainz(query) {
  const title = queryTitle(query);
  const recordingId = uuidFor(title);
  const releaseId = uuidFor(`release:${title}`);
  return JSON.stringify({
    created: "2026-01-01T00:00:00.000Z",
    count: 1,
    offset: 0,
    recordings: [
      {
        id: recordingId,
        title,
        length: 2000,
        score: 100,
        "artist-credit": [
          {
            name: "The Testers",
            artist: {
              id: "1c2d3e4f-5a6b-4c7d-8e9f-0a1b2c3d4e5f",
              name: "The Testers",
              "sort-name": "Testers, The",
            },
          },
        ],
        releases: [
          {
            id: releaseId,
            title: "First Light",
            date: "2024",
            status: "Official",
            "release-group": {
              id: uuidFor(`group:${title}`),
              "primary-type": "Album",
            },
            media: [
              {
                position: 1,
                "track-count": 3,
                track: [{ number: "1", title, length: 2000 }],
              },
            ],
          },
        ],
      },
    ],
  });
}

function lrclib(trackName) {
  const title = trackName.trim() || "Midnight";
  return JSON.stringify({
    id: 1,
    trackName: title,
    artistName: "The Testers",
    albumName: "First Light",
    duration: 2.0,
    instrumental: false,
    plainLyrics: "Midnight light\nTesters rise",
    syncedLyrics: "[00:00.00]Midnight light\n[00:01.00]Testers rise",
  });
}

function send(res, status, body, contentType = "application/json") {
  res.writeHead(status, { "content-type": contentType, "content-length": Buffer.byteLength(body) });
  res.end(body);
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url ?? "/", `http://127.0.0.1:${port}`);
  if (req.method === "GET" && url.pathname === "/healthz") {
    send(res, 200, "ok", "text/plain");
    return;
  }
  if (req.method === "GET" && url.pathname.startsWith("/ws/2/")) {
    send(res, 200, musicbrainz(url.searchParams.get("query") ?? ""));
    return;
  }
  if (
    req.method === "GET" &&
    (url.pathname.startsWith("/release/") || url.pathname.startsWith("/release-group/"))
  ) {
    res.writeHead(200, { "content-type": "image/png", "content-length": cover.length });
    res.end(cover);
    return;
  }
  if (
    req.method === "GET" &&
    (url.pathname === "/api/get" || url.pathname === "/api/search")
  ) {
    const trackName = url.searchParams.get("track_name") ?? "";
    send(res, 200, lrclib(trackName));
    return;
  }
  send(res, 404, "not found", "text/plain");
});

server.listen(port, host, () => {
  console.log(`fake ingest clients on http://${host}:${port}`);
});
