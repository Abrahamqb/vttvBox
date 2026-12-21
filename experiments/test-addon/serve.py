"""Addon falso de prueba (HU-03) y servidor de medios en 127.0.0.1. Solo biblioteca estándar.

  python serve.py <carpeta de medios> [puerto]

Cada addon es una carpeta distinta de la misma dirección:
  /prueba/manifest.json  streams HLS, MKV y MP4 de la carpeta de medios, para cualquier película
                         y para cualquier episodio de serie (HU-06)
  /vacio/manifest.json   sin streams
  /lento/manifest.json   tarda LENTO_S segundos (por defecto 15) en responder los streams
Con SUB_LENTO_S=<segundos>, "prueba" ofrece también un stream cuyo subtítulo externo tarda eso en llegar.
Con TORRENT_HASH=<40 hexadecimales>, "prueba" ofrece también ese torrent (HU-08), con los trackers
de TORRENT_TRACKERS (separados por espacios) y, si TORRENT_FILE_IDX está definida, con ese `fileIdx`.
Debe ser contenido de licencia libre o de dominio público.
Los medios están en /media/... con soporte de Range. Cada petición se anota en stderr.

El addon "prueba" ofrece además un MKV con dos pistas de audio y dos de subtítulos (HU-04 y
HU-05) y un MP4 con un subtítulo externo en el propio stream; `prueba.mkv` y `prueba.mp4`
tienen una sola pista de audio y ningún subtítulo.

/tmdb/t/p/<tamaño>/<archivo> hace de servidor de imágenes de TMDB para observar la medición de
la conexión (AD-25): el tamaño `original` es `poster-large.jpg` (más de 1 MiB) y se sirve a
IMAGE_MBPS megabits por segundo si está definida (por defecto, sin límite); los demás tamaños
son `poster-small.jpg`. Se usa arrancando la aplicación con
TMDB_IMAGE_BASE=http://127.0.0.1:8765/tmdb/t/p/w342 (AD-29).
"""

import json
import os
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

MEDIA = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else "."
PORT = int(sys.argv[2]) if len(sys.argv) > 2 else 8765
SLOW_SECONDS = float(os.environ.get("LENTO_S", "15"))
SLOW_SUB_SECONDS = float(os.environ.get("SUB_LENTO_S", "0"))
IMAGE_MBPS = float(os.environ.get("IMAGE_MBPS", "0"))
TORRENT_HASH = os.environ.get("TORRENT_HASH", "")
TORRENT_TRACKERS = os.environ.get("TORRENT_TRACKERS", "").split()
TORRENT_FILE_IDX = os.environ.get("TORRENT_FILE_IDX", "")
TYPES = {".m3u8": "application/vnd.apple.mpegurl", ".ts": "video/mp2t",
         ".mkv": "video/x-matroska", ".mp4": "video/mp4", ".srt": "application/x-subrip"}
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
        if parts[0] == "tmdb" and len(parts) == 5:
            return self.image(parts[3])
        variant = parts[0]
        if variant not in NAMES:
            return self.send_error(404)
        if path.endswith("/manifest.json"):
            return self.json({"id": "org.vttvbox.prueba." + variant, "version": "1.0.0",
                              "name": NAMES[variant], "description": "Addon falso de prueba",
                              "resources": ["stream"], "types": ["movie", "series"],
                              "catalogs": []})
        if (len(parts) == 4 and parts[1] == "stream" and parts[2] in ("movie", "series")
                and parts[3].endswith(".json")):
            if variant == "vacio":
                return self.json({"streams": []})
            if variant == "lento":
                time.sleep(SLOW_SECONDS)
            base = "http://127.0.0.1:%d/media" % PORT
            return self.json({"streams": [
                {"name": "HLS", "description": "HLS de prueba", "url": base + "/hls/index.m3u8"},
                {"name": "MKV", "description": "MKV de prueba", "url": base + "/prueba.mkv"},
                {"name": "MP4", "description": "MP4 de prueba", "url": base + "/prueba.mp4"},
                {"name": "MKV multipista", "description": "2 audios y 2 subtítulos embebidos",
                 "url": base + "/multi.mkv"},
                {"name": "MP4 con subtítulo", "description": "subtítulo externo del addon",
                 "url": base + "/prueba.mp4",
                 "subtitles": [{"id": "ext-1", "url": base + "/subs/ext.srt", "lang": "fra"}]},
            ] + ([{"name": "MP4 con subtítulo lento",
                   "description": "el subtítulo tarda %s s" % SLOW_SUB_SECONDS,
                   "url": base + "/prueba.mp4",
                   "subtitles": [{"url": base + "/subs/lento.srt", "lang": "ita"}]}]
                 if SLOW_SUB_SECONDS else [])
              + ([{"name": "Torrent", "description": "torrent de licencia libre",
                   "infoHash": TORRENT_HASH,
                   "sources": ["tracker:" + t for t in TORRENT_TRACKERS],
                   **({"fileIdx": int(TORRENT_FILE_IDX)} if TORRENT_FILE_IDX else {})}]
                 if TORRENT_HASH else [])})
        self.send_error(404)

    def image(self, size):
        full = os.path.join(MEDIA, "poster-large.jpg" if size == "original" else "poster-small.jpg")
        if not os.path.isfile(full):
            return self.send_error(404)
        data = open(full, "rb").read()
        self.send_response(200)
        self.send_header("Content-Type", "image/jpeg")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        step = 16384
        try:
            for i in range(0, len(data), step):
                self.wfile.write(data[i:i + step])
                if size == "original" and IMAGE_MBPS > 0:
                    time.sleep(step * 8 / (IMAGE_MBPS * 1e6))
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
            pass

    def media(self, rel):
        if rel == "subs/lento.srt":  # el mismo ext.srt, tras SUB_LENTO_S segundos
            time.sleep(SLOW_SUB_SECONDS)
            rel = "subs/ext.srt"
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
