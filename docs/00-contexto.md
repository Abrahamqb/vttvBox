> Estado: aprobado
> Última actualización: 2026-12-24
> Modo: new-project

# Contexto

## Problema

Quien quiere ver películas y series de distintas fuentes tiene que usar varias aplicaciones o sitios. Cada uno trae su propio catálogo, su propia forma de mostrar metadatos, su propio reproductor y su propio manejo de formatos de video y subtítulos. No hay un lugar neutral en el escritorio que reúna todo eso y que no dependa de una sola fuente de contenido. [inferido]

## Usuarios

- **Espectador (escritorio):** explora un catálogo de películas y series con sus metadatos, elige un título y lo reproduce eligiendo pista de audio y subtítulos. Usa perfiles locales, sin inicio de sesión. [inferido: el usuario describió la primera prueba desde este rol]

No se identificó otro tipo de usuario. Quienes escriben addons son terceros externos al proyecto y no son usuarios del producto.

## Restricciones

Solo las que declaró el usuario:

- El lenguaje principal es Rust.
- La interfaz usa GPUI, de forma nativa y como interfaz principal (decisión del usuario del 2026-12-18, que reemplaza a WinUI).
- Los addons y subtítulos se cargan con el motor de Stremio escrito en Rust, para tener toda la compatibilidad. `stremio-core` va embebido. Todo corre en el mismo proceso, sin puertos en uso, para poder compilar también para móviles: el motor de torrents viene integrado y apagado por defecto, y se activa solo con el consentimiento del usuario (declaración del usuario, 2026-12-20, AD-34).
- La reproducción debe ser flexible y cubrir la mayoría de los formatos de video. HLS, MKV y MP4 son ejemplos y no una lista cerrada.
- Los metadatos de películas y series salen de Cinemeta por defecto o TMDB con clave propia (AD-81).
- El contenido llega solo mediante extensiones (addons) externas, que no vienen incluidas. Los proveedores de contenido adicionales se agregarán más adelante. La aplicación avisa al usuario de que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo su propia responsabilidad. El proyecto se concibe como agregador neutral e intermediario tecnológico pasivo, amparado en el uso sustancial no infractor.
- La licencia de las dependencias no limita la elección (declaración del usuario, 2026-12-20, AD-35).
- No hay cuentas de usuario. Solo existen perfiles locales, sin inicio de sesión.
- El objetivo a largo plazo es que funcione en cualquier sistema operativo, incluidos los dispositivos móviles. El primer objetivo funcional es Windows.
- No hay fecha límite.
- El repositorio es público (AD-132).
- Flujo de trabajo del repositorio: solo existen `develop` y `main`. Todo el trabajo va directo a `develop` y pasa a `main` por pull request (confirmado por el usuario el 2026-12-18, AD-13).

El usuario no decidió el reproductor ni la estructura de capas. Las capas hexagonales de `AGENTS.md` las propuso el asistente y el usuario no las rechazó. Se registran como decisiones en `docs/03-arquitectura.md`.

## Equipo

Grupo de dos personas. Los roles de cada una no están registrados. Como el repositorio es público, los documentos usan roles y no nombres.

## Metodología

Elegida: flujo continuo basado en Kanban, sin límite de historias en curso, con prácticas XP (integración continua y revisión en el pull request de `develop` a `main`) y documentación previa (AD-133).
Razón: son dos personas sin fecha de entrega, y el alcance se descubre a medida que se prueba. Nadie ocupa el rol de product owner, así que las ceremonias de Scrum no tendrían contraparte. El límite anterior de dos historias no se usaba.
Consecuencias: no hay sprints ni velocidad. Cada historia pasa por estos estados:

1. **Propuesta:** está escrita, pero nadie la aprobó.
2. **Aprobada:** se puede empezar.
3. **En curso:** alguien la está implementando.
4. **Por verificar:** está implementada y le faltan criterios en `pass`.
5. **Verificada:** todos sus criterios están en `pass` en `docs/04-calidad.md`.

Las historias anteriores al 2026-12-24 conservan su texto de estado hasta que se toquen. Antes de publicar una versión se verifican todas las historias que incluye.

## Estándares de ingeniería

Se aplican a toda contribución (AD-134). Las reglas concretas de código, CI y proceso están en `AGENTS.md`.

