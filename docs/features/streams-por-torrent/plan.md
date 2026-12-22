> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-feature

# Plan: streams por torrent

## Orden

1. HU-07: sin el motor activo no hay nada que reproducir.
2. HU-08: depende de HU-07.

Este corte va después de `series-por-episodios` (propuesta del asistente, aceptada por el usuario el 2026-12-20 al aprobar los dos cortes).

## Dependencias

- HU-08 depende de HU-07 y de HU-03 (vista de streams y reproductor).
- AD-34 fija la arquitectura: `librqbit` en `infra-streaming` detrás de un puerto de `application`, y libmpv leyendo el archivo con `mpv_stream_cb_add_ro` en `infra-player`.

## Asignación

Grupo de dos personas. La asignación de personas a historias no está registrada.

## Riesgos

- `librqbit` y `tokio` alargan la compilación, que ya es lenta en el equipo del usuario (AD-30).
- CA-08.1 necesita descargar un torrent público de contenido de licencia libre desde otros equipos de la red. Es un efecto externo: el usuario dio permiso el 2026-12-20 para hacerlo con Sintel (Blender Foundation, CC BY).
- Las llamadas de lectura de libmpv bloquean un hilo de mpv mientras faltan piezas; detener la reproducción debe cancelar esa espera.
- Autorizado al agente: lo mismo que en `docs/features/primera-prueba-de-reproduccion/plan.md`. Reservado al usuario: conectarse a redes de torrents reales, push y pull requests.

## Siguiente paso

Revisión `94a18f1` (2026-12-20): HU-07 y HU-08 implementadas y observadas. Pendiente: que el usuario oiga el sonido de Sintel por torrent (CA-08.1). Se arranca el addon de prueba con `TORRENT_HASH=08ada5a7a6183aae1e09d831df6748d566095a10`, se activa el motor y se elige el stream "Torrent".
