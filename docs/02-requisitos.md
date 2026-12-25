> Estado: aprobado
> Última actualización: 2026-12-24
> Modo: new-project

# Requisitos

Cada requisito cita su fuente. Lo que no vino de una declaración directa del usuario o de `AGENTS.md` (reglas que el usuario pidió adoptar como obligatorias) lleva `[inferido]`.

## Funcionales

### RF-01: Metadatos de títulos desde el proveedor elegido

El sistema debe obtener de Cinemeta por defecto o de TMDB con clave propia el nombre, año, sinopsis y póster de películas y series.
Fuente: declaración del usuario (AD-81 revisa la elección de TMDB).

### RF-02: Listas de películas y series

El sistema debe mostrar en la interfaz una lista de películas y una lista de series, cada elemento con su póster y nombre; la sinopsis se lee en la ficha de cada título (decisión del usuario del 2026-12-21, AD-39, que revierte C-1).
Fuente: declaración del usuario (primera prueba: interfaz básica con películas y series).

### RF-03: Gestión de addons

El sistema debe permitir al usuario agregar un addon indicando su dirección, ver los addons instalados y quitar uno. Agregar un proveedor de contenido nuevo no debe requerir modificar ni recompilar la aplicación.
Fuente: declaración del usuario (cargar addons con el motor de Stremio; los proveedores se agregan más adelante como extensiones externas).

### RF-04: Streams de un título

El sistema debe consultar a los addons instalados los streams disponibles para un título y mostrar al usuario las opciones para que elija una.
Fuente: declaración del usuario (cargar una película a partir de un addon).

### RF-05: Reproducción de formatos de video

El sistema debe reproducir el stream elegido sin restringir los formatos a una lista cerrada definida por la aplicación. HLS, MKV y MP4 son los formatos de referencia con los que se verifica.
Fuente: declaración del usuario (flexible a la mayoría de formatos; HLS, MKV y MP4 como ejemplos).

### RF-06: Pista de audio

El sistema debe permitir elegir, durante la reproducción, entre las pistas de audio que traiga el stream. [inferido: "pista" entendida como pista de audio]
Fuente: declaración del usuario (cargar una película con pista y subtítulos).

### RF-07: Subtítulos

El sistema debe ofrecer los subtítulos que entreguen los addons o que traiga el stream, y permitir activar uno, cambiarlo o desactivarlos durante la reproducción.
Fuente: declaración del usuario (subtítulos mediante el motor de Stremio; película con subtítulos).

### RF-08: Series por episodios

El sistema debe permitir elegir una temporada y un episodio de una serie y reproducirlo con las mismas opciones que una película.
Fuente: declaración del usuario (el objetivo incluye series). Se verifica en un corte posterior a la primera prueba.

### RF-09: Perfiles locales sin inicio de sesión

El sistema debe permitir crear, elegir, renombrar y eliminar perfiles locales sin solicitar usuario, contraseña ni ningún otro dato de autenticación.
Fuente: declaración del usuario (sin cuentas, solo perfiles sin inicio de sesión).

### RF-11: Motor de torrents integrado y opcional

El sistema debe incluir un motor de torrents dentro del propio proceso, apagado por defecto: activarlo solo tras el consentimiento explícito del usuario, permitir apagarlo y usarlo para reproducir los streams que lo requieran. Cambiado el 2026-12-20 por declaración del usuario (todo en el mismo sistema, sin puertos en uso y apto para móviles, AD-34); antes el servidor se descargaba aparte.
Fuente: declaración del usuario (usar el motor de Stremio en Rust para toda la compatibilidad; los motores no vienen embebidos y son opcionales; la aplicación los descarga pidiendo consentimiento). Se verifica en un corte posterior a la primera prueba.

### RF-12: Aviso sobre addons externos

El sistema debe mostrar, antes de agregar un addon, un aviso de que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo la propia responsabilidad del usuario, y no debe agregarlo si el usuario nunca lo ha aceptado en ese dispositivo (AD-123).
Fuente: declaración del usuario (avisar al usuario de que los addons externos no están asociados, son peligrosos y están bajo su responsabilidad).

