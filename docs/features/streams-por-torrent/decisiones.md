> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-feature

# Decisiones: streams por torrent

Origen de cada insumo: lo que dijo el usuario se cita como tal. Lo que el asistente propuso y el usuario aún no ha aprobado se marca como propuesta.

## AD-31: El módulo de torrents es `stream-server` en Rust, para uso personal

Date: 2026-12-20
Context: al proponer este corte, el asistente señaló que la licencia GPL-3.0 de `stream-server` había que contrastarla con AD-06 y que `01-alcance.md` recomienda una revisión legal antes de publicar con el módulo de torrents.
Alternatives considered:
- A) `stream-server` en Rust, ejecutado como proceso aparte según AD-12.
- B) El servidor de streaming de Stremio en Node.js. Requiere un runtime aparte y revisar su licencia.
Decision: A (decisión del usuario, 2026-12-20): "stream-server en rust es lo más eficiente y nativo en este momento". El usuario declaró que por ahora el código es solo para uso personal y pidió no tratar los riesgos legales en este corte.
Consequences: al ejecutarse como proceso aparte y no enlazarse, AD-06 no lo trata como dependencia del binario. Si el proyecto deja de ser de uso personal, se revisan esta decisión, AD-06 y la regla de `AGENTS.md` §6 de consultar a un abogado antes del primer lanzamiento público.
Status: active
