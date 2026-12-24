> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: modo portable

## Orden

1. HU-97.
2. HU-98.

## Riesgos

- Dentro de un paquete `.app` de macOS o de un AppImage no se puede guardar junto al ejecutable. Hoy no se publica ninguno de los dos: hay que resolverlo al crearlos.
- `cargo clean` borra la carpeta portable de una compilación de desarrollo.

## Autorización

Autorizado al agente (2026-12-24): documentar, implementar, hacer commit y push a `develop`. Reservado al usuario: revisar este corte, borrar los datos antiguos y el pull request a `main`.
