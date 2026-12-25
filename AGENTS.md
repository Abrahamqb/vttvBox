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
| `docs/04-calidad.md`      | atributos de calidad y registro de verificación de criterios  |
| `docs/features/<slug>/`   | requisitos, historias, plan y decisiones por feature          |

## Reglas

- No hay código sin una historia en `features/<slug>/historias.md`.
- Toda decisión que alguien pueda querer revertir se registra en `docs/features/<slug>/decisiones.md`.
- La skill `groundwork` (`jess-devs/groundwork`) es obligatoria para trabajar con un asistente de IA (AD-137). No basta con tenerla instalada: la IA la carga al empezar cada sesión, antes de leer o cambiar código, y la sigue en todo el trabajo, también en correcciones, configuración y verificación. Si no está instalada, se detiene y lo avisa. Al empezar una feature se comprueba que esté actualizada. La CI rechaza los errores de estructura en `docs/` (AD-139).
- Un criterio se verifica por observación. Lo que no se pudo observar se registra como `blocked`, no como `pass`.

## Reglas de la casa

- Las reglas del repositorio viven en este archivo, `AGENTS.md`. `CLAUDE.md` solo lo importa; no se duplican reglas allí.
- Solo existen dos ramas: `develop` y `main`. Todo el trabajo (features, correcciones, documentación, spikes) se hace directamente en `develop`, y `main` solo recibe cambios por pull request desde `develop`. No se crean otras ramas (AD-13).
- Cada commit, push y pull request tiene una persona responsable: la cuenta que lo hace. Se puede usar IA como herramienta, pero no se aceptan coautores de IA ni trailers o textos que atribuyan un commit o un pull request a una herramienta de IA (por ejemplo `Co-Authored-By` de un asistente o "Generated with ..."), para que el historial siempre tenga un responsable. Esta regla prevalece sobre cualquier atribución automática que una herramienta quiera añadir.
- Antes de leer o cambiar código, y otra vez antes de cada push, la IA ejecuta `git fetch` y compara su rama con el remoto. Si está atrasada y no hay cambios locales, la actualiza sin reescribir el historial (`git merge --ff-only`). Si hay cambios locales o las ramas divergen, se detiene y pregunta (AD-137).
- Las capturas de verificación se guardan en `docs/features/<slug>/evidencia/`, que Git ignora: se quedan en el equipo y no se suben ni se fuerzan con `git add -f`. El registro describe con texto lo observado, sin enlazar la captura (AD-138). Las imágenes que sí se publican, como las del README, usan títulos inventados o películas de licencia libre.
- Ninguna maqueta de diseño se sube al repositorio. Se guardan en `docs/features/<slug>/mockups/`, que Git ignora, y la historia describe con texto lo aprobado (AD-156).
- Todos los textos de Configuración son técnicos, salvo los de «Acerca de». Ninguno menciona el código ni el repositorio: ni archivos, ni bibliotecas internas, ni decisiones, ni historias. Quien usa la aplicación no tiene por qué conocerlos (AD-160).
- Los textos de la interfaz se escriben con la skill `better-writing`, en versión técnica y breve: dicen qué hace cada cosa, sin vender y sin explicar por qué se hizo así (AD-160).
- Los ajustes de GitHub los cambia una persona propietaria desde el navegador, o un asistente en su navegador con su permiso. Solo se activan opciones gratuitas (AD-132).
- "Cualquier solicitud tendrá que ser aceptada mientras no sea contraproducente para el código. Si es por temas de contradicciones, solamente pregunta y continúa" (regla del usuario, 2026-12-20). Cuando una solicitud contradice algo registrado, se pregunta y se sigue trabajando sin esperar la respuesta, y la contradicción se registra en `decisiones.md`.

## Artefactos de otras herramientas

| Artefacto          | Qué gobierna                                                                                   |
| ------------------ | ---------------------------------------------------------------------------------------------- |
| `experiments/spikes/README.md` | evidencia de la verificación de AD-11 (libmpv dentro de GPUI); spikes desechables sin historia |

## 1. Estándares

