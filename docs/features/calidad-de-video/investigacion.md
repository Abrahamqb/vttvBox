> Estado: aprobado por el usuario el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Investigación: calidad de vídeo

Qué tecnologías existen, en qué sistemas funcionan y qué permite hoy el reproductor. Cada dato dice si se observó en el equipo de desarrollo o si solo lo dice una fuente. «Sin verificar» es conocimiento del asistente sin fuente ni prueba.

## Cómo llega hoy el vídeo a la pantalla

mpv decodifica con la GPU, copia cada fotograma a la memoria, lo convierte con la CPU a 8 bits y a 1920×1080 como máximo, y GPUI lo vuelve a subir a la GPU (AD-24, AD-72). De ahí salen tres límites:

- un vídeo 4K se ve a 1080p;
- no puede haber HDR, ni 10 bits, ni ninguna mejora que trabaje en la GPU;
- cuanto mayor es el vídeo, más trabaja la CPU.

## Lo medido

Portátil con i5-10300H, Intel UHD y GTX 1650 Ti, vídeos sintéticos de 60 s y ventana de 1600×900 en el monitor de 60 Hz. CPU en porcentaje de un núcleo. Una sola toma de 10 a 12 s por caso: vale el orden de magnitud, no la cifra.

| Vídeo | La aplicación hoy | El mismo mpv dibujando por GPU en su ventana |
| --- | --- | --- |
| H.264 1080p, 24 fps | 32 %, 293 MB | 3 %, 217 MB |
| H.264 1080p, 60 fps | 136 %, 337 MB | 10 %, 254 MB |
| HEVC 10 bits 4K, 24 fps, 30 Mbps | 123 %, 699 MB, mostrado a 1080p | 4 %, 404 MB, a 4K |

- A pantalla completa, el de 1080p a 24 fps cuesta un 42 % en la aplicación.
- La segunda columna no incluye la interfaz, así que la aplicación no bajará tanto. No se comprobó cuántos fotogramas llega a mostrar la aplicación a 60 fps, ni cuál de las dos tarjetas decodificó.

### Con una gráfica integrada

El usuario preguntó por quien no tiene tarjeta dedicada (2026-12-24). El mismo mpv, en su ventana y dibujando con la Intel UHD de este portátil:

| Vídeo | CPU | Uso de la gráfica | Fotogramas perdidos |
| --- | --- | --- | --- |
| H.264 1080p, 24 fps | 7 % | 38 % | 0 |
| H.264 1080p, 60 fps | 8 % | 69 % | 0 |
| HEVC 10 bits 4K, 24 fps | 1 % | 67 % | 0 |
| 1080p a 24 fps, sincronizado con el monitor y con interpolación simple | 11 % | 50 % | 0 |
| 1080p a 24 fps, con escalador de calidad y sin bandas | 6 % | 70 % | 0 |
| 1080p a 24 fps, ampliado al doble con el modo de Intel | 11 % | 75 % | 0 |

- Una integrada de 2020 puede con el vídeo por GPU, también en 4K, y es quien más gana: hoy ese trabajo lo hace la CPU.
- Le queda poco margen para mejoras, y menos con la interfaz encima, que aquí no se cuenta. En 4K usó 1,2 GB de memoria.
- Que el modo de Intel se acepte no demuestra que mejore la imagen. AMD integrada, Intel más antiguas y equipos sin decodificación HEVC están sin probar.

## Qué trae la copia de libmpv del proyecto

No es la misma en cada sistema (AD-85):

| Sistema | Copia | Consecuencia |
| --- | --- | --- |
| Windows | Compilación del 2026-12-07: 0.42 más los cambios hasta esa fecha | La de la tabla siguiente. |
| Linux | 0.42.0 publicada | Su API de dibujo no permite elegir `gpu-next`, que llegó el 2026-11-22. Para HDR y fluidez dentro de la ventana hace falta una copia más nueva. |
| macOS | Ninguna: la persona la pone | Hay que decidir de dónde sale. |

En Windows:

