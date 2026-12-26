> Estado: aprobado
> Última actualización: 2026-12-24
> Modo: new-project

# Alcance

## Dentro del alcance

Objetivo del proyecto:

- Una aplicación de escritorio que reúne películas y series de distintos proveedores mediante addons externos. El primer objetivo funcional es Windows. El objetivo a largo plazo es que funcione en cualquier sistema operativo, incluidos los dispositivos móviles.
- Reproducción flexible de la mayoría de los formatos de video, con HLS, MKV y MP4 como ejemplos de referencia.
- Carga de addons y de subtítulos con el motor de Stremio en Rust: `stremio-core` embebido, y un motor de torrents integrado en el mismo proceso, apagado por defecto, que se activa con el consentimiento del usuario (AD-34).
- Interfaz en GPUI como interfaz principal, para llegar a todos los dispositivos que sea posible.
- Metadatos de películas y series desde TMDB (AD-168).
- Portadas e imágenes de catálogo guardadas en el dispositivo, con tope de espacio y caducidad (AD-84), y el último Inicio (AD-112).
- Perfiles locales sin inicio de sesión.
- Proveedores de contenido adicionales, que se agregan más adelante como addons de terceros instalados por el usuario.

Primera prueba (primer corte, el único que se documenta con detalle por ahora):

- Una interfaz básica con una lista de películas y una lista de series, con título, póster y sinopsis tomados de TMDB.
- Seleccionar una película de la lista y cargarla para reproducirla a partir de un stream de un addon instalado por el usuario.
- Elegir la pista de audio y los subtítulos durante la reproducción de esa película.
- Mostrar un aviso, antes de agregar un addon, de que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo responsabilidad del usuario.

Cortes siguientes (aprobados por el usuario el 2026-12-20):

- `series-por-episodios`: elegir temporada y episodio de una serie y reproducirlo (RF-08).
- `streams-por-torrent`: activar y apagar el motor de torrents integrado y reproducir streams de torrent (RF-11, AD-34). Va después de `series-por-episodios`.

Corte `interfaz-adaptativa` (el usuario aprobó la dirección de diseño el 2026-12-20; los requisitos y las historias están en `docs/features/interfaz-adaptativa/`):

- Las 12 pantallas aprobadas: 01 Inicio, 02 ficha de película, 03 elegir fuente, 04 reproductor, 05 audio y subtítulos, 06 serie con episodios, 07 catálogo, 08 búsqueda para televisión, 09 biblioteca y colecciones, 10 perfiles locales, 11 configuración y 12 addons con aviso previo.
- Navegación adaptativa: lateral en escritorio y superior en televisión, con teclado, ratón y mando igual de importantes (RF-13, RF-14).
- Aspecto sin degradados genéricos, brillos, halos ni manchas decorativas (los degradados sobrios y con función se permiten, AD-38): fondos generales sólidos y neutros; se conservan paneles de cristal translúcido y controles superpuestos al video, con velo uniforme local para legibilidad. El blur local queda pendiente de verificar (RNF-08).
- Las imágenes de diseño son referencias y no una especificación literal. Cada elemento que no declaró el usuario queda marcado como `derivado` o `propuesta` en los requisitos, y las propuestas no se implementan sin aprobación. Se aprobó C-2 (atribución discreta a TMDB en Inicio); C-1 (sinopsis al enfocar o pasar el ratón) se aprobó y el usuario la revirtió el 2026-12-21; “Acerca de” sigue como propuesta.
- "Mi biblioteca" es la biblioteca del perfil (favoritos, pendientes, historial y colecciones). No es la biblioteca de archivos locales de las ideas no elegidas.

Alcance aprobado (2026-12-24; `docs/features/addons-completos/`; surgió de la prueba con addons externos del usuario): catálogos de los addons instalados (RF-24, HU-35), subtítulos pedidos a los addons (RF-25, HU-36, posible revisión de AD-28), pedir a cada addon solo lo que declara (RF-26, HU-37), identificadores que no son de IMDb (RF-27, HU-38) y aviso de streams descartados (RF-28, HU-39). HU-35 a HU-37 ya están hechas; HU-38 y HU-39 esperan la orden de empezar.

