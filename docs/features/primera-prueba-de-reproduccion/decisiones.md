> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-project

# Decisiones: primera prueba de reproducción

Origen de cada insumo: lo que dijo el usuario se cita como tal. Lo que el asistente propuso y el usuario aún no ha aprobado se marca como propuesta. Las fuentes externas consultadas el 2026-12-18 están al final.

## AD-01: Capas hexagonales con flujo de datos unidireccional

Date: 2026-12-18
Context: el núcleo debe funcionar en Windows primero y después en Linux, macOS y móviles (RNF-01). Solo la lógica de negocio puede ser común. Lo que cambia por dispositivo (red, disco, reproductor, interfaz) debe poder reemplazarse, y el usuario espera que eso ocurra (respuesta a la tercera pregunta de la Fase 4).
Alternatives considered:
- A) Capas hexagonales (puertos y adaptadores) con flujo unidireccional Acción → Mensaje → Modelo → Efectos, como el de `stremio-core`.
- B) Arquitectura en capas clásica (interfaz, servicios, datos) con llamadas directas. Rechazada: acopla la lógica a cada plataforma y obliga a reescribirla al portar.
- C) Cada plataforma con su propia lógica y solo compartir el protocolo de addons. Rechazada: duplica la lógica de negocio y los criterios deberían verificarse una vez por plataforma.
Decision: A. El núcleo define puertos (interfaces) para lo que depende de la plataforma y la interfaz de usuario solo envía acciones y recibe estado. Se aprovecha que `stremio-core` ya sigue este esquema.
Consequences: cada pieza dependiente de plataforma necesita un adaptador y pruebas de contrato. El flujo unidireccional exige que el estado sea serializable. Hay más piezas que en una arquitectura directa, a cambio de poder reemplazarlas.
Status: active

## AD-02: Usar `stremio-core` como motor de addons

Date: 2026-12-18
Context: restricción del usuario: los addons y subtítulos se cargan con el motor nativo de Stremio en Rust. `stremio-core` (licencia MIT, activo, con un commit el 2026-12-17) separa la plataforma tras el trait `Env` (HTTP, almacenamiento, ejecución de tareas y tiempo).
Alternatives considered:
- A) Depender de `stremio-core` e implementar `Env` por plataforma.
- B) Implementar solo el protocolo de addons (JSON sobre HTTP) con crates propios. Rechazada por la restricción del usuario; se conserva como plan de reserva si A resulta inviable.
- C) Copiar partes de `stremio-core` al repositorio. Rechazada: se pierde el mantenimiento upstream.
Decision: A.
Consequences: el proyecto hereda el modelo de estado de Stremio (`Ctx`, perfil, biblioteca) y su ritmo de cambios. `Ctx` incluye el inicio de sesión con la cuenta de Stremio, que el usuario no quiere. Falta verificar que se pueda usar solo con perfiles locales (RF-09). También falta verificar que compile para Android e iOS (RNF-01). Ambos puntos pasan a ser riesgos del plan.
Status: superseded by AD-12

## AD-03: Núcleo compartido con interfaz nativa por plataforma

Date: 2026-12-18
Context: el usuario fijó WinUI para la interfaz. WinUI solo existe en Windows, y el objetivo a largo plazo incluye otros sistemas y móviles.
Alternatives considered:
- A) Un núcleo compartido en Rust y una interfaz nativa por plataforma, empezando por WinUI 3 en C#.
- B) Una sola interfaz multiplataforma (por ejemplo una interfaz web empaquetada) sobre el núcleo. Rechazada: contradice la elección de WinUI del usuario. Queda como alternativa si mantener varias interfaces resulta demasiado costoso.
- D) GPUI (Apache-2.0, interfaz en Rust sin C#), propuesta por el usuario como reemplazo de WinUI si WinUI no convencía a largo plazo. Rechazada como primera interfaz y conservada como candidata para escritorio en Linux y macOS. Razones, verificadas en búsqueda web el 2026-12-18: es anterior a la versión 1.0; da soporte a Windows, macOS y Linux, iOS como experimental y no se encontró soporte de Android, por lo que no cubre el objetivo móvil; y el único reproductor de video encontrado para GPUI usa GStreamer (LGPL) y exige una versión de GPUI tomada del repositorio de Zed. Tampoco se encontró forma de incrustar un reproductor nativo del sistema en GPUI, lo que choca con AD-05.
- C) WinUI escrita en Rust. Rechazada por ahora: Microsoft lista Rust como lenguaje compatible mediante `windows-rs`, pero la creación de interfaces XAML completas en Rust depende de crates de la comunidad con cobertura parcial (verificado en búsqueda web, 2026-12-18).
Decision: A. WinUI 3 es la primera interfaz porque el reproductor nativo de AD-05 se incrusta de forma directa. Como la interfaz es una capa delgada reemplazable, usar GPUI para otros escritorios después no cambia el núcleo; se decide con una prueba de concepto cuando exista el núcleo.
Consequences: cada plataforma nueva exige una interfaz nueva y un adaptador de reproductor. La interfaz de Windows se escribe en C# y XAML, un segundo lenguaje además de Rust. Toda la lógica va en el núcleo para limitar esa duplicación.
Status: superseded by AD-10

## AD-04: Frontera entre núcleo e interfaz con C ABI y estado serializado

Date: 2026-12-18
Context: la interfaz en C# debe hablar con el núcleo en Rust, y otras interfaces (Swift, Kotlin) lo harán en el futuro.
Alternatives considered:
- A) Una biblioteca dinámica con funciones C (C ABI) que reciben acciones y entregan estado serializado como JSON. En C# se consume con enlaces generados.
- B) UniFFI, que genera enlaces para Kotlin y Swift y tiene soporte de terceros para C#. Rechazada por ahora: su licencia está por verificar frente a la política de AD-06 y C# no es un objetivo oficial.
- C) Un servicio local con gRPC o HTTP. Rechazada: no sirve en móviles, donde el núcleo debe vivir dentro de la aplicación.
Decision: A. Se verifica la licencia de cualquier generador de enlaces con `cargo deny` antes de adoptarlo.
Consequences: el estado se serializa en cada cambio, con un costo pequeño. El contrato queda estable y es el mismo para todas las interfaces. `unsafe` queda confinado a la frontera, como pide `AGENTS.md`.
Status: superseded by AD-10

## AD-05: Reproductor detrás de un puerto con backend nativo del sistema

Date: 2026-12-18
Context: RF-05 pide reproducir la mayoría de los formatos de video y el usuario pidió licencia MIT para no tener problemas, luego aceptó lo necesario para ser lo más abierto posible a la comunidad (ver AD-06). Los reproductores con más cobertura de formatos tienen licencias copyleft: mpv usa por defecto GPL y solo una compilación especial es LGPL, y libVLC, FFmpeg y GStreamer son LGPL o GPL.
Alternatives considered:
- A) Un puerto `Player` con un backend nativo de cada sistema: `MediaPlayerElement` en Windows, `AVPlayer` en Apple, `Media3` en Android.
- B) libmpv o libVLC enlazados dinámicamente. Cobertura de formatos muy amplia. Con la política de AD-06 (copyleft débil admisible con decisión propia) deja de estar prohibida, pero tiene obligaciones de licencia y de distribución que no se asumen en la primera prueba. Se conserva como segundo backend opcional para cuando la cobertura nativa no alcance.
- C) Decodificadores propios en Rust con licencia MIT. Rechazada: no hay uno con cobertura amplia de video.
Decision: A como backend por defecto. Un backend basado en libmpv o libVLC solo se agrega con una decisión nueva que revise sus obligaciones de licencia.
- En Windows, la documentación de Microsoft confirma HLS, varias pistas de audio mediante `MediaPlaybackItem.AudioTracks` y subtítulos externos mediante `TimedTextSource`. No confirma qué códecs de MKV se decodifican, por lo que se prueba con archivos reales.
- Que Android use `Media3` y que `AVPlayer` no reproduzca MKV son conocimiento general del asistente, no verificado en esta sesión.
Consequences: la cobertura de formatos depende del sistema operativo y puede ser menor que la de mpv. En Apple, MKV probablemente quede fuera sin otro backend. Linux no tiene reproductor nativo equivalente, así que su backend queda sin decidir. Si la cobertura resulta insuficiente, se reabre esta decisión y se pondera licencia contra formatos, con asesoría legal. Los criterios CA-03.2 a CA-03.4 miden lo que ocurre en Windows.
Status: superseded by AD-11

## AD-06: Política de licencias de dependencias

