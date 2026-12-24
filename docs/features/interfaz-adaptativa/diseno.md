> Estado: propuesta visual; las decisiones aprobadas están en `decisiones.md`
> Última actualización: 2026-12-24
> Modo: new-feature

# Diseño visual y navegación

Este documento reúne las referencias visuales de la interfaz adaptativa de vttvBox y propone un sistema visual para escritorio y televisión. Los valores son propuestas para validar durante implementación. Las imágenes son referencias de composición y contenido; no fijan colores ni comportamiento que contradigan este documento. Se conserva el cristal translúcido aprobado para paneles y controles superpuestos. AD-38 exige fondos neutros y sin degradados ni halos sintéticos; la translucidez localizada de un panel no convierte el fondo general en una superficie decorativa.

## Referencias

| Orden | Vista | Referencia |
|---:|---|---|
| 01 | Inicio | [mockups/01-inicio.png](mockups/01-inicio.png) |
| 02 | Película | [mockups/02-pelicula.png](mockups/02-pelicula.png) |
| 03 | Fuentes disponibles | [mockups/03-fuentes.png](mockups/03-fuentes.png) |
| 04 | Reproductor | [mockups/04-reproductor.png](mockups/04-reproductor.png) |
| 05 | Audio y subtítulos | [mockups/05-audio-subtitulos.png](mockups/05-audio-subtitulos.png) |
| 06 | Serie | [mockups/06-serie.png](mockups/06-serie.png) |
| 07 | Catálogo | [mockups/07-catalogo.png](mockups/07-catalogo.png) |
| 08 | Búsqueda en TV | [mockups/08-busqueda-tv.png](mockups/08-busqueda-tv.png) |
| 09 | Biblioteca | [mockups/09-biblioteca.png](mockups/09-biblioteca.png) |
| 10 | Perfiles | [mockups/10-perfiles.png](mockups/10-perfiles.png) |
| 11 | Configuración | [mockups/11-configuracion.png](mockups/11-configuracion.png) |
| 12 | Addons | [mockups/12-addons.png](mockups/12-addons.png) |
| 13 | Siguiente episodio (HU-80) | [prototipo](mockups/siguiente-episodio/index.html), con fotogramas de «Caminandes», (CC) Blender Foundation, CC BY |

Los PNG del 01 al 12 se copiaron sin edición desde `~/.codex/generated_images/01a2964f-90c3-7772-918a-ad4e7ec15b09`, en orden ascendente de `LastWriteTime`. Se conservaron sus bytes; la tabla siguiente registra SHA-256 del original y se comprobó contra cada copia.

| Archivo | SHA-256 |
|---|---|
| `01-inicio.png` | `D278493C1EEA4ACBF69FEF0148166F74C63BCFD9693F3040F580A69709CD3B8A` |
| `02-pelicula.png` | `6782885FE23B29FC201E32E05E36138248A0C890C2880886D98F53957A7115E0` |
| `03-fuentes.png` | `1DE726B20252756B3CFDF0F7D8AB5E40F9C20425AB3D4F254A1CB5C99EE61783` |
| `04-reproductor.png` | `EE70C4744E3C098B13221BA8D479F7577160F25D589FBB0553E5CD986B1C24B7` |
| `05-audio-subtitulos.png` | `4EFEEB910EE66E379BC8AF2C58D7C32E011B9E63CF6EF0BF0F38132BB049BD85` |
| `06-serie.png` | `BA8BD8E52D7B80933447284CC43DA7F54BD5B9CB0E7550A6EE0C1A3DC12F2130` |
| `07-catalogo.png` | `841AF84E7B52C2A379BEA90F9A4B2F035F12873EA8B1E611065C0841A5A5C2` |
| `08-busqueda-tv.png` | `A1E06B647E4B27E4A7EAAC14E78A414EE8138028668FBE6E5DE781B5E8E9695D` |
| `09-biblioteca.png` | `543C2AA2DF7DB17F65FF8709B13CA2C39184832CBDDC8E01347AE68380C00D8B` |
| `10-perfiles.png` | `60675404BD7A75DE73546437759739FD4A71C78DABE69A9D088B907E10192889` |
| `11-configuracion.png` | `EA4D3C523C17A78560D4B7859135F29008D79E6DBE679055141FC1E9C6784CF2` |
| `12-addons.png` | `10B3E6760222631B6969AC550848C7AC0121DC487B4FB314116EC4F45DE108A5` |

