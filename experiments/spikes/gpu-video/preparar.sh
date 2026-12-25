#!/usr/bin/env sh
# Crea la copia local del dibujante de GPUI y le aplica gpui.patch.
set -eu
cd "$(dirname "$0")"
[ ! -e gpui_renderer_d3d11 ] || { echo "Ya existe gpui_renderer_d3d11: bórrala para rehacerla."; exit 1; }
cargo fetch --manifest-path ../gpui-libmpv/Cargo.toml
source=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/gpui_renderer_d3d11-0.3.0 | head -n 1)
cp -r "$source" gpui_renderer_d3d11
rm -f gpui_renderer_d3d11/.cargo-ok gpui_renderer_d3d11/Cargo.lock
find gpui_renderer_d3d11 -name '*.rs' -exec sed -i 's/\r$//' {} +
patch -p1 -d gpui_renderer_d3d11 < gpui.patch
