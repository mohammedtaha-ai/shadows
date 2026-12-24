# /// script
# requires-python = ">=3.10"
# # av 17 dropped an argument faster-whisper 1.2 still passes.
# dependencies = ["faster-whisper>=1.2", "av<17", "piper-tts>=1.9"]
# ///
"""A speech server on this machine for Shadows' "Local server" voice provider.

    uv run scripts/local-voice.py [--port 8000] [--models DIR]

It serves OpenAI's `/v1/audio/transcriptions` (Whisper, through faster-whisper, MIT)
and `/v1/audio/speech` (Piper voices, Arabic and English; piper-tts is GPL-3.0 and
runs only in this process). Models download from Hugging Face on first use; audio
stays in memory.
"""

import argparse
import email
import io
import json
import threading
import wave
from email.policy import HTTP
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from faster_whisper import WhisperModel
from piper_tts import PiperVoice
from piper_tts.download_voices import download_voice

VOICES = {"ar": "ar_JO-kareem-medium", "en": "en_US-lessac-medium"}
LIMIT = 11 * 1024 * 1024

lock = threading.Lock()
whisper: dict[str, WhisperModel] = {}
voices: dict[str, PiperVoice] = {}


def load(model: str) -> WhisperModel:
    if model not in whisper:
        whisper[model] = WhisperModel(model, device="cpu", compute_type="int8")
    return whisper[model]


def transcribe(audio: bytes, model: str, language: str | None) -> str:
    with lock:
        segments, _ = load(model).transcribe(
            io.BytesIO(audio), language=language, vad_filter=True
        )
        return " ".join(segment.text.strip() for segment in segments).strip()


def synthesize(text: str, voice: str, models: Path) -> bytes:
    arabic = any("\u0600" <= c <= "\u06ff" for c in text)
    name = VOICES["ar" if arabic else "en"] if voice == "auto" else voice
    with lock:
        if name not in voices:
            path = models / f"{name}.onnx"
            if not path.exists():
                models.mkdir(parents=True, exist_ok=True)
                download_voice(name, models)
            voices[name] = PiperVoice.load(path)
        out = io.BytesIO()
        with wave.open(out, "wb") as wav:
            voices[name].synthesize_wav(text, wav)
        return out.getvalue()


class Handler(BaseHTTPRequestHandler):
    models: Path

    def reply(self, status: int, media: str, body: bytes) -> None:
        self.send_response(status)
        self.send_header("content-type", media)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def json(self, status: int, value: object) -> None:
        self.reply(status, "application/json", json.dumps(value).encode())

    def do_GET(self) -> None:
        if self.path == "/v1/models":
            self.json(200, {"data": [{"id": "small"}, {"id": "piper"}]})
        else:
            self.json(404, {"error": "not found"})

    def do_POST(self) -> None:
        # A web page the person visits must not use this server.
        if self.headers.get("origin"):
            return self.json(403, {"error": "browsers are refused"})
        length = int(self.headers.get("content-length") or 0)
        if not 0 < length <= LIMIT:
            return self.json(413, {"error": "too large"})
        body = self.rfile.read(length)
        try:
            if self.path == "/v1/audio/speech":
                asked = json.loads(body)
                wav = synthesize(asked["input"], asked.get("voice", "auto"), self.models)
                self.reply(200, "audio/wav", wav)
            elif self.path == "/v1/audio/transcriptions":
                head = f"content-type: {self.headers['content-type']}\r\n\r\n".encode()
                form = email.message_from_bytes(head + body, policy=HTTP)
                parts = {
                    part.get_param("name", header="content-disposition"): part.get_payload(decode=True)
                    for part in form.iter_parts()
                }
                language = parts.get("language")
                text = transcribe(
                    parts["file"],
                    parts.get("model", b"small").decode(),
                    language.decode() if language else None,
                )
                self.json(200, {"text": text})
            else:
                self.json(404, {"error": "not found"})
        except Exception as error:  # the caller shows the status, the console the cause
            self.log_error("%s: %s", type(error).__name__, error)
            self.json(500, {"error": "the request failed; see the server's console"})


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--port", type=int, default=8000)
    parser.add_argument("--models", type=Path, default=Path.home() / ".cache" / "shadows-voice")
    args = parser.parse_args()
    Handler.models = args.models
    # Loaded before listening: the first words spoken should not wait for a download.
    print("Loading the listening model (about 500 MB the first time)...", flush=True)
    load("small")
    print(f"Listening on http://127.0.0.1:{args.port}/v1", flush=True)
    ThreadingHTTPServer(("127.0.0.1", args.port), Handler).serve_forever()


if __name__ == "__main__":
    main()
