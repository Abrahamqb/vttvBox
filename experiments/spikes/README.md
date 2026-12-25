# Spikes técnicos (descartables)

Pruebas para verificar el riesgo principal de AD-11 (`docs/features/primera-prueba-de-reproduccion/decisiones.md`): que los fotogramas de libmpv se puedan dibujar dentro de una ventana de GPUI. No son código del producto y no tienen historia. Viven en `develop` fuera del workspace del producto, para poder repetir la prueba en otro equipo.

## Estado al 2026-12-18

| Prueba | Estado | Evidencia |
| --- | --- | --- |
| `mpv-headless` en release | observado | 164/164 fotogramas distintos y no vacíos, 27,3 FPS, renderizado de software, i5-10300H. |
| `gpui-libmpv` compila | observado | un ajuste: `Entity::read_with` devuelve el valor directamente en gpui 0.3.0. Compilado con VS Community 2026. |
| `gpui-libmpv`: los fotogramas se ven en la ventana | observado | `produced_by_mpv` entre 387 y 388, `shown_in_gpui=270`; captura con el fotograma correcto; el usuario no vio tirones. Unos 21 FPS recibidos, probablemente limitados por el temporizador (inferido). |
| La DLL es solo LGPL | observado en parte | mpv `-Dgpl=false`; FFmpeg LGPL v3 según el `ffmpeg.exe` de la misma release; libuavs3d sin verificar. |

Antecedente: la primera ejecución, en `debug` y con gráficos Intel UHD, entregó 12 fotogramas de 640x360 distintos y no vacíos (`current-vo = libmpv`). Su FPS no sirve porque era `debug`.

## Preparar libmpv (compilación LGPL de la comunidad, no oficial)

1. Descargar `mpv-dev-lgpl-x86_64-20261218-git-af46702b05.7z` de la publicación `2026-12-18-af46702b05` del repositorio `zhongfly/mpv-winbuild` en GitHub.
2. Su SHA-256 según GitHub es `250c39f30a5d6ac61b0a962936dfe34661c867790eb5263b6a0d039b3afdb504`. Comprobarlo antes de usarlo. Esto confirma integridad respecto a GitHub, no que quien lo compiló sea de confianza.
3. Extraer `libmpv-2.dll`. No se versiona (el `.gitignore` la excluye). Es un binario de terceros.

## Prueba 1: `mpv-headless`

```
cd experiments/spikes/mpv-headless
cargo build --release
copy <ruta>\libmpv-2.dll target\release\
target\release\spike-mpv-headless.exe
```

Esperado: `render_context_create(sw) -> 0`, `frames_rendered` mayor que 0, `non_blank` igual a `frames_rendered`, `distinct_frames` mayor que 1. Anotar `avg_fps` (en `release`).

## Prueba 2: `gpui-libmpv`

Necesita Windows con las herramientas de compilación de Visual Studio 2022 y una GPU con soporte de DirectX. La compilación de `gpui` es larga.

```
cd experiments/spikes/gpui-libmpv
cargo build --release
copy <ruta>\libmpv-2.dll target\release\
target\release\spike-gpui-libmpv.exe
```

Esperado: una ventana de 700x440 con una carta de ajuste en movimiento (`testsrc2`) durante unos 9 segundos. Al cerrarse imprime `RESULT produced_by_mpv=N shown_in_gpui=M`. Anotar:

- si la imagen se ve y se mueve de forma fluida (sí o no, y cuántos fotogramas por segundo aproximados);
- los valores de `produced_by_mpv` y `shown_in_gpui`;
- el uso de CPU durante la ejecución;
- cualquier error de compilación. El código compiló el 2026-12-18 con `gpui` 0.3.0; otra versión de `gpui` puede requerir ajustes de API.

## Qué decide el resultado

- Si los fotogramas se ven con fluidez razonable, AD-11 sigue en pie. El renderizado de software es el camino más lento. Una vía por GPU (OpenGL o D3D11) quedaría como optimización posterior.
- Si no se ve o es inutilizable, se reabre AD-11 y se evalúa la alternativa de GStreamer con `gpui-video-player`.
- En ambos casos, registrar el resultado en `decisiones.md` (AD-11) con fecha, equipo y evidencia.

Para usar la DLL con la aplicación (HU-03, AD-24) basta copiarla junto a `vttvbox.exe` o apuntar `VTTVBOX_LIBMPV` a ella. Los medios y el addon de prueba de HU-03 están en `experiments/test-addon/`.

## Vídeo por GPU (HU-115)

`gpu-video` compara tres vías para dibujar el vídeo por GPU dentro de una ventana de GPUI. Los resultados están en [su README](gpu-video/README.md).