Date: 2026-12-18
Context: el usuario pidió primero licencia MIT para no tener problemas, con un repositorio que será público. Después, ante la pregunta de si aceptaba licencias permisivas compatibles, respondió que se acepte lo que sea necesario para que la aplicación sea lo más abierta posible a la comunidad y a los creadores.
Alternatives considered:
- A) Solo MIT estricto. Rechazada: excluye crates con doble licencia o con Apache-2.0, que son la mayoría del ecosistema Rust.
- B) MIT, o doble licencia en la que MIT sea elegible, más licencias permisivas compatibles (Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0). [inferido: la lista de licencias permisivas es propuesta del asistente, pendiente de confirmar]
- C) Permitir también copyleft débil (MPL-2.0, LGPL con enlace dinámico), caso por caso.
- D) Permitir cualquier licencia de código abierto, incluida GPL y AGPL. Rechazada: obligaría a cambiar la licencia del propio proyecto, y esa licencia aún no se ha elegido.
Decision: B como lista permitida por defecto, con C admisible solo con una decisión registrada por dependencia. GPL y AGPL requieren antes decidir la licencia del proyecto. [inferido: el usuario dijo "lo que sea necesario"; el asistente fijó el límite en GPL y AGPL] La lista se aplica en `deny.toml` y se verifica con `cargo deny` en el CI.
Consequences: la mayor parte del ecosistema Rust es utilizable. Cada dependencia con copyleft débil requiere su propia decisión y cumplimiento de obligaciones. Falta elegir la licencia del propio proyecto, que condiciona esta política.
Status: superseded by AD-35

## AD-07: TMDB como adaptador de metadatos detrás de un puerto

Date: 2026-12-18
Context: el usuario eligió TMDB. Los metadatos deben poder reemplazarse más adelante (respuesta del usuario a la tercera pregunta de la Fase 4).
Alternatives considered:
- A) Un puerto `MetadataProvider` con un adaptador de TMDB que traduce las respuestas a tipos propios.
- B) Llamar a TMDB directamente desde el núcleo. Rechazada: acopla el dominio a su formato y a sus términos.
- C) Obtener los metadatos solo de addons de catálogo de Stremio. Rechazada: contradice la elección de TMDB.
Decision: A.
Consequences: se escribe y se prueba un adaptador. Los términos de uso de TMDB (atribución, clave de API, uso comercial) quedan confinados al adaptador. Cambiar de proveedor no toca el dominio.
Status: active

## AD-08: Compatibilidad con un servidor de streaming externo instalado por el usuario

Date: 2026-12-18
Context: el usuario propuso `stremio-native/stream-server` y aclaró que la aplicación solo debe ser compatible con él: no trae ningún servicio ni proveedor externo y el usuario es responsable de lo que instale. Inspeccionado el 2026-12-18: es un motor de streaming de torrents, alternativa de código abierto al `server.js` de Stremio (licencia MIT, 72 estrellas, creado en diciembre de 2025, organización creada en julio de 2026). Su README afirma tener los mismos endpoints que el servidor de Stremio, lo que no se verificó. No implementa el protocolo de addons.
Alternatives considered:
- A) Mantener `stremio-core` para el protocolo de addons (AD-02) y ser compatible con un servidor de streaming que el usuario instala y ejecuta por su cuenta, indicando su dirección en la configuración. La aplicación no lo incluye ni lo instala.
- B) Sustituir `stremio-core` por `stream-server`. Rechazada: no lee ni gestiona addons.
- C) Incluir `stream-server` dentro de la aplicación. Rechazada: la aplicación pasaría a descargar y compartir contenido por BitTorrent, lo que contradice la posición de intermediario pasivo (RNF-02 y la regla de neutralidad de `AGENTS.md`).
Decision: A. La compatibilidad se apoya en el modelo `StreamingServer` de `stremio-core`.
Consequences: los streams que requieren un servidor propio solo se reproducen si el usuario configura uno. La primera prueba no los necesita. Los términos de uso deben decir que el usuario es responsable de los servidores y addons que instale. Pendiente verificar la compatibilidad real con `stream-server` y con el servidor de Stremio.
Status: superseded by AD-12

## AD-09: Compatibilidad con proveedores de terceros mediante addons, sin incluir ninguno

Date: 2026-12-18
Context: el usuario pidió que la aplicación sea compatible con proveedores de contenido como páginas del tipo Cuevana, y aclaró que no se implementa de forma nativa ningún servicio o proveedor: lo instala el usuario bajo su propia responsabilidad.
Alternatives considered:
- A) El núcleo solo habla el protocolo de addons de Stremio. Un proveedor adicional lo escribe un tercero como addon, fuera de este repositorio, y el usuario lo instala (RF-03).
- B) Incluir en el repositorio integraciones o extractores para sitios concretos. Rechazada: contradice la regla de neutralidad y haría al proyecto autor de la integración.
- C) Un segundo mecanismo de extensiones propio, distinto del protocolo de Stremio, para extractores web instalados por el usuario. No se descarta, pero no es necesario para la primera prueba. Se evalúa en una decisión posterior, si el protocolo de addons no basta.
Decision: A. El protocolo de addons es la interfaz de proveedores. La aplicación no distribuye, recomienda ni preconfigura ningún addon (RNF-02).
Consequences: la comunidad y los creadores extienden la aplicación escribiendo addons, sin tocar el núcleo. El proyecto no mantiene integraciones con sitios concretos. La responsabilidad por los addons instalados es del usuario y debe constar en los términos de uso. Antes de instalar un addon, la aplicación avisa de que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo responsabilidad del usuario (RF-12).
Status: active

## AD-10: Interfaz en GPUI como interfaz principal y nativa

Date: 2026-12-18
Context: el usuario decidió que la interfaz use GPUI de forma nativa y principal, y que se olvide WinUI, para favorecer la compatibilidad con todos los dispositivos.
Alternatives considered:
- A) GPUI como interfaz principal, escrita en Rust y ejecutada en el mismo proceso que el núcleo.
- B) WinUI 3 en C# primero (AD-03). Rechazada por el usuario.
- C) Slint, la interfaz que usa `stremio-native`. No evaluada a fondo: su licencia y su soporte móvil no se verificaron en esta sesión.
Decision: A (decisión del usuario).
Consequences:
- Un solo lenguaje y ningún límite de lenguaje entre la interfaz y el núcleo, así que la frontera C ABI de AD-04 desaparece y el paquete `ffi-api` deja de existir.
- GPUI es anterior a la versión 1.0, así que sus cambios de API se asumen como costo. Según la búsqueda del 2026-12-18 soporta Windows, macOS y Linux, tiene iOS experimental y no se encontró soporte de Android. El objetivo móvil (RNF-01) queda en riesgo y se reevalúa si GPUI no lo cubre.
- GPUI no incrusta reproductores nativos del sistema, por lo que el reproductor se decide de nuevo en AD-11.
- La interfaz sigue siendo una capa delgada sin lógica de negocio, de modo que se puede reemplazar si GPUI no alcanza los objetivos.
Status: active

## AD-11: Reproductor basado en libmpv, compilado con licencia LGPL

Date: 2026-12-18
Context: GPUI no puede incrustar `MediaPlayerElement`, `AVPlayer` ni `Media3`, que era la base de AD-05. El reproductor debe cubrir la mayoría de formatos (RF-05), varias pistas de audio (RF-06) y subtítulos (RF-07) y dibujarse dentro de GPUI. El usuario aceptó lo necesario para ser lo más abierto posible a la comunidad (AD-06), lo que permite copyleft débil con una decisión por dependencia: esta es esa decisión.
Alternatives considered:
- A) libmpv enlazado dinámicamente, compilado en modo LGPL, con sus fotogramas dibujados en una textura de GPUI mediante su API de render. Cobertura muy amplia de formatos, pistas y subtítulos. Es el reproductor del cliente de referencia `stremio-native`.
- B) GStreamer mediante el crate `gpui-video-player` (LGPL). Existe un reproductor para GPUI, pero la versión 0.1.2 exige una versión de GPUI tomada del repositorio de Zed y GStreamer instalado en el equipo del usuario (verificado en búsqueda web, 2026-12-18).
- C) Reproductores nativos del sistema (AD-05). Rechazada: no se pueden incrustar en GPUI.
- D) Decodificadores propios en Rust con licencia permisiva. Rechazada: no hay uno con cobertura amplia de video.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-18, incluida la licencia LGPL v3 para escritorio).
Consequences:
- La compilación por defecto de mpv es GPL, y solo la compilación sin componentes GPL es LGPL. Hay que compilarla o conseguirla así y comprobarlo.
- La LGPL exige enlace dinámico, aviso de licencia y permitir reemplazar la biblioteca. Hay que distribuir un binario de libmpv por plataforma.
- Dibujar libmpv dentro de GPUI quedó verificado en escritorio Windows por renderizado de software (ver la verificación del 2026-12-18). La vía por GPU queda como optimización posterior.
- No hay verificación de libmpv en móviles.
- Verificación del 2026-12-18 (detalle en `experiments/spikes/README.md`):
  - Equipo: Windows 11 Pro, Intel Core i5-10300H, Intel UHD Graphics y NVIDIA GTX 1650 Ti, Visual Studio Community 2026 (MSVC 14.52).
  - Integridad: el SHA-256 del archivo de libmpv coincide con el publicado en GitHub.
  - `mpv-headless` en `release`: 164 de 164 fotogramas no vacíos y distintos, 27,3 FPS por renderizado de software.
  - `gpui-libmpv` compila en `release` con un único ajuste de API de `gpui` 0.3.0 y se ejecuta: `produced_by_mpv` entre 387 y 388 y `shown_in_gpui=270` en tres ejecuciones; una captura muestra el fotograma de libmpv en la ventana GPUI con los colores correctos; el usuario observó el movimiento sin tirones visibles. Uso aproximado de CPU: 12 % de un núcleo; memoria: 88 MB.
  - La ventana recibe unos 21 FPS frente a los 30 de mpv. [inferido: probablemente lo limita el temporizador del spike de ~33 ms, que en Windows rinde ~47 ms por la resolución de 15,6 ms; no medido] El producto debería sincronizar el dibujo con el callback de actualización de mpv o con el refresco de pantalla, no con un temporizador.
  - Licencia: mpv está compilado con `-Dgpl=false` (observado en `mpv-configuration`). FFmpeg está compilado sin `--enable-gpl` ni `--enable-nonfree` y con `--enable-version3`, es decir LGPL v3 (observado en el `ffmpeg.exe` de la misma release; que `libmpv-2.dll` use esa misma configuración se infiere del mismo run de CI). Sin verificar: la licencia de `libuavs3d` (GitHub la reporta como `NOASSERTION`).
  - LGPL v3 aceptada para escritorio por el usuario el 2026-12-18; en móviles queda pendiente de revisión legal.
