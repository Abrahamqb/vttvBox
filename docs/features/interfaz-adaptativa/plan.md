> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-feature

# Plan: interfaz adaptativa (HU-09 a HU-28)

Este plan ordena la implementación de las historias aprobables HU-09 a HU-28 de `historias.md` en entregas pequeñas. HU-29 a HU-34 son propuestas y no se planifican (ver el final). No hay código en este documento: es la secuencia, el reparto y las puertas. Los resultados de cada criterio nuevo están registrados como `blocked` en `docs/04-calidad.md` (sección "Interfaz adaptativa") y cambian solo por observación.

## Principios

- **Dos historias en curso como máximo.** Una historia está en curso desde su primera tarea hasta que sus criterios quedan registrados. Cada fase abre un par de historias y no empieza hasta cerrar el par anterior.
- **Validación separada de implementación.** Quien implementa no revisa ni observa. Cada entrega pasa por una revisión independiente de código (la otra herramienta) y por una observación hecha por quien no la implementó. El sonido, el mando físico y las decisiones son del usuario.
- **Probar pronto el mando y el vídeo a pantalla completa.** La fase 0 incluye una prueba exploratoria de HU-13 para el mando y una de HU-18 para el vídeo, antes de implementar sus vistas.
- **AD-38 prevalece.** Los fondos generales son sólidos y neutros. El cristal translúcido se limita a paneles flotantes y bandas de controles del reproductor. V2 mide la viabilidad y el coste del desenfoque local antes de decidir su uso.
- **Sin atajos de proceso.** Todo código tiene su historia. Toda dependencia nueva y toda decisión que alguien pueda querer revertir se registra en `decisiones.md` antes de mergear. Commits en `develop`, Conventional Commits, sin trailers ni coautores de IA (`AGENTS.md` prevalece sobre cualquier atribución automática).

## Roles y reparto

- **Orquestador (ventana principal):** planifica, delega, aprueba puertas y no escribe código. Claude trabaja con Sonnet por defecto; subir de modelo solo con una razón anotada en la entrega.
- **Implementador:** Claude o Codex según la tabla. Edita solo los archivos propios de su entrega.
- **Revisor independiente:** la otra herramienta. Recibe el diff, los criterios y este plan, no el razonamiento del implementador. Devuelve hallazgos clasificados (bloqueante, corregir, nota).
- **Observador:** el revisor o un tercero que no implementó la entrega. Registra en `docs/04-calidad.md` solo lo que observó.
- **Usuario:** confirma de oído el sonido, prueba con un mando físico, aprueba decisiones y cualquier cambio de alcance o criterio.

Tamaño por esfuerzo y coste de implementación: S = 1, M = 2, L = 3 puntos. La revisión cuesta la mitad de la implementación y la hace la otra herramienta, así que el reparto se compensa solo.

| Herramienta | Entregas que implementa | Puntos |
| --- | --- | --- |
| Claude | V2, HU-14, HU-23, HU-12, HU-27, HU-17, HU-19, HU-16, HU-20, HU-24, HU-26, Z | 24 |
| Codex | V1, HU-11, HU-13, HU-09, HU-18, HU-28, HU-10, HU-21, HU-15, HU-25, HU-22 | 24 |

Cada fase empareja una entrega de Claude con una de Codex, de modo que ambos avancen a la vez y cada uno revise lo del otro.

## Reglas de archivos compartidos

El árbol de trabajo es uno solo (`develop`, AD-13), así que dos entregas simultáneas nunca comparten archivos propios.