### RF-10: Atribución de TMDB

Al usar TMDB el sistema debe mostrar en la interfaz la atribución a TMDB que exigen sus términos de uso. [inferido: se deriva de los términos externos de TMDB, no de una declaración del usuario]
Fuente: elección de TMDB como proveedor.

### Interfaz adaptativa (RF-13 a RF-23)

Corte `interfaz-adaptativa` (2026-12-20). El detalle, la clasificación de cada elemento de los 12 mockups y las preguntas abiertas están en `docs/features/interfaz-adaptativa/requisitos.md`. Cada requisito lleva su estado:

- `aprobado`: lo declaró el usuario.
- `derivado`: hace falta para que una pantalla aprobada funcione. Es `[inferido]` y se puede revertir.
- `propuesta`: aparece en un mockup o lo sugiere el asistente, y no está aprobado. No se planifica ni se implementa sin aprobación.

### RF-13: Navegación adaptativa

Estado: aprobado. El cambio automático (RF-23) sigue sin hacer.

El sistema debe ofrecer dos modos de navegación que dan acceso a los mismos destinos: lateral en escritorio y superior en televisión. El usuario debe poder elegir el modo desde Configuración.
Fuente: declaración del usuario del 2026-12-20 (navegación adaptativa, lateral en escritorio y superior en TV; pantallas 01 a 12 aprobadas).

### RF-14: Entrada por teclado, ratón y mando

Estado: aprobado.

El sistema debe permitir completar toda acción de las pantallas aprobadas con teclado, con ratón y con mando, sin que ningún dispositivo tenga más prioridad que otro.
Fuente: declaración del usuario del 2026-12-20 (teclado, ratón y mando igual de importantes).

### RF-15: Búsqueda de títulos

Estado: derivado (pantalla 08).

El sistema debe permitir buscar películas y series por texto en el proveedor activo y mostrar los resultados con póster, tipo y año. [inferido: la pantalla de búsqueda está aprobada; sus datos se toman del proveedor activo por RF-01]
Fuente: declaración del usuario del 2026-12-20 (pantalla de búsqueda aprobada).

### RF-16: Mi lista del perfil

Estado: derivado (pantalla 09).

El sistema debe permitir a cada perfil marcar títulos como favoritos o pendientes, verlos en su biblioteca y quitarlos. [inferido]
Fuente: declaración del usuario del 2026-12-20 (biblioteca y colecciones aprobadas).

### RF-17: Progreso, continuar viendo e historial

Estado: derivado (pantallas 01, 06 y 09).

El sistema debe recordar por perfil la posición de lo que se reprodujo, ofrecer reanudarlo y listar lo visto. Para ello solo guarda datos del título, la posición y una huella de la última fuente usada (HU-75, AD-122), nunca la dirección del stream. [inferido]
Fuente: declaración del usuario del 2026-12-20 (biblioteca aprobada) y regla de `AGENTS.md` sobre datos de streams y datos personales.

### RF-18: Colecciones del perfil

Estado: derivado (pantalla 09).

El sistema debe permitir a cada perfil crear, renombrar y eliminar colecciones de títulos, y agregar y quitar títulos en ellas. [inferido]
Fuente: declaración del usuario del 2026-12-20 (biblioteca y colecciones aprobadas).

### RF-19: Configuración organizada por secciones

Estado: derivado (pantallas 11 y 12).

El sistema debe agrupar los ajustes disponibles en secciones de Configuración como General, Perfiles y Fuentes. Configuración permite elegir el proveedor y gestionar la credencial personal de TMDB (HU-46). General contiene el selector de modo y Fuentes mantiene el aviso previo de RF-12. El control del motor de torrents (RF-11) está solo en Fuentes (HU-76, AD-123); el consentimiento se pide desde cualquier pantalla que intente encenderlo. «Acerca de» sigue como propuesta. La atribución a TMDB se muestra de forma discreta al final del contenido de Inicio (RF-10). [inferido: organización de secciones]
Fuente: declaración del usuario del 2026-12-20 (configuración y addons aprobados); ubicación de atribución resuelta en C-2.

