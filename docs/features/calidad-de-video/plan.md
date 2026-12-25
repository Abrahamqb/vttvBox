> Estado: aprobado por el usuario el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: calidad de vídeo

La feature es grande, así que se divide en cortes. Cada uno se puede entregar solo, y todos necesitan el primero.

## Corte 1: vídeo por GPU (HU-115 a HU-118)

1. HU-110 (feature de optimización): la herramienta que mide.
2. HU-115: prototipo desechable y decisión.
3. HU-116 con HU-118: la vía nueva y la vuelta a la actual van juntas.
4. HU-120: la ventana aparte, el selector y el reinicio. Implementada. Para cerrarla hay que arrastrar la ventana con el ratón entre los dos monitores con «Ventana Win32 (HWND)», mirar Alt+Tab y la barra de tareas, y probar con un mando y en otro sistema.
5. HU-117: dibujar por encima de 1080p donde haya vídeo por GPU. El tope se queda como respaldo ([AD-154](decisiones.md#ad-154-el-tope-de-1080p-queda-como-respaldo)).

Vías que HU-115 comparó en Windows (2026-12-24), con las medidas en su [prototipo](../../../experiments/spikes/gpu-video/README.md). Las tres funcionan y bajan la CPU de 1080p a 60 fps del 136 % a entre el 11 y el 14 % de un núcleo. El usuario eligió la segunda por defecto y la tercera como opción ([AD-157](decisiones.md#ad-157-el-vídeo-por-gpu-usa-composición-y-la-vía-se-elige-en-configuración)):

| Vía | HDR | Riesgo |
| --- | --- | --- |
| mpv dibuja en una textura y GPUI la pinta | No: la ventana de GPUI es de 8 bits | Modificar GPUI. Redibuja la interfaz con cada fotograma |
| mpv entrega su superficie y se compone debajo de la de GPUI en la misma ventana | Posible | Modificar GPUI, que crea la composición y no la expone. El vídeo llega algo tarde al agrandar la ventana |
| mpv en una ventana propia debajo de una de GPUI transparente | Posible | Sin tocar GPUI, pero el vídeo sale negro al compartir solo esa ventana |

## Cortes siguientes, por detallar

2. **Movimiento.** Sincronizar con el monitor, igualar su frecuencia al vídeo y volver a la anterior al salir, y fotogramas intermedios: los de mpv para cualquier tarjeta y los de AMD donde existan. Primero lo que quita tirones sin inventar imagen.
3. **HDR y color.** HDR en pantallas que lo admitan, ajuste escena a escena en las que no, y quitar bandas.
4. **Mejora de la imagen.** RTX Video Super Resolution y RTX Video HDR, Intel, AMD y escaladores para cualquier tarjeta, cada uno solo si el equipo lo admite.

Las opciones de cada corte entran en la sección «Vídeo» de Configuración (HU-120, AD-157).

**Linux y macOS.** Cada corte dice qué ofrece en los tres sistemas, según la [investigación](investigacion.md). La vía por GPU de cada uno se programa cuando haya un equipo donde observarla. En macOS GPUI ya admite superficies y vistas nativas; en Linux hay que resolver lo mismo que en Windows.

**Valores por defecto propuestos.** Encendido lo que mejora sin inventar imagen: decodificar por hardware, sincronizar con el monitor, ajuste de HDR y quitar bandas. Apagado lo que cambia la imagen o la pantalla: fotogramas intermedios, conversión de SDR a HDR y cambio de frecuencia del monitor.

## Preguntas abiertas

1. ¿«Vídeo» es una sección de Configuración o un grupo dentro de Rendimiento? Se hizo como sección (AD-157), pendiente de confirmar.
2. ¿Quién puede probar en una NVIDIA RTX, una AMD, una pantalla HDR, Linux y macOS? Sin ellos, esos criterios quedan en `blocked` y sus historias no se publican (AD-133).
3. ¿Se actualiza libmpv? La interpolación por movimiento necesita una copia posterior al 2026-12-16, y Linux y macOS necesitan la suya. Se decide en el corte 2, con la publicación que exista entonces.

## Fuera de esta feature

- Incluir SVP o RIFE: SVP es un programa con licencia propia, y RIFE exige VapourSynth instalado y una tarjeta potente. La interpolación de mpv busca lo mismo sin instalar nada; se comparará en el corte 2.
- NVIDIA Smooth Motion: solo está documentado para juegos.
- Audio sin decodificar por HDMI: es otra feature.

## Autorización

Aprobados por el usuario la investigación, los requisitos, las historias del corte 1 y el plan (2026-12-24). La vía que salga de HU-115 se le presenta antes de HU-116, y cada corte siguiente antes de programarlo.