- Cada entrega lista sus archivos propios; los demás son de solo lectura para ella.
- Edición compartida permitida: una línea `mod` o `pub use` en un `lib.rs`, con commit inmediato y por ruta (`git add <ruta>`).
- `Cargo.toml` y `Cargo.lock` los toca solo la entrega que añade una dependencia, y esa dependencia ya tiene su decisión registrada.
- Migraciones de SQLite numeradas por dueño para evitar choques: HU-23 = 002 (la primera crea el mecanismo con `PRAGMA user_version`), HU-10 = 003, HU-24 = 004, HU-25 = 005, HU-26 = 006. La base con solo la tabla `addons` debe abrir sin pérdida.
- Estructura propuesta de `crates/ui-gpui/src/` (la ajusta quien implemente HU-14 y la deja documentada): `theme.rs`, `input/{actions,nav,gamepad}.rs`, `widgets/`, `shell/{sidebar,topbar}.rs`, `player/{view,controls,tracks}.rs`, `screens/{profiles,home,movie,series,catalog,search,library,sources}.rs`, `settings/{mod,general,addons,privacy}.rs`. `main.rs` queda como raíz de composición. Estado tras HU-14: `main.rs` (arranque), `compose.rs` (servicios), `screens/catalog.rs` (catálogo actual) y `theme.rs`; `addons_panel`, `movie_view`, `series_view` y `torrent_panel` siguen en la raíz hasta que su historia los mueva.

## Orden y dependencias

```
Fase 0  V1 mando (HU-13) ‖ V2 vídeo a pantalla completa (HU-18)
Fase A  HU-14 superficies ‖ HU-11 foco y teclado
Fase B  HU-23 perfiles ‖ HU-13 mando                     (hito M1: mando físico)
Fase C  HU-09 navegación lateral ‖ HU-12 ratón
Fase D  HU-18 reproductor ‖ HU-27 configuración          (hito M2: vídeo a pantalla completa)
Fase E  HU-17 elegir fuente ‖ HU-28 addons con aviso
Fase F  HU-19 audio y subtítulos ‖ HU-10 modo televisión
Fase G  HU-16 ficha de película ‖ HU-21 catálogo
Fase H  HU-15 Inicio ‖ HU-20 ficha de serie
Fase I  HU-24 favoritos ‖ HU-25 continuar viendo
Fase J  HU-26 colecciones ‖ HU-22 búsqueda
Fase Z  verificación transversal y cierre
```

| Historia | Depende de | Motivo |
| --- | --- | --- |
| HU-14 | V2 (solo para el cristal) | tokens y superficies; el desenfoque no entra sin V2 |
| HU-11 | HU-14 (módulos base) | acciones y foco sobre la estructura nueva |
| HU-23 | HU-11, HU-14 | selector con foco y borde sólido |
| HU-13 | V1, HU-11, decisión de dependencia | traduce el mando a las acciones de HU-11 |
| HU-09 | HU-23, HU-11, HU-14 | la barra exige perfil activo y foco |
| HU-12 | HU-11, HU-14 | convenciones de ratón y filas con botones |
| HU-18 | V2, HU-11, HU-14 | salto y volumen son operaciones nuevas del puerto del reproductor |
| HU-27 | HU-09, HU-11 | secciones dentro de la navegación; la ubicación del panel de torrents queda en C-3 |
| HU-17 | HU-18 | elegir una fuente inicia HU-18 |
| HU-28 | HU-27 | sección Addons y campo de texto reutilizable |
| HU-19 | HU-18 | panel sobre el reproductor |
| HU-10 | HU-09, HU-27, HU-11 | selector en General y barra superior |
| HU-16 | HU-17, HU-14 | amplía metadatos (fondo, géneros, duración, reparto) |
| HU-21 | HU-14, HU-11 | crea la tarjeta de póster con sinopsis al enfocar |
| HU-15 | HU-16, HU-17, HU-21 | reutiliza tarjeta, fondo y diálogo de fuentes |
| HU-20 | HU-16, HU-17 | amplía episodios con duración y miniatura |
| HU-24 | HU-23, HU-16 | el panel "+" vive en la ficha |
| HU-25 | HU-23, HU-18, HU-17 | guarda y reanuda posición con salto del puerto |
| HU-26 | HU-24 | reutiliza el panel "Agregar a" |
| HU-22 | HU-28, HU-13, HU-21 | campo de texto, teclado en pantalla con mando, resultados |

