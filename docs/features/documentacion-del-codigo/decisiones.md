> Estado: aprobado por el usuario el 2026-12-24, al pedir la feature completa
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: documentación del código

## AD-140: Documentación obligatoria en lo que se usa fuera de su módulo
Date: 2026-12-24
Context: el usuario pidió documentar el código completo y que la CI lo exija. `missing_docs` solo mira lo público de una biblioteca, así que no ve casi nada de `ui-gpui`, que es un ejecutable, ni lo interno de los adaptadores.
Options:
- A) Sumar `missing_docs_in_private_items` de Clippy con `missing-docs-in-crate-items`: exige comentario en todo lo que se usa fuera de su módulo.
- B) Solo `missing_docs`. La interfaz quedaría sin control.
- C) Exigirlo también en los detalles privados de cada módulo. Son muchos más comentarios, sobre código que se entiende leyendo ese mismo archivo.
Decision: A (elegida por el asistente con el trabajo delegado por el usuario).
Consequences: Clippy rechaza un elemento nuevo sin comentario, o sin sus errores y pánicos. La CI genera además la documentación y falla si tiene enlaces rotos o HTML mal cerrado. Los lints están en `Cargo.toml` y su alcance en `clippy.toml`. Las pruebas no necesitan comentarios.
Status: active
