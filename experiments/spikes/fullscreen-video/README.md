# V2: vídeo a pantalla completa con controles encima (HU-18)

Spike desechable de la fase 0 (`docs/features/interfaz-adaptativa/plan.md`, V2). No es código del producto. Reproduce con libmpv (render por software, igual que AD-11 y AD-24) dentro de una ventana GPUI, la lleva a pantalla completa con `Window::toggle_fullscreen` y dibuja encima una banda de cristal (`#111315` al 72 %), una barra superior y un panel flotante con `deferred`. Mide fotogramas entregados a la vista por segundo, CPU y memoria, y prueba un desenfoque local.

Fecha: 2026-12-20. Equipo: i5-10300H (8 hilos), Intel UHD + GTX 1650 Ti, un monitor de 1920 × 1080, Windows 11. gpui 0.3.0. DLL: `libmpv-2.dll` LGPL (la misma de AD-11). Medios: los de `experiments/test-addon/make-media.sh` (854 × 480, 30 fps, 30 s, con bucle): `prueba.mp4`, `prueba.mkv` y `hls/index.m3u8`. Cada medición es una sola ejecución. HLS se probó desde un archivo local (`hls/index.m3u8`), no por HTTP.

Qué cuentan las cifras de fps: son fotogramas entregados a la vista (el contador `shown` de `main.rs` sube en `view.update`), no fotogramas presentados en pantalla. El pintado y la presentación no se verificaron. Hay dos métricas. `shown_fps_avg` es `shown` entre los segundos totales de la ejecución, con la carga y la entrada a pantalla completa incluidas. `steady_avg_fps` y `steady_min_fps` se calculan por segundo sin los 2 primeros, es decir, en régimen.

## Resultado

| Criterio de la tarea | Estado | Evidencia |
| --- | --- | --- |
| Reproducir HLS, MKV y MP4 con `toggle_fullscreen` | pass | los tres a 29,1 a 29,7 fps de entrega medios (`shown_fps_avg`, incluye la carga), mínimo de 29 por segundo en régimen, con `is_fullscreen=true` y viewport 1920×1080. |
| Umbral propuesto: 24 fps durante 60 s con controles visibles | pass | MP4, 60 s, banda, barra, panel y desenfoque: 30,0 fps de entrega medios en régimen (`steady_avg_fps`, 58 s tras descartar los 2 primeros), mínimo 29 en cualquier segundo de esos 58. Mismo resultado sin desenfoque. Es entrega a la vista, no presentación verificada. |
| Presentar el búfer de 960 × 540 a 1080p | pass | ver tabla de rendimiento. |
| Presentar a 4K | blocked | el equipo solo tiene un monitor de 1080p y no se toca la configuración de pantalla. Solo se midió un búfer de 3840 × 2160 escalado a 1080p, que no es lo mismo que una pantalla 4K. |
| Banda, panel, contraste, clic y teclado con `deferred` | pass | ver tabla de entrada. |
| Foco de teclado tras un clic dentro del panel | blocked | no se observó: la raíz ya tenía el foco en la prueba. |
| Desenfoque local | pass (viable, con matiz) | ver más abajo. |
| Sonido | blocked | `ao=null`: el sonido no se midió y no se toca el volumen. CA-18.5 sigue siendo del usuario. |

## Rendimiento (búfer de libmpv presentado en pantalla completa 1920 × 1080)

CPU en % de un núcleo (promedio por segundo, sin los 2 primeros), muestreado desde fuera con `run.ps1`. "fps en régimen" es `steady_avg_fps` y mínimo `steady_min_fps`: fotogramas entregados a la vista por segundo, sin los 2 primeros segundos.

| Configuración | Duración | fps en régimen (medio / mínimo) | CPU | Memoria máx. |
| --- | --- | --- | --- | --- |
| MP4, 960×540, sin controles | 30 s | 30,0 / 29 | 34 % | 107 MB |
| MP4, 960×540, controles sin desenfoque | 60 s | 30,0 / 29 | 29 % | 106 MB |
| MP4, 960×540, controles con desenfoque | 60 s | 30,0 / 29 | 31 % | 105 MB |
| MKV, 960×540, controles con desenfoque | 20 s | 29,9 / 29 | 29 % | 103 MB |
| HLS, 960×540, controles con desenfoque | 20 s | 30,0 / 29 | 36 % | 109 MB |
| MP4, ventana 1280×720, controles con desenfoque | 20 s | 30,0 / 30 | 31 % | 106 MB |
| MP4, búfer 1920×1080, controles con desenfoque | 30 s | 30,0 / 29 | 73 % | 144 MB |
| MP4, búfer 3840×2160 (en pantalla 1080p), controles con desenfoque | 15 s | 28,2 / 27 | 257 % | 281 MB |

Lecturas:

- Los controles y el desenfoque no se notan en el coste (29 a 34 % con y sin ellos, dentro del ruido de una sola ejecución).
- El límite de 30 fps lo pone el medio de prueba (30 fps), no el equipo. No se midió el techo real: `untimed=yes` no quitó el límite con `vo=libmpv`, y `render_ms` (unos 30 ms) incluye la espera de mpv, no es coste de CPU. El margen se lee por la CPU: 960×540 usa cerca de un tercio de un núcleo, 1080p cerca de tres cuartos y un búfer 4K más de dos núcleos con 27 a 29 fps. Con un medio de 60 fps o un 1080p real el coste sería mayor y no se midió.
- El cuello de botella del búfer grande es la CPU: el render por software, la conversión `bgr0` a BGRA (1 ms a 1080p, 4,8 ms a 2160p) y la subida de la textura. Para 4K real haría falta render por GPU (OpenGL o D3D11), como ya anota AD-11.
- Alternar pantalla completa y ventana cinco veces seguidas (`--fs 1,0,1,0,1`): cada cambio fue correcto (`is_fullscreen` y viewport 1920×1080 o 1280×720), con un bache en el segundo del cambio (mínimo de 12 fotogramas en ese segundo, 26 fps medios en los 20 s).
- Las imágenes de prueba son de 854 × 480 ampliadas, así que no sirven para juzgar la nitidez de 960 × 540 frente a 1080p.