Criterios que dependen de historias posteriores no se omiten: quedan `blocked` y su entrega posterior los reobserva (CA-15.6 y CA-20.5 con HU-25, CA-16.6 con HU-24, CA-09.4 con HU-23, CA-10.3 con HU-22). Los criterios sobre "las 12 pantallas" (CA-11.3, CA-13.5, CA-12.x de listas, CA-14.2) se cierran en la fase Z.

## Fase 0: validación de HU-13 y HU-18

Cada prueba exploratoria deja su `README.md` con lo medido, las máquinas y el resultado `pass`, `fail` o `blocked`. La implementación de producción se realiza dentro de la misma historia, con sus pruebas y la decisión registrada.

### V1: mando en Windows dentro de GPUI (Codex, S; revisa Claude)

- Historia: HU-13.
- Archivos: `experiments/spikes/gamepad/**`.
- Tareas: (1) leer cruceta, stick, botón principal y secundario con una de las vías candidatas (XInput directo o un crate mantenido) en un hilo propio; (2) entregar los eventos a una ventana GPUI con `Window::dispatch_action` y mover el foco de una rejilla de prueba; (3) medir latencia, repetición al mantener, zona muerta del stick, conexión y desconexión en caliente.
- Salida: informe con la dependencia recomendada, su mantenimiento y su licencia (AD-35) para que se registre la decisión que HU-13 exige.
- Evidencia: registro de la ejecución con el mando del usuario. Sin mando físico, el spike queda `blocked` y solo valida la entrega de eventos simulados.

### V2: vídeo a pantalla completa con controles encima (Claude, M; revisa Codex)

- Historia: HU-18.
- Archivos: `experiments/spikes/fullscreen-video/**`.
- Tareas: (1) reproducir los medios de `experiments/test-addon/` (HLS, MKV y MP4) con `Window::toggle_fullscreen`; (2) presentar el búfer actual de 960 × 540 a 1080p y, si hay pantalla, 4K; (3) medir fotogramas por segundo, CPU y memoria con y sin controles; (4) dibujar una banda de cristal (`#111315` al 72 %) y un panel flotante sobre el vídeo y comprobar contraste, clic y foco con `deferred`; (5) probar si un desenfoque local es posible y su coste.
- Umbral propuesto [no aprobado]: 24 fotogramas por segundo sostenidos durante 60 s con controles visibles. Si no se alcanza, el informe identifica el cuello de botella y propone el ajuste que se pueda comprobar con los mismos medios y equipo.
- Salida: decisión sobre el desenfoque (viable, no viable, solo sólido) y sobre la resolución de presentación.

**Puerta de la fase 0:** ambos informes revisados por la otra herramienta y las decisiones propuestas en manos del usuario. Si V1 o V2 fallan, se vuelve a este plan antes de seguir.

**Fase 0 hecha (2026-12-20):** V1 y V2 hechas y puerta superada, con las decisiones AD-40, AD-41 y AD-42. La revisión de V2 la hizo Claude Sonnet (AD-40). La revisión cruzada de V1 está hecha (Claude Sonnet, aprobar con cambios, aplicados).

## Fase A

### HU-14: superficies sólidas y velo de legibilidad (Claude, M; revisa Codex)

- Archivos propios: `crates/ui-gpui/src/theme.rs`, `crates/ui-gpui/src/main.rs` y las vistas actuales solo para sustituir colores. Excepción: puede extraerse `main.rs` en módulos sin cambiar comportamiento como primera tarea, y se commitea antes de que HU-11 toque la raíz.
- Tareas: (1) partir `main.rs` en módulos (mecánico); (2) `theme.rs` con los tokens de `diseno.md`: fondo, superficies, texto, acento, error, selección con relleno sólido y borde, radios, escala de 4 px; (3) constructores `surface()`, `veil()` y `glass()`, este último de uso restringido a paneles flotantes y controles sobre vídeo, sin desenfoque; (4) sustituir los colores sueltos de las vistas actuales; (5) comprobación automática `rg -n -i "gradient" crates/ui-gpui` sin resultados.
- Evidencia: salida de la búsqueda y captura de selección con borde sólido (CA-14.4). Para CA-14.3, medir el contraste en Inicio y en las fichas de película y serie cuando estén disponibles, con velo local uniforme solo donde haga falta.

