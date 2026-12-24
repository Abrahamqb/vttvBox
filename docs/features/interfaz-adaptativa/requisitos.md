> Estado: borrador, pendiente de aprobación (las entradas `propuesta` y los umbrales `[inferido]`)
> Última actualización: 2026-12-20
> Modo: new-feature

# Requisitos: interfaz adaptativa

Corte que rediseña la interfaz con las 12 pantallas cuya dirección aprobó el usuario el 2026-12-20. Cada entrada refina un requisito de `docs/02-requisitos.md` y no amplía su alcance. Las imágenes son referencias, no una especificación literal: donde una imagen choca con un requisito registrado, manda el requisito (ver "Contradicciones y huecos").

## Estados de cada entrada

- `aprobado`: lo declaró el usuario.
- `derivado`: hace falta para que una pantalla aprobada funcione. Es `[inferido]` y se puede revertir.
- `propuesta`: aparece en un mockup o lo sugiere el asistente. No está aprobado y no se planifica sin aprobación.
- `opcional-datos`: se muestra solo si TMDB, el addon o el stream entregan el dato. Su ausencia no es un defecto: la pantalla no deja huecos, títulos de sección vacíos ni valores inventados.

## Decisiones aprobadas por el usuario (2026-12-20)

- Dirección de diseño de las pantallas 01 Inicio, 02 ficha de película, 03 fuentes, 04 reproductor, 05 audio y subtítulos, 06 serie con episodios, 07 catálogo, 08 búsqueda para televisión, 09 biblioteca y colecciones, 10 perfiles locales, 11 configuración y 12 addons con aviso previo.
- Navegación adaptativa: lateral en escritorio y superior en televisión.
- Teclado, ratón y mando igual de importantes.
- Fondos generales sólidos y neutros, sin degradados decorativos genéricos, brillos, halos ni manchas ambientales. Se conservan paneles de cristal translúcido localizados y controles superpuestos al video. Las imágenes reales pueden llevar velo local uniforme por legibilidad. El blur local está pendiente de verificación y tiene alternativa de mayor opacidad o superficie sólida. Se permiten degradados sobrios con una función clara (leer texto sobre una foto, fundir una imagen con el fondo, separar planos), en tonos del fondo o sacados de la propia imagen. Siguen fuera los decorativos genéricos: manchas de color, morado-azul, texto con degradado, halos, brillos y botones o tarjetas con degradado. No hay comprobación automática: se juzga mirando la pantalla.

## Funcionales

### RF-13.1: Navegación lateral en escritorio

Refines: RF-13. Estado: aprobado.
En modo escritorio, el sistema debe mostrar una barra lateral con los destinos Inicio, Buscar, Películas, Series, Biblioteca y Configuración, y el avatar del perfil activo.

### RF-13.2: Navegación superior en televisión

Refines: RF-13. Estado: aprobado.
En modo televisión, el sistema debe mostrar una barra superior con Inicio, Películas, Series, Mi lista, Buscar y el avatar del perfil activo. «Mi lista» abre la Biblioteca. El acceso a Configuración desde el avatar queda como propuesta (C-4).

### RF-13.3: Elegir el modo de navegación

Refines: RF-13. Estado: aprobado.
El sistema debe permitir elegir el modo (escritorio o televisión) desde Configuración, con una vista previa de cada uno, aplicarlo sin reiniciar y conservarlo al reiniciar. [inferido: la persistencia y que el modo sea de toda la aplicación]

### RF-14.1: Foco y navegación direccional

Refines: RF-14. Estado: aprobado.
El sistema debe permitir mover el foco entre elementos con las teclas de dirección, activar con Enter, volver con Esc, y mostrar siempre el elemento con foco.

### RF-14.2: Ratón

Refines: RF-14. Estado: aprobado.
El sistema debe resaltar al pasar el ratón, activar con clic, desplazar listas con la rueda y ofrecer un control visible para cerrar los diálogos.

### RF-14.3: Mando

Refines: RF-14. Estado: aprobado.
El sistema debe permitir con un mando conectado mover el foco con la cruceta o el stick, confirmar con el botón principal y volver con el secundario, también en el reproductor.