## Principios visuales

- **Superficies sobrias:** fondos generales sólidos y neutros. Propuesta oscura: fondo `#121212`, superficie opaca `#1C1C1C`, superficie secundaria `#262626`, borde `#404040` (AD-114). Los paneles flotantes y controles sobre video pueden usar cristal translúcido: relleno neutro semitransparente, borde fino claro y contenido legible. Como punto de partida, usar `#181818` al 88 % de opacidad en paneles y `#121212` al 72 % en bandas de controles sobre video. No usar degradados decorativos genéricos, halos, viñetas sintéticas ni manchas ambientales en fondos, paneles, botones o navegación. Se permiten degradados sobrios con una función clara (leer texto sobre una foto, fundir una imagen con el fondo, separar planos), en tonos del fondo o sacados de la propia imagen. Siguen fuera los decorativos genéricos: manchas de color, morado-azul, texto con degradado, halos, brillos y botones o tarjetas con degradado. No hay comprobación automática: se juzga mirando la pantalla. El desenfoque local del contenido que queda detrás del cristal es deseable como tratamiento, pero queda pendiente de verificar tanto su viabilidad en GPUI como su coste; translucidez y contraste deben seguir siendo correctos sin blur.
- **Imagen con función:** pósteres, fotogramas y fondos de cabecera son imágenes reales asociadas al título o a contenido aportado por un proveedor. Sobre la foto de Inicio y de las fichas, el texto se lee gracias a un oscurecido funcional (AD-38): denso a la izquierda, donde va el texto, y abajo, donde la foto se funde con la página; arriba a la derecha la foto queda limpia. El color de ese oscurecido, y el de la página donde acaba la foto, sale de la propia foto: un solo matiz, muy oscuro y poco saturado (saturación máxima 45 %, luminosidad 10 %); sin un matiz claro, el fondo neutro (AD-38). En otros casos se puede usar un velo de color y opacidad uniformes. Los paneles de cristal pueden superponerse a imágenes reales.
- **Color semántico:** texto principal `#F2F2F2`, secundario `#BDBDBD`, deshabilitado `#808080`; lo elegido y la acción que confirma, en marfil `#F8F1DE` (AD-118); azul claro `#8AB4F8` solo para el campo activo, los enlaces y el avance del reproductor. Error `#FF8178`, advertencia `#F2C66D`, éxito `#8BD5A5`. No comunicar estados solo por color.
- **Tipografía:** Inter, incluida en la aplicación (AD-114). Título de vista 28 px/34, título de contenido 24/30, cuerpo 16/24, metadatos 14/20, etiquetas 12/16. Peso normal para texto; semibold para títulos y acciones. En TV, cuerpo 24/32 y metadatos 18/24 como punto de partida.
- **Iconos:** trazos simples, consistentes, con etiqueta visible para acciones principales. Excepción: los controles habituales de HU-50 van sin texto (AD-86). No depender de símbolos ambiguos.
- **Forma:** píldora para botones y filtros (AD-118), 6 px para campos y filas, 10 px para tarjetas y 12 px para diálogos. Bordes de 1 px; evitar sombras difusas. Separación por espacio, borde y jerarquía, no por brillo ambiental.

## Espaciado y composición

Usar una escala base de 4 px: 4, 8, 12, 16, 24, 32, 48 y 64 px. En escritorio, margen exterior propuesto 32 px, separación entre secciones 32 px y entre tarjetas 16 px. Las tarjetas de catálogo mantienen una proporción de póster aproximada de 2:3; no recortar texto dentro del póster. El área de lectura de sinopsis tiene ancho máximo sugerido de 68 caracteres y permite expandir el texto completo.

La columna lateral de escritorio ocupa 64 px en modo compacto y hasta 208 px al expandirse, con el mismo orden y los mismos destinos. El contenido conserva un margen mínimo de 24 px respecto a la navegación. Los diálogos no superan 640 px de ancho ni 80 % de la altura disponible. En TV, componer para distancia de lectura: margen seguro de 5 % del área, tarjetas amplias, máximo de seis opciones visibles por fila cuando el tamaño lo permita y sin controles pequeños pegados a los bordes.

## Navegación adaptable