- Los spikes de `experiments/spikes/` se escribieron sin historia, como excepción desechable ligada a esta decisión (aprobada por el usuario el 2026-12-18). No son código del producto, no entran en el workspace y no se amplían: el código del reproductor se escribe desde HU-03.
Nota (2026-12-20): AD-35 retira la condición de usar una compilación LGPL de libmpv; el resto de la decisión sigue activo.
Status: active

## AD-12: `stremio-core` embebido y `stream-server` como módulo opcional

Date: 2026-12-18
Context: el usuario pidió usar el motor de Stremio en Rust para toda la compatibilidad y que se avise al usuario de que los addons externos no están asociados al proyecto, son peligrosos y se usan bajo su responsabilidad. La primera redacción embebía `stremio-core` y `stream-server` en el proceso. El usuario cambió el enfoque: los motores no vienen embebidos y son opcionales; `stremio-core` va embebido porque es el cliente del protocolo de addons; y la aplicación descarga el módulo opcional pidiendo consentimiento. El cliente de referencia `stremio-native` (GPL-3.0, Slint, mpv) embebe ambos y usa un fork de `stremio-core` por git. `stream-server` publica binarios solo para Windows y Linux x86_64.
Alternatives considered:
- A) `stremio-core` embebido y `stream-server` como proceso aparte, descargado por la aplicación solo con consentimiento explícito y apagado por defecto.
- B) Ambos embebidos en el proceso (primera redacción de esta decisión). Descartada por el usuario: el servidor de torrents estaría siempre presente.
- C) El usuario instala el módulo por su cuenta y la aplicación solo acepta su ruta. Ofrecida y no elegida por el usuario. Es más neutral que A.
- D) Copiar el código de `stream-server` al repositorio. Rechazada: carga con su mantenimiento y sus correcciones de seguridad sin ventaja sobre ejecutarlo aparte.
- E) Reutilizar código de `stremio-native`. Rechazada: GPL-3.0 es incompatible con la política de AD-06. Solo es referencia.
- F) Verificar la integridad del módulo con un hash y no ejecutarlo si falla. Propuesta del asistente, descartada por el usuario el 2026-12-18: no quiere que la aplicación falle por no poder verificar.
Decision: A (decisión del usuario).
- El módulo se descarga de las versiones publicadas del proyecto upstream, tras mostrar un consentimiento explícito. El consentimiento no se da por defecto ni se reutiliza para otra versión.
- La aplicación solo ofrece versiones concretas fijadas en este repositorio y no actualiza el módulo sin permiso.
- Se ejecuta como proceso aparte, se comunica por HTTP y se puede apagar y desinstalar desde la aplicación.
- La aplicación no verifica la integridad del binario descargado (por decisión del usuario).
Consequences:
- Una instalación nueva no tiene el módulo ni proceso de torrents (RNF-02). El proyecto sigue siendo quien trae el binario cuando el usuario acepta, algo menos neutral que C.
- Sin verificación de integridad, un binario alterado en la descarga o en la publicación se ejecutaría. Es un riesgo de cadena de suministro que asume el usuario del proyecto. Si cambia de opinión, F queda registrada como alternativa. Este comportamiento no tiene criterio de aceptación en este corte.
- Los binarios publicados cubren Windows y Linux x86_64. En macOS, ARM y móviles el módulo no estaría disponible, lo que limita RF-11 en esos sistemas.
- Fijar versiones implica que las versiones nuevas llegan con retraso, porque requieren un cambio en el repositorio.
- Los términos de uso deben decir que el usuario acepta el módulo y los addons bajo su responsabilidad y que el proyecto no responde por datos perdidos o robados por terceros. Esos términos protegen frente al usuario, no frente a reclamaciones de titulares de derechos. La revisión legal con un abogado de propiedad intelectual sigue recomendada antes de publicar. El usuario considera que el diseño opcional y los términos bastan.
- Está sin decidir si el módulo comparte datos (subida) por defecto.
- Falta verificar que `stremio-core` de upstream sirva o que haga falta el fork, que la API del módulo sea compatible con el modelo `StreamingServer`, que `Ctx` funcione solo con perfiles locales (RF-09) y que todo compile en los sistemas de RNF-01. Las dependencias por git necesitan una regla explícita en `deny.toml`.
Status: superseded by AD-34

## AD-13: Solo dos ramas: trabajo directo en develop y pull request a main

Date: 2026-12-18
Context: `00-contexto.md` decía que los cambios llegaban a `develop` por pull request y que, si se saltaba la revisión, la metodología se reabría como decisión. Desde el commit `2683673` el trabajo va directo a `develop` y se bloquea la creación de otras ramas. El usuario lo confirmó: "el trabajo de cada feature o cualquier código va a la rama develop, con PR se mueve al main".
Alternatives considered:
- A) Dos ramas. Todo el trabajo directo en `develop`; `main` solo por pull request desde `develop` con el CI en verde.
- B) Ramas de feature con pull request a `develop` (la redacción original). No elegida por el usuario.
Decision: A (decisión del usuario).
Consequences:
- La única revisión es el pull request de `develop` a `main`. Un error en `develop` no se detiene antes de llegar allí, y el CI solo corre en ese pull request (desde AD-136 corre también en cada push a `develop`).
- Con dos personas en `develop` a la vez, los conflictos se resuelven con `git pull --rebase` antes de cada push.
- El job `Branch policy` del CI rechaza pull requests que no sean de `develop` a `main`.
Status: active

## AD-14: Retirar los rulesets de GitHub mientras el repositorio sea privado

Date: 2026-12-18
Context: `.github/rulesets/` declaraba la protección de `main` y `develop` y el bloqueo de otras ramas, pero GitHub no aplica rulesets en repositorios privados del plan gratuito, y la cuenta de trabajo no es administradora. Los archivos aparentaban una protección que no existía.
Alternatives considered:
- A) Quitar los archivos de momento y cumplir las reglas por disciplina, con el CI como señal.
- B) Hacer público el repositorio para que se apliquen. No elegida ahora: depende de la revisión legal pendiente.
- C) Pagar un plan que los aplique en privado. No elegida.
Decision: A (decisión del usuario).
Consequences:
- Hoy nada impide técnicamente un push directo a `main` ni fusionar con el CI en rojo. `AGENTS.md` lo declara como regla de disciplina.
- Al hacer público el repositorio, o con un plan que los aplique, se recrean los rulesets (protección de `main` con pull request y el check `CI gate`, protección de `develop` contra borrado y force push, bloqueo de otras ramas) y esta decisión pasa a `superseded`. El contenido anterior queda en el historial de git (commit `2683673`).
Status: superseded by AD-132

## AD-15: Dependencias del workspace para HU-01, con cliente HTTP bloqueante y TLS del sistema