| Área | Referencia | Uso en vttvBox |
| --- | --- | --- |
| Formato | [Rust Style Guide](https://doc.rust-lang.org/style-guide/) | `rustfmt` sin configuración propia, comprobado en la CI |
| Análisis estático | [Clippy](https://doc.rust-lang.org/clippy/) | Los avisos son errores. Una excepción es local y explica su motivo |
| Diseño de API | [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html) | Lista de revisión para lo público entre crates |
| Código `unsafe` | [Rust Reference](https://doc.rust-lang.org/reference/unsafe-keyword.html) | Solo donde lo permite `AGENTS.md`, con `// SAFETY:` en cada bloque, comprobado por Clippy |
| Documentación | [Convenciones de rustdoc](https://doc.rust-lang.org/rustdoc/how-to-write-documentation.html) | En español: qué hace, qué recibe y qué devuelve, con `# Errors` y `# Panics` si aplican. La CI lo exigirá crate por crate |
| Errores | [`thiserror`](https://docs.rs/thiserror) | Errores tipados en las bibliotecas. El detalle técnico va al registro y la persona ve un mensaje claro |
| Concurrencia | Propia | La interfaz no espera a la red, al disco ni al reproductor. Un trabajo que ya no hace falta se cancela o se descarta su respuesta |
| Pruebas | [The Rust Book, capítulo 11](https://doc.rust-lang.org/book/ch11-00-testing.html) | Unitarias, de contrato con `wiremock` y de propiedades con `proptest`. Cada error corregido trae su regresión. `#[ignore]` solo con motivo escrito |
| Seguridad | [OWASP ASVS](https://owasp.org/www-project-application-security-verification-standard/) | Lista de consulta donde aplique a una aplicación de escritorio: entrada externa, red y secretos. Falta un modelo de amenazas |
| Dependencias | [RustSec](https://rustsec.org/) | `cargo audit` y `cargo deny`, `Cargo.lock` versionado y versiones fijadas. `vendor/` se revisa a mano (`vendor/README.md`) |
| Rendimiento | ISO/IEC 25010 | Los umbrales están en `docs/02-requisitos.md`. Una mejora se afirma con una medición antes y después |
| Accesibilidad | [WCAG 2.2](https://www.w3.org/TR/WCAG22/) | Guía de contraste, foco y tamaño. Todo se puede usar con teclado y mando, también en modo Televisión |
| Datos | [SQLite](https://www.sqlite.org/lang_altertable.html) | Un cambio de esquema conserva los datos y se prueba desde una base anterior |
| Privacidad | `AGENTS.md`, secciones 3 y 6 | Los datos se quedan en el equipo. No se registran direcciones con credenciales ni datos personales |
| Commits | [Conventional Commits 1.0.0](https://www.conventionalcommits.org/es/v1.0.0/) | Con la historia o decisión, por ejemplo `feat(player): … (HU-80)` |
| Versiones | [Semantic Versioning 2.0.0](https://semver.org/lang/es/) | Antes de `1.0.0`, una función nueva sube la versión menor y una corrección, el parche |
| Publicación | Propia | Cada versión lleva registro de cambios e instalador con su SHA-256, y solo historias verificadas |
| Terminología | Glosario de este documento | Un término nuevo se añade aquí antes de usarlo |

## Glosario

- **Título:** película o serie del catálogo.
- **Catálogo:** lista de títulos que el usuario explora en la interfaz.
- **Metadatos:** datos descriptivos de un título (nombre, año, sinopsis, póster) obtenidos del proveedor elegido.
- **Addon:** extensión externa que expone catálogos, streams o subtítulos mediante el protocolo de Stremio. No forma parte del proyecto.
- **Stream:** fuente reproducible de un título, entregada por un addon.
- **Pista de audio:** una de las pistas de sonido de un stream (idioma o mezcla). [inferido: se interpretó "pista" como pista de audio]
- **Subtítulo:** texto sincronizado entregado por un addon o embebido en el stream.
- **Perfil:** conjunto local de preferencias y datos de un espectador, sin credenciales ni inicio de sesión.
- **Motor de torrents:** componente integrado en la aplicación que descarga por BitTorrent, en el dispositivo del usuario, los streams que lo requieren y se los entrega al reproductor dentro del mismo proceso. Viene apagado.
- **Reproductor:** componente que decodifica y muestra un stream.
- **Núcleo:** código en Rust con la lógica del producto, sin interfaz.
