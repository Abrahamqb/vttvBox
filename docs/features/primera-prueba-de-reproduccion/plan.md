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

- HU-01 (historial 2026-12-19): los cuatro criterios se observaron entonces y AD-15 a AD-20 quedaron aprobadas. Estado vigente: CA-01.1 a CA-01.4 están `blocked` porque el código cambió y no se reobservaron; ver `docs/04-calidad.md`.
- Resuelto el 2026-12-20: el conflicto de licencias de `gpui` en macOS (MPL-2.0) desaparece con AD-35, que quita los límites de licencia.
- HU-02 (historial 2026-12-19): CA-02.1 a CA-02.8 se observaron y CA-02.3/CA-02.4 se reobservaron por el usuario; AD-21 y AD-22 se aprobaron con la excepción temporal de `chrono`. CA-02.9 fue sustituido por AD-34 y observado el 2026-12-20. Estado vigente: CA-02.1 a CA-02.9 tienen `pass` en el registro único de `docs/04-calidad.md`.
- HU-03 (historial 2026-12-19): CA-03.1 a CA-03.5 se observaron entonces y CA-03.6 estaba `blocked`. AD-23 a AD-25 fueron aprobadas el 2026-12-19. Estado vigente: CA-03.1 a CA-03.6 están `blocked` por cambios en el código y falta de observación bajo las condiciones actuales; la implementación de AD-25 está en `c0860f6`, pero CA-03.6 aún requiere limitar el enlace a 15 Mbps o menos y observar el timeout.
- HU-03, 2026-12-19: sonido de CA-03.2 a CA-03.4 confirmado por el usuario; AD-23 a AD-25 aprobadas. AD-25 se implementó después en `c0860f6`; se conserva la fecha histórica de esta nota.
- Detenido el 2026-12-19 a petición del usuario (traspaso a otra persona). El agente de AD-25 + HU-04 + HU-05 dejó en `develop`:
  - Código commiteado (`5abec67` a `ffcf423`): medición de conexión de AD-25 (`ConnectionMonitor`, `LinkProbe`, medida al arrancar antes de los pósters), pistas de audio y subtítulos detrás del puerto `Player`, subtítulos de addon descargados por la app con límites y pasados a mpv como texto, y el addon falso ampliado en `experiments/test-addon/`. fmt, clippy y `cargo test --workspace` pasan sobre `ffcf423`; `cargo deny` no se ejecutó.
  - Capturas en `evidencia/` (`hu04-*`, `hu05-*`, `hu01-reobservado-8ed2720.png` y las `hu03-0*` regeneradas), commiteadas sin registrar.
  - Pendiente entonces: registrar los detalles de implementación en decisiones, registrar HU-04/HU-05 y volver a comprobar neutralidad y `cargo deny`. Las filas de HU-04 y HU-05 ya se añadieron como `blocked` por falta de observación completa; sigue pendiente cerrar esos criterios con observaciones.
  - Se mantienen `blocked` los criterios de HU-01 y HU-03 porque los cambios de código no se han reobservado. AD-25 está implementada; CA-03.6 aún necesita una prueba observada con el enlace limitado a 15 Mbps o menos.
- Próximos pasos documentales: observar de nuevo HU-01 y HU-03 tras los cambios de código; observar HU-04 y HU-05 con `experiments/test-addon/README.md`; para CA-03.6 limitar el enlace y observar la espera; pedir al usuario confirmación de oído del cambio de pista (CA-04.2).
- Para probar HU-03 en otro equipo: `experiments/test-addon/README.md` (medios sintéticos y addon falso) y `libmpv-2.dll` junto a `vttvbox.exe` o en `VTTVBOX_LIBMPV` (AD-24).
- HU-04 y HU-05 tienen implementación de pistas/subtítulos en `c0860f6`; sus criterios siguen `blocked` hasta observación, y CA-04.2 requiere confirmación auditiva. `infra-player` dibuja por software a 960x540.
- Mejoras sin criterio, para después: "Acepto, agregar" solo se activa con el ratón (Intro y Escape cubren agregar y rechazar), y el campo de dirección se vacía aunque el addon falle.
- Cerrado en HU-03: `resource()` de `stremio-core` no se usa (AD-23) y el binario no enlaza Cinemeta. La espera adaptativa de 10/45 s está implementada por AD-25; sigue pendiente observarla con las condiciones de CA-03.5 y CA-03.6.
- Autorizado al agente: editar código y documentos en `develop`, añadir dependencias registrando cada una en `decisiones.md`, compilar y ejecutar pruebas locales, hacer commits en `develop` con Conventional Commits y sin atribución de IA, pedir por HTTP addons de prueba que él mismo sirva en `127.0.0.1`, y generar en local medios de prueba sintéticos (patrón de color y tono) para HLS, MKV y MP4.
- Reservado al usuario: push, pull requests, aprobar decisiones nuevas, cambiar alcance o criterios, e instalar addons de terceros.
- Aprueba lo demás: el usuario.
