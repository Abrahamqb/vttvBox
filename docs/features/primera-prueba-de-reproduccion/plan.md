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
- HU-02 (2026-12-19): los nueve criterios en `pass` (CA-02.3 y CA-02.4 reobservados por el usuario después de `d6b0c7f`). AD-21 y AD-22 aprobadas el 2026-12-19, con la excepción temporal de `chrono`. Se cierra cuando el pull request a `main` pase el CI.
- HU-03 (2026-12-19): CA-03.1 a CA-03.5 en `pass` y CA-03.6 en `blocked` (ver `docs/04-calidad.md`). AD-23 (streams con id de IMDb y petición propia, sin Cinemeta enlazada), AD-24 (libmpv cargado en ejecución, dibujo por software) y AD-25 (cómo distinguir una conexión lenta, sin implementar) son propuestas pendientes de aprobación del usuario.
- HU-03, 2026-12-19: sonido de CA-03.2 a CA-03.4 confirmado por el usuario, y AD-23 a AD-25 aprobadas. AD-25 falta implementarla.
- Detenido el 2026-12-19 a petición del usuario (traspaso a otra persona). El agente de AD-25 + HU-04 + HU-05 dejó en `develop`:
  - Código commiteado (`5abec67` a `ffcf423`): medición de conexión de AD-25 (`ConnectionMonitor`, `LinkProbe`, medida al arrancar antes de los pósters), pistas de audio y subtítulos detrás del puerto `Player`, subtítulos de addon descargados por la app con límites y pasados a mpv como texto, y el addon falso ampliado en `experiments/test-addon/`. fmt, clippy y `cargo test --workspace` pasan sobre `ffcf423`; `cargo deny` no se ejecutó.
  - Capturas en `evidencia/` (`hu04-*`, `hu05-*`, `hu01-reobservado-8ed2720.png` y las `hu03-0*` regeneradas), commiteadas sin registrar.
  - Sin hacer: registrar las decisiones nuevas (con el siguiente ID libre: valor exacto de espera lenta en AD-25, representación de pistas en el puerto, subtítulos de addon), registrar los criterios de HU-04 y HU-05 en `docs/04-calidad.md` a partir de las capturas o de una nueva observación, actualizar HU-04 y HU-05 en `historias.md`, repetir la búsqueda de direcciones de addons en el binario release y ejecutar `cargo deny check`.
  - Los criterios de HU-01 y CA-03.1 a CA-03.5 pasaron a `blocked` porque su código cambió; hay que volver a observarlos. CA-03.6 sigue necesitando limitar el enlace a 15 Mbps o menos.
- Siguiente paso para quien continúe: leer `git log 27315b3..ffcf423` y el código de esos commits, registrar las decisiones como propuesta, observar los criterios de HU-01, HU-03, HU-04 y HU-05 con `experiments/test-addon/README.md`, y que el usuario confirme de oído el cambio de pista (CA-04.2).
- Para probar HU-03 en otro equipo: `experiments/test-addon/README.md` (medios sintéticos y addon falso) y `libmpv-2.dll` junto a `vttvbox.exe` o en `VTTVBOX_LIBMPV` (AD-24).
- HU-04 y HU-05 ya tienen reproducción activa de la que partir, pero el puerto `Player` aún no tiene pistas de audio ni subtítulos, y `infra-player` solo dibuja por software a 960x540.
- Mejoras sin criterio, para después: "Acepto, agregar" solo se activa con el ratón (Intro y Escape cubren agregar y rechazar), y el campo de dirección se vacía aunque el addon falle.
- Cerrado en HU-03: `resource()` de `stremio-core` no se usa (AD-23) y el binario no enlaza Cinemeta. Sigue sin implementar la espera de 30 a 60 s con conexiones lentas (RNF-04.1, AD-25).
- Autorizado al agente: editar código y documentos en `develop`, añadir dependencias registrando cada una en `decisiones.md` con su licencia según AD-06, compilar y ejecutar pruebas locales, hacer commits en `develop` con Conventional Commits y sin atribución de IA, pedir por HTTP addons de prueba que él mismo sirva en `127.0.0.1`, y generar en local medios de prueba sintéticos (patrón de color y tono) para HLS, MKV y MP4.
- Reservado al usuario: push, pull requests, aprobar decisiones nuevas, cambiar alcance o criterios, e instalar addons de terceros.
- Aprueba lo demás: el usuario.
