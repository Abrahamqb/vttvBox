# Addon y medios de prueba (HU-03)

Herramientas para observar CA-03.x sin contenido de terceros. No son parte del producto y no hay
medios ni binarios versionados: se generan en una carpeta fuera del repositorio.

1. `make-media.sh <carpeta>`: con `ffmpeg`, genera 30 s de carta de ajuste y tono de 440 Hz en
   HLS (`hls/index.m3u8` y segmentos), MKV y MP4, todos con audio y una sola pista (HU-03).
   Para HU-04 y HU-05 genera además `multi.mkv` (dos pistas de audio, de 440 y 880 Hz con
   idioma, y dos de subtítulos embebidos con textos "SUB-ES 00:05" y "SUB-EN 00:05"),
   `subs/*.srt` (uno de ellos, `ext.srt`, lo ofrece el addon como subtítulo externo) y dos
   pósters sintéticos para el servidor de imágenes falso (más abajo).
2. `python serve.py <carpeta> [puerto]`: sirve esos medios y tres addons falsos en `127.0.0.1`
   (`/prueba`, `/vacio` y `/lento`; ver el comentario del archivo). Se instalan desde la aplicación
   con `http://127.0.0.1:8765/<nombre>/manifest.json`.

`libmpv-2.dll` se consigue como dice `experiments/spikes/README.md` y se pone junto a
`vttvbox.exe` o en la ruta de `VTTVBOX_LIBMPV` (AD-24).

## Pruebas con libmpv real

Con los medios generados y el servidor de prueba en marcha, ejecuta desde la raíz del repositorio
en PowerShell. Ajusta la carpeta de medios y el puerto a los que usaste al arrancar el servidor.

```powershell
$media = 'C:\ruta\a\medios'
$base = 'http://127.0.0.1:8765/media'
$env:VTTVBOX_LIBMPV = (Resolve-Path target/release/libmpv-2.dll).Path
$env:VTTVBOX_TEST_STREAM_URLS = "$base/hls/index.m3u8 $base/prueba.mkv $base/prueba.mp4"
$env:VTTVBOX_TEST_MULTI_URL = "$base/multi.mkv"
$env:VTTVBOX_TEST_SUB_FILE = Join-Path $media 'subs/ext.srt'
$env:VTTVBOX_TEST_MEDIA_FILE = Join-Path $media 'prueba.mp4'
$env:VTTVBOX_TEST_SILENT = '1'  # sin sonido (ao=null)
cargo test -p infra-player --test real_libmpv -- --ignored
```

La ejecución normal de `cargo test` informa estas cuatro pruebas como ignoradas.

## Medición de la conexión (AD-25, AD-29)

`serve.py` también hace de servidor de imágenes de TMDB, con el tamaño `original` limitado a
`IMAGE_MBPS` Mbps. Arranca la aplicación con `TMDB_IMAGE_BASE=http://127.0.0.1:8765/tmdb/t/p/w342`
para que mida la conexión contra él. Esto limita al servidor falso, no al enlace del equipo.
