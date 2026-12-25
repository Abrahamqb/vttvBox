> Estado: aprobado; B1 a B11 cerradas; HU-09 a HU-28 implementadas (cerradas salvo HU-15, HU-16, HU-20 y HU-22, pendientes de revisión)
> Última actualización: 2026-12-21
> Modo: new-feature

# Plan: interfaz adaptativa (HU-09 a HU-28)

Este plan ordena la implementación de las historias aprobables HU-09 a HU-28 de `historias.md` en entregas pequeñas. HU-29 a HU-34 están aprobadas y sin planificar (ver el final). No hay código en este documento: es la secuencia, el reparto y las puertas. Los resultados de cada criterio nuevo están registrados como `blocked` en `docs/04-calidad.md` (sección "Interfaz adaptativa") y cambian solo por observación.

## Principios

- **Dos pistas en paralelo, una entrega por pista (AD-47).** Backend (`domain`, `application`, `infra-*`) y frontend (`ui-gpui`) avanzan a la vez, con como máximo una entrega en curso en cada una. Una pantalla solo empieza cuando su backend está cerrado (pruebas en verde y revisión cruzada), para que llegue completa y no cruda. Una entrega está en curso desde su primera tarea hasta que sus criterios quedan registrados.
- **Validación separada de implementación.** Quien implementa no revisa ni observa. Cada entrega pasa por una revisión independiente de código (la otra herramienta); la observación en pantalla es una por fase y la hace quien no implementó. El sonido, el mando físico y las decisiones son del usuario.
- **Probar pronto el mando y el vídeo a pantalla completa.** La fase 0 incluye una prueba exploratoria de HU-13 para el mando y una de HU-18 para el vídeo, antes de implementar sus vistas.
- **AD-38 prevalece.** Los fondos generales son sólidos y neutros. El cristal translúcido se limita a paneles flotantes y bandas de controles del reproductor. V2 mide la viabilidad y el coste del desenfoque local antes de decidir su uso.
- **Sin atajos de proceso.** Todo código tiene su historia. Toda dependencia nueva y toda decisión que alguien pueda querer revertir se registra en `decisiones.md` antes de mergear. Commits en `develop`, Conventional Commits, sin trailers ni coautores de IA (`AGENTS.md` prevalece sobre cualquier atribución automática).

## Roles y reparto

- **Orquestador (ventana principal):** planifica, delega, aprueba puertas y no escribe código. Claude trabaja con Sonnet por defecto; subir de modelo solo con una razón anotada en la entrega. El modelo se elige por la complejidad real de la tarea: Opus vale para revisiones o depuración difíciles. Lo que se evita es el desperdicio: observaciones largas paso a paso en pantalla, rondas repetidas e informes largos.
- **Implementador:** Claude o Codex según la tabla. Edita solo los archivos propios de su entrega.
- **Revisor independiente:** la otra herramienta. Recibe el diff, los criterios y este plan, no el razonamiento del implementador. Devuelve hallazgos clasificados (bloqueante, corregir, nota).
- **Observador:** un agente o el usuario, que no implementó la fase observada. Registra en `docs/04-calidad.md` solo lo que observó.
- **Usuario:** confirma de oído el sonido, prueba con un mando físico, aprueba decisiones y cualquier cambio de alcance o criterio.

Tamaño por esfuerzo y coste de implementación: S = 1, M = 2, L = 3 puntos. La revisión cuesta la mitad y la hace la otra herramienta. Por defecto Codex implementa la pista de backend (B1 a B10, 20 puntos) y Claude la de frontend (pantallas y fase Z, 33 puntos aproximados); cada uno revisa la pista del otro. Si una herramienta no está disponible, se registra el desvío como en AD-40.

## Reglas de archivos compartidos

El árbol de trabajo es uno solo (`develop`, AD-13), así que dos entregas simultáneas nunca comparten archivos propios.

- Cada entrega lista sus archivos propios; los demás son de solo lectura para ella.
- Edición compartida permitida: una línea `mod` o `pub use` en un `lib.rs`, con commit inmediato y por ruta (`git add <ruta>`).
- `Cargo.toml` y `Cargo.lock` los toca solo la entrega que añade una dependencia, y esa dependencia ya tiene su decisión registrada.
- Migraciones de SQLite numeradas por dueño para evitar choques: HU-23 = 002 (la primera crea el mecanismo con `PRAGMA user_version`), HU-10 = 003, HU-24 = 004, HU-25 = 005, HU-26 = 006. La base con solo la tabla `addons` debe abrir sin pérdida.
- Estructura propuesta de `crates/ui-gpui/src/` (la ajusta quien implemente HU-14 y la deja documentada): `theme.rs`, `input/{actions,nav,gamepad}.rs`, `widgets/`, `shell/{sidebar,topbar}.rs`, `player/{view,controls,tracks}.rs`, `screens/{profiles,home,movie,series,catalog,search,library,sources}.rs`, `settings/{mod,general,addons,privacy}.rs`. `main.rs` queda como raíz de composición. Estado tras HU-14: `main.rs` (arranque), `compose.rs` (servicios), `screens/catalog.rs` (catálogo actual) y `theme.rs`; `addons_panel`, `movie_view`, `series_view` y `torrent_panel` siguen en la raíz hasta que su historia los mueva.

