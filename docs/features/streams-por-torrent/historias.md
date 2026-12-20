> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-feature

# Historias de usuario: streams por torrent

Las pruebas usan el addon de prueba propio, ampliado para ofrecer un torrent de contenido de licencia libre. Ningún criterio exige contenido protegido.

## HU-07: Activar, apagar y quitar el servidor de streaming

Cubre: RF-11.1, RNF-05.1

**Historia.** Como espectador, quiero activar el servidor de streaming solo cuando lo necesite, y poder apagarlo y quitarlo, para reproducir torrents sin tenerlo instalado por defecto.

**Criterios de aceptación.**

1. CA-07.1: Antes de descargar el servidor, se muestra un aviso con su nombre, su versión y la dirección de donde se descarga. Si el usuario no lo acepta, no se descarga nada y no aparece ningún archivo del módulo en el directorio de datos.
2. CA-07.2: Al aceptar el aviso, se descarga la versión fijada en el repositorio, la aplicación lo muestra como activo y hay un proceso del servidor en ejecución.
3. CA-07.3: Al apagarlo, no queda ningún proceso del servidor en ejecución. Al quitarlo, no queda ningún archivo del módulo en el directorio de datos.
4. CA-07.4: Con el servidor activo, todos sus puertos en escucha están en `127.0.0.1` y ninguno en otra interfaz.
5. CA-07.5: Si el usuario lo dejó apagado, al reiniciar la aplicación sigue apagado y no hay proceso del servidor.

**Estado.** pendiente

## HU-08: Reproducir un stream de torrent

Cubre: RF-11.2

**Historia.** Como espectador, quiero reproducir los streams de torrent que ofrece un addon para ver contenido que no llega por una dirección HTTP.

**Criterios de aceptación.**

1. CA-08.1: Con el servidor activo y el addon de prueba que ofrece un torrent de contenido de licencia libre, ese stream aparece en la lista de la película y, al elegirlo, se reproducen imagen y sonido sin intervención adicional.
2. CA-08.2: Con el servidor apagado o sin instalar, los streams de torrent aparecen en la lista marcados como que necesitan el servidor de streaming, en lugar de desaparecer.
3. CA-08.3: Al elegir un stream de torrent con el servidor apagado o sin instalar, se ofrece activarlo con el aviso de CA-07.1. Si el usuario lo rechaza, no se descarga nada y la lista sigue igual.

**Estado.** pendiente