### HU-11: foco y navegación con teclado (Codex, M; revisa Claude)

- Archivos propios: `crates/ui-gpui/src/input/{mod,actions,nav}.rs` y los puntos de enganche en la raíz tras la primera tarea de HU-14.
- Tareas: (1) acciones comunes `Activate`, `Back`, `Move(dir)` y su mapa de teclas; (2) navegación espacial pura sobre una rejilla de rectángulos, con pruebas unitarias y de propiedades (conserva columna, no salta al inicio en el borde); (3) foco inicial por pantalla, foco contenido en diálogos y regreso al origen al cerrar; (4) desplazamiento hasta el elemento enfocado con `scroll_to_item`; (5) indicador de foco de contraste mínimo 3:1.
- Evidencia: pruebas del módulo `nav` y observación en las pantallas existentes (catálogo y serie).
- Regla para todas las entregas siguientes: cada pantalla nueva usa estas acciones y observa sus propios criterios de teclado.

**Puerta de la fase A:** CI local verde, revisión cruzada cerrada, CA-11.1, CA-11.2, CA-11.4, CA-11.5, CA-14.1, CA-14.2 y CA-14.4 observados en las vistas disponibles. CA-14.3 queda `blocked` hasta que estén disponibles las tres pantallas que pide el criterio.

## Fase B

### HU-23: selector y gestión de perfiles (Claude, L; revisa Codex)

- Archivos propios: `crates/domain/src/` (entidad `Profile`), `crates/application/src/profiles.rs`, `crates/infra-store/src/{profiles,migrations}.rs`, `crates/ui-gpui/src/screens/profiles.rs`.
- Tareas: (1) entidad, puerto y casos de uso (crear, renombrar, eliminar con borrado en cascada, elegir) con dobles; (2) migración 002 y tabla de perfiles sin autenticación; (3) pantalla de primer perfil, "¿Quién está viendo?" y "Editar perfiles"; (4) aislamiento: toda consulta de datos del perfil recibe su id.
- Evidencia: pruebas de aislamiento y borrado, apertura de una base antigua con solo `addons`, capturas de CA-23.1 a CA-23.9 en una instalación limpia.

### HU-13: mando (Codex, M; revisa Claude)

- Requiere la decisión de dependencia registrada a partir de V1.
- Archivos propios: `crates/ui-gpui/src/input/gamepad.rs` y las dependencias en `Cargo.toml`.
- Tareas: (1) hilo de lectura del mando y traducción a las acciones de HU-11; (2) cruceta y stick con zona muerta y repetición; (3) conexión y desconexión en caliente sin cerrar la aplicación; (4) cuando exista el reproductor, botón principal para pausar y laterales para saltar (CA-13.2 se cierra en HU-18).
- Evidencia: observación con el mando del usuario sobre el selector de perfiles. Sin mando físico los CA-13.x quedan `blocked`.

**Puerta de la fase B, hito M1:** el usuario elige perfil y recorre pantallas solo con el mando. Si falla, no se sigue con pantallas nuevas hasta resolverlo.

## Fase C

### HU-09: navegación lateral (Codex, M; revisa Claude)

- Archivos propios: `crates/ui-gpui/src/shell/{mod,sidebar}.rs` y el cableado de rutas en `main.rs`.
- Tareas: (1) barra con los seis destinos, icono y nombre accesible; (2) destino activo con relleno sólido; (3) avatar arriba a la derecha que abre el cambio de perfil; (4) ocultar la barra en perfiles y reproducción; (5) pila de navegación que restaura el foco al volver (CA-09.6).
- Evidencia: capturas de cada destino y de Volver con el mismo foco.

### HU-12: ratón (Claude, S; revisa Codex)