> Sustituido por AD-116 en la forma y la posición: una sola barra superior, igual en los dos modos.

### Escritorio

Barra lateral vertical persistente a la izquierda con Inicio, Buscar, Películas, Series, Biblioteca y Configuración. El avatar del perfil activo queda arriba a la derecha. Propuesta de icono y etiqueta al expandir. Al contraer, cada icono conserva nombre accesible y tooltip. La ubicación activa usa relleno sólido y una marca lateral. `Esc` cierra un diálogo o menú y vuelve al contexto anterior. `Alt+Left` vuelve a la vista anterior cuando no hay edición activa. `Tab` y `Shift+Tab` recorren controles en orden visual. Las flechas se reservan para grupos de opciones, listas de pistas y cuadrículas.

### Televisión / mando

Barra superior horizontal con Inicio, Películas, Series, Biblioteca, Buscar y el avatar del perfil activo. Configuración desde el menú del avatar queda como propuesta (C-4 de AD-39). El foco inicial tiene un contorno sólido visible de 2,5 px (AD-125; se oculta al usar el ratón) con contraste alto y separación de 2 px, distinto de la marca de selección. Las flechas mueven el foco, `OK/Enter` activa y `Back/Escape` vuelve o cierra. En una cuadrícula, el movimiento intenta conservar columna al cambiar de fila y no salta al principio al llegar al borde. Al entrar a un diálogo, el foco va al título o primera acción segura y queda contenido hasta cerrarlo. Al salir, regresa al control que lo abrió.

El selector de modo en Configuración cambia navegación, densidad, objetivos de foco y escalado y conserva los datos y el contexto. La detección automática queda como propuesta pendiente de una regla de activación (C-6 de AD-39).

## Estados y comportamiento

Cada vista define estados de carga, contenido, vacío, error y contenido parcial. Carga usa bloques neutros con la forma del contenido, sin nombres ni imágenes inventadas (AD-93). Vacío explica el motivo y ofrece la siguiente acción válida. Error identifica el servicio o acción que falló, permite reintento cuando corresponda y no borra entradas del usuario. Texto largo se expande o desplaza dentro del panel; no se corta en mitad de una frase.

La selección y el foco tienen tratamientos distintos. Botones muestran estados normal, hover, foco, presionado, deshabilitado y ocupado. Para controles no disponibles, explicar brevemente por qué. La confirmación de instalación de addon incluye antes de instalar el aviso obligatorio de que addons externos no están asociados con vttvBox, pueden ser peligrosos y se usan bajo responsabilidad del usuario. No se incluyen addons preinstalados, catálogos de addons ni enlaces a repositorios.

### Excepciones y notas por referencia

