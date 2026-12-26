import hashlib
import os
import sys
import threading
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import numpy as np
import onnxruntime as ort

VERSION = "0.4.0"  # x-release-please-version
COMMIT = os.environ.get("MUKKE_COMMIT", "unknown")
MODEL = "muq-mulan-large"
MODEL_URL = (
    "https://huggingface.co/YvanM/MuQ-MuLan-large-onnx/resolve/"
    "3a3a3baeefef682cffc96e58108169b12ec03a58/audio.onnx"
)
MODEL_SHA256 = "9533a1a0f8bc338eb761290625eefdc3aea051f6188b6bde8f74d1de63d40f74"
WINDOW_SAMPLES = 24_000 * 10
MAX_WINDOWS = 32
BATCH = int(os.environ.get("ANALYSER_BATCH", "4"))
GPU_MEMORY = int(float(os.environ.get("ANALYSER_GPU_GB", "4")) * 1024**3)
MODELS = Path(os.environ.get("ANALYSER_MODELS", "/models"))


def fetch_model() -> Path:
    target = MODELS / f"{MODEL}.onnx"
    if target.exists():
        return target
    partial = target.with_suffix(".part")
    digest = hashlib.sha256()
    print(f"downloading {MODEL}", flush=True)
    with urllib.request.urlopen(MODEL_URL) as response, partial.open("wb") as file:
        while chunk := response.read(1 << 20):
            digest.update(chunk)
            file.write(chunk)
    if digest.hexdigest() != MODEL_SHA256:
        partial.unlink()
        raise SystemExit("the downloaded model is damaged")
    partial.rename(target)
    return target


def open_session(path: Path) -> ort.InferenceSession:
    if hasattr(ort, "preload_dlls"):
        ort.preload_dlls()
    gpu = {"gpu_mem_limit": GPU_MEMORY, "arena_extend_strategy": "kSameAsRequested"}
    available = ort.get_available_providers()
    providers = [("CUDAExecutionProvider", gpu)] if "CUDAExecutionProvider" in available else []
    session = ort.InferenceSession(str(path), providers=[*providers, "CPUExecutionProvider"])
    print(f"ready on {session.get_providers()[0]}", flush=True)
    return session


def release_gpu_memory(session: ort.InferenceSession) -> ort.RunOptions:
    options = ort.RunOptions()
    if "CUDAExecutionProvider" in session.get_providers():
        options.add_run_config_entry("memory.enable_memory_arena_shrinkage", "gpu:0")
    return options


def embed(session: ort.InferenceSession, pcm: bytes) -> bytes:
    samples = np.frombuffer(pcm, "<i2").astype(np.float32) / 32768
    windows = samples.reshape(-1, WINDOW_SAMPLES)
    batches = [windows[start : start + BATCH] for start in range(0, len(windows), BATCH)]
    options = release_gpu_memory(session)
    vectors = [session.run(["latent"], {"wav": batch}, options)[0] for batch in batches]
    return np.concatenate(vectors).astype("<f4").tobytes()


def handler(session: ort.InferenceSession) -> type[BaseHTTPRequestHandler]:
    lock = threading.Lock()

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            self.answer(200 if self.path == "/health" else 404, b"")

        def do_POST(self) -> None:
            size = int(self.headers.get("Content-Length", 0))
            window_bytes = WINDOW_SAMPLES * 2
            if self.path != "/embed" or size == 0 or size % window_bytes or size > MAX_WINDOWS * window_bytes:
                self.answer(400, b"")
                return
            pcm = self.rfile.read(size)
            with lock:
                vectors = embed(session, pcm)
            self.answer(200, vectors)

        def answer(self, status: int, body: bytes) -> None:
            self.send_response(status)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("X-Model", MODEL)
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, format: str, *args: object) -> None:
            return

    return Handler


def main() -> None:
    print(f"mukke-analyser {VERSION} ({COMMIT})", flush=True)
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8000
    session = open_session(fetch_model())
    ThreadingHTTPServer(("", port), handler(session)).serve_forever()


if __name__ == "__main__":
    main()
