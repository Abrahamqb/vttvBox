> Estado: aprobado
> Última actualización: 2026-12-21
> Modo: new-feature

# Historias de usuario: streams por torrent

Las pruebas usan el addon de prueba propio, ampliado para ofrecer un torrent de contenido de licencia libre. Ningún criterio exige contenido protegido. Criterios reescritos el 2026-12-20 por AD-34 (motor integrado en lugar de un servidor descargado aparte).

## HU-07: Activar y apagar el motor de torrents

Cubre: RF-11.1, RNF-05.1

**Historia.** Como espectador, quiero activar el motor de torrents solo cuando lo necesite y poder apagarlo, para reproducir torrents sin que esté funcionando por defecto.

**Criterios de aceptación.**

1. CA-07.1: Antes de activar el motor se muestra un aviso que dice que se conectará a redes de torrents y compartirá con otros equipos las partes que descargue mientras esté activo. Si el usuario no lo acepta, el motor sigue apagado.
2. CA-07.2: Al aceptar el aviso, la aplicación muestra el motor como activo, sin descargar ningún programa aparte ni lanzar otro proceso.
3. CA-07.3: Al apagar el motor, la aplicación deja de tener conexiones de torrents y no quedan datos de torrents en su directorio de datos.
4. CA-07.4: Con el motor activo, la aplicación no tiene ningún puerto TCP en escucha.
5. CA-07.5: Al reiniciar la aplicación, el motor está apagado, salvo que la persona pidiera mantenerlo activo (CA-07.6).
6. CA-07.6: El aviso trae una casilla «Mantener siempre activo», sin marcar. Si se acepta con ella marcada, el motor se enciende solo, sin volver a preguntar, al abrir la aplicación y entrar en un perfil, y al cambiar de perfil. Cancelar no guarda nada.
7. CA-07.7: Apagar el interruptor en Configuración → Fuentes apaga el motor y deja de mantenerlo activo: la próxima vez vuelve a preguntar.

**Estado.** en progreso (2026-12-20): implementada según AD-34 y AD-36. CA-07.1 a CA-07.4 en `pass`; CA-07.5 a CA-07.7 (2026-12-22, AD-120) implementados y sin observar (ver `docs/04-calidad.md`). Falta que el pull request a `main` pase el CI.

## HU-08: Reproducir un stream de torrent

Cubre: RF-11.2

**Historia.** Como espectador, quiero reproducir los streams de torrent que ofrece un addon para ver contenido que no llega por una dirección HTTP.

**Criterios de aceptación.**

1. CA-08.1: Con el motor activo y el addon de prueba que ofrece un torrent de contenido de licencia libre, ese stream aparece en la lista y, al elegirlo, se reproducen imagen y sonido sin intervención adicional.
2. CA-08.2: Con el motor apagado, los streams de torrent aparecen en la lista marcados como que necesitan el motor de torrents, en lugar de desaparecer.
3. CA-08.3: Al elegir un stream de torrent con el motor apagado, se ofrece activarlo con el aviso de CA-07.1. Si el usuario lo rechaza, el motor sigue apagado y la lista sigue igual.
4. CA-08.4: Del torrent solo se abre un archivo de video; si el pedido no lo es, se abre el video más grande (CA-40.2). La reproducción empieza sola (AD-79).

**Estado.** en progreso (2026-12-20): implementada según AD-34 y AD-36. CA-08.2 y CA-08.3 en `pass`; CA-08.1 en `blocked` hasta que el usuario confirme el sonido de oído (ver `docs/04-calidad.md`). CA-08.4 se añadió el 2026-12-21 (AD-72), en `blocked`.

## HU-40: Descartar los archivos que no son multimedia

Cubre: RF-11.3

**Historia.** Como espectador, quiero que la aplicación descarte los archivos que no son multimedia de lo que ofrecen los addons, para que ningún programa llegue a mi equipo junto a un video.

**Criterios de aceptación.**

1. CA-40.1: Al reproducir un torrent que contiene un video y otros archivos (por ejemplo `.exe`, `.bin` o `.txt`), solo se crean archivos de video en el directorio de datos.
2. CA-40.2: Si el addon señala un archivo del torrent que no es un video, se reproduce el video más grande del mismo torrent.
3. CA-40.3: Si el torrent no contiene ningún video, no se descarga ningún archivo y se muestra un error que lo indica.
4. CA-40.4: Un stream HTTP cuya dirección o nombre de archivo declarado termina en una extensión conocida que no es multimedia no aparece en la lista.

**Estado.** en progreso (2026-12-21): implementada según AD-73, con pruebas automáticas. Falta la observación en la aplicación (ver `docs/04-calidad.md`).

## HU-42: Avisar de una fuente dañada y no quedarse esperando

Cubre: RF-11.4. Pedida por el usuario el 2026-12-21.

**Historia.** Como espectador, quiero que la aplicación salte los trozos dañados de un torrent y me avise, para que el video no se quede parado y sepa que la fuente no es confiable.

**Criterios de aceptación.**

1. CA-42.1: Cuando se saltan partes de la fuente, aparece arriba a la derecha «A esta fuente le faltan algunas partes. Puede haber saltos.». Es la notificación breve de AD-77: se quita sola a los 6 s y sale una vez por reproducción.
2. CA-42.2: Los datos dañados no llegan nunca al reproductor.
3. CA-42.3: Si un trozo dañado no llega bien en 5 segundos, la reproducción lo salta y sigue, salvo en los primeros y últimos 16 MiB del archivo.

**Estado.** en progreso (2026-12-21): implementada según AD-75, con pruebas automáticas. Falta la observación en la aplicación (ver `docs/04-calidad.md`).

## HU-43: Ver un torrent grande sin descargarlo entero

Cubre: RF-11.5, RNF-15.1. Pedida por el usuario el 2026-12-21.

**Historia.** Como espectador, quiero ver un torrent de cualquier tamaño usando solo una parte fija del disco, para no necesitar espacio libre para el archivo completo.

**Criterios de aceptación.**

1. CA-43.1: Al reproducir un video de torrent mayor que el límite (4 GB por defecto), el espacio real en disco de los datos de torrents no pasa del límite más la tolerancia de AD-78, leyendo de principio a fin y con saltos.
2. CA-43.2: Lo leído coincide byte a byte con el original, también al volver a una parte que ya se había borrado.
3. CA-43.3: Tras saltar adelante, atrás, al final y de vuelta, y tras una pausa larga, la reproducción sigue sin quedarse colgada; dos lecturas del mismo torrent avanzan a la vez.
4. CA-43.4: Si el espacio libre del disco no alcanza para el límite, la ventana se reduce; si no cabe el mínimo de AD-78, un error dice que falta espacio.
5. CA-43.5: Al quitar el torrent, apagar el motor o cerrar la aplicación, también de forma brusca, no quedan datos de torrents en su directorio.
6. CA-43.6: Una parte ya borrada no se ofrece a otros pares, y pedirla no corta la conexión.
7. CA-43.7: En Configuración → Fuentes, junto al motor, «Espacio para streaming» permite elegir 2, 4, 8 o 16 GB con teclado, ratón y mando, y se conserva al reiniciar en ese dispositivo.

**Estado.** en progreso (2026-12-21): ver `docs/04-calidad.md`.
