import math
import random
import sys
import time
from collections import defaultdict
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

STEP = 30
HOUR = 3600
DAY = 24 * HOUR
GB = 1024**3

SECONDS = [0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10, 30]
JOB_SECONDS = [0.1, 0.25, 0.5, 1, 2.5, 5, 10, 30, 60, 120, 300, 600]
CLIENTS = {"web": 3, "desktop": 2, "android": 5}
ROUTES = [
    ("GET", "/api/v1/media/artwork/{id}", 9, 0.004, "200"),
    ("GET", "/api/v1/media/tracks/{id}/original", 3, 0.008, "206"),
    ("GET", "/api/v1/media/tracks/{id}/transcode", 1.5, 0.05, "200"),
    ("GET", "/api/v1/media/tracks/{id}/waveform", 1, 0.02, "200"),
    ("GET", "/api/v1/media/tracks/{id}/eternal", 0.1, 0.03, "200"),
    ("GET", "/api/v1/sync", 2, 0.012, "200"),
    ("GET", "/api/v1/search", 0.6, 0.03, "200"),
    ("GET", "/api/v1/ingest/search", 0.15, 1.6, "200"),
    ("POST", "/api/v1/plays", 0.7, 0.006, "204"),
    ("POST", "/api/v1/radio", 0.1, 0.09, "200"),
    ("GET", "/api/v1/ws", 0.2, 0.003, "101"),
    ("GET", "web", 1.2, 0.002, "200"),
]
STAGES = {
    "resolve": 4,
    "download": 14,
    "match": 2.5,
    "tag": 1.8,
    "lyrics": 0.9,
    "replaygain": 2.2,
    "dedup": 0.2,
    "import": 0.4,
}
DEPENDENCIES = {
    "yt-dlp": 7,
    "ytm-search": 1.4,
    "musicbrainz": 0.35,
    "coverartarchive": 1.1,
    "lrclib": 0.6,
    "deezer": 0.2,
    "rsgain": 2,
    "analyser": 6,
}


