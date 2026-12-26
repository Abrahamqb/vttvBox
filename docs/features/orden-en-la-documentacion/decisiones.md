> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: orden en la documentación

## AD-139: La CI descarga el comprobador de groundwork en un commit fijo

Date: 2026-12-24
Context: la documentación acumuló 56 errores estructurales porque nada la comprobaba.
Alternatives considered:
- A) Descargar `check_docs.py` de `jess-devs/groundwork` en un commit fijo y comprobar su SHA-256.
- B) Copiarlo en el repositorio. Habría que mantener una copia ajena.
- C) Usar siempre la última versión. La CI podría fallar sin que cambie el repositorio.
Decision: A (elegida por el asistente con el trabajo delegado por el usuario).
Consequences: actualizar el comprobador es cambiar el commit y el SHA-256 en `ci.yml`. El control es obligatorio en `CI gate`. Solo revisa la estructura: que un texto sea cierto lo sigue revisando una persona.
Status: active