## Entrada, foco y `deferred` (`input.ps1`, entrada real de Windows)

Con la ventana en pantalla completa se hicieron clics reales y teclas con `SetCursorPos`, `mouse_event` y `keybd_event`. El panel flotante y la banda usan `.occlude()`.

| Acción | Esperado | Observado |
| --- | --- | --- |
| Clic en "Pausa" y en "-10 s" (banda) | `clicks_band` +2 | 2 |
| Clic en fondo vacío de la banda | no llega al vídeo | `clicks_video` no sube (inferido: la banda no tiene contador propio) |
| Clic en "Elegir" (panel `deferred`) | `clicks_panel` +1 | 1 |
| Clic en fondo del panel | no llega al vídeo | `clicks_video` no sube |
| Clic en el vídeo | `clicks_video` +1 | 1 (único clic que llegó al vídeo) |
| Espacio y luego F | el foco sigue en la raíz y las teclas llegan | `keys_space=1`, `keys_f=1`, F salió de pantalla completa |

Nota: `clicks_panel_bg` salió 2 porque el clic en "Elegir" también burbujea al `on_click` del panel padre; es el comportamiento normal de GPUI y no una fuga al vídeo. El pico de 0 fps de esa ejecución es la pausa que provocó el clic en "Pausa" hasta que Espacio la quitó.

No se probó: el foco de teclado después de hacer clic dentro del panel (aquí la raíz ya lo tenía; queda `blocked`), ni mando (V1).

## Contraste y desenfoque

- GPUI 0.3.0 no ofrece un desenfoque local de elementos. Lo único que hay es el fondo de ventana `Blurred`, que desenfoca lo que hay detrás de la ventana, no el vídeo de dentro.
- El desenfoque local depende de tener los píxeles en CPU (render por software). Si se pasa a render por GPU para 4K, ese camino desaparece y habría que resolverlo en la GPU.
- Como el programa ya tiene los píxeles del fotograma, el desenfoque local es posible por CPU: se recorta la franja de la banda, se reduce 8 veces con promedio y se aplican dos pasadas de caja 3 × 3. La franja se pinta bajo el tinte con `object_fit(Fill)` y la GPU la amplía con filtrado lineal. Costó 0,11 ms por fotograma a 960×540, 0,40 ms a 1080p y 1,8 ms a 2160p. La captura `evidence/fullscreen-controles-blur.jpg` lo muestra.
- Contraste del texto blanco sobre la banda: el peor caso medido (el píxel más claro de la franja) dio 7,5 : 1 sin desenfoque y 7,9 : 1 con él. Como el peor caso posible es un píxel blanco puro, cualquier contenido da al menos unos 7,5 : 1, por encima de 4,5 : 1 (AA). El tinte al 72 % basta; el desenfoque es solo estético. Esto se calculó sobre los píxeles del búfer, no se midió con ojos.

Decisión propuesta [no aprobada]: el desenfoque es viable y barato, pero solo útil para el aspecto; para el hito M2 conviene la banda translúcida al 72 % sin desenfoque, y dejar el desenfoque local como mejora posterior. Presentación: un búfer de 960 × 540 sostiene el umbral con un medio de 854 × 480 a 30 fps, con un tercio de núcleo, y la GPU lo amplía. La decodificación real de 1080p, 4K y 60 fps no se midió. Un búfer 2160p por software no sostiene el umbral (27 a 29 fps, 257 % de CPU) y 4K requiere render por GPU. Una pantalla 4K mostrando un búfer de 1080p o menor queda sin probar. Subir el búfer a 1080p costó 73 % de un núcleo con ese mismo medio de 480p.

## Qué no se observó

- 4K real, y qué adaptador de GPU eligió GPUI (no se registró).
- Sonido y volumen (`ao=null`), a propósito.
- Los botones "-10 s" y la barra no hacen salto real: solo cuentan clics. El salto y el volumen son del puerto de HU-18.
- Una sola ejecución por configuración, en un solo equipo.

## Cómo reproducir

Necesita `libmpv-2.dll` (ver `experiments/spikes/README.md`) y los medios de `experiments/test-addon/make-media.sh`. Reutiliza el `target` del repositorio para no recompilar GPUI.

```
cd experiments/spikes/fullscreen-video
CARGO_TARGET_DIR=../../../target cargo build --release
copy <ruta>\libmpv-2.dll ..\..\..\target\release\
powershell -File bench.ps1 -Media <carpeta de medios> -Set a     # 5 configuraciones, unos 4 min
powershell -File bench.ps1 -Media <carpeta de medios> -Set b     # 7 configuraciones, unos 3 min
powershell -File input.ps1                                       # clics y teclas, 16 s
```

Cada ejecución se cierra sola (`--secs`). Opciones del binario: `--src`, `--w`, `--h`, `--secs`, `--controls on`, `--blur on`, `--fs 1,0,1` (secuencia de pantalla completa, un cambio cada 2 s desde el segundo 1) y `--opt k=v,k=v` (opciones de mpv). `input.ps1` mueve el cursor y supone una pantalla de 1920 × 1080; no lo uses mientras trabajas. `run.ps1` ejecuta una configuración y añade la línea `SAMPLER` con CPU y memoria.

Revisión: Claude Sonnet, 2026-12-20, contexto limpio (Codex no disponible por límite de uso; desvío del plan aprobado por el usuario).