### RF-20: Tráiler

Estado: aprobado (2026-12-24), sin implementar (pantallas 02 y 06).

Ver el tráiler de un título desde su ficha. No es un stream de addon.
Fuente: elemento de los mockups, sin declaración del usuario.

### RF-21: Ajuste de subtítulos

Estado: aprobado (2026-12-24), sin implementar (pantalla 05).

Ajustar la apariencia o el retardo de los subtítulos durante la reproducción.
Fuente: elemento de los mockups, sin declaración del usuario.

### RF-22: Búsquedas recientes y búsqueda de personas

Estado: aprobado (2026-12-24), sin implementar (pantalla 08).

Recordar por perfil las últimas búsquedas y permitir buscar personas del reparto.
Fuente: elementos de los mockups, sin declaración del usuario.

### RF-23: Cambio automático del modo de navegación

Estado: aprobado (2026-12-24), sin implementar (pantalla 11).

Cambiar de modo según el dispositivo o la pantalla, con un interruptor para desactivarlo. El criterio de detección no está definido.
Fuente: interruptor del mockup y la palabra "adaptativa" de la declaración del usuario; el criterio es una pregunta abierta.

### Addons completos (RF-24 a RF-28)

Corte propuesto `addons-completos` (2026-12-21). El usuario las aprobó el 2026-12-24. El detalle y las preguntas abiertas están en `docs/features/addons-completos/requisitos.md`.

### RF-24: Catálogos de los addons

Estado: aprobado el 2026-12-23 (HU-35, AD-127).

Mostrar los catálogos que declaran los addons instalados, además del de TMDB.
Fuente: hallazgo de la prueba con addons externos del 2026-12-21, sin declaración del usuario.

### RF-25: Subtítulos pedidos a los addons

Estado: aprobado el 2026-12-23 (HU-36, AD-126).

Pedir subtítulos a los addons que declaran ese recurso y ofrecerlos en el selector de pistas. Complementa AD-28.
Fuente: RF-07 y la prueba del 2026-12-21.

### RF-26: Pedir a cada addon solo lo que declara

Estado: aprobado (2026-12-24), sin implementar.

Enviar a cada addon solo las peticiones de los recursos y tipos que declara su manifiesto.
Fuente: hallazgo de la prueba del 2026-12-21.

### RF-27: Identificadores que no son de IMDb

Estado: aprobado (2026-12-24), sin implementar.

Usar en metadatos y streams los prefijos de identificador que declaran los addons, además del de IMDb.
Fuente: hallazgo de la prueba del 2026-12-21.

### RF-28: Avisar de los streams descartados

Estado: aprobado (2026-12-24), sin implementar.

Avisar o registrar los streams que se descartan por no traer `url` http(s) ni `infoHash`.
Fuente: hallazgo de la prueba del 2026-12-21.

### RF-32: Omitir intros

La aplicación debe permitir omitir la intro de películas y episodios.
Fuente: declaración del usuario (2026-12-24).

### RF-33: Ver el vídeo con la mejor calidad del equipo

La aplicación debe mostrar el vídeo con la mejor calidad que permitan el sistema, la tarjeta y la pantalla, y dejar que la persona cambie cada mejora.
Fuente: petición del usuario (2026-12-24).

### RF-34: Elegir cuánto trabaja el equipo

La persona debe poder elegir en la sección Rendimiento cuánto trabaja el equipo, con un nivel general y con cada opción por separado.
Fuente: petición del usuario (2026-12-24): «lograr poner todo configurable». El nivel general es propuesta del asistente.

### RF-35: Saber qué fuentes funcionan

