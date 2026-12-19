#!/usr/bin/env sh
# Genera 30 s de video y audio sintéticos (carta de ajuste y tono, sin contenido de terceros)
# en HLS, MKV y MP4. Uso: make-media.sh <carpeta de salida>
set -eu
out="${1:?uso: make-media.sh <carpeta de salida>}"
mkdir -p "$out/hls"
src="-f lavfi -i testsrc2=size=854x480:rate=30 -f lavfi -i sine=frequency=440:sample_rate=48000 -t 30"
enc="-c:v libx264 -preset veryfast -pix_fmt yuv420p -g 60 -c:a aac -b:a 96k"
# shellcheck disable=SC2086
ffmpeg -y -loglevel error $src $enc -f hls -hls_time 4 -hls_playlist_type vod \
  -hls_segment_filename "$out/hls/seg%03d.ts" "$out/hls/index.m3u8"
# shellcheck disable=SC2086
ffmpeg -y -loglevel error $src $enc -f matroska "$out/prueba.mkv"
# shellcheck disable=SC2086
ffmpeg -y -loglevel error $src $enc -movflags +faststart "$out/prueba.mp4"

# HU-04 y HU-05: subtítulos .srt con texto fácil de reconocer en una captura ("SUB-XX 00:05"
# se muestra del segundo 5 al 10, "SUB-XX 00:10" del 10 al 15, y así hasta el 30, sin huecos:
# el texto cambia cada 5 s y se ve si se oculta), y un MKV con dos pistas de audio
# (440 y 880 Hz, con idioma) y dos de subtítulos embebidos. `prueba.mkv` y `prueba.mp4`
# siguen siendo el caso de una sola pista de audio y sin subtítulos.
mkdir -p "$out/subs"
srt() { # <etiqueta> <archivo>
  n=1
  for t in 5 10 15 20 25; do
    printf '%s\n00:00:%02d,000 --> 00:00:%02d,000\n%s 00:%02d\n\n' \
      "$n" "$t" "$((t + 5))" "$1" "$t"
    n=$((n + 1))
  done > "$2"
}
srt SUB-ES "$out/subs/es.srt"
srt SUB-EN "$out/subs/en.srt"
srt SUB-EXT "$out/subs/ext.srt"
ffmpeg -y -loglevel error -f lavfi -i testsrc=size=854x480:rate=30 \
  -f lavfi -i sine=frequency=440:sample_rate=48000 -f lavfi -i sine=frequency=880:sample_rate=48000 \
  -i "$out/subs/es.srt" -i "$out/subs/en.srt" -t 30 \
  -map 0:v -map 1:a -map 2:a -map 3 -map 4 \
  -c:v libx264 -preset veryfast -pix_fmt yuv420p -g 60 -c:a aac -b:a 96k -c:s srt \
  -metadata:s:a:0 language=spa -metadata:s:a:0 title="Audio ES 440 Hz" \
  -metadata:s:a:1 language=eng -metadata:s:a:1 title="Audio EN 880 Hz" \
  -metadata:s:s:0 language=spa -metadata:s:s:0 title="Subtitulos ES" \
  -metadata:s:s:1 language=eng -metadata:s:s:1 title="Subtitulos EN" \
  -f matroska "$out/multi.mkv"

# Imagen para el servidor de TMDB falso de serve.py (AD-29): ruido, para que pese más de 1 MiB.
ffmpeg -y -loglevel error -f lavfi -i "nullsrc=size=1500x2250,geq=random(1)*255:128:128" \
  -frames:v 1 -update 1 -q:v 2 "$out/poster-large.jpg"
ffmpeg -y -loglevel error -f lavfi -i testsrc=size=342x513 -frames:v 1 -update 1 "$out/poster-small.jpg"
ls -l "$out" "$out/hls" "$out/subs" | head -40