1. **Inicio:** conservar el bloque destacado y las filas de continuar viendo/catálogos, pero el paisaje de cabecera solo se admite si pertenece a un título real. Suprimir el oscurecimiento ambiental de toda la pantalla. Usar velo uniforme detrás del texto superpuesto y mantener el resto sobre fondo sólido.
2. **Película:** mantener jerarquía de título, metadatos, sinopsis, reparto y acciones. El fondo de escena es arte real del título; limitar el velo uniforme al área de texto. Elipsis solo como resumen con acción explícita para leer sinopsis completa.
3. **Fuentes:** panel de cristal translúcido con borde fino y relleno neutro uniforme. El blur detrás del panel queda por verificar y no es requisito para conservar legibilidad. Si el contraste o el rendimiento no son suficientes, aumentar opacidad o usar panel sólido opaco. Mostrar nombre del addon y datos verificables de la fuente; estado de subtítulos/audio si está disponible, y marcar si requiere motor de torrents. Ordenar por campos mostrados, no por recomendación implícita.
4. **Reproductor:** mantener los controles superpuestos al video en bandas de cristal translúcido uniforme, con separación visual clara del contenido. El tratamiento de fondo puede usar blur local solo si se verifica en GPUI; hasta entonces, garantizar lectura con opacidad suficiente y velo uniforme bajo el control. Alternativa sólida disponible cuando contraste, rendimiento o dispositivo lo requieran. Ocultar controles por inactividad solo si el usuario puede recuperarlos con movimiento, tecla o botón del mando. El estado y el tiempo deben seguir legibles.
5. **Audio y subtítulos:** panel de cristal translúcido con listas separadas, selección marcada con texto e icono. “Desactivados” se distingue como opción. Blur queda pendiente de verificación; reforzar la opacidad o usar fondo opaco si no se alcanza contraste. Ajustes de subtítulo no deben tapar el video de forma permanente; restaurar foco al botón de pistas al cerrar.
6. **Serie:** cabecera basada en imagen real del título, con velo local. Episodios muestran número, nombre y duración cuando estén disponibles. Temporada seleccionada con relleno y borde; la opción no depende únicamente de miniaturas.
7. **Catálogo:** cuadrícula de pósteres sobre superficie neutra. Filtros en chips sólidos; indicar filtro activo con etiqueta y marca. Los pósteres faltantes usan un marcador neutral con título, nunca una imagen ficticia que parezca arte del contenido.
8. **Búsqueda en TV:** teclado en pantalla con teclas grandes y foco direccional claro. Resultados y consultas recientes se mantienen separados. El panel de resultados no usa halos; la cabecera de título solo lleva imagen real y velo local si hace falta.
9. **Biblioteca:** secciones por estado y colecciones, con acciones de crear/abrir visibles. Estado vacío invita a guardar títulos o crear una colección sin sugerir proveedores. La selección no se comunica solo con el fotograma.
10. **Perfiles:** selección explícita de perfil local; diferenciar “Agregar perfil” de perfiles existentes. El avatar es una trama de dos tonos según el perfil (AD-114). No mostrar login, nube ni sincronización.
11. **Configuración:** navegación secundaria en lista y controles alineados. La elección Escritorio/Televisión se muestra como dos opciones con explicación de efecto. “Reducir movimiento” debe ser fácil de localizar. Secciones sin implementación se presentan como no disponibles, no como controles activos falsos.
12. **Addons:** URL del manifiesto en campo editable con cursor, selección y pegado; el aviso de riesgo precede a la confirmación. Lista vacía dice que no hay addons instalados y no recomienda repositorios ni enlaza addons. Error de instalación conserva la URL y explica cómo corregirlo.

## Accesibilidad

Objetivo de contraste mínimo propuesto: 4.5:1 para texto normal y 3:1 para texto grande y componentes gráficos esenciales. Validar contraste también sobre cada imagen real; colocar velo uniforme local o mover el texto a superficie sólida hasta alcanzar el objetivo. El tamaño mínimo interactivo propuesto es 44×44 px en escritorio y 64×64 px en TV. El escalado del sistema y zoom de texto no deben ocultar acciones ni forzar desplazamiento horizontal.

Todos los controles tienen nombre accesible, rol, valor y estado; el foco es visible y nunca se elimina. Lectores de pantalla reciben cambios de carga, error y confirmación mediante anuncios breves, sin anunciar cada avance de reproducción. Los pósteres tienen texto alternativo con título y año; imágenes puramente decorativas usan alternativa vacía. Subtítulos y controles de reproducción siguen disponibles con teclado y mando. No usar destellos ni animación repetitiva.

## Movimiento

Los márgenes son los de AD-131: 120–180 ms para cambios de estado; 200–300 ms y 24 px como mucho para paneles, diálogos y avisos; hasta 500 ms cuando una foto pasa de una pantalla a otra. Mover el foco es inmediato y ninguna animación retrasa una acción. No animar fondos ni añadir parallax. Las filas pueden desplazarse de forma inmediata o con transición breve. Con “Reducir movimiento” activado, eliminar desplazamientos y transiciones no esenciales; mantener solo cambios instantáneos de estado y feedback de foco. Excepción: los ojos del avatar de la barra se mueven siempre, salvo que se apague en Rendimiento (AD-152).

## Validación pendiente

Los valores anteriores son propuestas de diseño, no criterios observados ni decisiones de arquitectura. Antes de convertirlos en requisitos implementables, validar legibilidad en tamaños de ventana pequeños y a distancia de TV, navegación completa con teclado y mando, contraste real de imágenes y comportamiento de sinopsis largas. Probar el cristal translúcido con y sin desenfoque local en GPU, incluida su legibilidad y coste durante la reproducción; el soporte de blur local no se considera confirmado por la capacidad de GPUI para difuminar la ventana o una sombra. Si el blur no es viable o penaliza la reproducción, conservar la apariencia translúcida con opacidad adecuada o pasar a fondo sólido. Las referencias no demuestran esos resultados.