La aplicación debe poder probar las primeras fuentes de la lista y separar las que no entregan nada, si la persona lo activa.
Fuente: petición del usuario (2026-12-24).

## No funcionales

Cada requisito no funcional indica su característica de ISO/IEC 25010:2023, como exige `AGENTS.md`. La clasificación la propuso el asistente y la aprobó el usuario el 2026-12-18.

### RNF-01: Portabilidad del núcleo

Característica ISO/IEC 25010: flexibilidad (adaptabilidad).

La lógica del núcleo, sin la interfaz, debe compilar y pasar sus pruebas en Windows, Linux y macOS, y debe compilar para dispositivos móviles (Android e iOS), medido por el CI en cada pull request. Ejecutar las pruebas en móvil no forma parte del umbral. [inferido: los sistemas concretos y el umbral de compilación en móvil los fijó el asistente para hacerlo verificable; el usuario confirmó Windows, Linux, macOS y dispositivos móviles en general]
Fuente: declaración del usuario (compatible con cualquier sistema operativo, hasta dispositivos móviles, a largo plazo; primer objetivo Windows).

### RNF-02: Neutralidad de la distribución

Característica ISO/IEC 25010: adecuación funcional (corrección). Es una restricción legal sin característica directa en la norma; se clasifica por el comportamiento observable de una instalación nueva (aprobado por el usuario el 2026-12-18).

Una instalación nueva debe tener 0 addons instalados, 0 direcciones de addons preconfiguradas en el código y en la configuración por defecto, y el motor de torrents apagado: sin conexiones a redes de torrents ni datos de torrents en disco. Excepciones aprobadas el 2026-12-21. AD-81 permite Cinemeta solo para catálogo y metadatos sin instalar ni importar addons. AD-74 permite la dirección del servicio interno de subtítulos de respaldo, encendido por defecto, que no es un addon instalado ni entrega video.
Fuente: declaración del usuario (agregador neutral, contenido solo por extensiones externas) y regla legal de `AGENTS.md`.

### RNF-03: Mantenibilidad verificable

Característica ISO/IEC 25010: mantenibilidad (capacidad de prueba y analizabilidad).

La lógica de negocio del núcleo, sin acceso a red ni a disco, debe tener cobertura de líneas de al menos 80 %, y el CI no debe tener advertencias de formato ni de análisis estático.
Fuente: `AGENTS.md`, sección de pruebas y puertas de calidad (reglas que el usuario pidió adoptar como obligatorias).

### RNF-04: Tiempo de espera a un addon

Característica ISO/IEC 25010: fiabilidad (tolerancia a fallos).

Con una conexión estable de más de 15 Mbps, el sistema debe esperar como máximo 45 segundos la respuesta de un addon, sin retrasar a los demás. Con una conexión de 15 Mbps o menos, o con caídas, debe esperar entre 30 y 60 segundos. Agotado el tiempo, debe mostrar un mensaje de error y seguir funcionando. [inferido: mostrar error y no cerrarse]
Fuente: declaración del usuario (10 segundos con más de 15 Mbps estables, ampliados a 45 por AD-124; 30 a 60 con menos o con caídas) y regla de timeouts de `AGENTS.md`.

### RNF-05: El motor de torrents no abre puertos de escucha

Característica ISO/IEC 25010: seguridad (confidencialidad e integridad). Clasificación propuesta por el asistente y aprobada por el usuario el 2026-12-20.

Con el motor de torrents activo, la aplicación debe tener 0 puertos TCP en escucha.
Fuente: declaración del usuario del 2026-12-20 (todo en el mismo sistema, para evitar puertos que ya estén en uso) y `AGENTS.md` §6. Reemplaza la versión anterior, que permitía escuchar en `127.0.0.1`.

### RNF-15: El motor de torrents ocupa un disco acotado

Característica ISO/IEC 25010: eficiencia de desempeño (utilización de recursos). Clasificación propuesta por el asistente.

