> Estado: borrador, pendiente de que el usuario revise el texto (el orden lo aceptó el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: gobierno del repositorio

## Orden

1. HU-84, desde el navegador del usuario.
2. HU-82 y HU-83, juntas en `develop`.
3. Después del primer pull request con la CI nueva en `main`: exigir en GitHub acciones fijadas por SHA. Activarlo antes rompería la CI que hay en `main`.

## Pospuesto

- Exigir macOS para fusionar (2026-12-24, decisión del usuario). Mientras tanto se prueba en `macos.yml`, sin bloquear.

## Features siguientes

Redactadas el 2026-12-24. El usuario aprobó ese día las dos primeras completas; las otras dos siguen como propuesta.

1. [Orden en la documentación](../orden-en-la-documentacion/historias.md): HU-85 y HU-86.
2. [Documentación del código](../documentacion-del-codigo/historias.md): HU-87 a HU-89.
3. [Auditoría de seguridad](../auditoria-de-seguridad/historias.md): HU-90 a HU-92.
4. [Inglés y traducción](../ingles-y-traduccion/historias.md): HU-93 a HU-95. Sin fecha.

## Pendiente de decidir

- La licencia del proyecto y la firma DCO. El usuario lo hablará con el otro integrante (2026-12-24).

## Autorización

Autorizado al agente: editar en `develop` y los ajustes gratuitos de GitHub de AD-132. Reservado al usuario: commits, push, pull requests, visibilidad y licencia.
