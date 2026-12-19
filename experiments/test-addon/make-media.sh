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
ls -l "$out" "$out/hls" | head -30
