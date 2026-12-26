> Estado: propuesto (el usuario eligió el comportamiento el 2026-12-24; falta que apruebe los documentos)
> Última actualización: 2026-12-26
> Modo: new-feature

# Plan: prueba de fuentes

## Orden

1. HU-122, en un solo corte.
2. HU-124, en un solo corte.

## Riesgos

- Un enlace directo puede responder con un vídeo de aviso («enlace caducado») o con una lista HLS cuyos segmentos no existen: contará como que responde.
- Algunos servicios limitan las peticiones por enlace. Cada prueba gasta una.
- La velocidad no se mide: una fuente que responde puede ir lenta después.

## Pendiente de verificar

- Los criterios `blocked` de HU-122 y HU-124 en `docs/04-calidad.md`: hacen falta addons con fuentes reales y el motor de torrents encendido.

## Autorización

Autorizado al agente (2026-12-24): documentar, implementar y ejecutar la aplicación. Reservado al usuario: aprobar estos documentos y el push. HU-124: implementar y probar sin `cargo build`, porque satura su equipo (2026-12-26).
