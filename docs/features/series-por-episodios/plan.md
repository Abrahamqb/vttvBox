> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-feature

# Plan: series por episodios

## Orden

1. HU-06: única historia del corte. Reutiliza la vista de streams y el reproductor de HU-03, HU-04 y HU-05.

## Estado (2026-12-20)

- HU-06 implementada en `9976867` y observada: ver `docs/04-calidad.md`. Siguiente paso: que el usuario confirme de oído CA-06.4 y CA-06.5 con `experiments/test-addon/README.md` (MKV multipista de un episodio: tono de 440 Hz y, al elegir "Audio EN", de 880 Hz) y apruebe AD-32 y AD-33.
- El código de `MovieView` cambió (AD-33): los criterios de HU-03, HU-04 y HU-05 deben volver a observarse.

## Dependencias

- HU-06 depende de HU-03 (elegir y reproducir un stream), y de HU-04 y HU-05 para CA-06.5.
- Antes de implementar: decisiones de arquitectura para obtener temporadas, episodios y el id de IMDb de la serie desde TMDB, y para pedir streams de episodios a un addon (`stream/series/<id>:<temporada>:<episodio>.json`).

## Asignación

Grupo de dos personas. La asignación de personas a historias no está registrada.

## Riesgos

- El addon de prueba aún no sirve series. Sin ampliarlo, CA-06.3 a CA-06.5 quedan `blocked`.
- CA-06.5 hereda las observaciones pendientes de HU-04 y HU-05.
- Autorizado al agente: lo mismo que en `docs/features/primera-prueba-de-reproduccion/plan.md`. Reservado al usuario: aprobar estos documentos y las decisiones, push y pull requests.