## Orden y dependencias

```
Hecho   Fase 0 (V1, V2) y fase A (HU-14, HU-11)
Backend B1 perfiles > B2 mando > B3 reproductor > B4 modo > B5 catálogo > B6 detalles > B7 favoritos > B8 progreso > B9 colecciones > B10 búsqueda
Frontend HU-12 > HU-23 > HU-13 (M1) > HU-09 > HU-27 > HU-28 > HU-18 (M2) > HU-17 > HU-19 > HU-10
         > HU-21 > HU-16 > HU-15 > HU-20 > HU-24 > HU-25 > HU-26 > HU-22 > Z
```

Cada pantalla espera al cierre de su backend (tablas siguientes). Mientras el backend de la siguiente pantalla no está cerrado, el frontend toma una historia sin backend (HU-12, HU-27, HU-28) o espera.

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

Criterios que dependen de historias posteriores no se omiten: quedan `blocked` y su entrega posterior los reobserva (CA-15.6 y CA-20.5 con HU-25, CA-16.6 con HU-24, CA-09.4 con HU-23, CA-10.3 con HU-22). Los criterios sobre "las 12 pantallas" (CA-11.3, CA-13.5, los de listas de HU-12, CA-14.2) se cierran en la fase Z.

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

### Entrega de HU-14: superficies sólidas y velo de legibilidad (Claude, M; revisa Codex)

- Archivos propios: `crates/ui-gpui/src/theme.rs`, `crates/ui-gpui/src/main.rs` y las vistas actuales solo para sustituir colores. Excepción: puede extraerse `main.rs` en módulos sin cambiar comportamiento como primera tarea, y se commitea antes de que HU-11 toque la raíz.
- Tareas: (1) partir `main.rs` en módulos (mecánico); (2) `theme.rs` con los tokens de `diseno.md`: fondo, superficies, texto, acento, error, selección con relleno sólido y borde, radios, escala de 4 px; (3) constructores `surface()`, `veil()` y `glass()`, este último de uso restringido a paneles flotantes y controles sobre vídeo, sin desenfoque; (4) sustituir los colores sueltos de las vistas actuales; (5) revisar en pantalla que no haya degradados decorativos (AD-38, corregida el 2026-12-21).
- Evidencia: salida de la búsqueda y captura de selección con borde sólido (CA-14.4). Para CA-14.3, medir el contraste en Inicio y en las fichas de película y serie cuando estén disponibles, con velo local uniforme solo donde haga falta.

### Entrega de HU-11: foco y navegación con teclado (Codex, M; revisa Claude)

- Archivos propios: `crates/ui-gpui/src/input/{mod,actions,nav}.rs` y los puntos de enganche en la raíz tras la primera tarea de HU-14.
- Tareas: (1) acciones comunes `Activate`, `Back`, `Move(dir)` y su mapa de teclas; (2) navegación espacial pura sobre una rejilla de rectángulos, con pruebas unitarias y de propiedades (conserva columna, no salta al inicio en el borde); (3) foco inicial por pantalla, foco contenido en diálogos y regreso al origen al cerrar; (4) desplazamiento hasta el elemento enfocado con `scroll_to_item`; (5) indicador de foco de contraste mínimo 3:1.
- Evidencia: pruebas del módulo `nav` y observación en las pantallas existentes (catálogo y serie).
- Regla para todas las entregas siguientes: cada pantalla nueva usa estas acciones y observa sus propios criterios de teclado.

**Puerta de la fase A:** CI local verde, revisión cruzada cerrada, CA-11.1, CA-11.2, CA-11.4, CA-11.5, CA-14.1, CA-14.2 y CA-14.4 observados en las vistas disponibles. CA-14.3 queda `blocked` hasta que estén disponibles las tres pantallas que pide el criterio.

## Pista de backend (entregas B1 a B11)

Cada entrega cierra la parte de `domain`, `application` e `infra-*` que sus pantallas necesitan, con pruebas con dobles y de contrato (`wiremock`, `proptest` en parsers), antes de que la pantalla empiece. Una entrega de backend está cerrada cuando sus pruebas están en verde, `cargo clippy` y `cargo deny`/`cargo audit` (si cambió una dependencia) pasan, y la otra herramienta cerró su revisión. Las entregas se hacen en este orden, una a la vez. Las tareas de pantalla de cada historia están en la pista de frontend.

