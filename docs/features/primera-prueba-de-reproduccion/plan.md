> Estado: aprobado
> Última actualización: 2026-12-19
> Modo: new-project

# Plan: primera prueba de reproducción

## Orden

0. Fase 4 (arquitectura): aprobar las decisiones AD-10, AD-11 y AD-12. Hecho el 2026-12-18: AD-10 y AD-12 son decisiones del usuario y AD-11 la aprobó el usuario ese día.
1. HU-01: es lo primero visible y no depende de nada. Prueba la integración con TMDB y con la interfaz.
2. HU-02: sin addon no hay streams. Se puede hacer a la vez que HU-01.
3. HU-03: es el centro de la prueba. Necesita HU-01 y HU-02.
4. HU-04: necesita HU-03.
5. HU-05: necesita HU-03.

## Dependencias

- HU-03 depende de HU-01 (elegir una película) y de HU-02 (tener un addon con streams).
- HU-04 y HU-05 dependen de HU-03 (necesitan una reproducción activa).
- HU-01 y HU-02 son independientes entre sí.

## Asignación

Grupo de dos personas. La asignación de personas a historias no está registrada. Con el límite de trabajo en curso en dos, HU-01 y HU-02 pueden avanzar en paralelo, y también HU-04 y HU-05 una vez que HU-03 esté verificada.

## Riesgos

- Falta un addon de prueba con contenido de licencia libre en HLS, MKV y MP4, con varias pistas de audio y subtítulos. Sin él, los criterios de HU-03, HU-04 y HU-05 quedan `blocked`.
- CA-03.5 y CA-03.6 exigen controlar el retardo de un addon y limitar la conexión. Sin una forma de simularlo, quedan `blocked`.
- Dibujar libmpv dentro de GPUI (AD-11) quedó verificado en Windows por renderizado de software (`experiments/spikes/README.md`). Sin verificar: la vía por GPU y la licencia de `libuavs3d`.
- La clave de la API de TMDB se necesita desde HU-01. Las preguntas aplazadas sobre quién la aporta pueden volverse bloqueantes.
- `stremio-core` incluye el inicio de sesión con cuentas de Stremio. Falta verificar que se pueda usar solo con perfiles locales y que compile para móviles (AD-12). El cliente de referencia usa un fork de `stremio-core`, lo que sugiere que upstream puede no bastar.
- GPUI no tiene soporte de Android confirmado y es anterior a la versión 1.0 (AD-10). El objetivo móvil queda en riesgo.

## Siguiente paso y traspaso (2026-12-19)

- HU-01: los cuatro criterios en `pass` (ver `docs/04-calidad.md`) y AD-15 a AD-20 aprobadas el 2026-12-19. Se cierra cuando el pull request a `main` pase el CI (cobertura de 80 % y `cargo audit` sin medir todavía).
- Conflicto abierto con AD-06: en macOS, `gpui` trae dependencias MPL-2.0 (AD-20). Lo decide el usuario antes de compilar para macOS.
- HU-02 (2026-12-19): los nueve criterios en `pass`, observados por el asistente en la aplicación compilada (ver `docs/04-calidad.md`). Commits `4fcf5ba` a `d6b0c7f` en `develop`, sin push.
- Pendiente del usuario para cerrar HU-02: aprobar AD-21 (SQLite empaquetado y ruta de datos) y AD-22 (`stremio-core` solo con su transporte HTTP y `allow-git`), y decidir sobre `chrono`: entra como dependencia directa sin mantenimiento (RUSTSEC-2026-0543), en conflicto con `AGENTS.md` §5, y `cargo deny` solo pasa con la excepción propuesta en `deny.toml`. Alternativas y costos en AD-22.
- Mejoras sin criterio, para después: "Acepto, agregar" solo se activa con el ratón (Intro y Escape cubren agregar y rechazar), y el campo de dirección se vacía aunque el addon falle.
- Para HU-03: `resource()` de `stremio-core` usa la dirección de Cinemeta; hay que repetir la búsqueda en el binario (AD-22). La espera de 30 a 60 s con conexiones lentas (RNF-04.1) no está implementada.
- Autorizado al agente: editar código y documentos en `develop`, añadir dependencias registrando cada una en `decisiones.md` con su licencia según AD-06, compilar y ejecutar pruebas locales, hacer commits en `develop` con Conventional Commits y sin atribución de IA, y pedir por HTTP el manifiesto de addons de prueba que él mismo sirva en local.
- Reservado al usuario: push, pull requests, aprobar decisiones nuevas, cambiar alcance o criterios, e instalar addons de terceros.
- Aprueba lo demás: el usuario.
