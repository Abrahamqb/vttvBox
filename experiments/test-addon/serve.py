"""Addon falso de prueba (HU-03) y servidor de medios en 127.0.0.1. Solo biblioteca estándar.

  python serve.py <carpeta de medios> [puerto]

Cada addon es una carpeta distinta de la misma dirección:
  /prueba/manifest.json  streams HLS, MKV y MP4 de la carpeta de medios, para cualquier película
  /vacio/manifest.json   sin streams
  /lento/manifest.json   tarda LENTO_S segundos (por defecto 15) en responder los streams
Los medios están en /media/... con soporte de Range. Cada petición se anota en stderr.
"""

import json
import os
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

MEDIA = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else "."
PORT = int(sys.argv[2]) if len(sys.argv) > 2 else 8765
SLOW_SECONDS = float(os.environ.get("LENTO_S", "15"))
TYPES = {".m3u8": "application/vnd.apple.mpegurl", ".ts": "video/mp2t",
         ".mkv": "video/x-matroska", ".mp4": "video/mp4"}
NAMES = {"prueba": "Addon de prueba local", "vacio": "Addon de prueba sin streams",
         "lento": "Addon de prueba lento"}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        now = time.time()
        stamp = time.strftime("%H:%M:%S", time.localtime(now)) + ".%03d" % (now % 1 * 1000)
        sys.stderr.write("%s %s\n" % (stamp, fmt % args))

    def json(self, body):
        data = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self.log_message("llega %s", self.path)  # el registro normal sale al responder
        path = self.path.split("?")[0]
        parts = path.strip("/").split("/")
        if parts[0] == "media":
            return self.media("/".join(parts[1:]))
        variant = parts[0]
        if variant not in NAMES:
            return self.send_error(404)
        if path.endswith("/manifest.json"):
            return self.json({"id": "org.vttvbox.prueba." + variant, "version": "1.0.0",
                              "name": NAMES[variant], "description": "Addon falso de prueba",
                              "resources": ["stream"], "types": ["movie"], "catalogs": []})
        if len(parts) == 4 and parts[1:3] == ["stream", "movie"] and parts[3].endswith(".json"):
            if variant == "vacio":
                return self.json({"streams": []})
            if variant == "lento":
                time.sleep(SLOW_SECONDS)
            base = "http://127.0.0.1:%d/media" % PORT
            return self.json({"streams": [
                {"name": "HLS", "description": "HLS de prueba", "url": base + "/hls/index.m3u8"},
                {"name": "MKV", "description": "MKV de prueba", "url": base + "/prueba.mkv"},
                {"name": "MP4", "description": "MP4 de prueba", "url": base + "/prueba.mp4"},
            ]})
        self.send_error(404)

    def media(self, rel):
        full = os.path.abspath(os.path.join(MEDIA, rel))
        if not full.startswith(MEDIA + os.sep) or not os.path.isfile(full):
            return self.send_error(404)
        size = os.path.getsize(full)
        start, end, status = 0, size - 1, 200
        rng = self.headers.get("Range")
        if rng and rng.startswith("bytes="):
            a, _, b = rng[6:].partition("-")
            start = int(a) if a else max(size - int(b), 0)
            end = int(b) if a and b else size - 1
            end = min(end, size - 1)
            status = 206
        self.send_response(status)
        self.send_header("Content-Type", TYPES.get(os.path.splitext(full)[1], "application/octet-stream"))
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Length", str(end - start + 1))
        if status == 206:
            self.send_header("Content-Range", "bytes %d-%d/%d" % (start, end, size))
        self.end_headers()
        try:
            with open(full, "rb") as f:
                f.seek(start)
                left = end - start + 1
                while left > 0:
                    chunk = f.read(min(65536, left))
                    if not chunk:
                        break
                    self.wfile.write(chunk)
                    left -= len(chunk)
        except (BrokenPipeError, ConnectionResetError):
            pass


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
