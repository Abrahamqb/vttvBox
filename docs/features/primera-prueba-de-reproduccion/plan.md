> Estado: aprobado
> Última actualización: 2026-12-18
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

## Siguiente paso y traspaso (2026-12-18)

- Revisión de partida: `1fcc589` en `develop`.
- En curso: esqueleto del workspace (crates de `AGENTS.md`) y HU-01, delegados a un agente. HU-02 empieza cuando HU-01 vuelva y se revise, para no editar los mismos crates a la vez en la misma copia de `develop`.
- Autorizado al agente: editar código y documentos en `develop`, añadir dependencias registrando cada una en `decisiones.md` con su licencia según AD-06, compilar y ejecutar pruebas locales, hacer commits en `develop` con Conventional Commits y sin atribución de IA, y hacer peticiones GET de solo lectura a la API de TMDB con la clave que el usuario ponga en una variable de entorno.
- Reservado al usuario: push, pull requests, aprobar decisiones nuevas, cambiar alcance o criterios, y dar la clave de TMDB.
- Aprueba lo demás: el usuario.
- Bloqueos conocidos: sin clave de TMDB, CA-01.1 a CA-01.4 quedan `blocked`.

## Estado de HU-01 al volver el agente (2026-12-18)

- Hecho en `develop`, sin push: workspace con los ocho crates de `AGENTS.md`, HU-01 implementada (`domain`, `application`, `infra-meta`, `ui-gpui`), `deny.toml` y `docs/04-calidad.md`.
- Decisiones nuevas AD-15 a AD-20, todas propuestas pendientes de aprobación del usuario.
- CA-01.1 a CA-01.4 están `blocked` por falta de la clave de TMDB (ver `docs/04-calidad.md`). Para reanudar: definir `TMDB_API_KEY`, ejecutar `cargo run -p ui-gpui` y observar los cuatro criterios. CA-01.4 ya se vio en parte, sin datos.
- No se ejecutaron `cargo audit` ni `cargo llvm-cov` porque no están instalados en el equipo. `cargo deny check` (cargo-deny 0.22.3, instalado fuera del proyecto) dio `advisories ok, bans ok, licenses ok, sources ok` con los targets de AD-20, con avisos de versiones duplicadas y de `ISC` sin usar. `advisories` también dio ok sin limitar targets.
- Conflicto abierto con AD-06: en macOS, `gpui` trae dependencias MPL-2.0 (AD-20). Lo decide el usuario antes de compilar para macOS.
- Siguiente paso: el usuario revisa y aprueba o rechaza AD-15 a AD-20 y aporta la clave de TMDB. HU-02 puede empezar.
