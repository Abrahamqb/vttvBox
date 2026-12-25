> Estado: aprobado
> Última actualización: 2026-12-19
> Modo: new-project

# Historias de usuario: primera prueba de reproducción

Las pruebas de reproducción usan un addon de prueba propio que sirve contenido de licencia libre. Ningún criterio exige contenido protegido.

## HU-01: Ver listas de películas y series

Cubre: RF-01.1, RF-02.1, RF-10.1

**Historia.** Como espectador, quiero ver una lista de películas y una de series con su información para elegir qué ver.

**Criterios de aceptación.**

1. CA-01.1: Al abrir la aplicación con conexión a internet, se muestran una lista de películas y una lista de series, y ninguna está vacía.
2. CA-01.2: Cada elemento de las listas muestra póster, nombre y sinopsis. Sustituido por CA-15.4 y AD-39 (2026-12-24).
3. CA-01.3: Para tres títulos elegidos al azar, el nombre y el año mostrados coinciden con los de su página en TMDB.
4. CA-01.4: La atribución a TMDB está visible en la interfaz principal. Sustituido por AD-91 (2026-12-22): va en Configuración → Acerca de.

**Estado.** en progreso

## HU-02: Agregar y quitar un addon

Cubre: RF-03.1, RF-12.1, RNF-02.1

**Historia.** Como espectador, quiero agregar un addon con su dirección y quitarlo cuando quiera para decidir de dónde vienen los streams.

**Criterios de aceptación.**

1. CA-02.1: En una instalación nueva (sin datos previos de la aplicación), la lista de addons está vacía.
2. CA-02.2: Una búsqueda de direcciones de addons en el código fuente y en los archivos de configuración por defecto no encuentra ninguna, salvo la del servicio interno de subtítulos de respaldo (AD-74).
3. CA-02.3: Al ingresar la dirección del manifiesto de un addon válido y aceptar el aviso, con la aplicación ya compilada y sin recompilarla, el addon aparece en la lista con su nombre.
4. CA-02.4: Al ingresar una dirección que no corresponde a un addon, se muestra un mensaje de error y la lista no cambia.
5. CA-02.5: Tras cerrar y volver a abrir la aplicación, el addon agregado sigue en la lista.
6. CA-02.6: Al quitar un addon, desaparece de la lista y no reaparece tras reiniciar la aplicación.
7. CA-02.7: Antes de agregar un addon se muestra un aviso que dice que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo responsabilidad del usuario.
8. CA-02.8: Si el usuario nunca ha aceptado el aviso (CA-76.4), el addon no se agrega y la lista no cambia.
9. CA-02.9: En una instalación nueva y tras usar la aplicación sin activar el motor de torrents, la aplicación no abrió ninguna conexión a redes de torrents y no hay datos de torrents en su directorio de datos. (Texto cambiado el 2026-12-20 por AD-34; antes hablaba de archivos y proceso de un servidor descargado aparte.)

**Estado.** en progreso: CA-02.1 a CA-02.9 tienen `pass` en `docs/04-calidad.md`. AD-21 y AD-22 están aprobadas; CA-02.9 refleja la verificación posterior a AD-34.

## HU-03: Elegir un stream y reproducir una película

Cubre: RF-04.1, RF-05.1, RNF-04.1

**Historia.** Como espectador, quiero elegir un stream de una película y reproducirla para verla.

**Criterios de aceptación.**

1. CA-03.1: Al seleccionar una película con un addon instalado que ofrece streams, se muestran esos streams. Si ningún addon ofrece streams, se muestra un mensaje que lo indica.
2. CA-03.2: Al elegir un stream HLS de prueba, se reproducen imagen y sonido sin intervención adicional.
3. CA-03.3: Al elegir un stream MKV de prueba, se reproducen imagen y sonido sin intervención adicional.
4. CA-03.4: Al elegir un stream MP4 de prueba, se reproducen imagen y sonido sin intervención adicional.
5. CA-03.5: Con un addon de prueba que tarda más de 45 segundos (AD-124) en responder y una conexión estable de más de 15 Mbps, la aplicación deja de esperar a los 45 segundos (con 1 segundo de tolerancia), deja su respuesta fuera de la lista y sigue funcionando; si ningún addon dio fuentes, lo dice y ofrece «Reintentar» (cambiado el 2026-12-21, AD-76).
6. CA-03.6: Con la conexión limitada a 15 Mbps o menos, la aplicación espera entre 30 y 60 segundos al mismo addon y luego hace lo mismo que en CA-03.5.
7. CA-03.7: Al compilar en Windows o Linux de 64 bits (x86_64), en debug o en release, si falta libmpv se descarga sola y queda junto al ejecutable; la aplicación abre sin el aviso de que falta el reproductor. Sin conexión, la compilación termina con un aviso y la siguiente lo intenta de nuevo.

**Estado.** en progreso: CA-03.1 a CA-03.6 están `blocked` en `docs/04-calidad.md` porque el código cambió y falta reobservarlos. CA-03.7 tiene `pass` (Windows 2026-12-22, Linux 2026-12-25; AD-165 y AD-167). AD-23, AD-24 y AD-25 están aprobadas; AD-25 se implementó en `c0860f6` con medición de hasta 1 MiB de un póster de TMDB, clasificación `<= 15 Mbps` como lenta y espera de 45 s tras una caída. Para CA-03.5/CA-03.6 falta observar bajo las condiciones del criterio; CA-03.6 además requiere limitar el enlace a 15 Mbps o menos.

## HU-04: Cambiar la pista de audio

Cubre: RF-06.1

**Historia.** Como espectador, quiero cambiar la pista de audio mientras veo una película para escucharla en otro idioma.

**Criterios de aceptación.**

1. CA-04.1: Al reproducir un stream que trae dos o más pistas de audio, la interfaz lista todas.
2. CA-04.2: Al elegir otra pista, el audio cambia a esa pista y la película continúa desde la misma posición, sin volver al inicio.
3. CA-04.3: Con un stream de una sola pista de audio, la interfaz indica que no hay otras y la reproducción no se interrumpe.

**Estado.** implementación disponible; criterios `blocked` en `docs/04-calidad.md` hasta observación completa. CA-04.2 requiere además confirmación auditiva del usuario.

## HU-05: Elegir y quitar subtítulos

Cubre: RF-07.1

**Historia.** Como espectador, quiero mostrar, cambiar y ocultar subtítulos mientras veo una película para entender el diálogo.

**Criterios de aceptación.**

1. CA-05.1: Al reproducir una película con subtítulos de un addon o embebidos, la interfaz los lista.
2. CA-05.2: Al elegir un subtítulo, su texto se muestra sobre el video en sincronía con el diálogo.
3. CA-05.3: Al elegir otro subtítulo, el texto mostrado pasa a ser el del nuevo.
4. CA-05.4: Al ocultar los subtítulos, no se muestra ningún texto sobre el video.
5. CA-05.5: Con una película sin subtítulos disponibles, la interfaz indica que no hay y la reproducción no se interrumpe.

**Estado.** verificada en Windows (2026-12-24).