Los datos de torrents en disco deben ocupar como máximo el límite de caché elegido (4 GB por defecto) más la tolerancia registrada en AD-78, sea cual sea el tamaño del torrent.
Fuente: declaración del usuario del 2026-12-21.

### Interfaz adaptativa (RNF-06 a RNF-12)

Corte `interfaz-adaptativa` (2026-12-20). Los umbrales marcados `[inferido]` los fijó el asistente para hacerlos verificables y los aprobó el usuario el 2026-12-24. La característica ISO/IEC 25010:2023 la propuso el asistente.

### RNF-06: Paridad de entrada

Característica ISO/IEC 25010: capacidad de interacción (operabilidad).

Para cada una de las 12 pantallas, su tarea principal debe poder completarse con solo teclado, con solo ratón y con solo mando, y las tres con el mismo resultado.
Fuente: declaración del usuario del 2026-12-20 (teclado, ratón y mando igual de importantes).

### RNF-07: Foco visible y contraste

Característica ISO/IEC 25010: capacidad de interacción (inclusividad).

El elemento con foco debe distinguirse del resto con un indicador de contraste mínimo 3:1 frente a lo que lo rodea, y el texto debe tener contraste mínimo 4.5:1 sobre su fondo, incluido el texto sobre fotos. [inferido: umbrales de WCAG 2.2 AA, no declarados por el usuario]
Fuente: necesidad de navegar con teclado y mando; umbrales del asistente.

### RNF-08: Superficies y legibilidad

Característica ISO/IEC 25010: capacidad de interacción (compromiso del usuario).

Los fondos generales son colores sólidos neutros. Se permiten paneles de cristal translúcido localizados y controles superpuestos al video, además de un velo local de color y opacidad uniformes sobre imágenes reales cuando haga falta para legibilidad. No se usan degradados decorativos genéricos, brillos, halos ni manchas ambientales. El desenfoque local detrás del cristal queda pendiente de verificación; si no es viable, no rinde o no alcanza contraste, se aumenta la opacidad o se usa una superficie sólida. Se permiten degradados sobrios con una función clara (leer texto sobre una foto, fundir una imagen con el fondo, separar planos), en tonos del fondo o sacados de la propia imagen. Siguen fuera los decorativos genéricos: manchas de color, morado-azul, texto con degradado, halos, brillos y botones o tarjetas con degradado. No hay comprobación automática: se juzga mirando la pantalla.
Fuente: declaración del usuario del 2026-12-20.

### RNF-09: Capacidad de respuesta

Característica ISO/IEC 25010: eficiencia de desempeño (comportamiento temporal).

Mientras una consulta de red está pendiente, la interfaz debe seguir respondiendo a la entrada: el foco debe moverse en 100 ms o menos. Un fallo de red debe mostrar un mensaje y no cerrar la aplicación. [inferido: el umbral de 100 ms es del asistente]
Fuente: `AGENTS.md` (timeouts y errores) y umbral del asistente.

### RNF-10: Adaptación a la resolución

Característica ISO/IEC 25010: flexibilidad (adaptabilidad).

En ambos modos de navegación, los controles de cada pantalla quedan enteros, legibles y accesibles en 1280×720, 1920×1080 y 3840×2160, incluidos los controles que se superponen deliberadamente al video. [inferido: las resoluciones las fijó el asistente]
Fuente: declaración del usuario del 2026-12-20 (adaptativa, escritorio y TV) y resoluciones del asistente.

### RNF-11: Datos del perfil locales

Característica ISO/IEC 25010: seguridad (confidencialidad).

Los datos de un perfil (lista, progreso, historial, colecciones, búsquedas recientes) deben quedar solo en el dispositivo: 0 solicitudes de red, a TMDB o a addons, que contengan el nombre del perfil o sus datos. [inferido]
Fuente: declaración del usuario (perfiles locales, sin cuentas) y `AGENTS.md` (no se registran datos personales).

### RNF-12: Reducir movimiento

Característica ISO/IEC 25010: capacidad de interacción (inclusividad).

