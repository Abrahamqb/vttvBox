> Estado: aprobado por el usuario el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: calidad de vídeo

## AD-154: El tope de 1080p queda como respaldo
Date: 2026-12-24
Context: AD-72 subió el tope de dibujo de 960×540 (AD-42) a 1920×1080 y quedó pendiente de confirmar hasta el 2026-12-24. El vídeo por GPU permite dibujar más, pero no todos los equipos podrán usarlo.
Options:
- A) Quitar el tope en todos los equipos. Donde no haya vídeo por GPU, un 4K pasaría entero por la CPU, que con el tope ya gasta más de un núcleo.
- B) Quitarlo solo con el vídeo por GPU y conservarlo en la vía actual, con un ajuste para fijarlo a mano.
Decision: B. El usuario lo pidió así: hay equipos sin ciertas funciones que deben poder seguir viendo. El ajuste manual es propuesta del asistente.
Consequences:
- Confirma los 1920×1080 de AD-72 para la vía actual y sustituye el tamaño que fijaba AD-42.
- La vía actual no se retira cuando exista la nueva: es la que usan los equipos sin la nueva, y Linux y macOS hasta que tengan la suya (HU-118).
- Rendimiento gana la opción «Resolución máxima del vídeo», «Automática» o «1080p» (HU-114, HU-117).
Status: active

## AD-157: El vídeo por GPU usa composición, y la vía se elige en Configuración
Date: 2026-12-24
Context: HU-115 midió tres vías en Windows. Las tres bajan el consumo; cambia cómo se coloca el vídeo dentro de la ventana.
Options:
- A) Solo composición, con la vía actual de respaldo.
- B) Solo una ventana aparte, sin modificar GPUI. El vídeo sale negro al capturar solo la ventana de la aplicación.
- C) Las dos, a elegir, con composición por defecto y reinicio al cambiar.
Decision: C (elegida por el usuario el 2026-12-24, que propuso hacerlas configurables y reiniciar; el asistente recomendaba A).
Consequences:
- Primero composición y el respaldo (HU-116, HU-118); después la ventana aparte, el selector y el reinicio (HU-120).
- Cada cambio del reproductor se prueba en las dos vías.
- Excepción a CA-114.7: esta opción se aplica al reiniciar. El resto, al momento.
- El usuario pidió un apartado propio en Configuración. Se llama «Vídeo» y lleva las opciones de vídeo que HU-114 ponía como grupo dentro de Rendimiento; esa historia cambia. Que sea una sección y no un grupo es la lectura del asistente, aprobada por el usuario el 2026-12-24.
Status: active

## AD-158: Copia modificada del dibujante de GPUI para Windows
Date: 2026-12-24
Context: GPUI ocupa la capa inferior de la ventana y no deja poner nada debajo, así que la composición exige cambiar `gpui_renderer_d3d11` (Apache-2.0).
Options:
- A) Copia en `vendor/` con un parche pequeño y `[patch.crates-io]`, como `librqbit` (AD-78).
- B) Un fork aparte en GitHub. Otro repositorio que mantener para 50 líneas.
- C) Esperar a que GPUI lo ofrezca. No hay fecha.
Decision: A (el usuario aceptó mantener la copia al elegir la vía).
Consequences:
- El parche añade una capa bajo la interfaz y `set_video_chain`, que recibe la superficie de mpv y guarda su propia referencia. No cambia nada si nadie la llama.
- `application` no conoce tipos de Windows: el puerto solo dice si el reproductor pone la imagen por su cuenta y recibe el tamaño. `infra-player` entrega la superficie a una función que le da la raíz de composición, y esa función llama a la copia de GPUI.
- Debajo del vídeo hay una capa negra del tamaño de la ventana. Al agrandarla, mpv tarda un momento en dar el tamaño nuevo, y sin esa capa se veía el escritorio por el hueco.
- La ventana es transparente solo mientras hay vídeo por esta vía, porque GPUI suaviza peor el texto en una ventana transparente.
- Al actualizar GPUI hay que rehacer el parche; los pasos están en `vendor/README.md`.
Status: active

## AD-159: `raw-window-handle` como dependencia directa en Windows
Date: 2026-12-24
Context: La ventana del vídeo sigue a la de la aplicación, y para eso hace falta el identificador de la ventana de GPUI, que GPUI entrega con los tipos de `raw-window-handle`.
Options:
- A) Añadir `raw-window-handle` 0.6.2 como dependencia directa. Ya estaba en `Cargo.lock` por GPUI.
- B) Buscar la ventana por su clase con `EnumWindows`. Frágil: depende de un nombre interno de GPUI.
Decision: A (del asistente).
Consequences:
- No entra código nuevo en la compilación. La versión tiene que ser la misma que use GPUI.
- El `unsafe` de la ventana queda en `ui-gpui/src/video_window.rs`, solo en Windows.
Status: active

## AD-160: Los textos de Configuración son técnicos y no mencionan el código
Date: 2026-12-24
Context: Las opciones de «Vídeo» se escribieron primero con palabras sencillas («el procesador apenas trabaja»). El usuario pidió ser «mucho más técnico». La segunda versión explicaba de más y citaba piezas internas (`libmpv`, `gpu-next`, HWND), y el usuario la corrigió.
Options:
- A) Lenguaje técnico en las opciones y lenguaje sencillo en los avisos de privacidad, claves y borrado (propuesta del asistente).
- B) Lenguaje técnico en toda la Configuración salvo «Acerca de», sin citar el código ni el repositorio y sin explicaciones.
Decision: B (regla del usuario, 2026-12-24). Los textos se escriben con `better-writing`, breves: qué hace cada opción, sin vender.
Consequences:
- Se puede nombrar una tecnología que figura en la documentación de Windows o de la tarjeta (DirectComposition, Direct3D 11, D3D11VA, LRU). No se nombran bibliotecas, archivos ni decisiones de este repositorio.
- Se reescribieron los textos de General, Catálogo, Fuentes, Almacenamiento, Vídeo y Rendimiento, y sus mensajes de error. Los criterios que citaban un texto llevan el nuevo.
- El aviso antes de instalar un addon y el del motor de torrents no cambian: los exigen AD-35 y AD-34.
Status: active