### RF-15.1: Buscar películas y series

Refines: RF-15. Estado: derivado.
El sistema debe consultar TMDB con el texto escrito y mostrar películas y series con póster, tipo y año, con filtros Todo, Películas y Series. En modo televisión o con mando, el texto se escribe con un teclado en pantalla.

### RF-16.1: Favoritos y pendientes

Refines: RF-16. Estado: derivado. El control de favoritos en la ficha no aparece en los mockups: es propuesta (ver pregunta abierta sobre "+").
El sistema debe permitir agregar un título a Pendientes y a Favoritos desde su ficha (botón "+" que abre el panel "Agregar a"), verlos en las pestañas de la Biblioteca y quitarlos.

### RF-17.1: Continuar viendo e historial

Refines: RF-17. Estado: derivado.
El sistema debe guardar por perfil el título, la temporada y el episodio (si los hay), la posición y la fecha de lo reproducido, mostrar lo que no terminó en "Continuar viendo" con su avance, reanudarlo en la posición guardada, y listar lo visto en Historial. No guarda direcciones de streams ni credenciales.

### RF-18.1: Colecciones

Refines: RF-18. Estado: derivado.
El sistema debe permitir crear, renombrar y eliminar colecciones, agregar y quitar títulos desde el panel "Agregar a", y abrir una colección para ver sus títulos y su cantidad.

### RF-19.1: Secciones de Configuración

Refines: RF-19. Estado: derivado.
El sistema debe mostrar un menú de secciones y solo las que tengan al menos un control: General (modo de navegación), Perfiles y Addons. Privacidad como ubicación del control del motor de torrents de RF-11 es una propuesta (C-3). «Acerca de», Reproducción y Audio y subtítulos del mockup son propuestas hasta que se apruebe su contenido. La atribución a TMDB aparece discretamente al final del contenido de Inicio (C-2, aprobado). [inferido: ocultar secciones vacías para no inventar contenido]

### RF-19.2: Preferencias de reproducción

Refines: RF-19. Estado: aprobado el idioma preferente de audio y de fuentes (2026-12-22, HU-58 y HU-59); propuesta el resto.
Idioma preferido de audio y de subtítulos por defecto y otros ajustes de reproducción. El resto no tiene contenido definido.

### RF-01.2: Datos ampliados de la ficha

Refines: RF-01. Estado: aprobado el título, año y sinopsis (ya en RF-01.1); `opcional-datos` el resto.
La ficha debe mostrar nombre, año y sinopsis y, si TMDB los entrega, duración, géneros, dirección, reparto (nombre, personaje y foto) y títulos similares. Si un dato falta, su fila o sección no se muestra.

### RF-02.2: Inicio y catálogos

Refines: RF-02. Estado: derivado.
El Inicio debe mostrar un título destacado y filas de películas populares y de series populares, y los destinos Películas y Series un catálogo en rejilla con póster, nombre, año y género principal, filtro por género y orden por defecto "Más populares". La tarjeta no superpone la sinopsis: se lee en la ficha (C-1 revertida por el usuario el 2026-12-21). Los órdenes distintos de "Más populares" y el botón "Filtros" son propuesta.

### RF-04.2: Diálogo de fuentes

Refines: RF-04. Estado: derivado.
El sistema debe mostrar los streams de un título en un diálogo con una fila por stream: nombre del addon que lo ofrece y nombre del stream. Resolución, HDR, idiomas y subtítulos son `opcional-datos`: se muestran solo si el addon o el stream los declaran y nunca se infieren.

### RF-05.2: Controles del reproductor

Refines: RF-05. Estado: derivado.
El reproductor debe ofrecer pausa y reanudación, barra de progreso con tiempo transcurrido y total, salto de 10 segundos atrás y adelante, volumen, pantalla completa y volver. Los controles se ocultan tras un periodo sin entrada.

### RF-06.2: Menú de audio y subtítulos

Refines: RF-06, RF-07. Estado: derivado (reúne RF-06.1 y RF-07.1 en un solo panel).
El reproductor debe ofrecer un panel con dos listas, Audio y Subtítulos, que marca lo activo, incluye "Desactivados" y aplica el cambio sin volver al inicio.