Date: 2026-12-18
Context: HU-01 necesita una interfaz GPUI, un cliente HTTP para TMDB, deserialización tipada, errores, registro y pruebas de contrato. Toda dependencia nueva debe cumplir AD-06. GPUI ejecuta sus tareas en un executor propio, sin reactor de tokio.
Alternatives considered:
- A) `reqwest` en modo bloqueante con `native-tls` (schannel en Windows, OpenSSL del sistema en Linux), llamado desde el executor de fondo de GPUI. El puerto `MetadataProvider` es síncrono.
- B) `reqwest` asíncrono con un runtime de tokio dentro de `ui-gpui`. Rechazada: añade un segundo executor que coordinar con GPUI para lo mismo.
- C) `reqwest` con su TLS por defecto (rustls con `aws-lc-rs`). Su licencia parece caber en AD-06 [inferido: solo se leyeron los manifiestos de `aws-lc-rs` y `aws-lc-sys`, no el árbol resuelto], pero compila una biblioteca criptográfica en C. No se eligió porque A usa el almacén de certificados del sistema sin esa compilación. [inferido: no se midió el costo de compilar `aws-lc-sys` en este equipo]
- D) `ureq` 3 con sus opciones por defecto. Rechazada: trae `webpki-roots` (CDLA-Permissive-2.0), fuera de la lista de AD-06.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19). Dependencias añadidas, con la licencia observada en `Cargo.toml` de cada crate:
- `gpui` 0.3.0 y `gpui_platform` 0.3.0 (Apache-2.0), en `ui-gpui`. Versión fijada a la usada en el spike de AD-11.
- `reqwest` 0.13 con `blocking` y `native-tls`, sin opciones por defecto (MIT OR Apache-2.0), en `infra-meta`.
- `serde` y `serde_json` 1 (MIT OR Apache-2.0), `thiserror` 2 (MIT OR Apache-2.0) y `tracing` 0.1 (MIT), en las bibliotecas.
- `tracing-subscriber` 0.3 (MIT), solo en el binario.
- `dotenvy` 0.15 (MIT), solo en el binario, para cargar `.env` (AD-18). Licencia leída de su `Cargo.toml` tras añadirla.
- Solo para pruebas: `wiremock` 0.6 (MIT OR Apache-2.0), `tokio` 1 (MIT) y `proptest` 1 (MIT OR Apache-2.0).
Consequences:
- Cada llamada a TMDB ocupa un hilo del executor de fondo mientras espera. Con dos listas y unos cuarenta pósters es aceptable; si se cargan muchas más imágenes a la vez, conviene un cliente asíncrono.
- El árbol completo, revisado con `cargo metadata` el 2026-12-18, solo tiene licencias de AD-06 en Windows x86_64 y Linux x86_64. En macOS, `gpui_platform_apple` trae `cbindgen` y `option-ext` (MPL-2.0). Ver AD-20.
- `anyhow` no se añadió: el binario no lo necesita todavía.
Status: active

## AD-16: Las listas salen de las populares de TMDB, primera página, en español de España

Date: 2026-12-18
Context: RF-02.1 dice que los títulos vienen de TMDB, pero el usuario no indicó qué criterio llena las listas. El idioma de la petición cambia el nombre y la sinopsis que se muestran, y CA-01.3 compara el nombre con la página de TMDB.
Alternatives considered:
- A) `/movie/popular` y `/tv/popular`, primera página (hasta 20 títulos cada una), con `language=es-ES`.
- B) `/trending/{movie,tv}/week`. Igual de válida; no se eligió para no depender de una ventana de tiempo.
- C) Sin parámetro de idioma, que en TMDB equivale a inglés. Las sinopsis faltan menos, pero la interfaz está en español.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19).
Consequences:
- Para CA-01.3 hay que consultar la página de TMDB en español de España, o el nombre puede no coincidir.
- Los títulos sin sinopsis en español se descartan (AD-17), así que una lista puede tener menos de 20 elementos.
Status: active

## AD-17: Se descartan los títulos sin póster, nombre o sinopsis

Date: 2026-12-18
Context: CA-01.2 exige que cada elemento muestre póster, nombre y sinopsis. TMDB devuelve a veces títulos sin póster o sin sinopsis en el idioma pedido.
Alternatives considered:
- A) El caso de uso `BrowseCatalog` en `application` descarta esos títulos.
- B) Mostrarlos con un marcador ("sin sinopsis"). Rechazada: incumpliría CA-01.2.
- C) Pedir la sinopsis en otro idioma como respaldo. No se eligió: duplica peticiones sin que nadie lo haya pedido.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19).
Consequences: es una regla de negocio en `application`, cubierta por pruebas unitarias. Si TMDB devolviera solo títulos incompletos, la lista quedaría vacía e incumpliría CA-01.1.
Status: active

## AD-18: La clave de TMDB se lee de la variable de entorno TMDB_API_KEY y admite clave v3 o token v4

Date: 2026-12-18
Context: el plan establece que el usuario pone la clave en una variable de entorno. TMDB ofrece una clave v3, que va como parámetro `api_key` en la URL, y un token de lectura v4, que va en la cabecera `Authorization: Bearer`. No se sabe cuál de las dos aportará el usuario.
Alternatives considered:
- A) Leer `TMDB_API_KEY` al arrancar, de la variable de entorno o, si no está definida, de un archivo `.env` en el directorio de trabajo (crate `dotenvy`; una variable ya definida gana sobre `.env`). Si el valor empieza por `eyJ` (forma de un JWT) se trata como token v4; si no, como clave v3.
- B) Archivo de configuración propio. Rechazada: el usuario pidió una variable de entorno. El `.env` de A solo es una forma cómoda de definirla en local.
- C) Solo token v4, que evita la clave en la URL. No se eligió por no saber qué credencial tendrá el usuario.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19).
Consequences:
- Con la clave v3, la URL contiene la clave. Los errores de red se reducen con `without_url()`, `TmdbClient` no implementa `Debug` y no se registra ninguna URL. Una prueba comprueba que el error de red no contiene la clave.
- Algunas dependencias de red (`hyper-util`) registran URIs en nivel DEBUG, así que el binario fija el nivel máximo de registro en INFO. Subirlo exigiría pasar antes a token v4 o filtrar esos registros.
- La clave solo se envía a la API. Las imágenes se piden al servidor de imágenes de TMDB sin credenciales y solo si la dirección empieza por esa base.
- `.env` no se versiona: `.gitignore` lo excluye y solo se versiona `.env.example`, con la clave vacía. La carga nunca registra la clave ni el contenido del archivo.
- Sin clave, la aplicación abre la ventana con un mensaje que dice qué variable definir (o que puede usar `.env`), y no se cierra.
Status: active

## AD-19: Atribución de TMDB con texto en el pie de la ventana principal, sin logotipo por ahora

Date: 2026-12-18
Context: RF-10.1 y CA-01.4 piden la atribución de TMDB visible en la interfaz principal. Los términos de TMDB no se consultaron en esta sesión. Según el conocimiento del asistente, exigen el aviso "This product uses the TMDB API but is not endorsed or certified by TMDB." y el uso de su logotipo. [inferido: no verificado contra los términos vigentes]
Alternatives considered:
- A) El aviso en inglés, tal cual, y una línea en español que nombra a TMDB como fuente, en el pie de la ventana.
- B) Añadir además el logotipo de TMDB. Pendiente: requiere descargar el archivo oficial y revisar sus reglas de uso.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19).
Consequences: hay que comprobar el texto y la obligación del logotipo contra los términos de TMDB antes de cualquier distribución pública (regla legal de `AGENTS.md`).
Status: active

**Aprobado el 2026-12-21, pendiente de interfaz.** HU-27 (Configuración → Acerca de) y HU-15 (crédito de Inicio) mostrarán el logotipo aprobado y la atribución de TMDB. [Requisitos de atribución de TMDB](https://developer.themoviedb.org/docs/faq#what-are-the-attribution-requirements)

## AD-20: cargo deny evalúa solo Windows x86_64 y Linux x86_64

Date: 2026-12-18
Context: `cargo deny` evalúa por defecto todos los targets. En macOS, el backend de `gpui` trae `cbindgen` y `option-ext` (MPL-2.0), copyleft débil que AD-06 solo admite con una decisión por dependencia. El primer objetivo es Windows (AD-10) y el CI compila en Windows.
Alternatives considered:
- A) Limitar `[graph] targets` de `deny.toml` a `x86_64-pc-windows-msvc` y `x86_64-unknown-linux-gnu`.
- B) Admitir esas dos dependencias de MPL-2.0 con una decisión propia según AD-06 C. Corresponde al usuario; no se tomó.
- C) No limitar los targets y dejar `cargo deny` en rojo.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19). No se añadió ninguna excepción de licencia.
Consequences: las licencias de macOS, iOS y Android no se comprueban en el CI. Antes de compilar para macOS hay que decidir B o reabrir esta decisión.
Status: active

## AD-21: Addons instalados en SQLite empaquetado, en el directorio de datos del usuario

