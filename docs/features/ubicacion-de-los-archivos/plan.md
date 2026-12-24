> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: ubicación de los archivos

## Orden

1. HU-99.
2. HU-100.

## Fuera de esta feature

- Elegir una carpeta cualquiera para la base de datos. Lo que se pidió evitar, AppData, lo resuelve el modo portable, y SQLite puede dañarse en una carpeta de red o sincronizada.
- Mostrar cuánto ocupa cada carpeta.

## Pendiente de verificar

- CA-99.1, CA-100.1, CA-100.3 y CA-100.7: reproducir un torrent, y llenar el espacio para imágenes.
- CA-99.2: pulsar el botón de los archivos temporales.
- CA-99.3: un mando, y recorrer la sección entera con el teclado.
- CA-100.4: una carpeta sin permiso de escritura.

## Ajustes durante la verificación (2026-12-24)

- El grupo «Descargas» pasó a llamarse «Archivos temporales», porque la aplicación no ofrece descargar vídeos.
- Las rutas largas se parten entre carpetas.

## Autorización

Autorizado al agente (2026-12-24): documentar, implementar, hacer commit y push a `develop`. Reservado al usuario: revisar este corte y el pull request a `main`.