| Capacidad | Resultado |
| --- | --- |
| Dibujar en una textura Direct3D 11 de la aplicación | Observado: el contexto se crea. No se llegó a dibujar un fotograma. |
| Entregar una superficie propia para componerla (`d3d11-output-mode=composition`) | Observado: entrega la superficie con `gpu-next`, reproduce 4K y cambia de tamaño. No se probó dentro de la ventana de GPUI. En este modo mpv no conoce la frecuencia del monitor: se la tiene que dar la aplicación. |
| Filtro de NVIDIA e Intel (`d3d11vpp`) | Observado: el filtro se crea. En la GTX el escalado usa la GPU (26 %) sin que sea RTX. |
| RTX Video HDR en una tarjeta que no es RTX | Observado: no da error y mpv marca la imagen como HDR. Los colores pueden salir mal. |
| Filtro de fluidez de AMD (`amf_frc`) sin tarjeta AMD | Observado: el vídeo se queda sin imagen. |
| VapourSynth, que necesitan SVP y RIFE | Observado: viene compilado, y un guion que no se puede abrir deja el vídeo sin imagen. No se probó uno válido. |
| Interpolación por movimiento propia de mpv | Observado: la rechaza. Entró en mpv el 2026-12-16; hace falta una copia más nueva. |

**Conclusión.** mpv no avisa de forma fiable cuando el equipo no admite una mejora. La aplicación tiene que comprobar antes el sistema y la tarjeta, y quitar la mejora si el vídeo deja de verse.

## GPUI es el punto delicado

| Sistema | Qué admite GPUI 0.3 | Fuente |
| --- | --- | --- |
| Windows | No dibuja superficies externas (la función existe y está vacía) y su ventana es de 8 bits, sin HDR. | código de `gpui_renderer_d3d11` |
| Linux | No dibuja superficies externas («macOS-only», dice su comentario). | código de `gpui_renderer_wgpu` |
| macOS | Dibuja superficies de vídeo y admite vistas nativas dentro de la ventana. | código de `gpui` |

Un vídeo dibujado a través de GPUI en Windows sería SDR de 8 bits. HDR y RTX Video HDR necesitan que mpv tenga su propia superficie debajo de los controles.

## Tecnologías por sistema

«Vía» es lo que usaría la aplicación. Nada de Linux ni macOS se ha observado: no hay equipo para probarlo.

### Lo que pidió el usuario

| Tecnología | Windows | Linux | macOS |
| --- | --- | --- | --- |
| Decodificar por hardware | D3D11VA para NVIDIA, AMD e Intel; NVDEC solo NVIDIA. Ya se usa, con copia a memoria; falta quitar la copia. | VA-API (AMD e Intel), NVDEC (NVIDIA) y Vulkan Video. | VideoToolbox. |
| Escalado con IA de la tarjeta | RTX Video Super Resolution (RTX 20 o posterior) e Intel VSR, con `d3d11vpp`. AMD, con el filtro `sr_amf` de FFmpeg, por comprobar en nuestra copia. | Sin vía de escritorio: el RTX Video SDK es solo Windows y el SDK de NVIDIA para Linux es para servidores. Se cubre con los escaladores para cualquier tarjeta. | Super resolución de VideoToolbox, macOS 26. mpv no la integra: habría que programarla. |
| Convertir SDR a HDR | RTX Video HDR con `d3d11vpp`. No se encontró equivalente de AMD ni de Intel. | Conversión de mpv para cualquier tarjeta. | Conversión de mpv para cualquier tarjeta. |
| Igualar la frecuencia del monitor | Cambiar el modo de la pantalla, sin verificar. `SetPresentDuration` evita el parpadeo, pero solo en paneles integrados. | X11 lo permite; en Wayland depende del escritorio. Sin verificar. | `CGDisplaySetDisplayMode`. La API de Apple que lo hace sola es solo de tvOS y visionOS. |
| Más fluidez con fotogramas intermedios | AMD: `amf_frc`. NVIDIA Smooth Motion: solo se encontró documentado para juegos. | La de mpv, para cualquier tarjeta. | La de mpv, o la conversión de frecuencia de VideoToolbox (macOS 15.4), que habría que programar. |
| SVP | Programa aparte, con versión gratuita y de pago, que se conecta a mpv por VapourSynth. | Igual. | Igual. |

### Lo que faltaba en la lista