Date: 2026-12-19
Context: HU-02 exige que los addons agregados sigan en la lista al reiniciar (CA-02.5, CA-02.6) y `AGENTS.md` asigna a `infra-store` la persistencia SQLite. Hace falta una ruta de datos por usuario y una biblioteca de SQLite que cumpla AD-06.
Alternatives considered:
- A) `rusqlite` 0.44 con la opción `bundled` (SQLite compilado dentro del binario) y la ruta calculada con la biblioteca estándar a partir de `LOCALAPPDATA` (Windows), `HOME` (macOS) o `XDG_DATA_HOME`/`HOME` (resto).
- B) `rusqlite` enlazado con el SQLite del sistema. Rechazada: Windows no trae una biblioteca de SQLite enlazable y obligaría a distribuirla aparte.
- C) Calcular la ruta con el crate `directories` 6. Rechazada: trae `dirs-sys` → `option-ext` 0.2 (MPL-2.0) en Windows (observado con `cargo tree` el 2026-12-19), que AD-06 solo admite con una decisión propia. La biblioteca estándar basta para tres variables de entorno.
- D) Un archivo JSON propio, sin dependencias. No se eligió: `AGENTS.md` fija SQLite para `infra-store` y las historias siguientes (perfiles, biblioteca) necesitarán consultas.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19).
- Base de datos: `%LOCALAPPDATA%\vttvBox\vttvbox.db` en Windows, `~/Library/Application Support/vttvBox/vttvbox.db` en macOS y `$XDG_DATA_HOME/vttvBox/vttvbox.db` (o `~/.local/share/vttvBox/vttvbox.db`) en el resto.
- Tabla `addons (manifest_url TEXT PRIMARY KEY, name TEXT)`, en orden de inserción. Volver a agregar la misma dirección actualiza el nombre y conserva la posición.
- Dependencias añadidas, licencia leída con `cargo metadata` el 2026-12-19: `rusqlite` 0.44.0 (MIT), `libsqlite3-sys` 0.41.0 (MIT; el código de SQLite que compila es de dominio público), `hashlink` 0.12.3, `fallible-iterator` 0.3.0, `fallible-streaming-iterator` 0.1.9, `bitflags` 2.13.2 y `smallvec` 1.16.6 (MIT OR Apache-2.0), `foldhash` 0.2.0 (Zlib); para compilar, `pkg-config` 0.3.34 y `vcpkg` 0.2.15 (MIT OR Apache-2.0). `cargo deny check` pasa sin excepciones nuevas.
Consequences:
- Compilar SQLite añade tiempo a la primera compilación y necesita un compilador de C (en Windows, el de MSVC que ya exige `gpui`).
- La base de datos se crea en el primer arranque, con la lista vacía. No hay migraciones todavía: un cambio de esquema futuro las necesitará.
- Si el sistema no da ninguna de esas variables, la aplicación muestra un error en el panel de addons y sigue funcionando sin ellos.
Status: active

## AD-22: `stremio-core` de upstream, solo con su transporte HTTP de addons y un `Env` propio

Date: 2026-12-19
Context: AD-12 embebe `stremio-core` como cliente del protocolo de addons y deja por verificar su licencia, si upstream compila o hace falta el fork y si funciona solo con perfiles locales. HU-02 necesita leer el manifiesto de un addon a partir de su dirección. Comprobado el 2026-12-19 en un proyecto de prueba fuera del repositorio y después en el workspace:
- `stremio-core` no está publicado en crates.io (`cargo info` no lo encuentra). Se usa por git, revisión `5cddc90aa0a4ad28184422963a2aad42b63fe72c` (commit del 2026-12-17). Compila en Windows 11 con rustc 1.100.0, edición 2024, sin el fork que usa `stremio-native`.
- Licencia: el repositorio de `stremio-core` tiene un archivo de licencia MIT, pero su `Cargo.toml` no declara `license`. `cargo deny` deduce MIT del archivo para `stremio-core` y para `localsearch`, una dependencia por git del repositorio `Stremio/local-search` (rama `main`, `LICENSE` MIT). `stremio-derive` y `stremio-watched-bitfield` están en el mismo repositorio con `publish = false` y sin archivo de licencia propio, así que la regla `[licenses.private] ignore = true` de `deny.toml` los omite. Los cubre el MIT del repositorio. [inferido: no declaran licencia propia] El resto del árbol tiene licencias de AD-06 (`cargo deny check licenses` pasa).
- `stremio-core` depende de `stremio-official-addons` 2.1.2 (MIT), que incrusta con `include_bytes!` un JSON con los manifiestos y las direcciones de seis addons oficiales de Stremio. `Profile::default()` llena la lista de addons con ellos, y `constants.rs` fija direcciones de Stremio (el manifiesto de Cinemeta, `api.strem.io` y otras). Para vaciar esa lista hay que definir la variable de entorno `EMPTY_OFFICIAL_ADDONS=1`, y en edición 2024 eso exige `unsafe` (`std::env::set_var`).
- Perfiles locales: `Profile.auth` es `None` cuando no hay cuenta. Leído en el código, no verificado en ejecución. HU-02 no lo necesita porque no usa `Ctx`.
- `chrono`, que `stremio-core` exige en su trait `Env`, tiene el aviso RUSTSEC-2026-0543 (sin mantenimiento, sin versión segura). No es una vulnerabilidad.
Alternatives considered:
- A) Usar solo `AddonHTTPTransport::manifest()` con un `Env` propio (cliente `reqwest` bloqueante de AD-15) y sin `Ctx` ni `Profile`. La lista de addons la guarda `infra-store` (AD-21).
- B) Usar `Ctx` con su `Profile`. Rechazada: el perfil por defecto trae los addons oficiales (incumple CA-02.1 y RNF-02.1), vaciarlo exige `unsafe` fuera de `infra-player` y `Ctx` pide la configuración remota a `api.strem.io`.
- C) Mantener un fork sin `stremio-official-addons`. No se eligió: carga con el mantenimiento del fork sin necesidad mientras A no enlace esas direcciones.
- D) Un cliente propio del protocolo (plan de reserva de AD-02). No se eligió: AD-12 pide `stremio-core` y A funciona.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19, incluida la excepción temporal de `chrono`: se quita cuando `stremio-core` cambie de biblioteca de fechas y se reabre si aparece una vulnerabilidad real en `chrono`).
- El adaptador `StremioAddons` de `infra-addons` implementa el puerto `AddonSource`. Solo acepta direcciones `http://` o `https://` que terminan en `/manifest.json`, la forma que `stremio-core` necesita después para pedir recursos. El manifiesto se valida con el tipo `Manifest` de `stremio-core` (serde) y además debe tener nombre.
- Red: espera máxima total de 10 s por manifiesto, reintentos incluidos (RNF-04.1 con conexión estable); hasta tres intentos con backoff de 250 ms y 500 ms, solo ante errores de red, 5xx o 429; respuesta de 1 MiB como máximo. Los errores se reducen con `without_url()` y no se registra ninguna dirección de addon, porque pueden llevar credenciales.
- El `Env` no implementa almacenamiento (devuelve `StorageUnavailable`), no envía analítica y no registra los mensajes de `stremio-core`.
- `deny.toml`: `allow-git` para `Stremio/stremio-core` y `Stremio/local-search`, e `ignore` de RUSTSEC-2026-0543 con su motivo. La excepción del aviso es lo que más conviene revisar al aprobar.
- Dependencias añadidas: `stremio-core` (git, MIT) y, como dependencias directas porque las pide el trait `Env`, `chrono` 0.4, `futures` 0.3 (`executor`), `http` 1 y `url` 2 (MIT OR Apache-2.0), que ya venían con `stremio-core`.
Consequences:
- La fuente de la dependencia (en la caché de cargo, fuera del repositorio) contiene direcciones de addons. El repositorio no las contiene (CA-02.2), y el binario no las incluye mientras solo se use `manifest()`. Verificado el 2026-12-19 en `target/release/vttvbox.exe` compilado en `b5071fd`: no contiene `strem.io`, `stremio.com` ni ninguno de los seis hosts de `addons.json`, ni el puerto `11470` del servidor de streaming.
- `resource()`, que HU-03 necesitará para pedir streams, usa `CINEMETA_URL`. HU-03 debe repetir la búsqueda en el binario; si la dirección de Cinemeta queda enlazada, choca con RNF-02.1 y el usuario decide entre aceptarlo, un fork (C) o un cliente propio (D).
- RNF-04.1 pide además entre 30 y 60 s con conexiones lentas. Aquí la espera es siempre de 10 s: distinguir la velocidad de la conexión queda para HU-03 (CA-03.6).
- `localsearch` sigue una rama en upstream. `Cargo.lock` fija su commit, pero un `cargo update` puede moverlo.
- Conflicto con `AGENTS.md` §5, que pide mantenimiento activo a toda dependencia nueva: `chrono` entra como dependencia directa (la firma `Env::now()` lo exige) y tiene el aviso RUSTSEC-2026-0543 de falta de mantenimiento. `cargo deny check` solo pasa con el `ignore` propuesto. Lo decide el usuario:
  - Aceptar la excepción mientras `stremio-core` use `chrono`. Costo: ninguno inmediato; queda una dependencia sin correcciones futuras, sin vulnerabilidad conocida hoy.
  - Un fork de `stremio-core` que cambie `chrono` por `jiff` o `time`. Costo: tocar el trait `Env` y los tipos de fecha de todo `stremio-core` y mantener el fork.
  - Un cliente propio del protocolo (D). Costo: reescribir el transporte y los tipos de addon; contradice AD-12.
