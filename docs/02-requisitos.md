> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-project

# Requisitos

Cada requisito cita su fuente. Lo que no vino de una declaración directa del usuario o de `AGENTS.md` (reglas que el usuario pidió adoptar como obligatorias) lleva `[inferido]`.

## Funcionales

### RF-01: Metadatos de títulos desde TMDB

El sistema debe obtener de TMDB el nombre, año, sinopsis y póster de películas y series.
Fuente: declaración del usuario (usar TMDB para los metadatos).

### RF-02: Listas de películas y series

El sistema debe mostrar en la interfaz una lista de películas y una lista de series, cada elemento con su póster, nombre y sinopsis.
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

El sistema debe mostrar, antes de agregar un addon, un aviso de que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo la propia responsabilidad del usuario, y no debe agregarlo si el usuario no lo acepta.
Fuente: declaración del usuario (avisar al usuario de que los addons externos no están asociados, son peligrosos y están bajo su responsabilidad).

### RF-10: Atribución de TMDB

El sistema debe mostrar en la interfaz la atribución a TMDB que exigen sus términos de uso. [inferido: se deriva de los términos externos de TMDB, no de una declaración del usuario]
Fuente: elección de TMDB como proveedor.

## No funcionales

Cada requisito no funcional indica su característica de ISO/IEC 25010:2023, como exige `AGENTS.md`. La clasificación la propuso el asistente y la aprobó el usuario el 2026-12-18.

### RNF-01: Portabilidad del núcleo

Característica ISO/IEC 25010: flexibilidad (adaptabilidad).

La lógica del núcleo, sin la interfaz, debe compilar y pasar sus pruebas en Windows, Linux y macOS, y debe compilar para dispositivos móviles (Android e iOS), medido por el CI en cada pull request. Ejecutar las pruebas en móvil no forma parte del umbral. [inferido: los sistemas concretos y el umbral de compilación en móvil los fijó el asistente para hacerlo verificable; el usuario confirmó Windows, Linux, macOS y dispositivos móviles en general]
Fuente: declaración del usuario (compatible con cualquier sistema operativo, hasta dispositivos móviles, a largo plazo; primer objetivo Windows).

### RNF-02: Neutralidad de la distribución

Característica ISO/IEC 25010: adecuación funcional (corrección). Es una restricción legal sin característica directa en la norma; se clasifica por el comportamiento observable de una instalación nueva (aprobado por el usuario el 2026-12-18).

Una instalación nueva debe tener 0 addons instalados, 0 direcciones de addons preconfiguradas en el código y en la configuración por defecto, y el motor de torrents apagado: sin conexiones a redes de torrents ni datos de torrents en disco.
Fuente: declaración del usuario (agregador neutral, contenido solo por extensiones externas) y regla legal de `AGENTS.md`.

### RNF-03: Mantenibilidad verificable

Característica ISO/IEC 25010: mantenibilidad (capacidad de prueba y analizabilidad).

La lógica de negocio del núcleo, sin acceso a red ni a disco, debe tener cobertura de líneas de al menos 80 %, y el CI no debe tener advertencias de formato ni de análisis estático.
Fuente: `AGENTS.md`, sección de pruebas y puertas de calidad (reglas que el usuario pidió adoptar como obligatorias).

### RNF-04: Tiempo de espera a un addon

Característica ISO/IEC 25010: fiabilidad (tolerancia a fallos).

Con una conexión estable de más de 15 Mbps, el sistema debe esperar como máximo 10 segundos la respuesta de un addon. Con una conexión de 15 Mbps o menos, o con caídas, debe esperar entre 30 y 60 segundos. Agotado el tiempo, debe mostrar un mensaje de error y seguir funcionando. [inferido: mostrar error y no cerrarse]
Fuente: declaración del usuario (10 segundos con más de 15 Mbps estables; 30 a 60 con menos o con caídas) y regla de timeouts de `AGENTS.md`.

### RNF-05: El motor de torrents no abre puertos de escucha

Característica ISO/IEC 25010: seguridad (confidencialidad e integridad). Clasificación propuesta por el asistente y aprobada por el usuario el 2026-12-20.

Con el motor de torrents activo, la aplicación debe tener 0 puertos TCP en escucha.
Fuente: declaración del usuario del 2026-12-20 (todo en el mismo sistema, para evitar puertos que ya estén en uso) y `AGENTS.md` §6. Reemplaza la versión anterior, que permitía escuchar en `127.0.0.1`.

## Sin requisito todavía

- Cómo detecta la aplicación el tipo de conexión y el valor exacto dentro de 30 a 60 segundos: se resuelve en la Fase 4. Comportamiento ante respuestas inválidas de un addon: no hay umbral declarado.
- Datos que serían dañinos si se filtran, y volumen de usuarios: el usuario no respondió. No se genera ningún requisito de seguridad ni de escala por rutina.
