> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: interfaz adaptativa

Las pruebas usan el addon de prueba propio (`experiments/test-addon/`) y títulos de licencia libre. Ningún criterio exige contenido protegido. Los requisitos y la clasificación de cada elemento de los mockups están en `requisitos.md`. Los nombres de ejemplo de los mockups (títulos, addons, perfiles) no se usan en el código.

Las historias son pequeñas y se pueden terminar en pocos días. Cuando una historia reutiliza criterios existentes, los cita por su id en lugar de repetirlos. Estado de todas: `pendiente`, salvo que se indique otra cosa.

## Mapa de mockups

Los archivos de referencia no están en el repositorio (AD-156): cada equipo los guarda en `mockups/`, que Git ignora.

| N.º | Archivo | Pantalla | Historias principales | Historias secundarias |
| --- | ------- | -------- | --------------------- | --------------------- |
| 01 | `01-inicio.png` | Inicio | HU-15 | HU-09, HU-14, HU-25 |
| 02 | `02-pelicula.png` | Ficha de película | HU-16 | HU-24, HU-26, HU-30 |
| 03 | `03-fuentes.png` | Elegir fuente | HU-17 | HU-14 |
| 04 | `04-reproductor.png` | Reproductor | HU-18 | HU-11, HU-12, HU-13 |
| 05 | `05-audio-subtitulos.png` | Audio y subtítulos | HU-19 | HU-32 |
| 06 | `06-serie.png` | Serie con episodios | HU-20 | HU-25, HU-30 |
| 07 | `07-catalogo.png` | Catálogo | HU-21 | |
| 08 | `08-busqueda-tv.png` | Búsqueda para televisión | HU-22 | HU-31 |
| 09 | `09-biblioteca.png` | Biblioteca y colecciones | HU-24, HU-25, HU-26 | |
| 10 | `10-perfiles.png` | Perfiles locales | HU-23 | |
| 11 | `11-configuracion.png` | Configuración | HU-27, HU-10 | HU-29, HU-33, HU-34 |
| 12 | `12-addons.png` | Addons con aviso previo | HU-28 | |

Transversales a las 12 pantallas: HU-09 y HU-10 (navegación), HU-11, HU-12 y HU-13 (entrada), HU-14 (aspecto).

## HU-09: Navegación lateral en escritorio

Cubre: RF-13.1, RNF-06.1. Mockups: 01 a 09, 11 y 12.

**Historia.** Como espectador en escritorio, quiero una barra lateral para ir a cualquier parte de la aplicación.

**Criterios de aceptación.**

1. CA-09.1: En modo escritorio y con un perfil elegido, se muestra una barra lateral con Inicio, Buscar, Películas, Series, Biblioteca y Configuración, en ese orden, cada uno con icono y nombre accesible. Sustituido por CA-72.1 (2026-12-24).
2. CA-09.2: El destino activo se distingue de los demás por un relleno sólido, no solo por el color del icono.
3. CA-09.3: Al elegir un destino se muestra su pantalla y la barra sigue visible. Películas y Series abren el catálogo de HU-21.
4. CA-09.4: El avatar del perfil activo aparece arriba a la derecha y abre el cambio de perfil de HU-23.
5. CA-09.5: La barra no se muestra en la selección de perfiles ni durante la reproducción.
6. CA-09.6: Desde una ficha, Volver regresa a la pantalla anterior con el mismo elemento enfocado.