Alcance implementado por encargo del usuario y aprobado el 2026-12-24: separar datos y caché en Linux y macOS (HU-96, `docs/features/carpetas-de-cada-sistema/`), modo portable (RF-30, HU-97 y HU-98, `docs/features/modo-portable/`), y ver y elegir dónde se guardan los archivos (RF-31, HU-99 y HU-100, `docs/features/ubicacion-de-los-archivos/`).

Alcance pedido el 2026-12-24: espacio para imágenes dentro de Almacenamiento (HU-103, `docs/features/ubicacion-de-los-archivos/`), hasta 10 perfiles con eliminación a la vista y avatares animados (HU-104 y HU-105, `docs/features/perfiles-de-la-casa/`), el de la barra siempre animado y con un ajuste en la sección Rendimiento (HU-107), y un selector visual de proveedor (HU-106, `docs/features/proveedor-de-metadatos/`).

Alcance pedido el 2026-12-24: probar las primeras fuentes de la lista y apartar las que no responden, apagado por defecto (RF-35, HU-122, `docs/features/prueba-de-fuentes/`). El 2026-12-26 se añadió elegir adónde van las que no responden (HU-124).

Aprobado el 2026-12-24 y todavía sin hacer: medir y reducir lo que gasta dibujar la interfaz (HU-110 a HU-114, `docs/features/optimizacion-del-dibujo/`), y ver el vídeo con la mejor calidad que permita cada equipo y sistema (HU-115 a HU-118 y tres cortes posteriores, `docs/features/calidad-de-video/`).

- Aprobado y todavía sin hacer (2026-12-24): tráiler (RF-20), ajuste de subtítulos (RF-21), búsquedas recientes y búsqueda de personas (RF-22), cambio automático de modo (RF-23), reducir movimiento (RNF-12), preferencias de subtítulos por defecto (las de audio se aprobaron el 2026-12-22, HU-58 y HU-59; salvo el idioma de audio del perfil, HU-64) (HU-29 a HU-34).

Corte `omitir-intros`, pedido y aprobado por el usuario el 2026-12-24: un botón para saltar la intro de películas y episodios, con los tiempos de TheIntroDB (RF-32, HU-101 y HU-102, `docs/features/omitir-intros/`).

## Fuera del alcance

- **Elementos de los mockups que nadie ha pedido** (2026-12-20): idioma de la interfaz, filtros avanzados y órdenes del catálogo distintos de "Más populares", avatares con imagen propia o incluida, el engranaje de ajustes del reproductor y la sección “Acerca de” en Configuración.
- **Reproducción de series por episodios en la primera prueba.** La interfaz las lista, pero la prueba de reproducción es con una película. Se aborda en un corte posterior.
- **Proveedores de contenido adicionales en la primera prueba.** Se agregan después, como addons de terceros instalados por el usuario.
- **Addons preinstalados o listas de addons.** La aplicación se distribuye sin ninguno. Es una regla legal de neutralidad registrada en `AGENTS.md`.
- **Alojar, cachear en servidores propios o hacer proxy de streams de terceros.** Mantiene la posición de intermediario pasivo.
- **Cuentas de usuario con inicio de sesión y servidor propio.** Solo hay perfiles locales (decidido por el usuario, 2026-12-18).
- **IMDb como proveedor de metadatos.** Se usa su identificador para las fuentes.
- **Funcionamiento verificado en sistemas distintos de Windows en la primera prueba.** El objetivo multiplataforma es a largo plazo (2026-12-18). GPUI no tiene soporte de Android confirmado, por lo que el objetivo móvil queda en riesgo (AD-10).
- **Incluir, distribuir o preconfigurar addons, o integraciones propias con sitios de contenido.** La aplicación es compatible con ellos, pero el usuario los instala bajo su propia responsabilidad (decisión AD-09, 2026-12-18).
- **Servidor de streaming en la primera prueba.** Es un módulo opcional y la primera prueba usa streams que no lo necesitan. Se verifica en un corte posterior (RF-11).
- **Activar el motor de torrents por defecto.** Viene integrado pero apagado en una instalación nueva (AD-34, 2026-12-20; antes, AD-12 lo dejaba fuera de la instalación).
- **Reproducir contenido o mostrar nombres de proveedores que el usuario no instaló.** Los nombres de addons de los mockups (Cine Norte, Luz Films, Archivo Sur) son de ejemplo y no se distribuyen (RNF-02).
- **Ideas ofrecidas y no elegidas todavía** (fuera del primer corte, 2026-12-18): sincronización con Trakt, Chromecast o DLNA, biblioteca local y Jellyfin o Plex como proveedores.