Estado: aprobado (2026-12-24), sin implementar (pantalla 11). Con el ajuste activo, la interfaz no debe animar posición, tamaño ni opacidad.
Fuente: ajuste del mockup, sin declaración del usuario.

### RNF-13: Los descartes son observables

Característica ISO/IEC 25010: mantenibilidad (analizabilidad).

Estado: aprobado (2026-12-24), sin implementar. Lo que la aplicación descarta de la respuesta de un addon deja constancia verificable.
Fuente: RF-28.

### RNF-14: Sin peticiones a recursos no declarados

Característica ISO/IEC 25010: eficiencia de desempeño (utilización de recursos).

Estado: aprobado (2026-12-24), sin implementar. La aplicación no envía a un addon peticiones de un recurso o tipo que su manifiesto no declara.
Fuente: RF-26.

### RNF-16: Protección de la credencial

Característica ISO/IEC 25010: seguridad (confidencialidad).

La aplicación solo persiste la clave de TMDB en el almacén seguro del sistema, la enmascara y la excluye de registros, errores y SQLite.
Fuente: AD-81.

### RNF-18: Un servicio opcional caído no interrumpe la reproducción

Característica ISO/IEC 25010: fiabilidad (tolerancia a fallos).

Si falla el servicio que da los tiempos de las intros, la reproducción debe continuar con 0 pausas y 0 avisos en pantalla, y el fallo debe quedar en el terminal.
Fuente: declaración del usuario (2026-12-24).

### RNF-19: Dibujar solo lo necesario

Característica ISO/IEC 25010: eficiencia de desempeño (utilización de recursos).
La aplicación no debe dibujar cuando nada cambia, ni animar un adorno a más de 60 fotogramas por segundo. Desplazarse y responder a la entrada siguen al ritmo del monitor. [inferido: el límite de 60 es del asistente]
Fuente: petición del usuario (2026-12-24).

### RNF-20: Vídeo sin copias por la CPU

Característica ISO/IEC 25010: eficiencia de desempeño (utilización de recursos).
En Windows, con decodificación por hardware disponible, el fotograma no debe pasar por la memoria principal. En el equipo de desarrollo, un vídeo de 1080p a 60 fps debe costar como mucho un 40 % de un núcleo (por la vía compatible, 136 %) y uno 4K a 24 fps, como mucho un 30 % (123 %). [inferido: los límites son del asistente]
Fuente: petición del usuario de optimizar el reproductor (2026-12-24).

### RNF-21: Una mejora nunca deja sin vídeo

Característica ISO/IEC 25010: fiabilidad (tolerancia a fallos).
Si una mejora no se puede usar o falla, el vídeo debe seguir viéndose sin ella, con los colores correctos y sin que la persona haga nada.
Fuente: propuesta del asistente, a partir de los fallos observados en la investigación.

### RNF-22: Cada plataforma ofrece lo suyo

Característica ISO/IEC 25010: flexibilidad (adaptabilidad).
La parte común (puerto del reproductor, ajustes e interfaz) no debe nombrar marcas ni sistemas concretos: cada plataforma declara qué mejoras admite y la interfaz muestra esas. Donde no haya nada propio del sistema se usan las de mpv, que sirven para cualquier tarjeta.
Fuente: petición del usuario (2026-12-24); la forma de cumplirla es propuesta del asistente.

## Sin requisito todavía

- Cómo detecta la aplicación el tipo de conexión y el valor exacto dentro de 30 a 60 segundos: se resuelve en la Fase 4. Comportamiento ante respuestas inválidas de un addon: no hay umbral declarado.
- Rendimiento en televisiones o equipos de poca potencia: no hay dispositivo de referencia ni umbral. Compatibilidad con mandos concretos: no hay modelo de referencia (ver `docs/features/interfaz-adaptativa/requisitos.md`).
- Datos que serían dañinos si se filtran, y volumen de usuarios: el usuario no respondió. No se genera ningún requisito de seguridad ni de escala por rutina.