**Estado.** Implementada (2026-12-21), cerrada tras la revisión cruzada (2026-12-21). Decisión [AD-61](decisiones.md#ad-61-barra-lateral-compacta-de-hu-09-destinos-y-pantallas-existentes). Capturas `evidencia/hu09-0N-*.png`.

## HU-10: Navegación superior en televisión y selector de modo

Cubre: RF-13.2, RF-13.3, RNF-10.1. Mockups: 11 (vista previa y barra superior).

**Historia.** Como espectador en televisión, quiero una barra superior y poder elegir el modo para usar la aplicación a distancia.

**Criterios de aceptación.**

1. CA-10.1: En Configuración, sección General, hay un selector con las opciones Escritorio y Televisión, cada una con una vista previa, y la activa está marcada.
2. CA-10.2: Al elegir Televisión, sin reiniciar, la barra lateral deja de mostrarse y aparece una barra superior con Inicio, Películas, Series, Biblioteca, Buscar y el avatar. Sustituido por CA-72.1 (2026-12-24).
3. CA-10.3: En modo televisión, "Biblioteca" abre la Biblioteca y Buscar abre la búsqueda con teclado en pantalla (HU-22).
4. CA-10.4: [propuesta C-4] En modo televisión, Configuración se alcanza desde el avatar. Sustituido por CA-72.1 (2026-12-24).
5. CA-10.5: Tras cerrar y volver a abrir la aplicación, el modo elegido se conserva.
6. CA-10.6: Cada destino muestra las mismas pantallas y datos en los dos modos.
7. CA-10.7: El destino activo de la barra superior va en marfil, y el anillo de foco se ve alrededor de él.
8. CA-10.8: En los dos modos, los controles de cada pantalla quedan enteros y legibles a 1280×720, 1920×1080 y 3840×2160 (RNF-10.1). Añadido el 2026-12-24: el requisito no tenía historia.

**Estado.** Implementada (2026-12-21), cerrada tras la revisión cruzada (2026-12-21). Decisión [AD-63](decisiones.md#ad-63-modo-televisión-y-selector-de-modo-de-hu-10). Capturas `evidencia/hu10-0N-*.png`. CA-10.3 cerrado con HU-22: «Buscar» abre la búsqueda con teclado en pantalla. CA-10.8 sin observar.

## HU-11: Foco y navegación con teclado

Cubre: RF-14.1, RNF-06.1, RNF-07.1. Mockups: todos.

**Historia.** Como espectador con teclado, quiero recorrer cualquier pantalla con las flechas para no necesitar el ratón.

**Criterios de aceptación.**

1. CA-11.1: En cada pantalla, las flechas mueven el foco al elemento vecino en esa dirección, Enter activa el elemento y Esc vuelve o cierra.
2. CA-11.2: El elemento con foco siempre está a la vista, con un indicador de contraste mínimo 3:1 (RNF-07.1).
3. CA-11.3: En las 12 pantallas, todo elemento activable se alcanza con teclado; ninguna pantalla deja el foco atrapado sin salida.
4. CA-11.4: En un diálogo o panel abierto, el foco queda dentro; al cerrarlo, vuelve al elemento que lo abrió.
5. CA-11.5: Al abrir la aplicación, cada pantalla tiene un elemento enfocado de partida.

**Estado.** Cerrada (2026-12-21): la puerta de la fase A se cumplió (registro en `158b670`, `docs/04-calidad.md`). CA-11.3 sigue `blocked` hasta recorrer las 12 pantallas. El desplazamiento de página con el foco está en [AD-69](decisiones.md#ad-69-el-foco-por-teclado-y-mando-desplaza-la-página).

## HU-12: Ratón

Cubre: RF-14.2, RNF-06.1. Mockups: todos.

**Historia.** Como espectador con ratón, quiero señalar, hacer clic y desplazar para usar la aplicación sin teclado.

**Criterios de aceptación.**

1. CA-12.1: Pasar el ratón sobre un elemento activable lo resalta, y un clic lo activa.
2. CA-12.2: La rueda desplaza las listas verticales, y Mayús + rueda o el panel táctil, las filas de pósters (AD-89), y cada fila desplazable tiene botones visibles para avanzar y retroceder.
3. CA-12.3: Todo diálogo y panel tiene un botón visible para cerrarlo, y las pantallas de detalle tienen Volver.
4. CA-12.4: En el reproductor, mover el ratón muestra los controles; la barra de progreso admite clic y arrastre.
5. CA-12.5: Tras un clic, el foco de teclado queda en el elemento clicado.

**Estado.** cerrada (2026-12-21), revisión cruzada aplicada (`6d50844`), pendiente de la observación de la fase B (aspecto del resaltado). CA-12.4 queda para HU-18 y la fase C. Decisión [AD-50](decisiones.md#ad-50-convenciones-de-ratón-de-hu-12-resaltado-único-fila-con-botones-solo-para-el-ratón).

## HU-13: Mando

Cubre: RF-14.3, RNF-06.1. Mockups: todos, y 08 en especial.

**Historia.** Como espectador con mando, quiero moverme y reproducir sin teclado ni ratón.

**Criterios de aceptación.** Se observan con un mando de disposición estándar conectado. Sin mando físico, los criterios se registran `blocked`, no `pass`.

1. CA-13.1: La cruceta y el stick izquierdo mueven el foco como las flechas, el botón principal activa y el secundario vuelve o cierra.
2. CA-13.2: En el reproductor, con la línea de tiempo elegida, el botón principal pausa y reanuda, y izquierda y derecha saltan 10 segundos.
3. CA-13.3: Conectar un mando con la aplicación abierta lo habilita sin reiniciarla; desconectarlo no cierra la aplicación.
4. CA-13.4: Las acciones de las pantallas se pueden completar solo con mando. Al editar un campo de texto con mando, en cualquiera de los dos modos, se puede recorrer y activar el teclado en pantalla de HU-22.
5. CA-13.5: Con un mando, las 12 pantallas completan su tarea principal (RNF-06.1).
6. CA-13.6: En Windows y sin ningún mando conectado, los identificadores abiertos de la aplicación no crecen con el tiempo mientras reproduce un vídeo.
7. CA-13.7: En Windows y con un mando WinMM conectado, los identificadores abiertos tampoco crecen con el tiempo.

**Estado.** Implementada en las pantallas existentes (2026-12-21), pendiente de revisión cruzada y de M1 con mando físico. CA-13.2 se observa con HU-18, el teclado de CA-13.4 con HU-22 y CA-13.5 en la fase Z.

## HU-14: Superficies neutras, cristal localizado y legibilidad

Cubre: RNF-08.1, RNF-07.1. Mockups: todos (corrige 01, 03, 05, 07 a 11).

**Historia.** Como espectador, quiero una interfaz limpia, sin efectos decorativos, para que el contenido sea lo que destaca.

**Criterios de aceptación.**

1. CA-14.1: En `crates/ui-gpui` no hay degradados decorativos genéricos; los que hay cumplen la regla de AD-38, comprobado mirando la pantalla.
2. CA-14.2: El fondo general de cada pantalla es un color neutro sólido, sin manchas decorativas.
3. CA-14.3: El texto sobre una imagen se lee gracias a un velo o a un oscurecido funcional (AD-38), sin halos ni brillos. En tres capturas (Inicio, ficha de película y ficha de serie), el texto sobre la imagen alcanza un contraste mínimo de 4.5:1.
4. CA-14.4: El perfil o elemento seleccionado se marca con un borde sólido, sin halo ni resplandor.
5. CA-14.5: Los diálogos y paneles (HU-17, HU-19) conservan el cristal translúcido aprobado cuando flotan sobre contenido. En fondos generales son superficies neutras sólidas. El blur local no se exige hasta verificar su viabilidad; opacidad mayor o superficie sólida deben mantener el contraste mínimo de 4.5:1.
6. CA-14.6: Ninguna sombra difusa se usa para destacar un elemento.

**Estado.** Cerrada (2026-12-21): la puerta de la fase A se cumplió (registro en `158b670`, `docs/04-calidad.md`). CA-14.3, CA-14.5 y CA-14.6 siguen `blocked` en ese registro. En las fichas, CA-14.3 queda sustituido en parte por [AD-70](decisiones.md#ad-70-fichas-con-la-foto-a-sangre-completa).

## HU-15: Inicio

Cubre: RF-02.2, RF-10.1. Mockup: 01.

**Historia.** Como espectador, quiero un Inicio con un destacado y filas de títulos para empezar a elegir.

**Criterios de aceptación.**

1. CA-15.1: Al entrar con un perfil, el Inicio muestra un título destacado con nombre, año y sinopsis de TMDB, y un botón Reproducir.
2. CA-15.2: Reproducir abre el diálogo de fuentes de HU-17; si ningún addon ofrece streams, muestra el mensaje de CA-03.1.
3. CA-15.3: Si hay más de un destacado, se muestran indicadores y se cambia de uno a otro con flechas, clic o mando; no hay rotación automática.
4. CA-15.4: Hay una fila de películas populares y otra de series populares, con póster y nombre, y ninguna está vacía.
5. CA-15.5: Al enfocar o pasar el ratón sobre un póster solo cambia su realce; no se superpone texto (C-1 revertida el 2026-12-21, AD-39).
6. CA-15.6: La fila "Continuar viendo" aparece solo si el perfil tiene progreso (HU-25). Sin progreso no hay fila ni título de fila.
7. CA-15.7: Sustituido por AD-91 (2026-12-22): la atribución a TMDB va solo en Configuración → Acerca de.
8. CA-15.8: Sin conexión y sin un Inicio guardado (CA-49.7), el Inicio muestra un mensaje de error y la aplicación sigue funcionando.
9. CA-15.9: El destacado tiene un botón "+" junto a "Más información" que abre el panel "Agregar a" de HU-24.
10. CA-15.10: Los títulos grandes de Inicio y de las fichas muestran enteros los descendentes, en una y en dos líneas.
11. CA-15.11: El oscurecido sobre la foto no deja una línea visible donde empieza a aclarar.

**Estado.** implementada (pendiente de revisión). Reemplaza la lista inicial de HU-01 en la interfaz; CA-01.1 a CA-01.4 siguen vigentes.

## HU-16: Ficha de película

Cubre: RF-01.2, RF-10.1. Mockup: 02.

**Historia.** Como espectador, quiero la ficha de una película para decidir si verla.

**Criterios de aceptación.**

1. CA-16.1: Seleccionar una película abre su ficha con nombre, año y sinopsis, y los botones Reproducir (o Continuar, CA-25.13), "+" y Volver.
2. CA-16.2: Duración, géneros, dirección, reparto y "Más como esta" se muestran solo si TMDB los entrega. Si falta uno, esa fila o sección no aparece y no queda un título sin contenido.
3. CA-16.3: Para tres películas al azar, el nombre y el año coinciden con TMDB (CA-01.3) y el reparto mostrado coincide con su página de TMDB.
4. CA-16.4: Elegir un título de "Más como esta" abre su ficha; Volver regresa a la ficha anterior.
5. CA-16.5: [propuesta C-5] La ficha reserva las etiquetas 4K y HDR a las filas de fuentes que las declaran (CA-17.3).
6. CA-16.6: "+" abre el panel "Agregar a" de HU-24 y HU-26.
7. CA-16.7: La atribución discreta a TMDB se muestra en Inicio (CA-15.7); no se requiere repetirla en cada ficha. Sustituido por AD-91 (2026-12-24).
8. CA-16.8: La foto de fondo cumple CA-14.3.
9. CA-16.9: La sinopsis de la ficha ocupa como mucho cuatro líneas; si se corta, "Leer más" la muestra entera y "Leer menos" la recoge.

**Estado.** implementada (2026-12-21), pendiente de revisión ([AD-67](decisiones.md#ad-67-ficha-de-película-de-hu-16), sustituido en parte por [AD-70](decisiones.md#ad-70-fichas-con-la-foto-a-sangre-completa): foto a sangre completa). C-5 aprobada el 2026-12-24. Captura con TMDB real y arte pixelado: `evidencia/hu16-03-ficha-a-sangre.png`.

## HU-17: Elegir fuente

Cubre: RF-04.2, RF-11.2, RNF-02.2, RNF-04.1. Mockup: 03.

**Historia.** Como espectador, quiero ver las fuentes de un título y elegir una para reproducirlo.

**Criterios de aceptación.**

1. CA-17.1: Reproducir abre un diálogo "Elegir fuente" con nombre y año del título.
2. CA-17.2: Hay una fila por stream con el nombre del addon que lo ofrece y el nombre del stream.
3. CA-17.3: Resolución, HDR, idiomas y subtítulos aparecen en una fila solo si el addon o el stream los declaran. Con el addon de prueba sin esos datos, la fila no muestra etiquetas vacías.
4. CA-17.4: Con 0 addons instalados, el diálogo muestra «Aún no tienes addons» y «Ir a Fuentes», sin nombres de proveedores (RNF-02.2).
5. CA-17.5: Con un addon de prueba lento, se muestra un indicador de espera y se respetan los tiempos de CA-03.5 y CA-03.6.
6. CA-17.6: Con el motor de torrents apagado, los streams de torrent aparecen marcados como que necesitan el motor y ofrecen activarlo (CA-08.2, CA-08.3).
7. CA-17.7: Las flechas recorren las filas, Enter reproduce y Esc cierra. El mando ofrece las acciones equivalentes. Con el ratón se puede elegir una fila y cerrar el diálogo con el control visible. El pie del diálogo muestra los atajos de teclado.
8. CA-17.8: Al cerrar con Esc, el foco vuelve a Reproducir.
9. CA-17.9: Elegir una fuente inicia la reproducción de HU-18.
10. CA-17.10: Las fuentes de todos los addons van mezcladas: primero las directas en su orden, después los torrents de más a menos semillas (a igualdad, por resolución), luego los que no declaran semillas y al final los de 0. Cada fila dice su addon y, si el torrent las declara, cuántas semillas tiene (AD-76). Con un idioma en el perfil, ese idioma va antes (CA-64.2).
11. CA-17.11: Un addon que responde con error o no responde no aparece ni deja un recuadro. Si ningún addon dio fuentes, hay un solo mensaje con «Reintentar» que distingue entre que no haya fuentes y que los addons no respondieran (AD-76).

**Estado.** implementada (2026-12-21), cerrada tras la revisión cruzada (2026-12-21). Reutiliza CA-03.1 a CA-03.6 y CA-08.1 a CA-08.3.

## HU-18: Controles del reproductor

Cubre: RF-05.2. Mockup: 04.

**Historia.** Como espectador, quiero controles de reproducción para pausar, saltar, cambiar el volumen y volver.

**Criterios de aceptación.**

1. CA-18.1: La reproducción ocupa toda la ventana. El título, el botón Volver y los controles visibles se superponen al video y siguen el tratamiento de CA-14.5.
2. CA-18.2: Hay un botón de pausa y reanudación; pausar detiene imagen y sonido, y reanudar continúa en la misma posición.
3. CA-18.3: La barra de progreso muestra tiempo transcurrido y total, y al elegir un punto con clic, flechas o mando, la reproducción salta a ese punto.
4. CA-18.4: Los botones de 10 segundos mueven la posición 10 segundos atrás y adelante, con una tolerancia de 1 segundo.
5. CA-18.5: Hay un control de volumen que permite silenciar, y el cambio se oye.
6. CA-18.6: Hay un botón de pantalla completa que alterna entre ventana y pantalla completa.
7. CA-18.7: Los controles se ocultan tras 4 segundos sin entrada y reaparecen con ratón, tecla o mando. [inferido: los 4 segundos]
8. CA-18.8: Atajos de teclado: Espacio pausa siempre, salvo con el panel de audio y subtítulos abierto, donde elige, flechas izquierda y derecha saltan 10 segundos, flechas arriba y abajo cambian el volumen, F alterna pantalla completa y Esc vuelve. Con el aviso o la pantalla final del siguiente episodio cambian como dicen CA-80.4 y CA-80.6.
9. CA-18.9: Volver detiene la reproducción y regresa a la ficha; desde un episodio, a la lista de episodios de la misma temporada (CA-06.6).
10. CA-18.10: El engranaje del mockup no se muestra hasta definir su contenido.
11. CA-18.11: Mientras el reproductor espera datos (al empezar, al saltar o a mitad), lo dice con «Cargando…» y el porcentaje o los segundos transcurridos, y los controles no se ocultan.
12. CA-18.12: Un clic en el tercio central del vídeo pausa o reanuda. Un doble clic en el tercio izquierdo retrocede 10 segundos y en el derecho avanza 10, y cada clic seguido salta otra vez. Un solo clic a un lado no hace nada.

**Estado.** Implementada (2026-12-21), revisión cruzada aplicada, cerrada; pendiente del hito M2 con confirmación de oído y mando físico. Reutiliza CA-03.2 a CA-03.4. CA-18.11 se añadió el 2026-12-21 (AD-72) y CA-18.12 el 2026-12-22 ([AD-95](decisiones.md#ad-95-clics-sobre-el-vídeo)).

## HU-19: Menú de audio y subtítulos

Cubre: RF-06.2. Mockup: 05.

**Historia.** Como espectador, quiero cambiar el audio y los subtítulos desde un solo panel mientras veo.

**Criterios de aceptación.**

1. CA-19.1: El botón de subtítulos abre un panel con dos listas, Audio y Subtítulos, que se cierra con Esc o con un botón visible.
2. CA-19.2: La lista de audio muestra todas las pistas del stream y marca la activa; con una sola pista, indica que no hay otras (CA-04.1, CA-04.3).
3. CA-19.3: La lista de subtítulos muestra "Desactivados" y los disponibles, y marca el activo; sin subtítulos, indica que no hay (CA-05.1, CA-05.5).
4. CA-19.4: Elegir otra pista de audio cambia el audio y la reproducción continúa desde la misma posición (CA-04.2).
5. CA-19.5: Elegir un subtítulo lo muestra o lo cambia, y "Desactivados" lo oculta (CA-05.2 a CA-05.4).
6. CA-19.6: Cada pista muestra el idioma o el título que declara el stream; si no declara ninguno, muestra "Pista N".
7. CA-19.7: Funciona con teclado, ratón y mando, y al cerrar el foco vuelve al botón de subtítulos. Al abrir, el foco está en la pista de audio que suena, y el panel muestra un solo botón de cerrar.
8. CA-19.8: "Ajustar subtítulos" no aparece hasta aprobar HU-32.
9. CA-19.9: El panel conserva el tratamiento de cristal translúcido aprobado y alcanza 4.5:1 de contraste en texto; si no, usa mayor opacidad o superficie sólida (CA-14.5).

**Estado.** Implementada (2026-12-21), revisión cruzada aplicada, cerrada; pendiente de la confirmación de oído del usuario (CA-19.4 `blocked`). Reutiliza CA-04.1 a CA-04.3 y CA-05.1 a CA-05.5.

## HU-20: Ficha de serie y episodios

Cubre: RF-08.2. Mockup: 06.

**Historia.** Como espectador, quiero la ficha de una serie con sus episodios para elegir uno y reproducirlo.

**Criterios de aceptación.**

1. CA-20.1: Seleccionar una serie abre su ficha con nombre, año, número de temporadas y sinopsis, y los botones Reproducir, "+" y Volver.
2. CA-20.2: Un selector de temporada lista las temporadas, y elegir una cambia la lista de episodios (CA-06.1).
3. CA-20.3: Cada episodio muestra número y nombre; duración y miniatura solo si TMDB los entrega. Para tres episodios al azar, número y nombre coinciden con TMDB (CA-06.2).
4. CA-20.4: Reparto y "Más como esta" aparecen como pestañas solo si TMDB entrega datos.
5. CA-20.5: Marca de visto y barra de avance aparecen en un episodio solo si el perfil tiene progreso (HU-25).
6. CA-20.6: El botón principal dice "Reproducir" y lleva al primer episodio; con progreso dice "Continuar" con temporada y episodio.
7. CA-20.7: Elegir un episodio abre el diálogo de fuentes de HU-17 (CA-06.3); al volver, se muestra la misma temporada (CA-06.6).

**Estado.** Implementada (2026-12-21), pendiente de revisión cruzada ([AD-70](decisiones.md#ad-70-fichas-con-la-foto-a-sangre-completa) y [AD-71](decisiones.md#ad-71-ficha-de-serie-tarjetas-de-episodio-foco-de-partida-y-continuar)). Capturas con TMDB real y arte pixelado: `evidencia/hu20-03-ficha-de-serie-a-sangre.png` y `hu20-04-ficha-de-serie-televisor.png`, con progreso de prueba sembrado. `screens/series.rs` reutiliza `screens/movie.rs` (fondo, oscurecido, reparto y recomendaciones). Reutiliza CA-06.1 a CA-06.6.

## HU-21: Catálogo de películas y de series

Cubre: RF-02.2. Mockup: 07.

**Historia.** Como espectador, quiero recorrer un catálogo por género para descubrir qué ver.

**Criterios de aceptación.**

1. CA-21.1: Con datos disponibles, Películas y Series muestran rejillas de pósters con el nombre de cada título, el año y el género principal.
2. CA-21.2: Los chips de género filtran la rejilla; "Todo" quita el filtro. Los géneros son los que entrega TMDB.
3. CA-21.3: El orden por defecto es "Más populares". Otros órdenes y el botón "Filtros" no aparecen hasta aprobarse.
4. CA-21.4: Al llegar al final de la rejilla se cargan más títulos sin congelar la interfaz.
5. CA-21.5: Enfocar o pasar el ratón sobre un póster solo cambia su realce, sin superponer texto (C-1 revertida el 2026-12-21, AD-39). Elegirlo abre su ficha.
6. CA-21.6: Al volver desde una ficha se conservan el género elegido y la posición.
7. CA-21.7: Sin conexión, se muestra un mensaje de error y la aplicación sigue funcionando.

**Estado.** Implementada (2026-12-21), cerrada tras la revisión cruzada (2026-12-21). Decisión [AD-65](decisiones.md#ad-65-catálogo-de-películas-y-series-y-tarjeta-de-póster-de-hu-21). Capturas `evidencia/hu21-0N-*.png`. El mando físico y el modo televisión quedan `blocked`.

## HU-22: Búsqueda

Cubre: RF-15.1, RNF-09.1. Mockup: 08.

**Historia.** Como espectador, quiero buscar un título por nombre, también desde el sofá, para llegar rápido a él.

**Criterios de aceptación.**

1. CA-22.1: Buscar abre una pantalla con el campo de texto enfocado.
2. CA-22.2: El texto se escribe con el teclado físico o con un teclado en pantalla (letras de la A a la Z y la Ñ, "123", Espacio y Borrar) operable con ratón, flechas y mando. En Escritorio, el teclado en pantalla sale solo con mando (CA-57.13).
3. CA-22.3: Al escribir, se muestran películas y series de TMDB que coinciden, con póster, tipo y año, sin bloquear la escritura (RNF-09.1).
4. CA-22.4: Los chips Todo, Películas y Series filtran los resultados. El chip Personas no aparece hasta aprobar HU-31.
5. CA-22.5: Sin coincidencias, se muestra un mensaje que incluye el texto buscado.
6. CA-22.6: El botón de borrar vacía el campo.
7. CA-22.7: Elegir un resultado abre su ficha; al volver, se conservan el texto y los resultados.
8. CA-22.8: Sin conexión, se muestra un mensaje de error y la aplicación sigue funcionando.
9. CA-22.9: La solicitud a TMDB no contiene el nombre del perfil (RNF-11.1).

**Estado.** Implementada (2026-12-21), pendiente de revisión cruzada. Decisión [AD-66](decisiones.md#ad-66-pantalla-de-búsqueda-y-teclado-en-pantalla-de-hu-22). Capturas `evidencia/hu22-0N-*.png`. El mando físico queda `blocked` (CA-22.2, CA-13.4).

## HU-23: Selector y gestión de perfiles

Cubre: RF-09.1, RNF-11.1. Mockup: 10.

**Historia.** Como espectador, quiero elegir mi perfil al abrir y gestionar los perfiles para que cada persona tenga lo suyo.

**Criterios de aceptación.**

1. CA-23.1: En una instalación nueva, la aplicación pide crear el primer perfil con solo un nombre, antes de mostrar el Inicio.
2. CA-23.2: Al abrirse con perfiles, se muestra "¿Quién está viendo?" con cada perfil, "Agregar perfil" (salvo con 10, HU-104) y "Administrar perfiles", sin barra de navegación.
3. CA-23.3: Crear un perfil no pide usuario, contraseña ni ningún dato de autenticación, y el perfil aparece en la lista.
4. CA-23.4: En "Administrar perfiles" se puede renombrar y eliminar un perfil. Eliminar pide confirmación y borra sus datos locales (lista, progreso, historial, colecciones).
5. CA-23.5: Elegir un perfil abre su Inicio; desde el avatar se cambia de perfil sin reiniciar.
6. CA-23.6: Lo agregado a la lista, el progreso y las colecciones de un perfil no aparecen en otro.
7. CA-23.7: Un perfil nuevo tiene un avatar propio, sin inicial (cambiado por AD-114 y HU-105).
8. CA-23.8: El perfil enfocado se marca con un borde sólido (CA-14.4).
9. CA-23.9: Tras cerrar y volver a abrir, los perfiles siguen. Al eliminar el último, la aplicación pide crear uno.

**Estado.** verificada en Windows (2026-12-24), tras la revisión cruzada del 2026-12-21. Decisión [AD-53](decisiones.md#ad-53-selector-de-perfiles-de-hu-23-raíz-de-la-ventana-avatares-y-flujo).

## HU-24: Favoritos y pendientes

Cubre: RF-16.1. Mockups: 09, 02 y 06.

**Historia.** Como espectador, quiero guardar títulos en mi lista para verlos después.

**Criterios de aceptación.**

1. CA-24.1: En una ficha, "+" abre el panel "Agregar a" con Pendientes y Favoritos, cada uno con su estado marcado o no.
2. CA-24.2: Marcar Pendientes o Favoritos agrega el título al perfil; desmarcarlo lo quita.
3. CA-24.3: Las pestañas Favoritos y Pendientes de la Biblioteca listan los títulos con póster y nombre, y elegir uno abre su ficha.
4. CA-24.4: Con la lista vacía, la pestaña muestra un mensaje que lo indica.
5. CA-24.5: Tras reiniciar la aplicación, las listas siguen.
6. CA-24.6: Las listas son del perfil activo (CA-23.6).

**Estado.** cerrada (2026-12-21), con revisión cruzada aplicada. El panel «Agregar a» se abre desde las fichas de película y serie. Biblioteca muestra las listas del perfil activo y permite quitar títulos.

## HU-25: Continuar viendo e historial

Cubre: RF-17.1, RNF-11.1. Mockups: 01, 06 y 09.

**Historia.** Como espectador, quiero retomar lo que dejé a medias y ver lo que ya vi.

**Criterios de aceptación.**

1. CA-25.1: Tras reproducir 5 minutos de una película y volver, la posición guardada difiere en 10 segundos o menos de la real.
2. CA-25.2: Ese título aparece en "Continuar viendo" del Inicio y de la Biblioteca con una barra de avance proporcional, y desde él se reanuda en la posición guardada.
3. CA-25.3: Al llegar al 90 % del total, el título se marca como visto y sale de "Continuar viendo". [inferido: el 90 %]
4. CA-25.4: Para un episodio, la tarjeta muestra el nombre de la serie, la temporada y el episodio.
5. CA-25.5: La pestaña Historial lista lo visto, del más reciente al más antiguo, con su fecha.
6. CA-25.6: Se puede quitar un elemento de "Continuar viendo" y del Historial.
7. CA-25.7: En una instalación nueva no hay filas ni pestañas con contenido vacío engañoso: la pestaña indica que no hay historial.
8. CA-25.8: Lo guardado es el título, la temporada y el episodio, la posición, la fecha y la huella de la fuente (HU-75); el almacén no contiene la dirección del stream ni credenciales.
9. CA-25.9: Los datos son del perfil activo (CA-23.6).
10. CA-25.10: La tarjeta de "Continuar viendo" dice cuánto queda ("Quedan 45 min") o, sin duración, hasta dónde se llegó ("Visto hasta 1 h 41 min").
11. CA-25.11: "Quitar" se ve con el puntero o el foco en su tarjeta, sin mover nada, y se alcanza con teclado y mando.
12. CA-25.12: Elegir una tarjeta de "Continuar viendo" que no tiene guardada su última fuente (si la tiene, HU-79) abre la ficha del título, no las fuentes. El botón principal dice "Continuar" y tiene el foco; en una serie es el episodio de esa tarjeta y se ve su temporada. Volver regresa a donde se estaba.
13. CA-25.13: La ficha de una película a medias dice "Continuar" y retoma donde iba, se abra desde donde se abra. Terminada, dice "Reproducir" y empieza de cero.
14. CA-25.14: Si la ficha no se puede cargar, un episodio a medias se puede continuar igual.
15. CA-25.15: En "Continuar viendo" de la Biblioteca cada tarjeta muestra la foto apaisada del título, la misma que en Inicio, y no su póster recortado. Sin foto muestra el nombre.

**Estado.** cerrada (2026-12-21), con revisión cruzada aplicada. La integración de la fila en Inicio sigue en HU-15.

## HU-26: Colecciones

Cubre: RF-18.1. Mockups: 09 y 02.

**Historia.** Como espectador, quiero agrupar títulos en colecciones propias.

**Criterios de aceptación.**

1. CA-26.1: "Nueva colección" pide un nombre y crea la colección, que aparece en "Mis colecciones" con la cantidad de títulos.
2. CA-26.2: El panel "Agregar a" de las fichas lista las colecciones, con su estado marcado o no, y permite crear una nueva.
3. CA-26.3: Abrir una colección muestra sus títulos en rejilla; con 0 títulos, muestra un mensaje que lo indica.
4. CA-26.4: Se puede quitar un título de una colección sin quitarlo de otras listas.
5. CA-26.5: Se puede renombrar una colección y eliminarla con confirmación; eliminarla no borra los títulos de Favoritos ni de Pendientes.
6. CA-26.6: La portada de la colección es la imagen de su primer título. Si el texto sobre la portada necesita contraste adicional, usa el velo local de CA-14.3.
7. CA-26.7: Las colecciones persisten tras reiniciar y son del perfil activo.

**Estado.** implementada (2026-12-21), cerrada tras la revisión cruzada (2026-12-21).

## HU-27: Configuración por secciones

Cubre: RF-19.1, RNF-06.1. Mockup: 11.

**Historia.** Como espectador, quiero una pantalla de Configuración ordenada para encontrar cada ajuste.

**Criterios de aceptación.**

1. CA-27.1: Configuración muestra un menú con General, Perfiles y Fuentes (HU-76), y se recorre con teclado, ratón y mando.
2. CA-27.2: No se muestra ninguna sección sin al menos un control.
3. CA-27.3: General contiene el selector de modo de HU-10.
4. CA-27.4: Perfiles lleva a la gestión de HU-23.
5. CA-27.5: (C-3, aprobada el 2026-12-21; cambiada por HU-76) Fuentes contiene el control del motor de torrents de HU-07, y ninguna otra pantalla lo muestra. El aviso de consentimiento aparece en cualquier pantalla que pida encenderlo. CA-07.1 a CA-07.5 siguen vigentes con independencia de la ubicación del control.
6. CA-27.6: La sección “Acerca de” no se implementa hasta aprobarse como propuesta. La atribución a TMDB se muestra discretamente en Inicio (CA-15.7). Sustituido por AD-91 (2026-12-24).
7. CA-27.7: La sección elegida se conserva al volver desde otra pantalla dentro de la misma sesión.

**Estado.** Implementada (2026-12-21), cerrada tras la revisión cruzada (2026-12-21). Decisión [AD-62](decisiones.md#ad-62-configuración-por-secciones-de-hu-27). Capturas `evidencia/hu27-0N-*.png`.

## HU-28: Addons con aviso previo

Cubre: RF-03.2, RF-12.1, RNF-02.2. Mockup: 12.

**Historia.** Como espectador, quiero agregar y quitar addons desde Configuración, leyendo antes el aviso.

**Criterios de aceptación.**

1. CA-28.1: Sustituido por CA-76.1 y CA-76.2: la lista va en Fuentes y el formulario, en el panel «Agregar addon».
2. CA-28.2: El aviso dice que los addons externos no están asociados a vttvBox, pueden ser peligrosos y se usan bajo responsabilidad del usuario (CA-02.7).
3. CA-28.3: Sin haber aceptado nunca los riesgos no se agrega nada, y pulsar Instalar dice qué falta (CA-02.8, CA-76.4).
4. CA-28.4: Con una dirección válida y la casilla marcada, el addon aparece en la lista con su nombre, sin recompilar (CA-02.3).
5. CA-28.5: Con una dirección inválida, se muestra un error y la lista no cambia (CA-02.4).
6. CA-28.6: Cerrar «Agregar addon» vacía el campo y desmarca la casilla.
7. CA-28.7: Sin addons, la lista muestra "Sin addons instalados."
8. CA-28.8: Cada addon instalado tiene un control para quitarlo (CA-02.6).
9. CA-28.9: El ejemplo del campo es un dominio reservado `.invalid` y ninguna dirección real está en el código ni en la configuración por defecto (CA-02.2, con su excepción de AD-74).
10. CA-28.10: Funciona con teclado, ratón y mando, y en televisión se escribe la dirección con el teclado en pantalla.
11. CA-28.11: Cada addon instalado muestra la versión, los recursos y los tipos globales que declara el manifiesto. Las instalaciones migradas conservan su fila y muestran estos datos cuando se vuelve a instalar la misma dirección.

**Estado.** Implementada (2026-12-21), cerrada tras la revisión cruzada (2026-12-21). Reubica la gestión de HU-02; se mantienen CA-02.1, CA-02.5 y CA-02.9. Decisión [AD-64](decisiones.md#ad-64-addons-con-aviso-previo-y-campo-de-texto-de-hu-28). Capturas `evidencia/hu28-0N-*.png`.

## HU-29: Cambio automático de modo

Cubre: RF-23.1. Mockup: 11. Aprobada el 2026-12-24.

**Historia.** Como espectador, quiero que la aplicación elija el modo según mi pantalla para no configurarlo.

**Criterios de aceptación.** Redactados por el asistente y aprobados el 2026-12-24. Falta decidir cómo se detecta la pantalla.

1. CA-29.1: Con el interruptor apagado, la aplicación abre en el modo elegido en HU-10.
2. CA-29.2: Con el interruptor encendido, la aplicación abre en Televisión cuando se cumple la regla de detección que se apruebe, y en Escritorio cuando no.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-30: Ver el tráiler

Cubre: RF-20.1. Mockups: 02 y 06. Aprobada el 2026-12-24.

**Historia.** Como espectador, quiero ver el tráiler de un título desde su ficha.

**Criterios de aceptación.** Redactados por el asistente y aprobados el 2026-12-24. Falta decidir de dónde sale y cómo se muestra. El tráiler no es un stream de addon.

1. CA-30.1: La ficha de un título con tráiler ofrece verlo, y al elegirlo se muestra.
2. CA-30.2: La ficha de un título sin tráiler no ofrece verlo.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-31: Búsquedas recientes y personas

Cubre: RF-22.1, RNF-11.1. Mockup: 08. Aprobada el 2026-12-24.

**Historia.** Como espectador, quiero ver mis últimas búsquedas y buscar personas del reparto.

**Criterios de aceptación.** Redactados por el asistente y aprobados el 2026-12-24.

1. CA-31.1: Buscar muestra las últimas búsquedas del perfil activo y no las de otro perfil.
2. CA-31.2: Las búsquedas recientes se pueden borrar, y siguen borradas al reiniciar.
3. CA-31.3: El chip "Personas" lista nombres y fotos de TMDB que coinciden con el texto.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-32: Ajustar subtítulos

Cubre: RF-21.1. Mockup: 05. Aprobada el 2026-12-24.

**Historia.** Como espectador, quiero ajustar los subtítulos para leerlos mejor.

**Criterios de aceptación.** Redactados por el asistente y aprobados el 2026-12-24. Falta decidir qué se ajusta (tamaño, color, retardo).

1. CA-32.1: Al cambiar un ajuste durante la reproducción, el subtítulo visible cambia sin reiniciar el vídeo.
2. CA-32.2: El ajuste elegido sigue al abrir otro vídeo.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-33: Preferencias de reproducción, audio y subtítulos

Cubre: RF-19.2. Mockup: 11. Aprobada el 2026-12-24.

**Historia.** Como espectador, quiero fijar el idioma de audio y de subtítulos por defecto. La parte de audio se aprobó el 2026-12-22 y está en HU-58 y HU-59; quedan los subtítulos. El de audio lo cubre HU-64 desde el 2026-12-22.

**Criterios de aceptación.** Redactados por el asistente y aprobados el 2026-12-24. HU-60 ya cubre los subtítulos por perfil, así que esta historia podría retirarse. Las secciones Reproducción y Audio y subtítulos no aparecen en Configuración hasta aprobarse (CA-27.2).

1. CA-33.1: El idioma de audio y el de subtítulos elegidos se activan solos al empezar un vídeo que los trae.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-34: Reducir movimiento

Cubre: RNF-12.1. Mockup: 11. Aprobada el 2026-12-24.

**Historia.** Como espectador sensible al movimiento, quiero desactivar las animaciones.

**Criterios de aceptación.** Redactados por el asistente y aprobados el 2026-12-24.

1. CA-34.1: Con el ajuste activo, ninguna animación cambia posición, tamaño ni opacidad.

**Estado.** aprobada (2026-12-24), sin implementar.

## Defectos pendientes de corregir

Observados en la prueba con addons externos del 2026-12-21 (`docs/04-calidad.md`). No cambian ningún resultado registrado y no tienen historia propia: se corrigen dentro de la historia indicada, con una prueba de regresión (AGENTS.md, sección 4).

1. D-01 (HU-17): la lista de streams de una ficha nueva abre con el desplazamiento de la anterior. Tras bajar hasta el final en una película, la lista de un episodio abrió ya desplazada al final. Esperado: una ficha nueva abre la lista arriba. Captura: `evidencia/addons-externos-05-lista-abre-desplazada.png`.
2. D-02 (HU-11): mientras se ve "Pidiendo streams a los addons…", el foco está en "Activar" de la cabecera del motor de torrents, y Enter allí abre el consentimiento (AD-34). Esperado: el foco no cae en un control de consentimiento mientras la lista no ha llegado; Enter no abre el consentimiento por accidente.

**Estado.** D-01 y D-02 corregidos con pruebas de regresión y observados por un agente independiente en `c905afa` (cierre de la fase A, `docs/04-calidad.md`): la lista de una ficha nueva abre arriba y, mientras se piden streams, el foco está en "Volver".

## HU-44: Entender qué pasó y cómo continuar

Como espectador, quiero mensajes claros y acciones accesibles para saber cómo continuar.

1. CA-44.1: Los errores muestran acciones según el tipo de fallo y mantienen el detalle técnico en el registro.
2. CA-44.2: Sin addons, «Ir a Fuentes» abre Configuración → Fuentes con teclado y ratón.
3. CA-44.3: El botón «Audio y subtítulos» es legible a 1100 y 360 px.

## HU-45: Ver las fuentes según responde cada addon

Cubre: RF-04.2, RNF-04.1. Petición del usuario del 2026-12-21.

**Historia.** Como espectador, quiero ver las fuentes en cuanto responde cada addon, para no esperar al más lento y sin que la lista salte mientras elijo.

**Criterios de aceptación.**

1. CA-45.1: Las fuentes de cada addon aparecen al responder, con el orden de CA-17.10. Mientras falte alguno se ve «Buscando más fuentes…», que no mueve la lista.
2. CA-45.2: Si no se ha tocado nada, el foco está en la primera fila. Si se ha tocado, el foco sigue en la misma fuente y la fila enfocada, o la que está bajo el puntero, no cambia de sitio en pantalla.
3. CA-45.3: Un clic hecho justo después de que las filas se muevan no elige otra fuente.
4. CA-45.4: Elegir una fuente o cerrar el diálogo cancela lo pendiente; al volver del reproductor a la lista se pide otra vez lo que faltaba.
5. CA-45.5: Los addons que fallan no aparecen, y «no hay fuentes» o «los addons no respondieron» sale solo cuando han terminado todos.

**Estado.** implementada (2026-12-21) y observada en Windows (2026-12-24); pendiente de revisión cruzada.

## HU-50: Reconocer los controles por su icono

Cubre: RNF-06.1. Petición del usuario del 2026-12-22: el texto de los controles habituales es ruido visual.

**Historia.** Como espectador, quiero que los controles habituales sean iconos, para ver el contenido y no una hilera de palabras.

**Criterios de aceptación.**

1. CA-50.1: En el reproductor, Volver, pausar, reanudar, silenciar y pantalla completa se muestran solo con icono, y el icono refleja el estado. Los saltos muestran icono y «10». «Audio y subtítulos» es solo icono y «Ver de nuevo» lleva icono y texto.
2. CA-50.2: En el resto de la aplicación son iconos, sin texto, cerrar un diálogo, borrar la búsqueda, las flechas de las filas, «Agregar a», borrar en el teclado en pantalla y quitar un elemento de una lista. «Volver» de las fichas conserva su texto con icono, y las marcas de selección usan el mismo juego de iconos.
3. CA-50.3: Las acciones que confirman un borrado conservan su texto.
4. CA-50.4: Todo control sin texto tiene nombre accesible, y su nombre se ve al pasar el ratón y al enfocarlo con teclado o mando, sin mover nada. La X de cerrar de un panel es la excepción: su nombre, justo debajo, parecía otro botón de cerrar (petición del usuario, 2026-12-22); un lector de pantalla lo sigue recibiendo.
5. CA-50.5: Silenciar y volumen son un solo control: en reposo se ve el icono, y la barra aparece con el ratón encima, al elegirlo con el mando o al cambiar el volumen, sin mover nada. El icono refleja el silencio, y subir el volumen lo quita. No se muestra un porcentaje.
6. CA-50.6: Con el mando, Y silencia y Menú (Start) alterna la pantalla completa en el reproductor; fuera de él no hacen nada.
7. CA-50.7: Los botones de solo icono no tienen caja: el fondo y el borde son transparentes, y al pasar el ratón aparece un fondo suave.
8. CA-50.8: El foco se marca con una línea de 2,5 px (AD-125), con contraste mínimo de 3:1, solo mientras se usa el teclado o el mando. Al mover el ratón o hacer clic se oculta sin perder el foco, y vuelve con la siguiente tecla o botón.

**Estado.** implementada (2026-12-22), revisada; pendiente de mando físico y de los criterios `blocked`. Decisión [AD-86](decisiones.md#ad-86-controles-habituales-solo-con-icono) y [AD-87](decisiones.md#ad-87-botones-de-icono-sin-caja-y-foco-fino-solo-con-teclado-o-mando).

## HU-51: Recorrer Inicio sin llegar al final enseguida

Cubre: RF-02.2. Petición del usuario del 2026-12-22.

**Historia.** Como espectador, quiero que Inicio siga ofreciendo títulos al avanzar hacia los lados y hacia abajo, y que la portada no tiña toda la aplicación.

**Criterios de aceptación.**

1. CA-51.1: Al acercarse al final de una fila de títulos se cargan más, sin congelar la interfaz ni mover lo que se ve, hasta agotar los del proveedor. No se repiten títulos dentro de una fila.
2. CA-51.2: Al bajar aparecen más filas, una por género y alternando películas y series, hasta agotar los géneros. Cada fila se pide al acercarse, no al abrir. Una fila sin títulos no aparece.
3. CA-51.3: Funciona igual con ratón, teclado y mando: la flecha lleva a la tarjeta o fila siguiente en cuanto existe, y el foco no salta al cargar.
4. CA-51.4: Si falla una carga, lo ya visible se conserva y se puede reintentar esa fila.
5. CA-51.5: Al volver de una ficha se conservan las filas cargadas y la posición. Las imágenes en memoria tienen un tope, por mucho que se avance.
6. CA-51.6: La página de Inicio y la de las fichas son del fondo neutro de la aplicación. El tono de la foto solo se usa en el oscurecido lateral que va sobre ella.
7. CA-51.7: Bajo la foto, el degradado ocupa como mucho el 30 % inferior de la banda, termina en el fondo neutro y no deja una línea visible. El texto conserva 4,5:1.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisiones [AD-88](decisiones.md#ad-88-página-neutra-y-degradado-corto-bajo-la-foto) y [AD-89](decisiones.md#ad-89-inicio-continuo-por-género).

## HU-52: Comparar fuentes de un vistazo

Cubre: RF-04.2. Petición del usuario del 2026-12-22: rediseñar «Elegir fuente». Sustituye la presentación de HU-17; su orden y su comportamiento (CA-17.8 a CA-17.11, HU-45) no cambian.

**Historia.** Como espectador, quiero comparar las fuentes por calidad, tamaño y disponibilidad sin leer párrafos.

**Criterios de aceptación.**

1. CA-52.1: «Elegir fuente» es un panel a la derecha, de alto completo, sobre un velo que impide que el texto de detrás se mezcle. El título de la ficha sigue a la vista a su izquierda si el ancho lo permite.
2. CA-52.2: Cada fuente ocupa dos líneas de alto fijo: la resolución destacada a la izquierda; en la primera línea tamaño, semillas y addon, y en la segunda el nombre de la versión, recortado. Ningún dato se repite, y lo que no se declara no deja hueco ni etiqueta vacía.
3. CA-52.3: A 1280×720 en modo Escritorio se ven al menos seis fuentes sin desplazar.
4. CA-52.4: El texto completo de la fuente enfocada o bajo el puntero se lee en una zona fija al pie del panel, sin mover la lista.
5. CA-52.5: Con el motor de torrents apagado, un solo aviso en la cabecera lo explica y ofrece activarlo; cada torrent lleva una marca corta. Elegir uno sigue abriendo el consentimiento (AD-34).
6. CA-52.6: Un lector de pantalla recibe resolución, tamaño, semillas y addon en el nombre de cada fila.
7. CA-52.7: «Agregar a», «Nueva colección» y las confirmaciones de Biblioteca llevan el mismo velo: el texto de detrás no compite con el del diálogo.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-90](decisiones.md#ad-90-elegir-fuente-como-panel-lateral-de-filas-cortas).

## HU-53: Moverse por Configuración con claridad

Cubre: RF-19.1. Petición del usuario del 2026-12-22: rediseñar la navegación de Configuración. Las secciones y sus ajustes (HU-27) no cambian.

**Historia.** Como espectador, quiero ver de un vistazo en qué sección estoy y qué contiene cada una.

**Criterios de aceptación.**

1. CA-53.1: El menú es una lista sin cajas: icono fino y nombre. Solo la sección actual lleva relleno, y se distingue también sin color.
2. CA-53.2: El orden es General, Catálogo, Fuentes, Perfiles y Acerca de (HU-76); esta última va separada de las demás.
3. CA-53.3: Cada sección empieza con su nombre y una frase que dice para qué sirve. El contenido tiene un ancho máximo de lectura y los botones no se estiran a todo el ancho.
4. CA-53.4: El menú se queda quieto mientras el contenido se desplaza, y no cambia de sitio ni de tamaño entre secciones.
5. CA-53.5: Con flechas o mando, derecha entra en el contenido e izquierda vuelve a la sección actual del menú. CA-27.7 se conserva.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-92](decisiones.md#ad-92-menú-de-configuración-sin-cajas-y-secciones-con-cabecera).

## HU-54: Esperar sin ver pantallas a medias

Cubre: RNF-12.1. Petición del usuario del 2026-12-22: al abrir, Inicio enseña el nombre de la película a secas.

**Historia.** Como espectador, quiero ver la forma de lo que viene mientras carga, y no nombres sueltos sobre un fondo vacío.

**Criterios de aceptación.**

1. CA-54.1: Al abrir Inicio, la portada y las filas se ven como bloques neutros con la forma y el tamaño del contenido final, sin nombres, botones ni pósteres a medias.
2. CA-54.2: La portada aparece completa de una vez, con foto, título, datos y botones, cuando su foto está lista. Si la foto falla o tarda más de 4 segundos, aparece sin ella sobre el fondo neutro.
3. CA-54.3: Cada tarjeta muestra un bloque hasta que su póster está listo, y entonces aparecen póster y nombre. Si el póster falla, se muestra el nombre, como hasta ahora.
4. CA-54.4: También usan bloques la ficha, las temporadas y los episodios, la rejilla de Películas y Series, la búsqueda y las filas que se añaden al avanzar.
5. CA-54.5: Al llegar el contenido, nada cambia de sitio.
6. CA-54.6: Los bloques laten con suavidad. No se pintan si la espera dura menos de 150 ms, para que no parpadeen.
7. CA-54.7: Los bloques no reciben el foco. Mientras se carga, el foco espera en la navegación y pasa al elemento de partida al llegar, salvo que la persona lo haya movido. Un lector de pantalla recibe un solo aviso de carga.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-93](decisiones.md#ad-93-bloques-de-carga-con-la-forma-del-contenido).

## HU-55: Ver los botones de lo que tengo en la mano

Cubre: RNF-06.1. Petición del usuario del 2026-12-22.

**Historia.** Como espectador, quiero que las ayudas muestren las teclas si uso el teclado y los botones de mi mando si uso uno de Xbox o de PlayStation.

**Criterios de aceptación.**

1. CA-55.1: Las ayudas cambian con lo último que se usó: teclas con el teclado y botones con el mando. Con el ratón no se ven, y nada se mueve al aparecer.
2. CA-55.2: Con un mando de Xbox se ven A y B. Con un DualShock 4 o un DualSense se ven cruz y círculo. Con un mando genérico se ven símbolos neutros: un círculo con el número del botón (1 y 2). Con el mando Pro o el de SNES de Nintendo Switch se ven A y B.
3. CA-55.3: El botón que se muestra es el que hace la acción. En un mando de PlayStation, cruz acepta y círculo vuelve, también conectado sin programas intermedios. En los de Nintendo, A acepta y B vuelve, como en sus consolas, aunque A esté a la derecha.
4. CA-55.4: «Elegir fuente» muestra navegar, elegir y cerrar. El reproductor no muestra ninguna ayuda con teclado ni ratón; con el mando, solo el nombre de lo elegido (CA-121.6). Sus teclas y botones siguen funcionando.
5. CA-55.5: Cambiar de mando con la aplicación abierta cambia las ayudas sin reiniciar. Un lector de pantalla recibe el nombre del botón, no el dibujo.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisiones [AD-94](decisiones.md#ad-94-ayudas-según-teclado-xbox-o-playstation) y [AD-163](decisiones.md#ad-163-los-mandos-de-nintendo-switch-tienen-su-propio-mapa) (Nintendo, 2026-12-24). Los criterios con mando quedan `blocked` hasta probarlos con uno físico de cada tipo.

## HU-56: Elegir temporada y lista en un panel lateral

Cubre: RNF-06.1. Petición del usuario del 2026-12-22: «Temporadas» y «Agregar a» con la misma filosofía que «Elegir fuente». Sustituye la presentación de los dos diálogos; lo que hacen no cambia. La parte de CA-52.7 que habla de «Agregar a» queda cubierta aquí.

**Historia.** Como espectador, quiero que los paneles de la ficha se abran y se manejen igual, para no aprender cada uno.

**Criterios de aceptación.**

1. CA-56.1: «Temporadas», «Agregar a» y los créditos de las fotos del reparto son paneles a la derecha, de alto completo, con el mismo velo, ancho, cabecera, cierre y pie de ayudas que «Elegir fuente». La cabecera lleva el título de la obra en pequeño y el del panel en grande.
2. CA-56.2: En «Temporadas», al abrir se ve la temporada actual, marcada y con el foco. Cada fila dice cuántos episodios tiene, si se sabe.
3. CA-56.3: En «Agregar a», cada fila es una casilla: marcada o sin marcar se distingue sin depender del color, y pulsarla no cierra el panel. «Nueva colección» se distingue de las casillas y siempre está a la vista, por larga que sea la lista.
4. CA-56.4: Si la lista no cabe, se nota: una fila asoma cortada o el borde se difumina.
5. CA-56.5: Esc, el botón de volver del mando y el clic en el velo cierran, y el foco vuelve a quien abrió.
6. CA-56.6: El nombre de un botón no se queda encima del panel o diálogo que abrió.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-96](decisiones.md#ad-96-un-solo-panel-lateral-para-elegir).

## HU-57: Una disposición que no salta ni se corta

Cubre: RNF-06.1. Revisión de disposición de toda la aplicación, aprobada por el usuario el 2026-12-22.

**Historia.** Como espectador, quiero que cada cosa esté siempre en su sitio y se lea entera, para moverme sin buscar.

**Criterios de aceptación.**

1. CA-57.1: La marca, la barra de navegación y el avatar están en la misma posición en todas las pantallas de un mismo modo.
2. CA-57.2: La ventana tiene un tamaño mínimo. A ese tamaño, en los dos modos, ningún control ni título queda cortado o fuera de alcance; en Buscar, los resultados pasan debajo del teclado si no caben al lado.
3. CA-57.3: Una ficha se abre arriba del todo, con la navegación a la vista, si «Reproducir» ya se ve sin desplazar.
4. CA-57.4: Películas, Series y Buscar reparten el ancho entre las columnas, sin una franja vacía a la derecha, y los pósteres se pierden en el borde inferior de la ventana.
5. CA-57.5: El reparto usa el ancho disponible: un personaje no se recorta si queda sitio a la derecha.
6. CA-57.6: Al desplazar Inicio o una ficha no se ve ninguna línea de la foto bajo el degradado.
7. CA-57.7: En Configuración, cada grupo de ajustes lleva su título y queda separado del siguiente. Las tarjetas de modo bajan de línea si no caben.
8. CA-57.8: Los elementos de una misma columna empiezan en el mismo borde: «Volver» y las pestañas de la ficha, el título de Configuración y los filtros de Buscar. Los títulos de pantalla miden lo mismo.
9. CA-57.9: Dentro de una colección, «Volver» y el nombre van a la izquierda y las acciones a la derecha, con «Eliminar» separado. Colecciones vacía dice qué hacer.
10. CA-57.10: En todos los diálogos centrados, los botones terminan en el borde derecho del contenido, con «Cancelar» antes de la acción; «Eliminar perfil» queda apartado de «Guardar» y «Cancelar».
11. CA-57.11: El selector de perfiles mide lo mismo al abrir la aplicación que al llegar desde Configuración.
12. CA-57.12: En los filtros de género, los de Buscar y las pestañas de Biblioteca, el elegido lleva el relleno marfil de la navegación, sin marca de verificación. Elegir otro no mueve los demás.
13. CA-57.13: En Escritorio, Buscar no muestra el teclado en pantalla y los resultados ocupan todo el ancho; aparece solo si se está usando un mando. En Televisión se ve siempre.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-97](decisiones.md#ad-97-posición-fija-de-la-navegación-y-tamaño-mínimo).

## HU-58: Ver primero las fuentes en mi idioma

Cubre: RF-04.2, RF-19.2. Petición del usuario del 2026-12-22. Amplía el orden de CA-17.10.

**Historia.** Como espectador, quiero que las fuentes en mi idioma salgan primero y poder filtrarlas, sin repetirlo en cada título.

**Criterios de aceptación.**

1. CA-58.1: La primera vez que entra cada perfil se le pregunta su idioma preferente, con «Sin preferencia» como opción. Al elegir no se le vuelve a preguntar; volver sin elegir regresa a los perfiles. Sustituido por CA-66.7 (2026-12-24).
2. CA-58.2: Configuración, General, permite cambiarlo. Sustituido por CA-66.7 (2026-12-24).
3. CA-58.3: En «Elegir fuente», las que declaran el idioma preferente van primero, aunque tengan menos semillas; detrás, las «multi audio», que no dicen si lo traen. Dentro de cada grupo se mantiene el orden de CA-17.10. El español latino y el de España son opciones distintas; la otra variante va detrás de la elegida y antes que los demás idiomas. Sustituido por CA-66.3 y CA-66.4 (2026-12-24).
4. CA-58.4: Un control cambia entre más y menos semillas primero. Otro abre un filtro donde se eligen uno o varios idiomas. Sustituido por CA-66.1 (2026-12-24).
5. CA-58.5: El idioma, el orden y el filtro son de cada perfil. Se conservan entre títulos y tras cerrar la aplicación, y se borran con el perfil. Sustituido por CA-66.6 (2026-12-24).
6. CA-58.6: La fila muestra los idiomas de audio que la fuente declara, y nada si no los declara.
7. CA-58.7: Si el filtro no deja ninguna fuente, se dice y se ofrece ver todos los idiomas. Sustituido por CA-66.4 (2026-12-24).
8. CA-58.8: Cambiar el orden o el filtro no quita el foco del control. Volver desde el filtro regresa a la lista sin cerrar el panel. Sustituido por CA-66.1 (2026-12-24).

**Estado.** implementada (2026-12-22); pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-99](decisiones.md#ad-99-idioma-preferente-y-filtro-de-las-fuentes) y [AD-101](decisiones.md#ad-101-las-preferencias-de-fuentes-son-de-cada-perfil).

## HU-59: Empezar en el doblaje de mi idioma

Cubre: RF-06, RF-19.2. Petición del usuario del 2026-12-22. Aprueba la parte de audio de HU-33.

**Historia.** Como espectador, quiero que el vídeo empiece en mi idioma si lo trae, sin buscar la pista.

**Criterios de aceptación.**

1. CA-59.1: Si el medio trae una pista en el idioma preferente, suena desde el principio, sin oírse antes otra y sin saltarse el comienzo.
2. CA-59.2: Entre varias en español se elige la variante preferida, después la que no dice variante y después la otra. Los comentarios y la audiodescripción no cuentan.
3. CA-59.3: Si no la trae, o con «Sin preferencia», suena la que marque el medio.
4. CA-59.4: La pista que se elige a mano durante la reproducción se respeta.

**Estado.** implementada (2026-12-22); pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-100](decisiones.md#ad-100-la-pista-de-audio-se-elige-antes-de-leer-el-medio).

## HU-63: Saber que el vídeo está llegando

Cubre: RNF-06.1. Pedida por el usuario el 2026-12-22 sobre una captura: 33 segundos en negro con «Buscando la fuente…». Eligió las ondas entre doce propuestas y pidió mejorar el texto.

**Historia.** Como espectador, quiero ver qué pasa mientras se abre un vídeo o al saltar, para no creer que la aplicación se ha colgado.

**Criterios de aceptación.**

1. CA-63.1: Al abrir una fuente se ve la foto del título a pantalla completa, oscurecida por igual, o el fondo neutro si no la hay. Encima, solo volver, las ondas, el título, la temporada y el episodio, y una línea de estado. No se ven los controles apagados. Al pasar desde el aviso del siguiente episodio, la foto es la de ese episodio (CA-80.5).
2. CA-63.2: La línea dice lo que pasa: «Conectando», «Descargando la película» o «Descargando el episodio» cuando llegan datos de un torrent, y «Empieza enseguida» cuando el reproductor ya lo prepara. Un enlace directo pasa de «Conectando» a «Empieza enseguida». A los 8 segundos de descarga se añade la velocidad. No hay contador, ni porcentaje, ni tiempo restante.
3. CA-63.3: Con datos, las ondas salen seguidas. Sin ellos, salen despacio.
4. CA-63.4: A los 20 segundos sin que llegue nada se dice «Está tardando más de lo normal» y aparece «Elegir otra fuente», alcanzable con ratón, teclado y mando. El intento sigue. Si llegan datos, el aviso se va.
5. CA-63.5: Con el primer fotograma, la pantalla de carga se funde con el vídeo sin retrasarlo. Un fallo también la quita y se muestra como hasta ahora.
6. CA-63.6: Al saltar o quedarse sin datos, el fotograma se queda y salen las ondas pequeñas en el centro, sin texto, solo si la espera pasa de 300 ms. Varios saltos seguidos son una sola espera, sin parpadeo.
7. CA-63.7: Un lector de pantalla recibe el estado sin la velocidad. La animación no pide fotogramas cuando no se ve.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-104](decisiones.md#ad-104-ondas-y-foto-del-título-mientras-carga-el-vídeo).

## HU-70: Que lo mismo se vea igual en todas las pantallas

Cubre: RNF-06.1. Revisión de la interfaz del 2026-12-22, con sus diez puntos aceptados por el usuario.

**Historia.** Como espectador, quiero que un color, una forma o una tarjeta signifiquen lo mismo en toda la aplicación, para no volver a aprenderla en cada pantalla.

**Criterios de aceptación.**

1. CA-70.1: Lo elegido se marca siempre con marfil: relleno en navegación, filtros y opciones cortas; texto y marca en las filas de una lista y en el menú de Configuración; borde en las tarjetas de modo. Ningún botón sin elegir lleva ese aspecto. El azul queda para el campo de texto activo, los enlaces y el avance del reproductor.
2. CA-70.2: La acción que confirma un formulario o un diálogo es marfil, salvo la que elimina, que es gris con el texto en rojo (AD-150); los demás botones, gris neutro. Botones y filtros tienen forma de píldora, y los filtros la misma separación en todas las pantallas.
3. CA-70.3: Las pistas de audio o subtítulos con el mismo texto se numeran.
4. CA-70.4: «Continuar viendo» usa la misma foto y el mismo ancho en Inicio y en Biblioteca, y su barra de avance se distingue sobre una foto clara.
5. CA-70.5: En «Elegir fuente», el nombre de la fuente va primero y destaca; sus datos y el addon van debajo. «No dicen su idioma» se lee como título de grupo. Sustituye el orden de líneas de CA-52.2 y conserva CA-52.3.
6. CA-70.6: En una película o un episodio a medias, si se sabe la duración, una barra de avance va pegada bajo el botón «Continuar», de su mismo ancho y sin texto. Lo que queda está en la línea de datos, «Quedan 1 h 5 min»; en una película, en lugar de su duración. La barra se distingue del fondo con 3:1.
7. CA-70.7: La fila de géneros termina difuminada, sin letras sueltas detrás de la flecha.
8. CA-70.8: Lo que se enciende o se apaga en Configuración es un interruptor, y se pulsa toda su fila. Cada sección lleva su nombre, sin la frase de CA-53.3.
9. CA-70.9: El Resumen de Biblioteca muestra, además de lo que está a medias, pendientes, favoritos y colecciones. Lo que está vacío no sale.
10. CA-70.10: Todo botón con texto da su nombre y su función a un lector de pantalla.

**Estado.** implementada (2026-12-22), sin revisión cruzada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-118](decisiones.md#ad-118-un-solo-lenguaje-para-lo-elegido-y-las-acciones).

## HU-71: Una identidad propia

Cubre: RNF-06.1. Aprobada por el usuario el 2026-12-22, también en lo que contradice decisiones anteriores.

**Historia.** Como espectador, quiero que la aplicación tenga un aspecto propio y sea igual en cualquier sistema.

**Criterios de aceptación.**

1. CA-71.1: Toda la interfaz usa Inter, incluida en la aplicación, sin depender de lo instalado.
2. CA-71.2: Los iconos son de un solo juego, con el trazo de 1,5 de AD-86.
3. CA-71.3: Cada perfil tiene un avatar tramado de dos tonos según su id. Sustituye la inicial de CA-23.7. Su nombre se lee al lado, en el aviso del avatar y con un lector de pantalla. Sustituido por CA-105.1 (2026-12-24).
4. CA-71.4: Fondos, bordes y textos son grises neutros, y conservan 4,5:1.
5. CA-71.5: La marca no aparece en la cabecera ni en el selector de perfiles. Está en Configuración, Acerca de, con el icono, el nombre y la versión.
6. CA-71.6: Pulsar ese icono, con ratón, teclado o mando, cambia su cara entre las cuatro de la serie mango. Es un guiño: no cambia el icono de la ventana ni se guarda.

**Estado.** implementada (2026-12-22), sin revisión cruzada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-114](decisiones.md#ad-114-tipografía-iconos-avatares-y-grises) y [AD-117](decisiones.md#ad-117-la-marca-solo-en-acerca-de).

## HU-69: Reconocer la aplicación por su icono

Como espectador quiero reconocer vttvBox entre las aplicaciones abiertas y en el explorador.

1. CA-69.1. El ejecutable de Windows incluye el icono mango redondeado como recurso 1.
2. CA-69.2. La ventana de Windows usa el mismo icono.
3. CA-69.3. En X11 la ventana muestra el mismo icono.

Decisión [AD-115](decisiones.md#ad-115-icono-de-la-aplicación).

## HU-72: Una sola barra de navegación

Cubre: RNF-06.1. Petición del usuario del 2026-12-22: no le gustaba la barra lateral y prefería la de Televisión, con el nombre solo en lo seleccionado. Sustituye a CA-09.1, CA-10.2, CA-10.4 y CA-57.1 en lo que se indica.

**Historia.** Como espectador, quiero la misma barra en los dos modos y siempre a mano, para saber dónde estoy y moverme sin volver arriba.

**Criterios de aceptación.**

1. CA-72.1: En Escritorio y en Televisión hay una barra arriba a la derecha con Inicio, Buscar, Películas, Series, Biblioteca y Configuración, y a su lado el avatar. No hay barra lateral.
2. CA-72.2: Todos los destinos llevan icono. Solo el actual muestra además su nombre, sobre marfil. Un lector de pantalla recibe el nombre de todos y cuál es el actual.
3. CA-72.3: El nombre de los demás sale debajo al apuntarlos o enfocarlos, sin mover la barra.
4. CA-72.4: El avatar cambia de perfil en los dos modos.
5. CA-72.5: La barra no se va al desplazar Inicio ni una ficha. Lo que pasa por debajo se oscurece, y lo que se enfoca con teclado o mando no queda tapado.
6. CA-72.6: Con las flechas, a la barra se llega subiendo desde el principio de la página; al final de una fila no se salta a ella.
7. CA-72.7: El avatar y el borde derecho de la barra están en el mismo sitio en todas las pantallas de un modo. El contenido empieza en el mismo margen en los dos.
8. CA-72.8: En Configuración, la vista previa de cada modo muestra la misma disposición a distinto tamaño.

**Estado.** implementada (2026-12-22), sin revisión cruzada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-116](decisiones.md#ad-116-una-sola-barra-de-navegación-para-los-dos-modos).

## HU-73: Barra de navegación a un lado

Cubre: RNF-06.1. Petición del usuario del 2026-12-22: poder poner la barra vertical, a la izquierda o a la derecha, y en ese caso solo con iconos, por espacio.

**Historia.** Como espectador, quiero elegir dónde va la barra de navegación, para aprovechar el alto de mi pantalla.

**Criterios de aceptación.**

1. CA-73.1: En Configuración → General se elige Arriba, Izquierda o Derecha. Cambia al momento, se recuerda al reabrir y vale para los dos modos. Sin elegir, va arriba.
2. CA-73.2: A un lado, la barra es vertical, centrada, con los seis destinos y el avatar debajo. Ninguno muestra su nombre; el actual va sobre marfil. Cabe entera en la ventana mínima en los dos modos.
3. CA-73.3: El nombre de cualquier destino sale hacia el contenido al enfocarlo, y junto al puntero al apuntarlo. Un lector de pantalla recibe los mismos nombres que con la barra arriba.
4. CA-73.4: Con las flechas se llega a la barra saliendo de la página por su lado, al destino actual. Arriba y abajo la recorren, y hacia el otro lado se vuelve al contenido.
5. CA-73.5: Ninguna pantalla deja su contenido debajo de la barra. La foto de Inicio y de las fichas sigue ocupando todo el ancho.

**Estado.** implementada (2026-12-22), pendiente de observar en la aplicación. Decisión [AD-119](decisiones.md#ad-119-la-barra-también-a-un-lado).

## HU-74: Pantalla completa en toda la aplicación

Cubre: RNF-06.1. Petición del usuario del 2026-12-23: entrar y salir de pantalla completa con F11.

**Historia.** Como espectador, quiero poner la aplicación a pantalla completa desde cualquier pantalla, no solo al reproducir.

**Criterios de aceptación.**

1. CA-74.1: F11 entra en pantalla completa y, al repetirlo, vuelve a la ventana. Funciona al elegir perfil, en el catálogo, con un diálogo abierto, al escribir en un campo y en el reproductor.
2. CA-74.2: Si se entró antes de reproducir, al salir del reproductor sigue a pantalla completa. Si se entró en el reproductor, con F o F11, al salir vuelve a la ventana.

**Estado.** verificada en Windows (2026-12-24).

## HU-75: Recordar la última fuente usada

Cubre: RF-17.1. Petición del usuario del 2026-12-23: que la aplicación recuerde qué fuente eligió, por si quiere retomar su serie o película.

**Historia.** Como espectador, quiero encontrar a la primera la fuente con la que estaba viendo algo, para retomarlo sin buscarla otra vez.

**Criterios de aceptación.**

1. CA-75.1: Al volver a abrir las fuentes de una película o un episodio, la última con la que se vio sale la primera, enfocada y con «La última que usaste», también en el nombre accesible. Con una pulsación se retoma.
2. CA-75.2: Si llega después que otras y la lista no se ha tocado, sube y toma el foco. Si ya se tocó, lo que se está mirando no se mueve.
3. CA-75.3: Solo cuenta una fuente que llegó a reproducirse. Al ver otra, la sustituye. Al volver del reproductor a la lista las filas no cambian de sitio.
4. CA-75.4: Si ya no se ofrece, la lista queda como siempre. Si es un torrent con 0 semillas, se marca sin subirla.
5. CA-75.5: Respeta los idiomas elegidos: sube aunque no diga el suyo, pero no sale si es de otro.
6. CA-75.6: Es de cada perfil, se conserva al reabrir y se borra con «Quitar» o con el perfil. No se guarda la dirección.
7. CA-75.7: Un episodio sin fuente propia sube, enfocado y con «Como el episodio anterior», otro archivo del mismo torrent con el que se vio el que va justo antes, aunque sea de otra temporada. Con las reglas de CA-75.2, CA-75.4 y CA-75.5.
8. CA-75.8: Si el paquete ofrece dos archivos distintos para el episodio, o falta el índice de alguno, no se propone ninguno. Con fuentes directas tampoco.

**Estado.** implementada (2026-12-23), revisada en lectura con otro modelo antes de CA-75.7; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-122](decisiones.md#ad-122-huella-de-la-última-fuente-usada).

## HU-76: Los addons y los torrents, juntos en Fuentes

Cubre: RF-03, RF-11, RF-12.1, RF-19.1. Petición del usuario del 2026-12-23: unir los dos ajustes, darles un diseño más agradable y no volver a enseñar el aviso a quien ya aceptó los riesgos.

**Historia.** Como espectador, quiero gestionar en un solo sitio de dónde sale lo que veo, sin formularios ni avisos que ya atendí.

**Criterios de aceptación.**

1. CA-76.1: Configuración → Fuentes tiene dos grupos, Addons y Torrents. El motor, el espacio y la comprobación del idioma son filas iguales, y el motor se enciende con un interruptor que abre su aviso (CA-07.1). Privacidad desaparece, y sus textos sobre subtítulos y fotos del reparto pasan a «Acerca de».
2. CA-76.2: Primero se ven los addons instalados. La dirección, el aviso e «Importar archivo» están en el panel «Agregar addon».
3. CA-76.3: Cada addon muestra lo que ofrece, su versión y su servidor, nunca su dirección entera, que puede llevar claves.
4. CA-76.4: Los riesgos se aceptan una vez por dispositivo. Después no salen ni el recuadro ni la casilla, solo el texto del aviso en pequeño. Quien ya tiene addons instalados cuenta como que aceptó.
5. CA-76.5: «Exportar» avisa antes de que el archivo puede llevar claves. Sin addons no se muestra.
6. CA-76.6: Todo se alcanza con teclado, ratón y mando. Al subir o bajar no se salta ninguna fila, y tras la casilla se llega a «Instalar».

**Estado.** implementada (2026-12-23), sin revisión cruzada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-123](decisiones.md#ad-123-addons-y-torrents-en-una-sola-sección).

## HU-77: Ver qué perfil está elegido

Cubre: RNF-06.1, RF-16. Petición del usuario del 2026-12-23, probando con un mando de PS4: no se veía el foco en el avatar de la barra ni en el selector de perfiles.

**Historia.** Como espectador, quiero ver desde el sofá qué perfil voy a elegir.

**Criterios de aceptación.**

1. CA-77.1: El avatar de la barra lleva el mismo anillo de foco que los demás destinos, con la barra arriba o a un lado, y la imagen no lo tapa.
2. CA-77.2: En «¿Quién está viendo?» el elegido lleva el anillo de foco, separado del círculo, y su nombre en negrita; los demás nombres se apagan. Vale también para «Agregar perfil».
3. CA-77.3: Al mover el foco o pasar el ratón nada cambia de sitio, salvo los iconos de un perfil al administrarlo (CA-104.4).

**Estado.** verificada en Windows (2026-12-24).

## HU-78: Pasar al episodio anterior o al siguiente

Cubre: RF-17.1. Petición del usuario del 2026-12-23: botones a los lados de los saltos de 10 segundos para cambiar de episodio, si el torrent o el servicio que se usa lo permite.

**Historia.** Como espectador de una serie, quiero pasar de episodio sin salir del reproductor ni volver a elegir la fuente.

**Criterios de aceptación.**

1. CA-78.1: Al ver un episodio hay un botón «Episodio anterior» antes de «Retroceder 10 s» y otro «Episodio siguiente» después de «Avanzar 10 s». En una película no salen. Sin episodio a ese lado, o si no se ha emitido, el botón está apagado.
2. CA-78.2: Se pasa de una temporada regular a la contigua. Los especiales no salen de su temporada.
3. CA-78.3: Al pulsarlo se guarda el avance y se ve enseguida la pantalla de apertura del otro episodio, sin pasar por «Elegir fuente». Con el aviso de HU-80 a la vista, antes crece su foto (CA-80.5). Se reproduce sola la que sigue a la que se veía: otro archivo del mismo torrent o la que el addon declara equivalente, con los mismos idiomas. Un torrent sin semillas no cuenta.
4. CA-78.4: Si no hay ninguna, o el paquete ofrece dos archivos distintos, se abre la lista y lo dice. Si la búsqueda pasa de 20 segundos, la pantalla de apertura ofrece «Elegir otra fuente».
5. CA-78.5: También con P y N, y con LB y RB (L1 y R1) en el mando.
6. CA-78.6: La pantalla completa se conserva al cambiar. Al salir, la ventana vuelve a como estaba antes del primer episodio.

**Estado.** implementada (2026-12-23), sin revisión cruzada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-128](decisiones.md#ad-128-seguir-con-la-misma-fuente-al-cambiar-de-episodio).

## HU-79: Retomar directamente desde «Continuar viendo»

Cubre: RF-17.1. Petición del usuario del 2026-12-23: que elegir algo en «Continuar viendo» lo reproduzca con la última fuente vista, sin volver a elegirla.

**Historia.** Como espectador, quiero seguir con lo que dejé a medias con una sola pulsación.

**Criterios de aceptación.**

1. CA-79.1: Elegir una tarjeta de «Continuar viendo», en Inicio o en Biblioteca, muestra la pantalla de apertura con su foto y retoma donde iba con la última fuente. Vale para películas y episodios.
2. CA-79.2: Si esa fuente ya no se ofrece, o es un torrent sin semillas, se abre la lista y lo dice. Si la búsqueda pasa de 20 segundos se puede abrir la lista, como en CA-78.4.
3. CA-79.3: Sin una fuente guardada se abre la ficha, como en CA-25.12.
4. CA-79.4: Volver, desde el reproductor o la lista, regresa a la tarjeta.
5. CA-79.5: Si es un torrent y el motor se está encendiendo, se espera. Si está apagado, se pide el permiso de siempre (CA-07.1) y al darlo se reproduce.

**Estado.** implementada (2026-12-23), sin revisión cruzada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-129](decisiones.md#ad-129-continuar-viendo-reproduce-la-última-fuente).

## HU-80: Pasar solo al siguiente episodio al terminar

Cubre: RF-17.1. Petición del usuario del 2026-12-23: que al terminar un episodio empiece el siguiente, como en otros servicios, sin que el aviso moleste durante el final. Diseño: prototipo.

**Historia.** Como espectador de una serie, quiero que el siguiente episodio empiece solo, y poder quedarme a ver los créditos.

**Criterios de aceptación.**

1. CA-80.1: En los últimos 15 segundos de un episodio que tiene siguiente ya emitido sale abajo a la derecha una píldora «Siguiente episodio» que se va llenando. En una película o en el último episodio no sale nada.
2. CA-80.2: Mientras se ven los controles, y en los últimos 5 segundos aunque no se vean, la píldora es una tarjeta con la foto, el número y el nombre del episodio, los segundos que faltan y «Ver créditos». Si se ocultan los controles antes de esos 5 segundos, vuelve a ser píldora. Sin controles está en la esquina, a 24 px de los bordes; con ellos sube a 24 px por encima de la banda. Durante los primeros 500 ms, un clic donde estaba la píldora cuenta como «Siguiente episodio», y ni la banda ni «Ver créditos» reciben clics.
3. CA-80.3: Al terminar el vídeo se pasa al siguiente con las reglas de CA-78.3 y CA-78.4. Nunca antes: no se corta el final. En pausa la cuenta se detiene, y si se retrocede por encima de los 15 segundos el aviso se va. Solo se pasa si ya se encontró con qué seguir (CA-81.1) y el aviso llegó a salir; si no, la píldora no se llena ni cuenta y al terminar se ve la pantalla de CA-80.6. Nadie que no lo pidió ve la lista de fuentes ni un permiso.
4. CA-80.4: Enter, el botón principal del mando o el aviso pasan ya. Espacio sigue pausando. Esc, «Atrás» del mando o «Ver créditos» quitan el aviso sin salir del reproductor, y ese episodio ya no salta solo. Con el panel de pistas abierto, las teclas son del panel.
5. CA-80.5: Al pasar, la foto crece desde el aviso hasta llenar la pantalla en 460 ms y se funde con el primer fotograma. Si aún no lo hay, queda como la pantalla de apertura (HU-63).
6. CA-80.6: Si se quitó el aviso, al terminar se ve la foto del siguiente a pantalla completa con su nombre, «Siguiente episodio» y «Ver de nuevo». Sin siguiente, todo queda como ahora.
7. CA-80.7: Si no se conoce la duración, o es menor de un minuto, no sale el aviso ni se pasa solo. Tampoco se pasa solo si el vídeo se corta cuando aún faltaban más de 3 segundos. Sin foto del episodio se usa la de la serie. Un lector de pantalla anuncia el aviso una vez, no cada segundo.

**Estado.** implementada (2026-12-24), revisión cruzada el 2026-12-24; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-130](decisiones.md#ad-130-el-siguiente-episodio-empieza-al-terminar-el-vídeo).

## HU-81: Preparar el siguiente episodio antes de que haga falta

Cubre: RF-17.1. Petición del usuario del 2026-12-23: que el siguiente episodio se cargue mientras termina el actual, para que el salto sea casi instantáneo.

**Historia.** Como espectador de una serie, quiero que el siguiente episodio empiece sin esperas.

**Criterios de aceptación.**

1. CA-81.1: Cuando faltan 3 minutos se busca en segundo plano la fuente con la que seguiría HU-78. Al pasar, solo o a mano, no se vuelve a preguntar a los addons. Una dirección directa encontrada hace más de 10 minutos no se usa: se busca otra vez, también durante una pausa en los últimos 3 minutos.
2. CA-81.2: Si sigue en el mismo torrent y el motor está encendido, se abre ese archivo y se descarga solo su principio. De otro torrent o de una fuente directa solo se prepara cuál es. Nunca enciende el motor ni pide permisos.
3. CA-81.3: El episodio que se ve va primero: la preparación no empieza, o espera, mientras el reproductor se queda sin datos.
4. CA-81.4: Si no hay fuente o algo falla no se avisa, y pasar de episodio funciona como en HU-78.
5. CA-81.5: Al salir, cambiar de fuente o ir a otro episodio se suelta lo preparado, y con ello los datos de ese torrent.

**Estado.** implementada (2026-12-23), revisión cruzada el 2026-12-24; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-130](decisiones.md#ad-130-el-siguiente-episodio-empieza-al-terminar-el-vídeo).

## HU-121: Manejar todo con el mando y ver qué está elegido

Cubre: RF-14.3, RNF-06.1. Petición del usuario del 2026-12-24, tras probar un DualShock 4.

**Historia.** Como espectador con mando, quiero cambiar de sección con un botón y ver siempre qué tengo elegido, también en el reproductor, sin que la ayuda estorbe.

**Criterios de aceptación.**

1. CA-121.1: Fuera del reproductor, R1 pasa a la siguiente sección de la barra y L1 a la anterior, en su orden: Inicio, Buscar, Películas, Series, Biblioteca y Configuración. Desde la última, R1 vuelve a la primera, y L1 al revés. Son LB y RB en Xbox, L y R en Nintendo y los botones 5 y 6 en un mando genérico. En la ficha de un título también cambian de sección.
2. CA-121.2: Con un diálogo o un panel abierto, L1 y R1 no cambian de sección. En el reproductor siguen siendo el episodio anterior y el siguiente.
3. CA-121.3: Mientras se usa el mando, a los lados de la barra de secciones se ven los nombres de esos dos botones, pequeños y en color secundario. Con el teclado no salen, y con el ratón se ocultan sin mover nada.
4. CA-121.4: En el reproductor, con el mando, abajo entra en la fila de botones por la pausa, izquierda y derecha la recorren, arriba vuelve a la línea de tiempo y el botón principal pulsa lo elegido. En la línea de tiempo, izquierda y derecha saltan 10 segundos y el botón principal pausa. Lo elegido manda sobre el aviso del siguiente episodio y sobre «Omitir intro», que el botón principal pulsa desde la línea de tiempo. La pantalla del final y la de fallo conservan sus propios botones.
5. CA-121.5: Con el mando, arriba y abajo solo cambian el volumen si está elegido el altavoz; izquierda y derecha salen de él. El teclado no cambia (CA-18.8).
6. CA-121.6: En el reproductor siempre se ve qué está elegido con el mando: el botón lleva un anillo y su nombre sale entre los dos tiempos, sin tapar nada; la línea de tiempo se engrosa y agranda su punto. Al usar el ratón o el teclado, o al ocultarse los controles, la elección se quita.
7. CA-121.7: Con el mando, el anillo de lo elegido es más grueso que con el teclado y lleva una línea oscura por dentro, para que se vea sobre carteles claros y botones marfil.
8. CA-121.8: Todo se ve entero a 960×600, en Escritorio y en Televisión, con la barra arriba y a un lado.

**Estado.** implementada (2026-12-24), sin revisión cruzada; pendiente de los criterios `blocked` de `docs/04-calidad.md`, que necesitan un mando físico. Decisión [AD-162](decisiones.md#ad-162-el-mando-elige-en-el-reproductor-y-cambia-de-sección).