- **Omitir resúmenes y créditos, saltar la intro sin pulsar nada y enviar tiempos a TheIntroDB** (2026-12-24): no se pidieron en el corte `omitir-intros`.

## Supuestos

Cada uno es un riesgo hasta confirmarse.

- El usuario instala por su cuenta al menos un addon que entrega streams para probar la reproducción.
- La aplicación necesita conexión a internet para metadatos y streams; sin ella solo se ve el último Inicio guardado (AD-112).
- "Pista" significa pista de audio. [inferido]
- La primera prueba es un prototipo de desarrollo y no se distribuye públicamente. Confirmado por el usuario el 2026-12-20: por ahora el código es solo para uso personal (AD-31).
- Existe un acuerdo de uso de la API de TMDB compatible con un proyecto que será público. [inferido, por verificar]
- El mando funciona con un mando de disposición estándar (tipo Xbox) en Windows. GPUI no ofrece soporte de mando confirmado: hay que verificarlo y puede requerir una dependencia nueva con decisión registrada. [inferido, por verificar] Ajuste (2026-12-21): el mando se lee con WinMM y XInput fuera de GPUI (AD-41), implementado y a la espera de M1 con mando físico.
- Los datos opcionales (duración, géneros, reparto, similares, resolución, idiomas) se muestran solo si TMDB, el addon o el stream los entregan. [inferido]
- Los addons son de toda la instalación y no de cada perfil, como hasta ahora (HU-02). [inferido, por confirmar]

Confirmado por el usuario el 2026-12-18: no hay cuentas, solo perfiles locales sin inicio de sesión.

## Preguntas abiertas

Ninguna que bloquee los siguientes pasos. El usuario declaró irrelevantes por ahora (2026-12-18) estas cinco, que se retoman cuando afecten una decisión:

- Si hay un paso de revisión de pull requests entre las dos personas y quién aprueba. Hoy GitHub exige el pull request y la CI, pero ninguna aprobación (AD-132).
- El idioma en que se publicarán los documentos y la interfaz.
- Cuándo se hace la revisión legal con un abogado de propiedad intelectual. Al ofrecer el módulo de torrents (AD-12) se recomienda antes de publicar el repositorio.

Pendiente para la primera descarga pública (el usuario lo aplazó el 2026-12-22; mientras tanto, el README no ofrece ninguna descarga):

- Crear y publicar el instalador de Windows, con `libmpv-2.dll` incluida.
- Escribir los términos de uso, la política de retiro de contenido y el contacto, y hacer la consulta legal (`AGENTS.md`, sección 6).
- Unir `develop` en `main` y devolver al README el botón de descarga.

Preguntas nuevas, que no bloquean y se retoman cuando afecten una decisión:

- Corte `interfaz-adaptativa`: criterio del cambio automático de modo; si "Mi lista" es Pendientes y qué abre el botón "+"; cómo se presenta el tráiler y de dónde sale; qué contiene el engranaje del reproductor; si los addons son globales o por perfil; avatar por defecto; idioma de la interfaz (se junta con la pregunta de idioma de arriba).
- Feature `listas-propias` (documentos aprobados el 2026-12-24): si la aplicación admite listas M3U que aporte cada persona, sin traer ninguna. No forma parte del alcance hasta que el usuario responda las preguntas de su plan y autorice programarla (`docs/features/listas-propias/plan.md`).