### RF-08.2: Ficha de serie

Refines: RF-08. Estado: derivado.
La ficha de serie debe mostrar su información, un selector de temporada, los episodios con número y nombre y, si hay datos, duración y miniatura; y un botón principal que lleve al primer episodio o, si hay progreso, a continuar. Reparto y títulos similares son `opcional-datos`.

### RF-09.1: Selector y gestión de perfiles

Refines: RF-09. Estado: derivado.
El sistema debe mostrar al abrirse "¿Quién está viendo?" con los perfiles y "Añadir perfil", permitir crearlos, renombrarlos y eliminarlos desde "Editar perfiles" sin pedir ningún dato de autenticación, y cambiar de perfil sin reiniciar. Un perfil nuevo tiene un avatar sólido con su inicial; las imágenes de avatar son propuesta.

### RF-03.2: Addons desde Configuración

Refines: RF-03, RF-12. Estado: aprobado (pantalla 12).
La sección Addons debe contener el campo de la dirección del manifiesto, el aviso previo de RF-12.1, una casilla de aceptación, los botones Cancelar e Instalar (deshabilitado hasta marcar la casilla) y la lista de addons instalados con su estado vacío.

### RF-20.1: Ver el tráiler

Refines: RF-20. Estado: propuesta. Criterios provisionales, sin aprobar.

### RF-21.1: Ajustar subtítulos

Refines: RF-21. Estado: propuesta. Criterios provisionales, sin aprobar.

### RF-22.1: Búsquedas recientes y personas

Refines: RF-22. Estado: propuesta. Criterios provisionales, sin aprobar.

### RF-23.1: Modo automático

Refines: RF-23. Estado: propuesta. Sin criterio de detección definido.

## No funcionales

### RNF-02.2: Ninguna pantalla muestra proveedores que el usuario no instaló

Refines: RNF-02
Con 0 addons instalados, ninguna pantalla muestra nombres, listas ni enlaces de addons o proveedores de contenido, y los datos de ejemplo de los mockups (nombres de addons, títulos ficticios) no están en el código ni en la configuración por defecto. El campo de dirección puede mostrar de ejemplo un dominio reservado `.invalid`.

### RNF-06.1: Paridad de entrada

Refines: RNF-06
Para cada pantalla, su tarea principal se completa con solo teclado, con solo ratón y con solo mando. Se verifica pantalla por pantalla y dispositivo por dispositivo.

### RNF-07.1: Foco y contraste

Refines: RNF-07
Indicador de foco con contraste mínimo 3:1 y texto con contraste mínimo 4.5:1, medidos sobre capturas, incluido el texto sobre fotos con velo. El estado activo o seleccionado no se distingue solo por color.

### RNF-08.1: Superficies y legibilidad

Refines: RNF-08
Los fondos generales son colores neutros sólidos. Se permiten paneles de cristal translúcido localizados y controles superpuestos al video, sin degradados decorativos genéricos, halos ni manchas ambientales. Cuando un texto o control sobre una imagen necesite más contraste, se puede aplicar un velo de color y opacidad uniformes limitado al área que lo rodea. El estado seleccionado se marca con borde sólido. El desenfoque local detrás del cristal queda pendiente de verificación. Si falla la viabilidad, el rendimiento o el contraste, se aumenta la opacidad o se usa una superficie sólida. No se usan sombras difusas para destacar elementos. Se permiten degradados sobrios con una función clara (leer texto sobre una foto, fundir una imagen con el fondo, separar planos), en tonos del fondo o sacados de la propia imagen. Siguen fuera los decorativos genéricos: manchas de color, morado-azul, texto con degradado, halos, brillos y botones o tarjetas con degradado. No hay comprobación automática: se juzga mirando la pantalla.

### RNF-09.1: Respuesta con la red pendiente

Refines: RNF-09
El foco se mueve en 100 ms o menos mientras una consulta de red está pendiente, y un fallo de red muestra un mensaje sin cerrar la aplicación.

### RNF-10.1: Adaptación a la resolución

