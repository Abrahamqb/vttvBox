# Vídeo por GPU dentro de la ventana (HU-115)

Prototipo descartable de la historia HU-115 (`docs/features/calidad-de-video/historias.md`). No es código del producto. Pone vídeo de libmpv dibujado por GPU debajo de controles translúcidos de GPUI, por tres vías:

- **textura**: mpv dibuja en la propia textura de la ventana, antes que la interfaz.
- **composicion**: mpv entrega su superficie y Windows la compone debajo de la interfaz, en la misma ventana.
- **ventana**: mpv dibuja en una ventana propia, colocada debajo de una de GPUI transparente.

Fecha: 2026-12-24. Equipo: i5-10300H, Intel UHD (monitor secundario, 60 Hz) y GTX 1650 Ti (monitor principal, 180 Hz), los dos de 1920×1080, Windows 11, gpui 0.3.0. Ventana de 1600×900 en el monitor secundario, vídeos sintéticos, 8 segundos y una sola toma por caso. CPU en porcentaje de un núcleo.

## Consumo

| Vídeo | Hoy, en la aplicación | textura | composicion | ventana |
| --- | --- | --- | --- | --- |
| 1080p, 24 fps: CPU | 32 % | 10 % | 4 % | 3 a 7 % |
| 1080p, 60 fps: CPU | 136 % | 11 % | 14 % | 12 % |
| 4K, 24 fps: CPU | 123 % | 16 % | 3 % | 7 % |
| 1080p, 24 fps: GPU (dibujo / decodificación) | sin medir | 3 / 5 % | 2 / 5 % | 2 / 5 % |
| 1080p, 60 fps: GPU | sin medir | 7 / 12 % | 6 / 12 % | 7 / 12 % |
| 4K, 24 fps: GPU | sin medir | 9 / 9 % | 8 / 9 % | 5 / 9 % |
| Memoria con 1080p 60 fps / 4K | 337 / 699 MB | 248 / 385 MB | 240 / 378 MB | 271 / 405 MB |

«Hoy» es la aplicación entera, con su interfaz; el prototipo solo tiene dos bandas de controles, así que la diferencia real será algo menor. En «ventana», el dibujo se hizo en la Intel y la decodificación en la NVIDIA.

Con la Intel UHD, «composicion» dio 13 % de CPU y 72 % de gráfica en 1080p a 60 fps, y 7 % y 72 % en 4K, con 1,2 GB de memoria.

mpv no contó fotogramas perdidos durante la medida, salvo 43 en una toma de «ventana» a 24 fps que no se repitió. mpv no conoce la frecuencia del monitor en «textura» ni en «composicion», y en «ventana» dijo 60 Hz, que es la del monitor donde se midió. No se probó si se entera al cambiar de monitor. Contar cero perdidos no demuestra que se presentaran todos.

## Comportamiento

| Prueba | textura | composicion | ventana |
| --- | --- | --- | --- |
| Controles translúcidos encima, pausa y salto con clic | bien | bien | bien |
| Minimizar, restaurar, pantalla completa y volver | bien; al estar minimizada pierde fotogramas | bien | bien |
| Pasar al otro monitor | bien | bien | bien |
| Desfase del borde derecho al agrandar la ventana | 0 a 4 px | 0 a 24 px, unas dos pasadas; 0 al parar | 1 a 4 px |
| Desfase al mover | 0 | 0 | 1 px |
| Capturar o compartir solo esa ventana | se ve el vídeo | se ve el vídeo | **sale negro** |

La ventana se movió con órdenes, no arrastrándola con el ratón.

## Lo que decide

| | textura | composicion | ventana |
| --- | --- | --- | --- |
| Modificar GPUI | sí | sí | no: probado con GPUI publicado |
| HDR (deducido, sin pantalla para verlo) | no: la ventana es de 8 bits | posible: la superficie es de mpv | posible |
| La interfaz se redibuja con cada fotograma | sí | no | no |
| Equivalente en macOS (deducido) | superficie de GPUI | capa o vista nativa debajo | ventana hija |
| Equivalente en Linux (deducido) | modificar el otro dibujante de GPUI | subsuperficie de Wayland | no en Wayland |

GPUI ocupa la capa inferior de la ventana (`CreateTargetForHwnd(hwnd, false)`) y la que queda libre va encima de los controles, así que «composicion» no se puede hacer desde fuera.

**Recomendación:** «composicion». Es la única que reúne poco consumo, HDR posible y vídeo visible al compartir la ventana. Cuesta mantener un parche pequeño de GPUI (en `gpui.patch`, junto al de «textura») y corregir el retraso al agrandar. Si no se quiere una copia de GPUI, «ventana» es la alternativa. La decisión es del usuario (CA-115.5).

## Repetirlo

```
cd experiments/spikes/gpu-video
sh preparar.sh
cargo build --release
copy <ruta>\libmpv-2.dll target\release\
target\release\spike-gpu-video.exe composicion <vídeo>
```

`preparar.sh` crea la copia de GPUI con `gpui.patch`; Git la ignora. Para probar «ventana» con GPUI sin cambios, quitar `[patch.crates-io]` de `Cargo.toml` y compilar con `--no-default-features`. Se puede añadir cualquier opción de mpv al final, por ejemplo `"d3d11-adapter=Intel(R) UHD Graphics"`.
