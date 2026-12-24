#!/usr/bin/env sh
set -eu

cd "$(dirname "$0")/.."

case "${1:-all}" in
  debug) cargo build --locked -p ui-gpui ;;
  release) cargo build --locked --release -p ui-gpui ;;
  all)
    cargo build --locked -p ui-gpui
    cargo build --locked --release -p ui-gpui
    ;;
  *)
    echo "Uso: scripts/build.sh [debug|release|all]" >&2
    exit 2
    ;;
esac