- Archivos propios: `crates/ui-gpui/src/widgets/{hover,row}.rs`.
- Tareas: (1) estilo de resaltado al pasar el ratón; (2) fila desplazable con rueda y botones de avanzar y retroceder; (3) foco de teclado en el elemento clicado; (4) botón de cierre y Volver como piezas reutilizables.
- Los controles del reproductor (CA-12.4) se observan en HU-18.

**Puerta de la fase C:** CA-09.1 a CA-09.6 y CA-12.1 a CA-12.3 y CA-12.5 observados con teclado, ratón y, si hay mando, mando.

## Fase D

### HU-18: controles del reproductor (Codex, L; revisa Claude)

- Archivos propios: `crates/application/src/player.rs`, `crates/infra-player/src/{lib,api}.rs`, `crates/ui-gpui/src/player/{view,controls}.rs`; extrae el reproductor de `movie_view.rs`.
- Tareas: (1) operaciones nuevas del puerto: salto a una posición y volumen y silencio, con pruebas con doble y con libmpv real; (2) vista de reproducción a pantalla completa con título y Volver; (3) banda de controles de cristal localizada sobre el vídeo; (4) barra de progreso con clic, flechas y arrastre; (5) atajos de teclado, ocultar tras 4 s y reaparecer con entrada; (6) botón de pantalla completa; (7) sin engranaje.
- Evidencia: HLS, MKV y MP4 a pantalla completa con controles, fotogramas por segundo y CPU registrados con el equipo y el medio; salto de 10 s medido con tolerancia de 1 s.

### HU-27: configuración por secciones (Claude, S; revisa Codex)

- Archivos propios: `crates/ui-gpui/src/settings/mod.rs`.
- Tareas: menú de secciones General, Perfiles y Addons, que muestra cada sección cuando tiene un control disponible, y conserva la sección elegida durante la sesión. General y Addons se rellenan en HU-10 y HU-28. La ubicación del control del motor de torrents en Privacidad (C-3) y la sección Acerca de (C-2) esperan aprobación.
- Evidencia: capturas del menú y confirmación de que el control y el aviso de torrents mantienen CA-07.1 a CA-07.5.

**Puerta de la fase D, hito M2:** el usuario oye el audio a pantalla completa con controles (CA-18.2, CA-18.5), y los criterios CA-12.4 y CA-13.2 se observan aquí.

## Fase E

### HU-17: elegir fuente (Claude, M; revisa Codex)

- Archivos propios: `crates/ui-gpui/src/screens/sources.rs` y la zona de fuentes de `movie_view.rs` que se retira.
- Tareas: (1) diálogo "Elegir fuente" con filas por addon y stream; (2) etiquetas solo si el addon las declara; (3) estados de carga, vacío, error y espera; (4) marca y activación del motor de torrents con el aviso existente; (5) foco dentro del diálogo y regreso a Reproducir; (6) pie con atajos.
- Evidencia: con el addon de prueba, el addon vacío, el lento y con el motor apagado (CA-17.4 a CA-17.6).

### HU-28: addons con aviso previo (Codex, M; revisa Claude)

- Archivos propios: `crates/ui-gpui/src/settings/addons.rs`, `crates/ui-gpui/src/widgets/text_field.rs`; retira `addons_panel.rs`.
- Tareas: (1) campo de texto reutilizable con cursor, selección y pegado, y composición IME donde GPUI lo permita; (2) aviso, casilla "Entiendo los riesgos" y botones; (3) error de instalación que conserva la dirección (corrige la observación abierta de HU-02); (4) lista y quitar con el caso de uso existente; (5) ejemplo `.invalid` y ninguna dirección real.
- Evidencia: repetir CA-02.1 a CA-02.8 en la nueva sección, incluido el rechazo sin cambios, y una búsqueda de direcciones de addons en código y configuración.

**Puerta de la fase E:** neutralidad comprobada (`git grep` de direcciones y nombres de proveedores) y CA-17.x, CA-28.x observados.

## Fase F

### HU-19: audio y subtítulos (Claude, M; revisa Codex)

