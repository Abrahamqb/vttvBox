> Estado: aprobado
> Última actualización: 2026-12-20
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
5. CA-07.5: Al reiniciar la aplicación, el motor está apagado.

**Estado.** en progreso (2026-12-20): implementada según AD-34 y AD-36. Los cinco criterios en `pass` (ver `docs/04-calidad.md`); falta que el pull request a `main` pase el CI.

## HU-08: Reproducir un stream de torrent

Cubre: RF-11.2

**Historia.** Como espectador, quiero reproducir los streams de torrent que ofrece un addon para ver contenido que no llega por una dirección HTTP.

**Criterios de aceptación.**

1. CA-08.1: Con el motor activo y el addon de prueba que ofrece un torrent de contenido de licencia libre, ese stream aparece en la lista y, al elegirlo, se reproducen imagen y sonido sin intervención adicional.
2. CA-08.2: Con el motor apagado, los streams de torrent aparecen en la lista marcados como que necesitan el motor de torrents, en lugar de desaparecer.
3. CA-08.3: Al elegir un stream de torrent con el motor apagado, se ofrece activarlo con el aviso de CA-07.1. Si el usuario lo rechaza, el motor sigue apagado y la lista sigue igual.
4. CA-08.4: Del torrent solo se abre un archivo de video; si el pedido no lo es, se dice. Si el torrent trae programas, se avisa de que la fuente es sospechosa y la reproducción espera en pausa a que el usuario la reanude.

**Estado.** en progreso (2026-12-20): implementada según AD-34 y AD-36. CA-08.2 y CA-08.3 en `pass`; CA-08.1 en `blocked` hasta que el usuario confirme el sonido de oído (ver `docs/04-calidad.md`). CA-08.4 se añadió el 2026-12-21 (AD-72), en `blocked`.
