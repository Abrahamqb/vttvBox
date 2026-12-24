> Estado: borrador, pendiente de que el usuario revise el texto (el orden lo aceptó el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: gobierno del repositorio

## Orden

1. HU-84, desde el navegador del usuario.
2. HU-82 y HU-83, juntas en `develop`.
3. Después del primer pull request con la CI nueva en `main`: exigir en GitHub acciones fijadas por SHA. Activarlo antes rompería la CI que hay en `main`.

## Features siguientes

En este orden, cada una con sus propias historias aprobadas antes de empezar:

1. **Orden en la documentación:** corregir los errores estructurales que encuentra el comprobador de `groundwork` (56 el 2026-12-24) y ejecutarlo en la CI.
2. **Documentación del código:** `missing_docs`, `missing_errors_doc` y `missing_panics_doc` crate por crate, empezando por `domain` y `application`. El 2026-12-24 faltaban unos 330 comentarios y 163 secciones de errores.
3. **Auditoría de seguridad** con `cloudflare/security-audit-skill`, manual y antes de la primera versión. Los informes quedan fuera del repositorio.
4. **Inglés y traducción** de la aplicación, el código y la documentación. Sin fecha.

## Pendiente de decidir

- Si el repositorio sigue público mientras faltan la licencia, los textos legales y la revisión de las capturas que pide AD-26.
- La licencia del proyecto y la firma DCO.

## Autorización

Autorizado al agente: editar en `develop` y los ajustes gratuitos de GitHub de AD-132. Reservado al usuario: commits, push, pull requests, visibilidad y licencia.
