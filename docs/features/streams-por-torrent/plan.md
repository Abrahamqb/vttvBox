> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-feature

# Plan: streams por torrent

## Orden

1. HU-07: sin el servidor activo no hay nada que reproducir.
2. HU-08: depende de HU-07.

Este corte va después de `series-por-episodios` (propuesta del asistente, aceptada por el usuario el 2026-12-20 al aprobar los dos cortes): es más grande y depende de un módulo externo.

## Dependencias

- HU-08 depende de HU-07 y de HU-03 (vista de streams y reproductor).
- Antes de implementar, decisiones de arquitectura: de qué publicación de `stream-server` se descarga cada versión y para qué sistemas, cómo arranca y se detiene el proceso, en qué puerto escucha, cómo se le pasa un torrent y cómo se obtiene la dirección HTTP que recibe mpv, y si comparte datos (subida) por defecto (pendiente desde AD-12).

## Asignación

Grupo de dos personas. La asignación de personas a historias no está registrada.

## Riesgos

- `stream-server` publica binarios solo para Windows y Linux x86_64 (AD-12). En otros sistemas el corte no se puede cumplir.
- CA-08.1 necesita descargar un torrent público de contenido de licencia libre desde otros equipos de la red. Es un efecto externo: el agente debe pedir permiso antes de observarlo.
- Sin verificación de integridad del binario (AD-12, decisión del usuario), un binario alterado se ejecutaría.
- Autorizado al agente: lo mismo que en `docs/features/primera-prueba-de-reproduccion/plan.md`. Reservado al usuario: aprobar estos documentos y las decisiones, descargar el módulo y torrents reales, push y pull requests.