Refines: RNF-10
En ambos modos, los controles quedan enteros, legibles y accesibles en 1280×720, 1920×1080 y 3840×2160, incluidos los controles que se superponen deliberadamente al video. [inferido: resoluciones de prueba]

### RNF-11.1: Datos del perfil locales

Refines: RNF-11
0 solicitudes de red con el nombre del perfil o sus datos, verificado con un registro de las solicitudes.

### RNF-12.1: Reducir movimiento

Refines: RNF-12. Estado: propuesta.

## Inventario de elementos de los mockups

Los PNG de referencia se conservan en `mockups/`, numerados por LastWriteTime ascendente: [01 Inicio](mockups/01-inicio.png), [02 película](mockups/02-pelicula.png), [03 fuentes](mockups/03-fuentes.png), [04 reproductor](mockups/04-reproductor.png), [05 audio y subtítulos](mockups/05-audio-subtitulos.png), [06 serie](mockups/06-serie.png), [07 catálogo](mockups/07-catalogo.png), [08 búsqueda TV](mockups/08-busqueda-tv.png), [09 biblioteca](mockups/09-biblioteca.png), [10 perfiles](mockups/10-perfiles.png), [11 configuración](mockups/11-configuracion.png), [12 addons](mockups/12-addons.png). Clases: A aprobado, D derivado, P propuesta, O `opcional-datos`, N no adoptado (referencia visual que no se copia).

| Mockup | Elemento | Clase | Requisito |
| ------ | -------- | ----- | --------- |
| 01 | Barra lateral, avatar arriba a la derecha | A | RF-13.1 |
| 01 | Destacado con título, año, duración, género, sinopsis y botón Reproducir | D, duración y género O | RF-02.2 |
| 01 | Botón "+" junto a Reproducir | D | RF-16.1 |
| 01 | Indicadores de varios destacados | P | HU-15 (sin rotación automática) |
| 01 | Fila "Continuar viendo" con barra de avance | D, O (solo con progreso) | RF-17.1 |
| 01 | Fila "Películas populares" | D | RF-02.2 |
| 01 | Brillo del sol y niebla de la foto, tipografía del título dibujada | N (es arte de la foto, no UI) | RNF-08.1 |
| 02 | Título, año, géneros, sinopsis, Reproducir, Volver | A | RF-01.2 |
| 02 | Duración, dirección, reparto, "Más como esta" | O | RF-01.2 |
| 02 | Etiquetas 4K y HDR en la ficha | N (son datos de un stream, no de TMDB; viven en la fila de fuente) | RF-04.2 |
| 02 | Botón "Ver tráiler" | P | RF-20 |
| 03 | Diálogo "Elegir fuente" con fila por stream y atajos al pie | D | RF-04.2 |
| 03 | Nombres Cine Norte, Luz Films, Archivo Sur | N (ejemplos, RNF-02.2) | RNF-02.2 |
| 03 | Etiquetas de resolución, HDR, idiomas, subtítulos | O | RF-04.2 |
| 03 | Fondo con vidrio esmerilado | N (sin confirmar blur local) | RNF-08.1 |
| 04 | Título, volver, tiempos, progreso, pausa, 10 s, volumen, pantalla completa | D | RF-05.2 |
| 04 | Botón de subtítulos | D | RF-06.2 |
| 04 | Engranaje | P (contenido sin definir) | pregunta abierta |
| 05 | Listas Audio y Subtítulos, "Desactivados", marcas de activo | D | RF-06.2 |
| 05 | "Ajustar subtítulos" | P | RF-21 |
| 05 | Panel translúcido | A (cristal localizado; blur pendiente) | RNF-08.1 |
| 06 | Datos de serie, "Continuar T1 E3", selector de temporada, episodios con número, nombre y duración | D | RF-08.2 |
| 06 | Marca de visto y barra de avance en el episodio | O (solo con progreso) | RF-17.1 |
| 06 | Miniatura del episodio | O | RF-08.2 |
| 06 | Pestañas Reparto y Más como esta | O | RF-08.2 |
| 06 | Ver tráiler | P | RF-20 |
| 07 | Rejilla de pósters con año y género | D | RF-02.2 |
| 07 | Chips de género | D | RF-02.2 |
| 07 | Orden "Más populares" | D | RF-02.2 |
| 07 | Botón "Filtros" y otros órdenes | P | RF-02.2 |
| 07 | Manchas de luz en el fondo | N (RNF-08.1) | RNF-08.1 |
| 08 | Campo con borrar, teclado en pantalla, resultados con tipo y año, chips Todo, Películas y Series | D | RF-15.1 |
| 08 | "Búsquedas recientes" | P | RF-22 |
| 08 | Chip y sección "Personas" | P | RF-22 |
| 09 | Pestañas Resumen, Favoritos, Pendientes, Historial, Colecciones | D | RF-16.1, RF-17.1, RF-18.1 |
| 09 | "Continuar viendo", "Ver todo" | D | RF-17.1 |
| 09 | "Mis colecciones" con cantidad de títulos y "Nueva colección" | D | RF-18.1 |
| 10 | "¿Quién está viendo?", perfiles, "Añadir perfil", "Editar perfiles" | D | RF-09.1 |
| 10 | Fotos de avatar | P | RF-09.1 |
| 10 | Halo naranja del perfil seleccionado y niebla del fondo | N (RNF-08.1) | RNF-08.1 |
| 11 | Menú General, Perfiles y Addons | D | RF-19.1 |
| 11 | Privacidad y Acerca de | P | RF-19.1, C-2 y C-3 |
| 11 | Reproducción, Audio y subtítulos, Acerca de | P (contenido) | RF-19.2 |
| 11 | Selector Escritorio y Televisión con vista previa | A | RF-13.3 |
| 11 | "Cambiar de modo automáticamente" | P | RF-23 |
| 11 | "Idioma de la interfaz" | P (pregunta abierta de idioma) | pregunta abierta |
| 11 | "Reducir movimiento" | P | RNF-12 |
| 11 | Barra superior de televisión | A | RF-13.2 |
| 12 | Campo de dirección, aviso, casilla, Cancelar, Instalar deshabilitado, lista vacía | A | RF-03.2, RF-12.1 |
| 12 | Texto de aviso: no asociados, peligrosos, bajo tu responsabilidad | A | RF-12.1 |