- `rustsec/audit-check` del CI no lee `deny.toml`. Por defecto informa los avisos `unmaintained` sin fallar. [inferido: no se ejecutó la acción; si fallara, haría falta el mismo `ignore` en `.cargo/audit.toml`]
Status: active

## AD-23: Streams de una película con el id de IMDb de TMDB y una petición propia, sin `resource()` de `stremio-core`

Date: 2026-12-19
Context: HU-03 pide a cada addon instalado los streams de una película con `/stream/movie/<id>.json` (RF-04.1). Los addons entienden el identificador de IMDb (`tt0111161`), y TMDB identifica sus películas con otro número. AD-22 dejó por verificar si `resource()` de `stremio-core` enlaza la dirección de Cinemeta. Leído en el código de la revisión fijada (`src/addon_transport/http_transport/http_transport.rs`), `resource()` referencia `CINEMETA_URL`, y `ResourceResponse` arrastra `MetaItem`, que también la referencia (`src/types/resource/meta_item.rs`). Que usarla enlazaría esa dirección es una inferencia por lectura: no se compiló esa variante.
Alternatives considered:
- A) Una petición propia a `<ruta del manifiesto>/stream/movie/<imdb>.json` con el cliente HTTP de AD-15, y un tipo `serde` mínimo para la respuesta, bajo un puerto nuevo `StreamProvider` en `application`. El id de IMDb sale de `GET /movie/{id}/external_ids` de TMDB.
- B) `AddonHTTPTransport::resource()` y buscar Cinemeta en el binario. Descartada sin probar: el código la referencia, y además `Env::fetch` es una función sin estado y no admite una espera distinta por llamada, que RNF-04.1 necesita.
- C) Un fork de `stremio-core` sin esas referencias. Ya descartada en AD-22 (C): carga con el mantenimiento sin necesidad mientras A funcione.
- D) Un cliente propio de todo el protocolo (AD-22 D). Contradice AD-12.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19).
- `Title` gana el `id` de TMDB. `MetadataProvider::imdb_id` lo convierte; el valor debe cumplir `tt` más 7 a 10 dígitos, porque va dentro de una ruta de addon. Sin id de IMDb, la vista muestra un mensaje y no consulta a ningún addon.
- `StremioAddons` implementa `StreamProvider`. La dirección se arma sobre la del manifiesto, conservando lo que haya antes de `manifest.json` en la ruta, con el id como segmento de ruta codificado. Se reutilizan `get_with_retries` (reintentos con backoff, límite de 1 MiB, errores sin la dirección) y el timeout, ahora con la espera como parámetro.
- La respuesta se deserializa con un `struct` propio (`url`, `name`, `description` o `title`). Los streams sin `url` (torrents, YouTube, enlaces externos) no se ofrecen: necesitan el módulo opcional de AD-12. Tampoco los que no sean `http` o `https`, porque mpv abre también `file://`, `edl://` y otros.
- `ListStreams` consulta a todos los addons a la vez (`std::thread::scope`), para que uno lento no sume su espera a la de los demás, y el fallo o el tiempo agotado de uno se muestra por separado sin ocultar los streams de otro.
- Verificado el 2026-12-19 en `target/release/vttvbox.exe` compilado en `9567989`: no contiene `strem.io`, `stremio.com`, `stremio.net`, `cinemeta`, ninguno de los hosts de `addons.json` ni el puerto `11470`.
Consequences:
- No se consulta el manifiesto para saber si el addon ofrece `stream` para `movie`. Un addon que no lo ofrece responde 404 y aparece como error en la lista de cada película. Mejora posible: guardar `resources` y `types` al instalar el addon y filtrar.
- Solo películas. Las series necesitan un id con temporada y episodio y quedan para otra historia.
- Cada addon instalado recibe el id de IMDb de la película que el usuario abre. Es inherente al protocolo, y los términos de uso deberían decirlo.
- Es un paso parcial hacia la alternativa D de AD-22 (cliente propio del protocolo): el manifiesto sigue pasando por `AddonHTTPTransport` de `stremio-core`, pero los streams y el id ya no. Quien apruebe esta decisión acepta que el protocolo de addons quede repartido entre `stremio-core` y código propio.
- Los subtítulos que traen los streams se ignoran (HU-05).
- La dirección de un stream es dato de un tercero: se valida antes de pasarla al reproductor y nunca se registra ni se muestra.
Status: active

## AD-24: Reproductor sobre libmpv cargado en ejecución, con dibujo por software sincronizado con mpv