- Archivos propios: `crates/ui-gpui/src/player/tracks.rs`.
- Tareas: (1) panel con listas separadas, activa marcada y "Desactivados"; (2) "Pista N" cuando no hay idioma o título; (3) foco dentro y regreso al botón; (4) sin "Ajustar subtítulos" (HU-32 no aprobada).
- Evidencia: stream multipista del addon de prueba; el cambio audible lo confirma el usuario (CA-19.4).

### HU-10: navegación superior en televisión y selector de modo (Codex, M; revisa Claude)

- Archivos propios: `crates/ui-gpui/src/shell/topbar.rs`, `crates/ui-gpui/src/settings/general.rs`, `crates/application/src/settings.rs`, `crates/infra-store/src/settings.rs` (migración 003).
- Tareas: (1) preferencia de modo persistida; (2) selector con vista previa; (3) barra superior con cinco destinos y el avatar, sin reiniciar; (4) mismas pantallas y datos en ambos modos, con densidad y objetivos de foco propios. La ruta de Configuración desde el avatar espera aprobación (C-4).
- Evidencia: capturas en ambos modos, cambio sin reinicio, modo conservado al reabrir y recorrido con mando en televisión.

**Puerta de la fase F:** CA-10.x y CA-19.x observados; CA-10.3 queda `blocked` hasta HU-22.

## Fase G

### HU-21: catálogo (Codex, M; revisa Claude)

- Archivos propios: `crates/ui-gpui/src/screens/catalog.rs`, `crates/ui-gpui/src/widgets/poster_card.rs`, `crates/application/src/browse.rs`, `crates/infra-meta/src/browse.rs`.
- Tareas: (1) tarjeta de póster con sinopsis al enfocar o pasar el ratón (C-1) como primera tarea, porque la reutilizan HU-16 y HU-15; (2) rejilla virtualizada por filas con carga incremental sin bloquear la interfaz; (3) géneros de TMDB como chips y orden por popularidad; (4) conservar género y posición al volver.
- Evidencia: medición de memoria y conexiones al recorrer una lista extensa (hoy hay 28 conexiones TLS de imágenes), y captura de sinopsis al enfocar.

### HU-16: ficha de película (Claude, L; revisa Codex)

- Archivos propios: `crates/domain/src/` (campos de fondo, géneros, duración, reparto), `crates/application/src/details.rs`, `crates/infra-meta/src/details.rs`, `crates/ui-gpui/src/screens/movie.rs`.
- Tareas: (1) partir `infra-meta/src/lib.rs` en módulos (mecánico, commit primero para no chocar con HU-21); (2) detalles de TMDB validados con `serde` tipado; (3) ficha con secciones opcionales que no dejan títulos vacíos; (4) velo local uniforme cuando lo requiera el contraste (CA-14.3); (5) "Más como esta" cuando exista la tarjeta de HU-21; (6) botón "+" sin panel hasta HU-24.
- Evidencia: tres películas contra TMDB y contraste del texto sobre la imagen. La ubicación de las etiquetas de fuente queda en C-5.

**Puerta de la fase G:** CA-16.x y CA-21.x observados; CA-16.6 queda `blocked` hasta HU-24.

## Fase H

### HU-15: Inicio (Codex, M; revisa Claude)

- Archivos propios: `crates/ui-gpui/src/screens/home.rs`.
- Tareas: (1) destacado con botón Reproducir hacia HU-17 y velo local uniforme si hace falta contraste; (2) indicadores sin rotación automática; (3) filas de populares con la tarjeta de HU-21; (4) crédito discreto de TMDB en el pie, ya aprobado por el usuario; (5) estado sin conexión que no cierra la aplicación; (6) la fila "Continuar viendo" no se dibuja hasta HU-25.
- Evidencia: capturas con y sin conexión y medida de contraste del texto sobre la foto.

### HU-20: ficha de serie y episodios (Claude, M; revisa Codex)

