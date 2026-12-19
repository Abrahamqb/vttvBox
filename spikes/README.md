# Spikes técnicos (descartables)

Pruebas para verificar el riesgo principal de AD-11 (`docs/features/primera-prueba-de-reproduccion/decisiones.md`): que los fotogramas de libmpv se puedan dibujar dentro de una ventana de GPUI. No son código del producto y no tienen historia. No se fusionan a `develop` ni a `main`; esta rama existe para probarlas en otro equipo.

## Estado al 2026-12-18

| Prueba | Estado | Evidencia |
| --- | --- | --- |
| `mpv-headless`: libmpv entrega fotogramas por renderizado de software | observado en un equipo con gráficos Intel UHD, en modo `debug` | 12 fotogramas de 640x360, todos distintos y no vacíos; `current-vo = libmpv`. El valor de FPS de esa ejecución no sirve: era `debug` y el cálculo de la suma de verificación lo ralentizaba. |
| `gpui-libmpv`: GPUI compila | las dependencias de `gpui` 0.3.0 compilaron; el código de esta prueba **no se llegó a compilar** | la compilación se detuvo antes de terminar |
| `gpui-libmpv`: los fotogramas se ven en la ventana | **sin observar** | pendiente |
| La DLL es solo LGPL | **sin observar** | solo lo respalda el nombre del archivo `mpv-dev-lgpl-...` |

## Preparar libmpv (compilación LGPL de la comunidad, no oficial)

1. Descargar `mpv-dev-lgpl-x86_64-20261218-git-af46702b05.7z` de la publicación `2026-12-18-af46702b05` del repositorio `zhongfly/mpv-winbuild` en GitHub.
2. Su SHA-256 según GitHub es `250c39f30a5d6ac61b0a962936dfe34661c867790eb5263b6a0d039b3afdb504`. Comprobarlo antes de usarlo. Esto confirma integridad respecto a GitHub, no que quien lo compiló sea de confianza.
3. Extraer `libmpv-2.dll`. No se versiona (el `.gitignore` la excluye). Es un binario de terceros.

## Prueba 1: `mpv-headless`

```
cd spikes/mpv-headless
cargo build --release
copy <ruta>\libmpv-2.dll target\release\
target\release\spike-mpv-headless.exe
```

Esperado: `render_context_create(sw) -> 0`, `frames_rendered` mayor que 0, `non_blank` igual a `frames_rendered`, `distinct_frames` mayor que 1. Anotar `avg_fps` (en `release`).

## Prueba 2: `gpui-libmpv`

Necesita Windows con las herramientas de compilación de Visual Studio 2022 y una GPU con soporte de DirectX. La compilación de `gpui` es larga.

```
cd spikes/gpui-libmpv
cargo build --release
copy <ruta>\libmpv-2.dll target\release\
target\release\spike-gpui-libmpv.exe
```

Esperado: una ventana de 700x440 con una carta de ajuste en movimiento (`testsrc2`) durante unos 9 segundos. Al cerrarse imprime `RESULT produced_by_mpv=N shown_in_gpui=M`. Anotar:

- si la imagen se ve y se mueve de forma fluida (sí o no, y cuántos fotogramas por segundo aproximados);
- los valores de `produced_by_mpv` y `shown_in_gpui`;
- el uso de CPU durante la ejecución;
- cualquier error de compilación. El código de esta prueba nunca se compiló, así que puede necesitar correcciones por cambios en la API de `gpui`.

## Qué decide el resultado

- Si los fotogramas se ven con fluidez razonable, AD-11 sigue en pie. El renderizado de software es el camino más lento. Una vía por GPU (OpenGL o D3D11) quedaría como optimización posterior.
- Si no se ve o es inutilizable, se reabre AD-11 y se evalúa la alternativa de GStreamer con `gpui-video-player`.
- En ambos casos, registrar el resultado en `decisiones.md` (AD-11) con fecha, equipo y evidencia.
