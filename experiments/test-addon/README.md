# Addon y medios de prueba (HU-03)

Herramientas para observar CA-03.x sin contenido de terceros. No son parte del producto y no hay
medios ni binarios versionados: se generan en una carpeta fuera del repositorio.

1. `make-media.sh <carpeta>`: con `ffmpeg`, genera 30 s de carta de ajuste y tono de 440 Hz en
   HLS (`hls/index.m3u8` y segmentos), MKV y MP4, todos con audio.
2. `python serve.py <carpeta> [puerto]`: sirve esos medios y tres addons falsos en `127.0.0.1`
   (`/prueba`, `/vacio` y `/lento`; ver el comentario del archivo). Se instalan desde la aplicación
   con `http://127.0.0.1:8765/<nombre>/manifest.json`.

`libmpv-2.dll` se consigue como dice `experiments/spikes/README.md` y se pone junto a
`vttvbox.exe` o en la ruta de `VTTVBOX_LIBMPV` (AD-24).