- Archivos propios: `crates/ui-gpui/src/screens/series.rs` (reemplaza `series_view.rs`), ampliación de `details.rs` para episodios.
- Tareas: (1) selector de temporada y lista con número y nombre, y duración y miniatura solo si TMDB las entrega; (2) pestañas de reparto y "Más como esta" opcionales; (3) botón Reproducir o Continuar; (4) volver a la misma temporada.
- Evidencia: tres episodios al azar contra TMDB y repetición de CA-06.1 a CA-06.6 en la nueva ficha.

**Puerta de la fase H:** CA-15.x y CA-20.x observados; CA-15.6 y CA-20.5 `blocked` hasta HU-25.

## Fase I

### HU-24: favoritos y pendientes (Claude, M; revisa Codex)

- Archivos propios: `crates/application/src/library.rs`, `crates/infra-store/src/library.rs` (migración 004), `crates/ui-gpui/src/screens/library.rs`, `crates/ui-gpui/src/widgets/add_to_panel.rs`.
- Tareas: (1) listas por perfil con casos de uso y dobles; (2) panel "Agregar a" desde las fichas; (3) pestañas Favoritos y Pendientes con estados vacíos; (4) persistencia tras reinicio.
- Evidencia: dos perfiles sin mezcla de datos y reinicio.

### HU-25: continuar viendo e historial (Codex, L; revisa Claude)

- Archivos propios: `crates/application/src/progress.rs`, `crates/infra-store/src/progress.rs` (migración 005), `crates/ui-gpui/src/widgets/continue_row.rs`, `crates/ui-gpui/src/screens/library_history.rs`.
- Tareas: (1) guardar título, temporada, episodio, posición y fecha sin dirección del stream ni credenciales; (2) reanudar con el salto de HU-18 sobre una fuente elegida de nuevo; (3) marcar como visto al 90 %; (4) fila "Continuar viendo" en Inicio y pestaña Historial; (5) quitar elementos; (6) reobservar CA-15.6 y CA-20.5.
- Evidencia: reproducción de 5 minutos con posición guardada a 10 s o menos de la real, y revisión del almacén sin URL.

**Puerta de la fase I:** CA-24.x y CA-25.x observados y CA-16.6, CA-15.6, CA-20.5 reobservados.

## Fase J

### HU-26: colecciones (Claude, M; revisa Codex)

- Archivos propios: `crates/application/src/collections.rs`, `crates/infra-store/src/collections.rs` (migración 006), pestaña de colecciones en `screens/library.rs`.
- Tareas: (1) crear, renombrar, eliminar con confirmación sin tocar Favoritos ni Pendientes; (2) integración en "Agregar a"; (3) portada con una sola imagen y velo local únicamente si el texto requiere más contraste (CA-26.6).
- Evidencia: reinicio y aislamiento por perfil.

### HU-22: búsqueda (Codex, L; revisa Claude)

- Archivos propios: `crates/application/src/search.rs`, `crates/infra-meta/src/search.rs`, `crates/ui-gpui/src/screens/search.rs`, `crates/ui-gpui/src/widgets/osk.rs`.
- Tareas: (1) operación de búsqueda en TMDB con descarte de respuestas desfasadas, sin enviar el nombre del perfil; (2) campo de HU-28 enfocado al abrir; (3) teclado en pantalla con A a Z, Ñ, "123", Espacio y Borrar operable con ratón, flechas y mando; (4) chips Todo, Películas y Series (sin Personas); (5) estados vacío, error y sin conexión; (6) conservar texto y resultados al volver; (7) cerrar CA-10.3.
- Evidencia: consulta con acentos y pegado, escritura rápida, y búsqueda completa con mando.

**Puerta de la fase J:** CA-22.x y CA-26.x observados.

## Fase Z: verificación transversal (Claude, M; revisa Codex)

- Archivos propios: `docs/04-calidad.md` (solo las filas de HU-09 a HU-28), `docs/features/interfaz-adaptativa/evidencia/`.
- Tareas: (1) recorrer las 12 pantallas con teclado, ratón y mando en ambos modos (CA-11.3, CA-13.4, CA-13.5, CA-10.6); (2) repetir la búsqueda sin degradados y el contraste en las capturas de las pantallas con foto (CA-14.x); (3) tamaños de ventana pequeños y escalas de Windows; (4) cobertura de `domain` y `application` a 80 % con `cargo llvm-cov`; (5) cerrar el estado de cada historia en `historias.md`.
- Quien implementó una pantalla no observa esa pantalla.

