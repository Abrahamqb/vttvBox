> Estado: aprobado por el usuario el 2026-12-24, al pedir la feature completa
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: documentación del código

## Orden

1. HU-87: `domain` y `application` son los que usan todos los demás.
2. HU-88: los cinco crates juntos.
3. HU-89, y con ella el control obligatorio para todo el proyecto (AD-140).

## Dependencias

- Ninguna de código. Conviene hacerla después de ordenar la documentación.

## Riesgos

- Comentarios de relleno para contentar al lint. Por eso cada historia pide la lectura de una persona.
- Si más adelante el repositorio pasa a inglés, habrá que traducirlos.

## Autorización

Autorizado al agente (2026-12-24): las tres historias, con commit y push a `develop`. Reservado al usuario: pedir la lectura de los comentarios y el pull request a `main`.

## Pendiente

- Que una persona del equipo lea los comentarios (CA-87.3, CA-88.3 y CA-89.3). Se pueden leer con `cargo doc --workspace --no-deps --document-private-items --open`.