class Demo:
    def __init__(self, start: float, now: float) -> None:
        self.random = random.Random(4747)
        self.values: dict[str, float] = defaultdict(float)
        self.outage = (now - 9 * HOUR, now - 7 * HOUR)
        self.album_night = (now - 3 * HOUR, now - 2.6 * HOUR)
        self.scan_at = now - 14 * HOUR
        self.restart_at = now - 14.2 * HOUR
        self.playing = dict.fromkeys(CLIENTS, 0)
        self.online = dict.fromkeys(CLIENTS, 1)
        self.queued = 0
        self.tracks = 8412
        self.analysed = 8290
        self.waiting_likes = 6
        self.transcodes = 9.4 * GB
        self.process_start = start - 5 * DAY
        self.reset_counters()

    def reset_counters(self) -> None:
        self.values.clear()
        for outcome in ("done", "failed", "duplicate", "cancelled"):
            self.count("mukke_ingest_jobs_finished_total", 0, status=outcome)
        for completed in ("true", "false"):
            self.count("mukke_plays_total", 0, completed=completed)

    def key(self, name: str, labels: dict[str, str]) -> str:
        inner = ",".join(f'{label}="{value}"' for label, value in labels.items())
        return f"{name}{{{inner}}}" if inner else name

    def count(self, name: str, amount: float = 1, **labels: str) -> None:
        self.values[self.key(name, labels)] += amount

    def gauge(self, name: str, value: float, **labels: str) -> None:
        self.values[self.key(name, labels)] = value

    def observe(self, name: str, bounds: list[float], value: float, **labels: str) -> None:
        for bound in bounds:
            self.count(f"{name}_bucket", value <= bound, **labels, le=str(bound))
        self.count(f"{name}_bucket", **labels, le="+Inf")
        self.count(f"{name}_sum", value, **labels)
        self.count(f"{name}_count", **labels)

    def times(self, mean: float) -> int:
        whole, part = divmod(mean, 1)
        return int(whole) + (self.random.random() < part)

    def around(self, median: float, spread: float = 0.6) -> float:
        return median * self.random.lognormvariate(0, spread)

    def step(self, at: float) -> None:
        if self.restart_at <= at < self.restart_at + STEP:
            self.process_start = at
            self.reset_counters()
        hour = (at - time.timezone) % DAY / HOUR
        activity = 0.08 + 0.92 * math.exp(-(((hour - 20) % 24 - 24 * ((hour - 20) % 24 > 12)) ** 2) / 24)
        scanning = 0 <= at - self.scan_at < 0.4 * HOUR
        self.listen(activity)
        self.serve(activity, scanning)
        self.ingest(at, activity)
        self.store(at)
        if scanning and at - self.scan_at < STEP:
            self.observe("mukke_scan_duration_seconds", JOB_SECONDS, 412, scope="library")

    def listen(self, activity: float) -> None:
        for client, devices in CLIENTS.items():
            wanted = devices * activity
            if self.random.random() < 0.06:
                self.playing[client] = min(devices, self.times(self.random.uniform(0, 1.6) * wanted))
            if self.random.random() < 0.05:
                self.online[client] = self.playing[client] + self.times(1.5 * wanted)
            self.online[client] = max(self.online[client], self.playing[client])
            self.gauge("mukke_listeners", self.playing[client], client=client)
            self.gauge("mukke_open_sockets", self.online[client], client=client)
        listeners = sum(self.playing.values())
        for _ in range(self.times(listeners * STEP / 200)):
            completed = self.random.random() < 0.78
            self.count("mukke_plays_total", completed="true" if completed else "false")
            played = self.random.uniform(150, 290) if completed else self.random.uniform(5, 90)
            self.count("mukke_played_milliseconds_total", round(played * 1000))
        for kind, rate in (("audio/ogg", 16_000), ("audio/flac", 45_000), ("audio/mpeg", 14_000)):
            self.count(
                "mukke_media_sent_bytes_total",
                round(listeners * rate * STEP * self.random.uniform(0.3, 1.7)),
                content_type=kind,
            )
        self.count(
            "mukke_media_sent_bytes_total",
            round(self.around(450_000 * activity)),
            content_type="image/webp",
        )
        for _ in range(self.times(listeners * 0.12)):
            hit = self.random.random() < 0.7
            self.count("mukke_transcode_requests_total", cache="hit" if hit else "miss")
            if not hit:
                outcome = self.random.choices(("done", "cancelled", "failed"), (90, 9, 1))[0]
                self.observe(
                    "mukke_transcode_duration_seconds", JOB_SECONDS, self.around(3.5), outcome=outcome
                )
                self.transcodes += 3_500_000

    def serve(self, activity: float, scanning: bool) -> None:
        slow = 6 if scanning else 1
        for method, route, weight, median, status in ROUTES:
            for _ in range(self.times(weight * activity * 2)):
                roll = self.random.random()
                if roll < 0.0001 * slow:
                    status = "500"
                    self.log("error", "mukke_server::error")
                elif roll < 0.012:
                    status = self.random.choice(("401", "404"))
                self.request(method, route, self.around(median * slow), status)
        if self.random.random() < 0.02 * activity:
            status = self.random.choices(("200", "401", "429"), (60, 35, 5))[0]
            self.request("POST", "/api/v1/auth/login", self.around(0.25, 0.2), status)
        for _ in range(self.times(6 * activity + 40 * scanning)):
            wait = self.around(0.12 if scanning else 0.0006, 1.1)
            self.observe("mukke_database_write_wait_seconds", SECONDS, wait)
        self.count("process_cpu_seconds_total", STEP * self.around(0.02 + 0.12 * activity + 0.9 * scanning, 0.25))
        self.gauge("process_resident_memory_bytes", (130 + 60 * activity + 180 * scanning) * 1e6 * self.around(1, 0.03))
        self.gauge("process_open_fds", round(28 + 40 * activity * self.around(1, 0.1)))

    def request(self, method: str, route: str, seconds: float, status: str) -> None:
        self.count("mukke_http_requests_total", route=route, method=method, status=status)
        self.observe("mukke_http_request_duration_seconds", SECONDS, seconds, route=route, method=method)

    def log(self, level: str, module: str) -> None:
        self.count("mukke_log_messages_total", level=level, module=module)

    def call(self, dependency: str, outcome: str = "ok") -> None:
        seconds = self.around(DEPENDENCIES[dependency])
        self.observe(
            "mukke_dependency_duration_seconds", JOB_SECONDS, seconds, dependency=dependency, outcome=outcome
        )

    def ingest(self, at: float, activity: float) -> None:
        outage = self.outage[0] <= at < self.outage[1]
        self.queued += self.times(0.12 * activity + 0.25 * outage)
        if 0 <= at - self.album_night[0] < STEP:
            self.queued += 46
        running = min(2, self.queued)
        for _ in range(self.times(running * 0.55)):
            self.queued -= 1
            self.job(outage)
        self.gauge("mukke_ingest_jobs", self.queued, status="queued")
        self.gauge("mukke_ingest_jobs", min(2, self.queued), status="running")
        if self.analysed < self.tracks and self.random.random() < 0.8:
            self.analysed += 1
            self.call("analyser")
        if self.random.random() < 0.05:
            self.call("deezer", "error" if self.random.random() < 0.04 else "ok")
        if outage and self.random.random() < 0.05:
            self.waiting_likes += 1
        elif not outage and self.waiting_likes and self.random.random() < 0.02:
            self.waiting_likes -= 1

    def job(self, outage: bool) -> None:
        failed = self.random.random() < (0.9 if outage else 0.03)
        self.call("ytm-search")
        self.observe("mukke_ingest_stage_duration_seconds", JOB_SECONDS, self.around(4), stage="resolve")
        self.call("yt-dlp", "error" if failed else "ok")
        if failed:
            self.observe("mukke_ingest_stage_duration_seconds", JOB_SECONDS, self.around(38), stage="download")
            self.count("mukke_ingest_jobs_finished_total", status="failed")
            self.log("warn", "mukke_server::ingest::pipeline")
            return
        for stage, median in list(STAGES.items())[1:]:
            self.observe("mukke_ingest_stage_duration_seconds", JOB_SECONDS, self.around(median), stage=stage)
        for dependency, error in (("musicbrainz", 0.05), ("coverartarchive", 0.02), ("lrclib", 0.03), ("rsgain", 0)):
            broken = self.random.random() < error
            self.call(dependency, "error" if broken else "ok")
            if broken:
                self.log("warn", "mukke_server::ingest::pipeline")
        outcome = self.random.choices(("done", "duplicate", "cancelled"), (88, 9, 3))[0]
        self.count("mukke_ingest_jobs_finished_total", status=outcome)
        if outcome == "done":
            self.tracks += 1

    def store(self, at: float) -> None:
        music = self.tracks * 9.1e6
        self.gauge("mukke_library_tracks", self.tracks)
        self.gauge("mukke_library_albums", self.tracks // 9)
        self.gauge("mukke_library_artists", self.tracks // 14)
        self.gauge("mukke_library_bytes", music)
        self.gauge("mukke_library_duration_seconds", self.tracks * 231)
        self.gauge("mukke_library_analysed_tracks", self.analysed)
        self.gauge("mukke_users", 6)
        self.gauge("mukke_scan_errors", 2 if at >= self.scan_at else 0)
        for status, count in (("waiting", self.waiting_likes), ("imported", 1290), ("failed", 14)):
            self.gauge("mukke_soundcloud_likes", count, status=status)
        for cache, size in (
            ("transcode", self.transcodes),
            ("artwork", 0.6 * GB),
            ("waveform", 2e6),
            ("eternal", 0.9 * GB),
            ("previews", 0.2 * GB),
        ):
            self.gauge("mukke_cache_bytes", size, cache=cache)
        self.gauge("mukke_transcode_cache_limit_bytes", 20 * GB)
        self.gauge("mukke_database_bytes", 48e6 + self.tracks * 4200)
        for volume in ("data", "music"):
            self.gauge("mukke_disk_size_bytes", 233 * GB, volume=volume)
            self.gauge("mukke_disk_free_bytes", 233 * GB - 96 * GB - music - self.transcodes, volume=volume)
        backup = (at - time.timezone - 3.5 * HOUR) // DAY * DAY + time.timezone + 3.5 * HOUR
        self.gauge("mukke_last_backup_timestamp_seconds", backup)
        self.gauge("process_start_time_seconds", self.process_start)
        self.gauge("mukke_build_info", 1, version="0.6.0", commit="demo")

    def render(self) -> str:
        return "".join(f"{key} {value}\n" for key, value in self.values.items())


def main() -> None:
    now = time.time() // STEP * STEP
    at = now - DAY
    demo = Demo(at, now)
    with Path(sys.argv[1]).open("w") as history:
        while at < now:
            demo.step(at)
            for key, value in demo.values.items():
                name, _, labels = key.partition("{")
                labels = f",{labels}" if labels else "}"
                history.write(f'{name}{{instance="demo",job="mukke"{labels} {value} {at:.0f}\n')
            history.write(f'up{{instance="demo",job="mukke"}} 1 {at:.0f}\n')
            at += STEP
        history.write("# EOF\n")

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            nonlocal at
            while at < time.time():
                demo.step(at)
                at += STEP
            body = demo.render().encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/plain; version=0.0.4")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, format: str, *args: object) -> None:
            return

    HTTPServer(("127.0.0.1", 4749), Handler).serve_forever()


if __name__ == "__main__":
    main()