## Puertas por entrega

1. **Entrada.** La historia está aprobada; la decisión que necesita está registrada (dependencia de mando, desenfoque, nuevas dependencias); los archivos propios no están en uso; hay una fase abierta con menos de dos historias.
2. **Salida del implementador.** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` en verde; pruebas nuevas para la lógica con ramas (navegación, estados, casos de uso); sin `unwrap`, `expect` ni `panic!` fuera de pruebas; `cargo deny check advisories bans sources` y `cargo audit` si cambió una dependencia; búsqueda sin degradados en `crates/ui-gpui` sin resultados; sin URLs de stream ni datos personales en `tracing`.
3. **Revisión independiente.** La otra herramienta revisa el diff contra los criterios, AD-38 y la arquitectura hexagonal (la UI solo habla con `application`). Los hallazgos bloqueantes se corrigen con una prueba de regresión antes de seguir.
4. **Observación.** Compilación limpia en `develop`, `LOCALAPPDATA` temporal, addon de `experiments/test-addon/`, libmpv por `VTTVBOX_LIBMPV`. Capturas en `docs/features/interfaz-adaptativa/evidencia/` con nombre `huNN-NN-descripcion.png`. El observador registra en `docs/04-calidad.md` revisión, binario, equipo y qué observó; lo que no vio queda `blocked`.
5. **Cierre.** Estado de la historia actualizado en `historias.md`, entrega marcada en este plan y siguiente par abierto solo entonces.

Sonido, mando físico y ajuste de las decisiones los confirma el usuario; hasta entonces esos criterios se quedan `blocked`, nunca `pass`.

## Riesgos

- **Mando sin soporte en GPUI.** Mitigado por V1 y por el hito M1. Sin mando físico, todo CA-13.x queda `blocked`.
- **Rendimiento a pantalla completa.** El render de libmpv es por software a 960 × 540. V2 y el hito M2 lo miden antes de invertir en el resto del reproductor.
- **Desenfoque y contraste del cristal.** V2 comprueba la viabilidad y el coste del desenfoque local. Si el tratamiento no cumple el contraste o perjudica la reproducción, se incrementa la opacidad o se usa una superficie sólida (AD-38).
- **Conflictos en el árbol único.** Se limitan con archivos propios por entrega, commits por ruta y la numeración de migraciones.
- **Metadatos de TMDB.** HU-16, HU-20 y HU-21 amplían el mismo adaptador; se separa en módulos desde HU-16.
- **Memoria e imágenes.** Rejillas largas multiplican la decodificación; HU-21 mide antes de seguir.

## Preguntas que no bloquean

AD-39 registra las propuestas pendientes. Acerca de con un crédito adicional a TMDB (C-2), el control de torrents en Privacidad (C-3), Configuración desde el avatar en TV (C-4), la ubicación de las etiquetas de fuente (C-5) y el cambio automático de modo (C-6) quedan pendientes de aprobación.

## Fuera del plan: HU-29 a HU-34

Son propuestas sin criterios aprobados y no tienen entregas: cambio automático de modo (HU-29), tráiler (HU-30), búsquedas recientes y personas (HU-31), ajuste de subtítulos (HU-32), preferencias de reproducción (HU-33) y reducir movimiento (HU-34). Las entregas de este plan no muestran ningún control suyo (CA-19.8, CA-21.3, CA-22.4, CA-27.2). Si el usuario aprueba alguna, se añade una entrega nueva a una fase con hueco y este plan se revisa.

## Defectos pendientes (2026-12-21)

D-01 (lista de streams que abre con el desplazamiento de la ficha anterior, HU-17) y D-02 (foco en "Activar" del motor de torrents mientras se piden streams, HU-11) están en `historias.md`. Se corrigen con una prueba de regresión cada uno; no forman una fase nueva.