Date: 2026-12-19
Context: HU-03 necesita reproducir HLS, MKV y MP4 con imagen y sonido dentro de GPUI (RF-05.1). AD-11 eligió libmpv, enlazado dinámicamente y dibujado en una textura de GPUI, y dejó para el producto sincronizar el dibujo con el aviso de mpv y no con un temporizador. `libmpv-2.dll` es un binario de terceros que no se versiona.
Alternatives considered:
- A) Un puerto `Player` en `application` y un adaptador `MpvPlayer` en `infra-player` que carga la biblioteca con `libloading` desde una ruta, con un hilo propio para mpv, dibujo por software y aviso de fotograma por callback.
- B) Enlazar `libmpv` en tiempo de compilación con una biblioteca de importación. Rechazada: la compilación fallaría sin la DLL, también en el CI, y la LGPL pide que se pueda reemplazar sin recompilar.
- C) Un crate con bindings ya hechos (`libmpv`, `libmpv2`). No se evaluó su licencia ni su mantenimiento: las funciones que se usan son unas quince y caben en un módulo.
- D) Dibujo por GPU (OpenGL o D3D11). Queda como optimización posterior, como dice AD-11.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-19).
- Puerto: `Player` con `load`, `set_paused`, `stop`, `info`, `take_frame` y `on_frame`. No conoce GPUI ni libmpv. Los fotogramas son BGRA opacos y solo se guarda el último, sin cola.
- Backend: un hilo crea mpv y hace todas las llamadas. Los callbacks de mpv (`mpv_render_context_set_update_callback` y `mpv_set_wakeup_callback`) solo despiertan al hilo, que llama a `mpv_render_context_update` y dibuja con `mpv_render_context_render` en un búfer de 960x540, `bgr0`. La interfaz dibuja cuando el reproductor avisa. El video se escala dentro de ese tamaño. Tamaño fijo por ahora.
- Todo el `unsafe` está en `crates/infra-player/src/api.rs`, cada bloque con su `// SAFETY:`. `ui-gpui` no tiene ninguno. `Core` no es `Send`, así que el compilador impide llamar a mpv desde otro hilo.
- GPUI: cada fotograma es un `RenderImage`, y el anterior se retira del atlas con `Window::drop_image`. Medido el 2026-12-19 sobre `9567989`: tres muestras separadas 10 s durante un HLS de 30 s dieron 157, 157 y 148 MB. En una corrida anterior sobre `0e0ee1a`, con la ventana abierta más tiempo y tres reproducciones, la memoria se mantuvo en 448 a 452 MB; la diferencia entre corridas no se investigó, y en ambas no creció.
- Dónde está la biblioteca: la ruta de la variable `VTTVBOX_LIBMPV` si existe, y si no, `libmpv-2.dll` junto a `vttvbox.exe`. Nunca se busca por nombre, para que Windows no cargue una copia del directorio actual o de `PATH`. Si falta o no carga, la aplicación sigue y el error aparece al elegir un stream, con la ruta que se probó.
- En desarrollo: se obtiene como dice `experiments/spikes/README.md` (queda en `experiments/spikes/vendor/`, que `.gitignore` excluye) y se copia a `target/<perfil>/`, o se apunta con `VTTVBOX_LIBMPV`. `cargo run` no la copia (sustituido por AD-85). Cómo la trae un instalador queda para cuando haya distribución, junto con el aviso de licencia que pide AD-11.
- Opciones de mpv fijas: `config=no`, `load-scripts=no`, `ytdl=no`, `terminal=no`, `input-default-bindings=no`, `osc=no`, `hwdec=no`, `vo=libmpv`, y una lista blanca de protocolos para el demuxer de ffmpeg (`http,https,tcp,tls,crypto,data`), para que una lista HLS no pueda abrir `file://`. HLS reproduce con esa lista; que bloquee `file://` no se probó. El audio usa la salida por defecto de mpv (`wasapi` en Windows).
- Solo se aceptan direcciones `http` y `https`.
- Dependencias, licencia leída con `cargo metadata` el 2026-12-19. Las tres ya estaban en `Cargo.lock` por `gpui`, con la misma versión, y `cargo deny check` pasa sin excepciones nuevas: `libloading` 0.8.9 (ISC, en `infra-player`), `image` 0.25.10 (MIT OR Apache-2.0, sin opciones por defecto, en `ui-gpui` para `Frame` y `RgbaImage`) y `smallvec` 1.16.6 (MIT OR Apache-2.0, en `ui-gpui` para `RenderImage::new`). `futures` pasa también a `ui-gpui` para el canal de avisos.
Consequences:
- Dibujo por software a 960x540: el rendimiento y la calidad en videos grandes no se midieron. Sí se observaron unos 30 fotogramas por segundo con los medios de prueba de 854x480 en un i5-10300H (894 de unos 900 fotogramas en una reproducción completa de 30 s). El uso de CPU no se midió.
- **Actualización (2026-12-21).** `hwdec=no` y el búfer de 960x540 se sustituyen por `hwdec=auto-copy-safe` y 1920x1080 (AD-72).
- La interfaz usa un temporizador de 400 ms solo para refrescar el texto de estado (posición, audio), no para dibujar.
- Sin verificar: la vía por GPU, libmpv en Linux y macOS (los nombres de archivo `libmpv.so.2` y `libmpv.2.dylib` son una suposición), y la licencia de `libuavs3d` dentro de la DLL (AD-11).
- El sonido se comprobó por propiedades de mpv, no por oído (ver `docs/04-calidad.md`).
- `cargo test` no necesita la DLL. Las pruebas con libmpv real se ejecutan según la [configuración del addon de prueba](../../../experiments/test-addon/README.md#pruebas-con-libmpv-real).
Status: active

## AD-25: Distinguir una conexión lenta de una estable para la espera a un addon

Date: 2026-12-19
Context: RNF-04.1 pide esperar como máximo 10 s con más de 15 Mbps estables, y entre 30 y 60 s con 15 Mbps o menos o con caídas (CA-03.5 y CA-03.6). Hace falta algo que clasifique la conexión. Un addon lento no envía bytes mientras espera, así que la señal no puede salir de su respuesta.
Alternatives considered:
- A) Medir un tamaño fijo de descarga contra el servidor de imágenes de TMDB, que la aplicación ya contacta: leer hasta 1 MiB de un póster en tamaño `original` y calcular los Mbps. Se mide al arrancar y se repite al abrir una película. Es automática y se puede observar contra un servidor local con ancho de banda limitado. Mide el camino a TMDB, no el camino al addon, y cuesta hasta 1 MiB de datos por medición. Las caídas no quedan cubiertas.
- B) Un ajuste que el usuario cambia a mano (una opción de conexión limitada). Es lo más simple y observable, pero el texto de RNF-04.1 y de CA-03.6 habla de la conexión y no de una opción, así que no lo cumple a la letra.
- C) Aprender de los resultados anteriores: si una consulta a un addon agota los 10 s, la siguiente espera 45 s. Cubre las caídas, pero la primera consulta ya habría fallado y el criterio exige esperar más desde el principio.
Decision: propuesta del asistente, aprobada por el usuario el 2026-12-19: A, con C como complemento para las caídas. Implementada después en `c0860f6` (ver estado de implementación abajo).
- Estado histórico al aprobar la decisión (2026-12-19): existían `Connection` (10 s estable, 45 s lenta), la espera parametrizada del puerto y pruebas automáticas de timeout; aún no existía la clasificación. CA-03.6 no se había observado.
- Implementación en `c0860f6`: `ConnectionMonitor` y `LinkProbe` en `application`; el adaptador de metadatos mide hasta 1 MiB de un póster de TMDB y devuelve bytes/tiempo. Se mide al arrancar y otra vez al abrir una película. Con 256 KiB o más se calcula Mbps; `<= 15 Mbps` es `Slow`, más de 15 es `Stable`. Si no se puede medir (error, póster ausente o menos de 256 KiB), se asume `Stable`. Una consulta a addons que agota su espera marca la siguiente como `Slow`; una consulta limpia borra esa marca. El puerto de addons recibe un máximo de 10 s (`Stable`) o 45 s (`Slow`, punto medio de RNF-04.1), reintentos incluidos.
- Esto implementa la decisión, pero no observa por sí solo CA-03.5 ni CA-03.6: los resultados de medición y de espera necesitan comprobación visible bajo las condiciones de cada criterio.
Consequences: cada medición consume hasta 1 MiB del póster de TMDB y mide el camino a TMDB, no al addon. La clasificación inicial sin medida asume conexión estable; las caídas solo se reconocen después de un timeout del addon.

Implementation: implementada en `c0860f6`; falta observación de CA-03.5 y CA-03.6 con las condiciones de los criterios.
Status: active

Corrección (2026-12-21): la aplicación medía de 33 a 41 Mbps en un enlace de cientos. Una sola descarga de 1 MiB termina dentro del arranque lento de TCP. Ahora se pide el primer MiB del póster (cabecera `Range`) hasta tres veces por la misma conexión y vale la descarga más rápida; pasado 1 s no se repite, así que una conexión lenta gasta lo mismo que antes y una rápida hasta 3 MiB. Medido con el código de la aplicación contra TMDB, conexión nueva, cuatro veces: antes 34 a 38 Mbps, después 355 a 619 Mbps; una descarga sostenida de 50 MB desde otro servidor dio en el mismo equipo de 545 a 797 Mbps. La clasificación sigue igual (`<= 15 Mbps` es `Slow`).

## AD-26: Las capturas de evidencia se versionan sin recortar

Date: 2026-12-19
Context: algunas capturas de HU-01 y HU-03 en `evidencia/` muestran pósters y títulos de películas comerciales sacados de TMDB, y en HU-03 junto al botón "Reproducir" de un stream sintético de prueba. `AGENTS.md` §6 pide que ni la documentación ni las capturas promocionen contenido protegido ni su obtención sin autorización.
Alternatives considered:
- A) Versionarlas tal cual. Los títulos son metadatos públicos de TMDB y los streams mostrados son medios sintéticos propios, no contenido protegido.
- B) Recortarlas o taparlas para que no se vean títulos comerciales. Propuesta del asistente, no elegida por el usuario.
Decision: A (decisión del usuario, 2026-12-19).
Consequences: el repositorio es privado y la documentación es interna. Antes de hacerlo público o de usar capturas fuera del repositorio (marketing, README), se revisan contra `AGENTS.md` §6, porque una captura con un título comercial junto a "Reproducir" puede leerse como promoción aunque el stream sea sintético.
Status: superseded by AD-138

## AD-27: Número sin decisión registrada

Date: 2026-12-24
Context: la numeración salta de AD-26 a AD-30. Ningún documento, commit ni comentario del código dice qué decidía AD-27.
Alternatives considered: no se conocen.
Decision: el número queda reservado y no se reutiliza.
Consequences: ninguna sobre el código.
Status: sin contenido

## AD-28: Subtítulos que ofrece cada stream (reconstruida)

Date: 2026-12-24 (reconstrucción; el código es del 2026-12-19)
Context: el código cita AD-28 y su texto nunca se registró. Esto se deduce de `c0860f6`, `ffcf423` y `crates/infra-addons/src/lib.rs`. Un subtítulo externo que tardaba 8 s impedía a mpv mostrar el vídeo.
Alternatives considered: no se registraron.
Decision: [inferido] se ofrecen los subtítulos que trae cada stream, 30 como máximo. La aplicación los descarga con tiempo de espera, límite de 1 MiB y reintentos mientras el vídeo ya se reproduce, y los entrega a mpv como texto.
Consequences: [inferido] un addon no puede llenar la interfaz ni retener la reproducción. AD-126 la complementa con los subtítulos que se piden a los addons.
Status: active (reconstruida; confirmada por el usuario el 2026-12-24)

## AD-29: Servidor de imágenes configurable para medir la conexión (reconstruida)

Date: 2026-12-24 (reconstrucción; el código es del 2026-12-19)
Context: el código cita AD-29 junto a AD-25 y su texto nunca se registró. Esto se deduce del comentario de `IMAGE_BASE_VAR` en `crates/infra-meta/src/lib.rs`.
Alternatives considered: no se registraron.
Decision: [inferido] la variable `TMDB_IMAGE_BASE` cambia el servidor de imágenes, para observar la medición de la conexión contra un servidor local de ancho de banda limitado.
Consequences: [inferido] sin la variable se usa el servidor de TMDB.
Status: active (reconstruida; confirmada por el usuario el 2026-12-24)

## AD-30: Compilación de desarrollo sin información de depuración completa y con el enlazador LLD

