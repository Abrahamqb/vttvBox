# vttvBox — reglas obligatorias del proyecto

Agregador neutral de contenido (Rust + WinUI 3). Reproduce HLS, MKV y MP4 de proveedores externos mediante addons. Estas reglas son obligatorias: no se omiten sin un ADR aprobado que lo justifique.

## 1. Marco normativo

- **ISO/IEC 25010 (2023):** modelo de calidad. Todo requisito no funcional se clasifica en una de sus características (mantenibilidad, fiabilidad, seguridad, eficiencia de desempeño, usabilidad, compatibilidad, portabilidad) y se registra en `docs/requirements/nfr.md`.
- **ISO/IEC/IEEE 42010:** descripción de arquitectura. La arquitectura se documenta en `docs/architecture/` con vistas y stakeholders. Cada decisión relevante tiene un ADR en `docs/adr/NNNN-titulo.md`.
- **ISO/IEC 5055** y **ISO/IEC/IEEE 29119** son referencia para medir calidad de código y diseñar pruebas.
- Estas normas se usan como vocabulario y lista de verificación. El proyecto no declara certificación.

## 2. Arquitectura en capas (hexagonal)

```
crates/
  domain/        entidades puras, sin I/O
  application/   casos de uso y traits (puertos)
  infra-addons/  adaptador del protocolo de addons / stremio-core
  infra-meta/    adaptadores de metadatos (TMDB, Trakt)
  infra-player/  adaptador libmpv
  infra-store/   persistencia SQLite
  ffi-api/       frontera hacia WinUI (C ABI o gRPC local)
```

- Dirección de dependencias: `domain` ← `application` ← `infra-*` ← `ffi-api`. Nunca al revés.
- `domain` y `application` no dependen de ningún crate `infra-*`, de `tokio` I/O, de `reqwest` ni de `libmpv`.
- La UI (WinUI 3, C#) solo habla con `ffi-api`. No contiene lógica de negocio.
- Todo proveedor externo (metadatos, addons, reproductor, almacenamiento) se accede a través de un trait definido en `application`.

## 3. Reglas de código Rust

- `#![forbid(unsafe_code)]` en `domain` y `application`. El `unsafe` solo existe en `ffi-api` e `infra-player`, y cada bloque lleva un comentario `// SAFETY:` que justifica su validez.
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
- Un cambio que afecte la arquitectura o una dependencia nueva requiere un ADR.
- Dependencias nuevas: licencia compatible (verificada con `cargo deny`), mantenimiento activo y justificación en el PR.
- Commits en formato Conventional Commits.

## 6. Reglas legales y de neutralidad (obligatorias)

La defensa del proyecto se basa en ser un intermediario tecnológico pasivo con uso sustancial no infractor. Para no perderla por inducción:

- La aplicación se distribuye **sin ningún addon preinstalado** y sin listas ni enlaces a repositorios de addons que sirvan contenido sin licencia.
- Ni el código, ni la documentación, ni el marketing, ni las capturas promocionan contenido protegido ni su obtención sin autorización.
- El proyecto no aloja, cachea en servidores propios ni hace proxy de streams de terceros.
- Se incluyen términos de uso, política de retiro de contenido y un contacto, antes de cualquier distribución pública.
- Se cumplen los términos de las APIs de metadatos (atribución de TMDB, límites de uso y restricciones comerciales).
- Antes del primer lanzamiento público se consulta a un abogado de propiedad intelectual de la jurisdicción correspondiente. Esta lista no es asesoría legal.