| Entrega | Historia | Contenido | Archivos propios | Tamaño | Depende de |
| --- | --- | --- | --- | --- | --- |
| B1 | HU-23 | entidad `Profile`, puerto y casos de uso (crear, renombrar, eliminar con borrado en cascada, elegir); mecanismo de migraciones con `PRAGMA user_version` y migración 002; toda consulta de datos del perfil recibe su id | `crates/domain/src/` (perfil), `crates/application/src/profiles.rs`, `crates/infra-store/src/{profiles,migrations}.rs` | L | nada |
| B2 | HU-13 | lectura del mando según AD-41 (WinMM y XInput con `windows-sys`) en un hilo propio, zona muerta, repetición, conexión y desconexión en caliente, traducción a las acciones de HU-11; sin pantallas | `crates/ui-gpui/src/input/gamepad.rs`, dependencias en `Cargo.toml` (AD-41) | M | HU-11 hecha |
| B3 | HU-18 | **Cerrada (2026-12-21)**. Revisión cruzada aplicada. Saltos absoluto y relativo, volumen y silencio verificados con libmpv real ([AD-51](decisiones.md#ad-51-saltos-precisos-y-controles-de-audio-en-el-puerto-del-reproductor)). HU-19 reutiliza el estado de las pistas. | `crates/application/src/player.rs`, `crates/infra-player/src/lib.rs`, `crates/infra-player/tests/real_libmpv.rs` | M | nada |
| B4 | HU-10 | **Cerrada (2026-12-21), revisión aplicada** ([AD-52](decisiones.md#ad-52-modo-de-pantalla-como-preferencia-del-dispositivo)). Preferencia de modo (escritorio o televisión) persistida: caso de uso y migración 003 | `crates/application/src/settings.rs`, `crates/infra-store/src/settings.rs` | S | B1 (migraciones) |
| B5 | HU-21, HU-15 | **Cerrada (2026-12-21), revisión ponytail aplicada** ([AD-54](decisiones.md#ad-54-géneros-paginación-y-destacado-de-tmdb)). Adaptador TMDB separado primero en un commit mecánico. Catálogo por género, popularidad y páginas, y filas de populares con destacado para Inicio. | `crates/application/src/browse.rs`, `crates/infra-meta/src/{lib,browse}.rs` | M | nada |
| B6 | HU-16, HU-20 | **Cerrada (2026-12-21), revisión ponytail aplicada** ([AD-57](decisiones.md#ad-57-fichas-de-películas-y-series-desde-tmdb)). Fondo, géneros, duración, dirección de película, reparto, recomendaciones, temporadas y episodios con duración y miniatura. Las secciones opcionales ausentes o nulas se devuelven vacías. | `crates/domain/src/`, `crates/application/src/details.rs`, `crates/infra-meta/src/details.rs` | L | B5 (módulos de `infra-meta`) |
| B7 | HU-24 | **Cerrada (2026-12-21), revisión ponytail aplicada** ([AD-55](decisiones.md#ad-55-favoritos-y-pendientes-por-perfil)). Favoritos y Pendientes por perfil con altas, bajas, consulta de pertenencia y listado en orden de alta. La migración 004 conserva los datos previos y activa el borrado en cascada de las listas. | `crates/application/src/library.rs`, `crates/infra-store/src/{library,migrations}.rs` | M | B1 |
| B8 | HU-25 | **Cerrada (2026-12-21), revisión ponytail aplicada** ([AD-56](decisiones.md#ad-56-progreso-e-historial-por-perfil)). Progreso e historial por perfil con umbral de visto al 90 %, eliminación de entradas y migración 005. | `crates/application/src/progress.rs`, `crates/infra-store/src/{progress,migrations}.rs` | M | B1, B3, B7 |
| B9 | HU-26 | **Cerrada (2026-12-21), revisión ponytail aplicada** ([AD-58](decisiones.md#ad-58-colecciones-por-perfil)). Colecciones por perfil con creación, renombrado, borrado, recuento y altas y bajas de títulos en orden de incorporación. La migración 006 conserva las listas y demás datos previos. | `crates/application/src/collections.rs`, `crates/infra-store/src/{collections,migrations}.rs` | S | B7 |
| B10 | HU-22 | **Cerrada (2026-12-21), revisión ponytail aplicada** ([AD-59](decisiones.md#ad-59-búsqueda-de-títulos-en-tmdb)). Búsqueda en TMDB con filtros Todo, Películas y Series, descarte de respuestas desfasadas y estados de error y sin conexión. Consulta vacía sin llamada de red y solicitudes sin datos del perfil. | `crates/application/src/search.rs`, `crates/infra-meta/src/search.rs` | M | B5 (módulos de `infra-meta`) |
| B11 | HU-28 | **Cerrada (2026-12-21), revisión aplicada.** Versión, recursos y tipos globales del manifiesto en la lista de addons. La migración 008 conserva las instalaciones previas ([AD-64](decisiones.md#ad-64-addons-con-aviso-previo-y-campo-de-texto-de-hu-28)). | `crates/domain/`, `crates/infra-addons/`, `crates/infra-store/` | S | ninguna |

Sin backend nuevo: HU-09, HU-11, HU-12, HU-14, HU-17, HU-19 y HU-27. Si al implementar una de ellas aparece trabajo de `application` o `infra-*`, se anota y se añade como entrega B antes de continuar. La migración 001 es la tabla `addons` existente; la base con solo esa tabla debe abrir sin pérdida.

**B1 cerrada (2026-12-21), revisión cruzada aplicada.** Decisión [AD-49](decisiones.md#ad-49-perfiles-locales-y-migraciones-sqlite).

**B2 cerrada (2026-12-21).** Revisión cruzada aplicada y formato, Clippy y pruebas del workspace en verde. El sondeo entrega las acciones de HU-11 a la ventana activa. Los criterios de HU-13 siguen `blocked` hasta la observación con mando físico desde M1. Decisión [AD-41](decisiones.md#ad-41-vía-del-mando-para-hu-13-winmm-y-xinput-con-windows-sys).

## Pista de frontend

Cada pantalla empieza solo cuando su backend está cerrado, de modo que llega completa. El orden de pantallas se mantiene salvo donde una historia no tiene backend y puede adelantarse sin dejarse a medias (HU-12 al inicio, HU-27 y HU-28 antes de HU-18 mientras corren B2 a B4). Quien implementa la pista de backend revisa la de frontend y al revés (Claude implementa la pista de frontend y Codex la de backend por defecto; si una herramienta no está disponible se registra el desvío como en AD-40).

Tamaño de las entregas de pantalla: S = 1, M = 2, L = 3 puntos (revisión: la mitad). Con el backend separado, las pantallas son más pequeñas que las historias originales.

| Orden | Historia (pantalla) | Backend previo | Tamaño |
| --- | --- | --- | --- |
| 1 | HU-12 ratón | ninguno | S |
| 2 | HU-23 selector y edición de perfiles | B1 | M |
| 3 | HU-13 cableado del mando y hito M1 | B2 | S |
| 4 | HU-09 navegación lateral | B1 | M |
| 5 | HU-27 configuración por secciones | ninguno | S |
| 6 | HU-28 addons con aviso previo y campo de texto | B11 para versión y capacidades | M |
| 7 | HU-18 vista y controles del reproductor, cerrada. Pendiente M2 | B3 | M |
| 8 | HU-17 elegir fuente, cerrada | ninguno (HU-18 hecha) | M |
| 9 | HU-19 audio y subtítulos | ninguno (HU-18 hecha) | M |
| 10 | HU-10 modo televisión y selector de modo | B4 | M |
| 11 | HU-21 catálogo y tarjeta de póster | B5 | M |
| 12 | HU-16 ficha de película | B6 | M |
| 13 | HU-15 Inicio | B5 (HU-16, HU-17, HU-21 hechas) | M |
| 14 | HU-20 ficha de serie y episodios | B6 | M |
| 15 | HU-24 favoritos y pendientes | B7 | M |
| 16 | HU-25 continuar viendo e historial (**implementada, revisión cruzada aplicada**) | B8 | M |
| 17 | HU-26 colecciones | B9 | S |
| 18 | HU-22 búsqueda y teclado en pantalla | B10 (HU-28, HU-13, HU-21 hechas) | M |
| Z | verificación transversal | todas | M |

Las dependencias entre historias de la tabla "Orden y dependencias" se mantienen. El orden respeta cada fila de esa tabla: ninguna pantalla aparece antes de las de las que depende.

### Fases de frontend y observación

La observación en pantalla es una por fase, corta, con lista de pasos escrita antes, y la hace un agente o el usuario. Lo mecánico (foco, teclado, navegación, estados) lo cubren pruebas automáticas de GPUI en cada entrega.

- **Fase B (base de navegación):** pantallas 1 a 5. Hito M1: el usuario elige perfil y recorre pantallas solo con el mando. Si falla, no se sigue con pantallas nuevas. Criterios: CA-09.1 a CA-09.6 (CA-09.4 tras HU-23), CA-12.1 a CA-12.3 y CA-12.5, criterios de HU-13 con mando físico, CA-23.1 a CA-23.9, criterios de HU-27.

  **Pasos del hito M1 con mando físico**

  1. Cerrar Steam y DS4Windows si están abiertos (AD-41). Arrancar desde la raíz con `cargo run -p ui-gpui`, con la ventana activa y el mando desconectado. Para el recorrido, tener al menos un perfil creado y acceso al catálogo. Si es el primer arranque, crear el perfil con teclado y volver a abrir la app.
  2. Conectar el mando en el selector. Comprobar el anillo en el primer perfil, mover el foco con la cruceta y el stick izquierdo, mantener una dirección para probar la repetición y elegir un perfil con el botón principal (A en XInput, botón 1 en el mapa WinMM de AD-41).
  3. En el catálogo, abrir una ficha de película y una de serie con el botón principal. Volver con el secundario (B en XInput, botón 2 en el mapa WinMM) y comprobar que se restaura el foco de la fila que abrió cada ficha.
  4. Abrir el aviso de torrents con «Activar», comprobar que el foco entra en «Cancelar» y cerrarlo con el botón secundario. Volver al selector desde el avatar y repetir con «Agregar perfil», verificando que el foco pasa al campo y vuelve a «Agregar perfil» al cerrar.
  5. Desconectar el mando con la app abierta y comprobar que sigue funcionando. Reconectarlo y repetir el movimiento y la selección sin reiniciar.
  6. Anotar el modelo del mando, la conexión y cualquier paso que falle en `docs/04-calidad.md`. CA-13.2 se observa con HU-18 en M2, el teclado en pantalla con HU-22 y el recorrido de las 12 pantallas en la fase Z.

- **Fase C (addons y reproductor):** pantallas 6 y 7. Hito M2: el usuario oye el audio a pantalla completa con controles (CA-18.2, CA-18.5); CA-12.4 y CA-13.2 se observan aquí. Neutralidad comprobada (`git grep` de direcciones y nombres de proveedores) y criterios de HU-28.
- **Fase D (fuentes, pistas y modo TV):** pantallas 8 a 10. Criterios de HU-17, criterios de HU-19 (el cambio audible lo confirma el usuario) y criterios de HU-10; CA-10.3 queda `blocked` hasta HU-22.
- **Fase E (catálogo y ficha de película):** pantallas 11 y 12. Criterios de HU-16 y criterios de HU-21; CA-16.6 queda `blocked` hasta HU-24.
- **Fase F (Inicio y ficha de serie):** pantallas 13 y 14. Criterios de HU-15 y criterios de HU-20; CA-15.6 y CA-20.5 `blocked` hasta HU-25.
- **Fase G (biblioteca):** pantallas 15 a 17. Criterios de HU-24, criterios de HU-25 y criterios de HU-26, y se reobservan CA-16.6, CA-15.6 y CA-20.5.
- **Fase H (búsqueda):** pantalla 18. Criterios de HU-22 y cierre de CA-10.3.

### Tareas de pantalla por historia

- **HU-12 (S):** archivos `crates/ui-gpui/src/widgets/{hover,row}.rs`. Estilo de resaltado, fila desplazable con rueda y botones de avanzar y retroceder, foco de teclado en el elemento clicado, botón de cierre y Volver reutilizables. **Cerrada (2026-12-21).** Revisión cruzada aplicada en `6d50844` ([AD-50](decisiones.md#ad-50-convenciones-de-ratón-de-hu-12-resaltado-único-fila-con-botones-solo-para-el-ratón)): el botón de cierre reutilizable se extrae con el segundo diálogo (HU-17 o HU-19) y CA-12.4 llega con HU-18.
- **HU-23 (M):** **Cerrada (2026-12-21)** tras aplicar la revisión cruzada y las pruebas de regresión de GPUI ([AD-53](decisiones.md#ad-53-selector-de-perfiles-de-hu-23-raíz-de-la-ventana-avatares-y-flujo)). Capturas en `evidencia/hu23-0N-*.png`. La observación en pantalla de los criterios de HU-23 queda para el cierre de la fase B y la hace quien no implementó.
- **HU-13 (S):** **Implementada (2026-12-21), revisión cruzada aplicada (2026-12-21), pendiente de M1.** Las pruebas GPUI recorren el selector de arranque, el catálogo, las fichas, los diálogos, el reproductor y el diálogo de fuentes con acciones inyectadas por el canal del mando. Sin mando físico los criterios de HU-13 quedan `blocked`.
- **HU-09 (M):** `shell/{mod,sidebar}.rs` y rutas en `main.rs`. Seis destinos, destino activo con relleno sólido, avatar que abre el cambio de perfil, barra oculta en perfiles y reproducción, pila de navegación que restaura el foco (CA-09.6).
- **HU-27 (S):** implementada (2026-12-21) en `settings/mod.rs` y `screens/catalog.rs`, revisión cruzada aplicada, cerrada ([AD-62](decisiones.md#ad-62-configuración-por-secciones-de-hu-27)). Menú General, Perfiles, Addons, Privacidad y Acerca de, con la sección conservada en la sesión; torrents en Privacidad (C-3) y atribución de TMDB en Acerca de, ambas aplicadas por defecto y pendientes de aprobación; sin logotipo hasta leer su licencia. Pruebas de GPUI: recorrido por ratón y teclado, sección conservada y consentimiento de torrents. **Cerrada (2026-12-21).** Revisión cruzada: «Acerca de» queda como excepción registrada a CA-27.2 en AD-62.
- **HU-28 (M):** **Cerrada (2026-12-21), revisión cruzada aplicada.** `settings/addons.rs`, `widgets/text_field.rs`; retira `addons_panel.rs`. Campo de texto con cursor, selección y pegado (IME donde GPUI lo permita), aviso con casilla "Entiendo los riesgos", error de instalación que conserva la dirección, ejemplo `.invalid`. Repetir CA-02.1 a CA-02.8. **Cerrada (2026-12-21).** Revisión cruzada aplicada ([AD-64](decisiones.md#ad-64-addons-con-aviso-previo-y-campo-de-texto-de-hu-28)): composición cerrada en toda edición, pegado acotado y de una línea, movimiento por grafema. `blocked`: IME nativo.
- **HU-18 (M):** **Cerrada (2026-12-21), pendiente del hito M2.** Implementada en `player/{view,controls}.rs`, con la revisión cruzada aplicada ([AD-42](decisiones.md#ad-42-controles-del-reproductor-para-el-hito-m2-banda-translúcida-sin-desenfoque)). Pantalla completa con título y Volver, banda de controles de cristal (AD-42), barra de progreso con clic, flechas y arrastre, atajos y ocultamiento tras 4 s. El registro de calidad incluye HLS, MKV y MP4, fotogramas por segundo, CPU y saltos de 10 s.
- **HU-09 (M):** implementada (2026-12-21) en `shell/{mod,sidebar}.rs` y `screens/catalog.rs`, revisión cruzada aplicada, cerrada ([AD-61](decisiones.md#ad-61-barra-lateral-compacta-de-hu-09-destinos-y-pantallas-existentes)). Barra compacta con seis destinos y avatar; Inicio, Películas y Series usan el catálogo actual y Buscar, Biblioteca y Configuración muestran un estado vacío con su nombre hasta HU-22, HU-24 a HU-26 y HU-27. Las pruebas de GPUI cubren destino activo, barra oculta en perfiles y reproductor, avatar y retorno del foco. **Cerrada (2026-12-21).** Revisión cruzada aplicada: los destinos de ambas barras son botones accesibles (`Role::Button` y `aria_label`) y comparten clave de foco y acción en `shell::nav_item`, con prueba por barra. `blocked`: lector de pantalla real.
- **HU-17 (M):** implementada (2026-12-21) en `screens/sources.rs`. **Cerrada (2026-12-21)**, con la revisión cruzada aplicada. Diálogo «Elegir fuente» con estados de carga, vacío, error y espera, metadatos declarados, consentimiento para torrents y atajos. Las pruebas de GPUI cubren el foco, la restauración y las regresiones de desplazamiento (AD-60).
- **HU-19 (M):** implementada (2026-12-21) en `player/tracks.rs`, revisión cruzada aplicada, cerrada. Panel de cristal (`glass_panel`, 88 %) con listas separadas, activa con ✓ y foco aparte, "Desactivados" y "Pista N", sin "Ajustar subtítulos". El panel que ya existía se extrajo de `controls.rs`. **Cerrada (2026-12-21).** Revisión cruzada aplicada: el mando abre el panel con el botón X (`ChooseTracks`), el botón «Audio y subtítulos» recibe el foco al cerrar si lo abrió él (si fue el atajo o el mando, vuelve al reproductor), aparece con una sola pista de audio y sin subtítulos para leer los avisos, y `addons_panel.rs` se borró. `blocked`: mando físico y audio real.
- **HU-10 (M):** implementada (2026-12-21) en `shell/topbar.rs`, `settings/general.rs` y `screens/catalog.rs`, revisión cruzada aplicada, cerrada ([AD-63](decisiones.md#ad-63-modo-televisión-y-selector-de-modo-de-hu-10)). Selector con vista previa, barra superior con cinco destinos y avatar, sin reiniciar, mismas pantallas y datos en ambos modos. Solo elección manual (C-6) y Configuración desde el avatar (C-4), ambas aplicadas por defecto y pendientes de aprobación. CA-10.3 `blocked` hasta HU-22. **Cerrada (2026-12-21).** Revisión cruzada: prueba de cambio de modo con Enter conservando el foco en ambos sentidos. **Para HU-21:** en televisión, `catalog.rs` deja un contenedor lateral vacío; retirarlo al tocar esa pantalla.
- **HU-21 (M):** **Cerrada (2026-12-21), revisión cruzada aplicada.** `screens/catalog.rs`, `widgets/poster_card.rs`. Tarjeta de póster con sinopsis al enfocar o pasar el ratón (C-1) como primera tarea, rejilla virtualizada por filas, géneros como chips, conservar género y posición. Evidencia: memoria y conexiones al recorrer una lista extensa. **Cerrada (2026-12-21), revisión cruzada aplicada** ([AD-65](decisiones.md#ad-65-catálogo-de-películas-y-series-y-tarjeta-de-póster-de-hu-21)). Memoria estable (unos 507 a 514 MB, +90 MB sobre Inicio) y 31 conexiones de pico tras unos 1 044 títulos.
- **HU-16 (M):** `screens/movie.rs`. Ficha con secciones opcionales sin títulos vacíos, velo local uniforme si el contraste lo pide (CA-14.3), "Más como esta" con la tarjeta de HU-21, botón "+" sin panel hasta HU-24. Implementada (2026-12-21), pendiente de revisión ([AD-67](decisiones.md#ad-67-ficha-de-película-de-hu-16)); C-5 aplicada por defecto.
- **HU-15 (M):** `screens/home.rs`. Destacado con Reproducir hacia HU-17, indicadores sin rotación automática, filas de populares con la tarjeta de HU-21, crédito de TMDB, estado sin conexión que no cierra la aplicación; la fila "Continuar viendo" no se dibuja hasta HU-25. **Implementada (pendiente de revisión)**, ver [AD-68](decisiones.md#ad-68-inicio-de-hu-15) y las capturas Inicio (`hu15-01-inicio-destacado.png`) y filas (`hu15-02-filas-y-sinopsis.png`).
- **HU-20 (M):** `screens/series.rs` (reemplaza `series_view.rs`). Selector de temporada, lista de episodios con duración y miniatura solo si TMDB las entrega, pestañas opcionales, Reproducir o Continuar, volver a la misma temporada. Repetir CA-06.1 a CA-06.6.
- **HU-24 (M):** cerrada (2026-12-21), con revisión cruzada aplicada. `screens/library.rs` y `widgets/add_to_panel.rs` conectan las fichas y las pestañas Favoritos y Pendientes con B7. Las pruebas de GPUI verifican el cambio de perfil, las altas y bajas, la apertura de fichas, los estados vacíos y el foco con teclado y mando simulado. También comprueban dos clics consecutivos en Favoritos, el marcado ante un fallo de escritura y el registro del diálogo al navegar con la barra lateral. Dos arranques de vttvBox con los mismos datos temporales verifican la persistencia. Ver [AD-55](decisiones.md#ad-55-favoritos-y-pendientes-por-perfil) y las capturas de Agregar a (`hu24-01-agregar-a.png`) y Favoritos tras reiniciar (`hu24-02-favoritos-tras-reinicio.png`).
- **HU-25 (M):** `widgets/continue_row.rs`, `screens/library_history.rs`. Reanudar con el salto de HU-18 sobre una fuente elegida de nuevo, fila reutilizable "Continuar viendo" en Biblioteca, pestaña Historial y borrado con confirmación. La ficha de serie actual muestra avance y visto por episodio. HU-15 montará la fila en Inicio. Ver [AD-56](decisiones.md#ad-56-progreso-e-historial-por-perfil) y las capturas [Resumen](evidencia/hu25-01-continuar-viendo.png) e [Historial](evidencia/hu25-02-historial.png). Tras HU-24, simplificar `Watch::from_progress` y `from_library` en `movie_view.rs`.
- **HU-26 (S):** implementada (2026-12-21). **Cerrada (2026-12-21).** Revisión cruzada aplicada (ver AD-58). Biblioteca lista y abre colecciones del perfil, permite crearlas, renombrarlas, eliminarlas con confirmación y quitar títulos. «Agregar a» permite crear colecciones y marcar o desmarcar el título. Los nombres se editan con el campo de HU-28. Ver [AD-58](decisiones.md#ad-58-colecciones-por-perfil). Capturas de [Mis colecciones](evidencia/hu26-01-mis-colecciones.png) y [la rejilla de títulos](evidencia/hu26-02-titulos-de-la-coleccion.png).
- **HU-22 (M):** `screens/search.rs`, `widgets/osk.rs`. Campo de HU-28 enfocado al abrir (con debounce de unos 300 ms y una sola petición por consulta: la búsqueda descarta respuestas viejas, pero no cancela la red), teclado en pantalla (A a Z, Ñ, "123", Espacio, Borrar) operable con ratón, flechas y mando, chips Todo, Películas y Series, estados, conservar texto y resultados, cerrar CA-10.3. **Implementada (2026-12-21), pendiente de revisión cruzada** ([AD-66](decisiones.md#ad-66-pantalla-de-búsqueda-y-teclado-en-pantalla-de-hu-22)).

## Fase Z: verificación transversal (Claude, M; revisa Codex)

- Archivos propios: `docs/04-calidad.md` (solo las filas de HU-09 a HU-28), `docs/features/interfaz-adaptativa/evidencia/`.
- Tareas: (1) recorrer las 12 pantallas con teclado, ratón y mando en ambos modos (CA-11.3, CA-13.4, CA-13.5, CA-10.6); (2) revisar en pantalla que solo haya degradados con función (AD-38) y el contraste en las capturas de las pantallas con foto (criterios de HU-14); (3) tamaños de ventana pequeños y escalas de Windows; (4) cobertura de `domain` y `application` a 80 % con `cargo llvm-cov`; (5) cerrar el estado de cada historia en `historias.md`.
- Quien implementó una pantalla no observa esa pantalla.

## Puertas por entrega

0. **Cierre de backend (pista de backend).** Pruebas con dobles y de contrato en verde, `cargo fmt`, `clippy`, `test` (y `deny`/`audit` si cambió una dependencia) y la revisión cruzada cerrada, sin observación en pantalla. La entrega se marca cerrada en este plan.
1. **Entrada.** La historia está aprobada; la decisión que necesita está registrada (dependencia de mando, desenfoque, nuevas dependencias); los archivos propios no están en uso; no hay otra entrega en curso en la misma pista. Una pantalla exige además su backend cerrado.
2. **Salida del implementador.** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` en verde; pruebas nuevas para la lógica con ramas (navegación, estados, casos de uso); pruebas automáticas de GPUI (`#[gpui::test]`) para foco, teclado, navegación y estados cuando sean posibles; sin `unwrap`, `expect` ni `panic!` fuera de pruebas; `cargo deny check advisories bans sources` y `cargo audit` si cambió una dependencia; sin URLs de stream ni datos personales en `tracing`.
3. **Revisión independiente.** La otra herramienta revisa el diff contra los criterios, AD-38 y la arquitectura hexagonal (la UI solo habla con `application`). Los hallazgos bloqueantes se corrigen con una prueba de regresión antes de seguir.
4. **Observación.** Una por fase de frontend, corta, con la lista de pasos escrita antes de empezar y hecha por un agente ligero (Sonnet o Haiku) o por el usuario, nunca por quien implementó. Solo cubre lo que las pruebas automáticas no pueden: aspecto, vídeo, sonido y mando. Lo mecánico (foco, teclado, navegación, estados) se registra con el nombre de la prueba de GPUI que lo cubre. Compilación limpia en `develop`, `LOCALAPPDATA` temporal, addon de `experiments/test-addon/`, libmpv por `VTTVBOX_LIBMPV`. Capturas en `docs/features/interfaz-adaptativa/evidencia/` con nombre `huNN-NN-descripcion.png`. El observador registra en `docs/04-calidad.md` revisión, binario, equipo y qué observó; lo que no vio queda `blocked`.
5. **Cierre.** Estado de la historia actualizado en `historias.md`, entrega marcada en este plan y siguiente par abierto solo entonces.

Sonido, mando físico y ajuste de las decisiones los confirma el usuario; hasta entonces esos criterios se quedan `blocked`, nunca `pass`.

## Riesgos

- **Mando sin soporte en GPUI.** Mitigado por V1 y por el hito M1. Sin mando físico, todo criterio de HU-13 queda `blocked`.
- **Rendimiento a pantalla completa.** El render de libmpv es por software a 960 × 540. V2 y el hito M2 lo miden antes de invertir en el resto del reproductor.
- **Desenfoque y contraste del cristal.** V2 comprueba la viabilidad y el coste del desenfoque local. Si el tratamiento no cumple el contraste o perjudica la reproducción, se incrementa la opacidad o se usa una superficie sólida (AD-38).
- **Conflictos en el árbol único.** Se limitan con archivos propios por entrega, commits por ruta y la numeración de migraciones.
- **Metadatos de TMDB.** B5, B6 y B10 amplían el mismo adaptador; B5 lo parte en módulos como primer commit y las tres se hacen en serie en la pista de backend.
- **Frontend ocioso.** Con el backend primero, el frontend puede esperar. Se mitiga con las historias sin backend (HU-12, HU-27, HU-28) y con el orden de B1 a B4 antes de las pantallas largas.
- **Memoria e imágenes.** Rejillas largas multiplican la decodificación; HU-21 mide antes de seguir.

## Preguntas que no bloquean

AD-39 registra las propuestas pendientes. Acerca de con un crédito adicional a TMDB (C-2), el control de torrents en Privacidad (C-3), Configuración desde el avatar en TV (C-4), la ubicación de las etiquetas de fuente (C-5) y el cambio automático de modo (C-6) se aprobaron el 2026-12-24 tal como están aplicadas.

## Fuera del plan: HU-29 a HU-34

Aprobadas el 2026-12-24 y todavía sin entregas: cambio automático de modo (HU-29), tráiler (HU-30), búsquedas recientes y personas (HU-31), ajuste de subtítulos (HU-32), preferencias de reproducción (HU-33) y reducir movimiento (HU-34). Las entregas de este plan no muestran ningún control suyo (CA-19.8, CA-21.3, CA-22.4, CA-27.2). Cuando el usuario dé la orden de empezar una, se añade su entrega y este plan se revisa.

## Fuera del plan: HU-121

Implementada el 2026-12-24. Lo siguiente es repetir CA-121.1 a CA-121.7 y CA-13.2 con un mando físico, y de paso el stick izquierdo (CA-13.1), desconectarlo y volver a conectarlo (CA-13.3) y cerrar el monitor de recursos con su botón (CA-119.2). Los símbolos y el orden de Nintendo (AD-163) necesitan un mando Pro o de SNES de Switch.

## Defectos pendientes (2026-12-21)

D-01 (lista de streams que abre con el desplazamiento de la ficha anterior, HU-17) y D-02 (foco en "Activar" del motor de torrents mientras se piden streams, HU-11) están en `historias.md`. Se corrigen con una prueba de regresión cada uno; no forman una fase nueva.