| Tecnología | Qué aporta | Sistemas |
| --- | --- | --- |
| HDR de verdad (HDR10) | Los vídeos HDR se ven en HDR si la pantalla lo admite. | Windows; Linux solo en Wayland con un escritorio que lo admita (X11 no); macOS con EDR. |
| Conversión de HDR a SDR | Un vídeo HDR se ve con colores naturales en una pantalla que no lo es. Con `gpu-next` se ajusta escena a escena. | Los tres |
| Dolby Vision | mpv usa sus datos para dibujar en HDR10 o SDR; no envía Dolby Vision a la pantalla. | Los tres, sin verificar |
| Sincronizar el vídeo con el monitor (`display-resample`) | Quita los tirones periódicos de 24 fps en 60 Hz sin inventar fotogramas ni cambiar de modo. Observado junto con la interpolación simple: 8 % de CPU. | Los tres |
| Interpolación por movimiento de mpv | Fotogramas intermedios como los de SVP, sin programas aparte. Es de hace una semana y su calidad está sin comparar. | Donde funcione `gpu-next` |
| Escaladores de calidad | `ewa_lanczos` y otros, sin depender de la marca. Observado: 7 % de GPU en 1080p. | Los tres |
| Escaladores entrenados | ArtCNN y Anime4K (licencia MIT), y FSRCNNX (GPL). Su calidad y su coste están sin medir. | Los tres |
| Quitar bandas y tramado | Cielos y sombras sin escalones, y 10 bits en pantallas de 8. | Los tres |
| Desentrelazar | Para televisión y DVD antiguos. | Los tres |
| Frecuencia variable (G-Sync, FreeSync, ProMotion) | Puede evitar el cambio de modo. Sin verificar en vídeo. | Depende de la pantalla |
| Elegir la tarjeta en portátiles con dos | Decodificar con la integrada para ahorrar o con la dedicada para mejorar. | Windows y Linux |
| Audio sin decodificar por HDMI (Dolby, DTS) | Para receptores y barras de sonido. Es audio: feature aparte. | Windows y Linux, por comprobar |

## Qué no se puede comprobar en este equipo

- RTX Video Super Resolution y RTX Video HDR: hace falta una NVIDIA RTX 20 o posterior.
- Lo de AMD y lo de Intel Arc: hace falta una de esas tarjetas. Intel VSR en la UHD de este equipo está sin comprobar.
- HDR en pantalla: no se sabe si alguno de los monitores lo admite.
- Linux y macOS: falta el equipo.

Los vídeos de prueba sintéticos cubren 4K y 60 fps, y se pueden generar en HDR.

## Fuentes

- mpv: [manual de filtros](https://github.com/mpv-player/mpv/blob/master/DOCS/man/vf.rst), [opciones](https://github.com/mpv-player/mpv/blob/master/DOCS/man/options.rst), [API de dibujo](https://github.com/mpv-player/mpv/blob/master/include/mpv/render.h) y [su parte de Direct3D 11](https://github.com/mpv-player/mpv/blob/master/include/mpv/render_d3d11.h).
- NVIDIA: [RTX Video SDK](https://developer.nvidia.com/rtx-video-sdk/getting-started) y [Smooth Motion](https://www.nvidia.com/en-in/geforce/news/geforce-rtx-5090-5080-dlss-4-game-ready-driver/).
- NVIDIA en Linux: [SDK de efectos](https://docs.nvidia.com/maxine/vfx/latest/LinuxVFXSDK/GetStartedonLinux.html).
- AMD: [filtro sr_amf de FFmpeg](https://ayosec.github.io/ffmpeg-filters-docs/8.1/Filters/Video/sr_amf.html).
- Microsoft: [SetPresentDuration](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_3/nn-dxgi1_3-idxgiswapchainmedia).
- Apple: [procesado de fotogramas en VideoToolbox](https://developer.apple.com/documentation/videotoolbox/frame-processing) y [AVDisplayManager](https://developer.apple.com/documentation/avkit/avdisplaymanager).
- HDR en Linux: [mpv 0.42](https://phoronix.com/news/MPV-0.42-Released) y [guía de Arch](https://wiki.archlinux.org/title/HDR_monitor_support_(Magyar)).
- SVP: [licencias](https://svp-team.com/wiki/Licensing) y [uso con mpv](https://svp-team.com/wiki/SVP:mpv).
- Escaladores: [ArtCNN](https://github.com/Artoriuz/ArtCNN), [Anime4K](https://github.com/bloc97/Anime4K) y [FSRCNNX](https://github.com/igv/FSRCNN-TensorFlow).