Date: 2026-12-20
Context: el usuario pidió que compilar tarde menos en su equipo (Intel i3-10110U, 2 núcleos, 3,8 GB de RAM, Windows). Medido el 2026-12-20 con el perfil `dev` por defecto: tocar solo `crates/ui-gpui/src/main.rs` y compilar tardó 2 min 52 s (170 s en la unidad `vttvbox`), y tocar `crates/domain/src/lib.rs`, 3 min 14 s. El ejecutable pesaba 45 MB y su `vttvbox.pdb`, 393 MB: casi todo el tiempo se va en generar y enlazar información de depuración completa de `gpui` y del resto de dependencias con `link.exe` y poca memoria.
Alternatives considered:
- A) En `Cargo.toml`, `[profile.dev] debug = "line-tables-only"` y `[profile.dev.package."*"] debug = false`, y en `.cargo/config.toml` el enlazador `rust-lld.exe` para `x86_64-pc-windows-msvc`, que viene con la toolchain de Rust y no es una dependencia nueva. Los backtraces siguen mostrando archivo y línea del código propio. Se pierde inspeccionar variables con un depurador, y en las dependencias también las líneas.
- B) Solo cambiar el enlazador. Menos ganancia: la información de depuración se sigue generando y escribiendo.
- C) Optimizar las dependencias en `dev` (`opt-level` mayor en `profile.dev.package."*"`). Acelera la aplicación en ejecución, pero alarga cada compilación desde cero; no responde a lo pedido.
- D) Cambios fuera del repositorio que decide cada persona: excluir `target` y `%USERPROFILE%\.cargo` del análisis en tiempo real de Microsoft Defender, o usar una Dev Drive. Requieren permisos de administrador.
Decision: propuesta del asistente, aprobada por el usuario el 2026-12-20: A, con D recomendada como paso aparte de cada persona.
Consequences: el primer `cargo build` tras el cambio recompila todo una vez. Quien necesite depurar con variables puede volver a `debug = true` en local sin commitearlo. El CI de Windows usa la misma toolchain y por tanto el mismo enlazador; si `rust-lld` falla con alguna dependencia, se revierte `.cargo/config.toml` sin tocar el perfil.
Medidas con A en el mismo equipo (2026-12-20): la recompilación completa tardó 19 min 38 s; tocar `main.rs`, 2 min 9 s (antes 2 min 52 s); tocar `domain`, 2 min 14 s (antes 3 min 14 s). El `.pdb` bajó de 393 MB a 47 MB y el ejecutable de 45 MB a 40 MB. `cargo check` tras tocar `main.rs` tarda 6 s: el resto del tiempo es generación de código y enlace del binario, que concentra las instancias genéricas de `gpui` y con 2 núcleos apenas se paraleliza.
Status: active

## Fuentes consultadas (2026-12-18)

- Documentación y código de `stremio-core` (README y `src/runtime/env.rs`), repositorio en GitHub.
- Documentación de Microsoft sobre `MediaPlaybackItem`, pistas de audio y `TimedTextSource` en reproducción de medios de Windows.
- Archivo `Copyright` del repositorio de mpv: licencia GPL por defecto, LGPL-2.1+ en una compilación sin archivos GPL.
- Repositorio del cliente `stremio-native` en GitHub (README, `Cargo.toml`): licencia GPL-3.0, interfaz Slint, `stremio-core` en un fork por git, `stream-server` embebido, reproducción con mpv.
- Repositorio `stremio-native/stream-server` en GitHub (descripción, licencia y estructura): motor de streaming de torrents.
- Resultados de búsqueda sobre GPUI: licencia Apache-2.0, soporte de Windows, macOS y Linux, iOS experimental, sin evidencia de Android, y reproductor de video con GStreamer.
- Resultados de búsqueda sobre Rust y WinUI 3: soporte oficial de Rust vía `windows-rs`, XAML en Rust cubierto por crates de la comunidad con cobertura parcial.

## AD-85: La compilación descarga libmpv si falta

Date: 2026-12-21
Context: libmpv se copiaba a mano a `target/<perfil>/` (AD-24), así que cada `cargo clean` o clon nuevo dejaba la aplicación sin video. El usuario pidió que en Windows y en Linux se descargue sola si no está. La compilación que se usaba, de `zhongfly/mpv-winbuild`, se borra de GitHub a los 30 días.
Alternatives considered:
- A) `crates/ui-gpui/build.rs` descarga un archivo fijado por SHA-256 y deja la biblioteca junto al ejecutable.
- B) Versionar el binario en el repositorio. Rechazada: el usuario prefiere la descarga, y suma unos 40 MB al historial para siempre.
- C) Descargar al abrir la aplicación. Rechazada: el programa distribuido bajaría y ejecutaría código por su cuenta.
- D) En Linux, usar la del sistema. Rechazada: instalarla pide permisos de administrador, así que no puede ser automática.
Decision: A.
- Origen: `flow-vid/flowvid-libmpv-desktop`, con publicaciones inmutables, para Windows y Linux x86_64. Declara mpv con `-Dgpl=false` y FFmpeg sin componentes GPL, como pide AD-11. Es un proyecto pequeño y no oficial: el SHA-256 asegura que el archivo no cambia, no que quien lo compiló sea de confianza.
- Usa `curl` y `tar` del sistema (Windows 10 o posterior los trae) y `sha2`, que ya estaba en `Cargo.lock`, para comprobar el archivo antes de extraerlo.
- Si la biblioteca ya está, no se toca. Para pasar a otra versión fijada hay que borrarla y compilar.
- Sin red, la compilación avisa y sigue, para que las pruebas y el CI no dependan de la descarga.
Consequences:
- La primera compilación de cada perfil baja 26 MB en Windows o 14 MB en Linux.
- Si el proyecto de origen desaparece, hay que fijar otro en `build.rs`. `VTTVBOX_LIBMPV` sigue sirviendo.
- Otras arquitecturas y macOS siguen a mano. No se probó en Linux, por indicación del usuario.
- El instalador sigue pendiente: tendrá que llevar la biblioteca y su aviso de licencia (AD-24).
Status: active

## AD-165: Una libmpv sin Lua se acepta

Date: 2026-12-25
Context: la libmpv que descarga la compilación en Linux (AD-85) está compilada sin Lua. No conoce las opciones `ytdl` ni `osc`, y al fijarlas el reproductor no arrancaba (CA-03.7).
Alternatives considered:
- A) Ignorar «opción desconocida» solo en `ytdl` y `osc`, que sin Lua no existen.
- B) Quitar las dos opciones. Rechazada: con una libmpv con Lua quedarían activas.
- C) Usar la libmpv del sistema. Rechazada en AD-85: no se puede instalar sola.
Decision: A.
Consequences:
- Cualquier otro error, y «opción desconocida» en cualquier otra opción, sigue impidiendo arrancar.
- Las pruebas que manejan el mando se compilan solo en Windows, como el mando. En Linux se pierde también lo que algunas de ellas comprobaban con teclado y ratón.
- Pendiente de respuesta del usuario: un cambio local, sin confirmar, busca la libmpv del sistema en Linux cuando no hay una junto al ejecutable. Contradice la alternativa D de AD-85.
Status: active

## AD-166: El medio se declara abierto con sus pistas ya leídas

Date: 2026-12-25
Context: las pistas leídas durante la carga podían estar a medias, y `FileLoaded` cambiaba el estado antes de volver a leerlas. La interfaz decide una sola vez el aviso de idioma (CA-64.7) y podía hacerlo sin la pista que faltaba. En Linux, `starts_in_the_language_of_the_profile` falló 7 de 40 veces con la libmpv descargada y 2 de 40 con la del sistema.
Alternatives considered:
- A) Publicar el estado y las pistas juntos al recibir `FileLoaded`.
- B) Que la interfaz espere a la segunda lectura. Rechazada: deja el fallo en el puerto y depende del intervalo de lectura.
- C) Cambiar la prueba para que espere las tres pistas. Rechazada: oculta el fallo.
Decision: A.
Consequences:
- Vale para todos los sistemas, también Windows.
- Con A, la misma prueba pasó 60 de 60 veces con cada biblioteca.
Status: active

## AD-167: GPUI se compila con Wayland y X11

Date: 2026-12-25
Context: `gpui_platform` no activa ningún sistema de ventanas en Linux por defecto. La aplicación compilaba y el proceso quedaba en marcha sin ventana ni error.
Alternatives considered:
- A) Activar las features `wayland` y `x11`.
- B) Solo `wayland`. Rechazada: dejaría sin ventana las sesiones de X11.
Decision: A.
Consequences:
- Las dos features solo llegan a `gpui_platform_linux`: Windows y macOS compilan lo mismo que antes.
- `Cargo.lock` suma las bibliotecas de Wayland, X11 y accesibilidad de Linux.
- Observado en niri (Wayland). X11 sin observar.
Status: active