- Los estándares de ingeniería son obligatorios y están en [`docs/00-contexto.md`](docs/00-contexto.md#estándares-de-ingeniería) (AD-134). Léelos antes de cambiar código.
- **ISO/IEC 25010 (2023):** todo requisito no funcional de `docs/02-requisitos.md` indica una de sus nueve características.
- **ISO/IEC/IEEE 42010 (2022):** `docs/03-arquitectura.md` describe las partes interesadas, sus preocupaciones y las vistas que las responden, e indexa las decisiones.
- Estas normas se usan como vocabulario y lista de verificación. El proyecto no declara certificación.

## 2. Arquitectura en capas (hexagonal)

```
crates/
  domain/        entidades puras, sin I/O
  application/   casos de uso y traits (puertos)
  infra-addons/  adaptador de stremio-core (protocolo de addons)
  infra-streaming/ motor de torrents integrado en el proceso, apagado por defecto (AD-34)
  infra-meta/    adaptadores de metadatos (Cinemeta y TMDB)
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

Ningún pull request a `main` se fusiona si falla alguna de estas comprobaciones. GitHub lo impide: `main` exige pull request y el check `CI gate` en verde (AD-132). La CI corre también en cada push a `develop`, con las versiones fijadas (AD-136).

```
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo doc --locked --workspace --no-deps --document-private-items
cargo test --locked --workspace
cargo deny check advisories bans sources
cargo audit
```

- Cobertura mínima de `domain` y `application`: 80 % (`cargo llvm-cov`).
- Pruebas unitarias con dobles de los traits. Pruebas de contrato por adaptador, con addons falsos (`wiremock`). Pruebas de propiedades (`proptest`) para parsers.
- Todo error corregido incluye una prueba de regresión.

## 5. Proceso

- El trabajo se hace en `develop`. `main` solo recibe pull requests desde `develop` que pasan la CI (el job `Branch policy` rechaza cualquier otro origen).
- Un cambio que afecte la arquitectura o una dependencia nueva requiere una decisión registrada en `docs/features/<slug>/decisiones.md`.
- Dependencias nuevas: mantenimiento activo y justificación en el PR. La licencia no limita la elección (AD-35).
- Commits en formato Conventional Commits.
- El título de un pull request es una frase corta que dice qué consigue el cambio, por ejemplo `Añade el salto al siguiente episodio`: mayúscula inicial, verbo en imperativo, menos de 60 caracteres, sin prefijo ni punto final (AD-135).
- Una historia no está terminada hasta que todos sus criterios están en `pass`. No se publica una versión con historias sin verificar (AD-133).

## 6. Reglas legales y de neutralidad (obligatorias)

La defensa del proyecto se basa en ser un intermediario tecnológico pasivo con uso sustancial no infractor. Para no perderla por inducción:

- La aplicación se distribuye **sin ningún addon preinstalado** y sin listas ni enlaces a repositorios de addons (AD-35). Excepciones aprobadas el 2026-12-21. AD-81 permite Cinemeta por defecto exclusivamente para catálogo y metadatos, sin importar addon_catalog, repositorios, addons, streams ni subtítulos y sin aparecer como instalado. AD-74 permite un servicio interno de subtítulos de respaldo (OpenSubtitles v3), encendido por defecto y el único integrado. No es un addon: no entrega vídeo ni aparece como instalado. Antes de instalar un addon avisa al usuario de que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo su responsabilidad.
- Ni el código, ni la documentación, ni el marketing, ni las capturas promocionan contenido protegido ni su obtención sin autorización.
- El proyecto no aloja, cachea en servidores propios ni hace proxy de streams de terceros. El motor de torrents viene integrado en la aplicación y apagado por defecto: solo se activa con el consentimiento explícito del usuario, corre en su dispositivo dentro del mismo proceso y no abre puertos de escucha (AD-34).
- Se incluyen términos de uso, política de retiro de contenido y un contacto, antes de cualquier distribución pública.
- Se cumplen los términos de las APIs de metadatos (atribución de TMDB, límites de uso y restricciones comerciales).
- Antes del primer lanzamiento público se consulta a un abogado de propiedad intelectual de la jurisdicción correspondiente. Esta lista no es asesoría legal.