## Contradicciones y huecos

Según `AGENTS.md`, una contradicción se pregunta y se sigue; debe registrarse en `decisiones.md` (lo hace otro agente). Se siguió con la opción indicada.

- C-1 (resuelta y aprobada): RF-02 y CA-01.2 exigen póster, nombre y sinopsis en las listas, mientras los mockups 01 y 07 muestran póster, año y género sin sinopsis. Se aprobó mostrar la sinopsis al enfocar o pasar el ratón; el usuario lo revirtió el 2026-12-21 y la sinopsis se lee en la ficha (AD-39).
- C-2 (resuelta y aprobada): RF-10 y CA-01.4 exigen atribución a TMDB y ningún mockup la muestra. Se aprobó una atribución discreta en Inicio; “Acerca de” permanece propuesta, no es requisito.
- C-3 (propuesta): el motor de torrents (RF-11, HU-07, HU-08) no tiene ubicación en los mockups. Se propone Configuración → Privacidad para su control y conservar la marca existente «necesita el motor» en la fila de fuente.
- C-4 (propuesta): la barra de televisión no incluye Configuración. Se propone llegar desde el avatar.
- C-5 (propuesta): el mockup 02 pone 4K y HDR en la ficha. Se propone mostrarlos solo en la fila de fuente si el addon o el stream declara que corresponden a esa fuente.
- C-6 (propuesta): el mockup 11 muestra el cambio automático activado. Se propone conservar la elección manual y aplazar el cambio automático hasta que se apruebe una regla de detección (RF-23).
- Decisiones técnicas abiertas: integración de mando (RF-14.3) y diseño de la persistencia de progreso, historial, listas y colecciones en `infra-store` (RF-16 a RF-18). Cualquier dependencia nueva se registra como decisión. `ui-gpui` mantiene la presentación y usa los casos de uso de `application`.
