# vttvBox — reglas obligatorias del proyecto

Agregador neutral de contenido (Rust + GPUI). Reproduce HLS, MKV y MP4 de proveedores externos mediante addons. Estas reglas son obligatorias: no se omiten sin una decisión registrada y aprobada que lo justifique.

## Documentación

Las decisiones que gobiernan este repositorio viven en `docs/`. Léelas antes de cambiar código.

| Archivo                   | Qué contiene                                                  |
| ------------------------- | ------------------------------------------------------------- |
| `docs/00-contexto.md`     | problema, usuarios, restricciones, metodología                |
| `docs/01-alcance.md`      | dentro y fuera del alcance, supuestos, preguntas abiertas     |
| `docs/02-requisitos.md`   | requisitos funcionales y no funcionales del sistema           |
| `docs/03-arquitectura.md` | estructura, límites y el índice de decisiones                 |
| `docs/features/<slug>/`   | requisitos, historias, plan y decisiones por feature          |

El documento 04-calidad se añade a esta tabla cuando se creen.

## Reglas

- No hay código sin una historia en `features/<slug>/historias.md`.
- Toda decisión que alguien pueda querer revertir se registra en `docs/features/<slug>/decisiones.md`.
- Un criterio se verifica por observación. Lo que no se pudo observar se registra como `blocked`, no como `pass`.

## Reglas de la casa

- `main` solo recibe cambios por pull request. El desarrollo de features se hace desde la rama `develop`.
- Cada commit, push y pull request tiene una persona responsable: la cuenta que lo hace. Se puede usar IA como herramienta, pero no se aceptan coautores de IA ni trailers o textos que atribuyan un commit o un pull request a una herramienta de IA (por ejemplo `Co-Authored-By` de un asistente o "Generated with ..."), para que el historial siempre tenga un responsable. Esta regla prevalece sobre cualquier atribución automática que una herramienta quiera añadir.

## 1. Marco normativo

- **ISO/IEC 25010 (2023):** modelo de calidad. Todo requisito no funcional se clasifica en una de sus características (mantenibilidad, fiabilidad, seguridad, eficiencia de desempeño, usabilidad, compatibilidad, portabilidad) y se registra en `docs/02-requisitos.md`.
- **ISO/IEC/IEEE 42010:** descripción de arquitectura. La arquitectura se documenta en el documento de arquitectura (`docs/03-arquitectura.md`) con vistas y stakeholders. Cada decisión relevante se registra en `docs/features/<slug>/decisiones.md` y se indexa en ese documento.
- **ISO/IEC 5055** y **ISO/IEC/IEEE 29119** son referencia para medir calidad de código y diseñar pruebas.
- Estas normas se usan como vocabulario y lista de verificación. El proyecto no declara certificación.

## 2. Arquitectura en capas (hexagonal)

```
crates/
  domain/        entidades puras, sin I/O
  application/   casos de uso y traits (puertos)
  infra-addons/  adaptador de stremio-core (protocolo de addons)
  infra-streaming/ gestión del módulo opcional del servidor de streaming (stream-server)
  infra-meta/    adaptadores de metadatos (TMDB, Trakt)
  infra-player/  puerto del reproductor, con backend libmpv
  infra-store/   persistencia SQLite
  ui-gpui/       interfaz GPUI y raíz de composición
```

- Dirección de dependencias: `domain` ← `application` ← `infra-*` ← `ui-gpui`. Nunca al revés.
- `domain` y `application` no dependen de ningún crate `infra-*`, de `tokio` I/O, de `reqwest` ni de ningún reproductor concreto.
- La UI (GPUI) solo habla con `application`. No contiene lógica de negocio.
- Todo proveedor externo (metadatos, addons, reproductor, almacenamiento) se accede a través de un trait definido en `application`.

## 3. Reglas de código Rust

- `#![forbid(unsafe_code)]` en `domain` y `application`. El `unsafe` solo existe en `infra-player` y en las integraciones nativas de `ui-gpui`, y cada bloque lleva un comentario `// SAFETY:` que justifica su validez.
- Errores: `thiserror` en librerías, `anyhow` solo en binarios. Prohibido `unwrap()` y `expect()` fuera de pruebas, salvo invariantes documentadas.
- Sin `panic!` en rutas de ejecución normales.
- Un módulo, una responsabilidad. Se respeta el umbral de `clippy::cognitive_complexity`.
- Todo dato externo (respuestas de addons, JSON, URLs) se valida con `serde` tipado antes de entrar al dominio.
- Toda llamada de red lleva timeout, límite de tamaño de respuesta y reintentos con backoff.
- Registro con `tracing`. No se registran URLs de streams con credenciales ni datos personales.

## 4. Pruebas y puertas de calidad (CI obligatoria)

Ningún cambio se fusiona si falla alguna de estas comprobaciones:

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
cargo audit
```

- Cobertura mínima de `domain` y `application`: 80 % (`cargo llvm-cov`).
- Pruebas unitarias con dobles de los traits. Pruebas de contrato por adaptador, con addons falsos (`wiremock`). Pruebas de propiedades (`proptest`) para parsers.
- Todo error corregido incluye una prueba de regresión.

## 5. Proceso

- Cambios por rama y pull request. `main` solo recibe cambios que pasan la CI.
- Un cambio que afecte la arquitectura o una dependencia nueva requiere una decisión registrada en `docs/features/<slug>/decisiones.md`.
- Dependencias nuevas: licencia compatible (verificada con `cargo deny`), mantenimiento activo y justificación en el PR.
- Commits en formato Conventional Commits.

## 6. Reglas legales y de neutralidad (obligatorias)

La defensa del proyecto se basa en ser un intermediario tecnológico pasivo con uso sustancial no infractor. Para no perderla por inducción:

- La aplicación se distribuye **sin ningún addon preinstalado** y sin listas ni enlaces a repositorios de addons que sirvan contenido sin licencia. Antes de instalar un addon avisa al usuario de que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo su responsabilidad.
- Ni el código, ni la documentación, ni el marketing, ni las capturas promocionan contenido protegido ni su obtención sin autorización.
- El proyecto no aloja, cachea en servidores propios ni hace proxy de streams de terceros. El servidor de streaming es un módulo opcional: no viene incluido ni se ejecuta por defecto, se descarga solo con el consentimiento explícito del usuario, con versión fijada, y corre en el dispositivo del usuario.
- Se incluyen términos de uso, política de retiro de contenido y un contacto, antes de cualquier distribución pública.
- Se cumplen los términos de las APIs de metadatos (atribución de TMDB, límites de uso y restricciones comerciales).
- Antes del primer lanzamiento público se consulta a un abogado de propiedad intelectual de la jurisdicción correspondiente. Esta lista no es asesoría legal.
