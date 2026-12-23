# vttvBox

vttvBox es un agregador neutral de contenido para escritorio, escrito en Rust con una interfaz nativa en GPUI. Reúne en una sola aplicación el catálogo de películas y series, sus metadatos y la reproducción de las fuentes que entregan los addons externos que instale el usuario.

La aplicación no incluye addons que entreguen contenido, ni listas o repositorios de addons. No aloja, no guarda en servidores propios y no hace de intermediario de ningún stream.

## Estado del proyecto

En desarrollo (versión 0.1.0). No hay instalador ni publicaciones descargables: se usa compilando el código fuente.

| Plataforma     | Situación                                                                     |
| -------------- | ----------------------------------------------------------------------------- |
| Windows x86_64 | Objetivo principal.                                                           |
| Linux x86_64   | La compilación descarga libmpv, pero el funcionamiento no se ha verificado.   |
| macOS          | Sin verificar. libmpv se debe instalar a mano.                                |

El registro de criterios verificados y pendientes está en [docs/04-calidad.md](docs/04-calidad.md).

## Funciones principales

- Catálogo y búsqueda de películas y series, con fichas, temporadas y episodios.
- Reproducción mediante libmpv (HLS, MKV, MP4 y otros formatos), con selección de pista de audio y subtítulos.
- Gestión de addons compatibles con el protocolo de Stremio.
- Perfiles locales sin inicio de sesión, con favoritos, pendientes, colecciones, historial y progreso.
- Idioma preferente, orden y filtro de fuentes por perfil.
- Motor de torrents integrado, apagado por defecto.
- Control con teclado, ratón y mando.

## Estructura

Arquitectura en capas (hexagonal). La dirección de dependencias es `domain` <- `application` <- `infra-*` <- `ui-gpui`.

```
crates/
  domain/           Entidades puras, sin entrada ni salida
  application/      Casos de uso y puertos (traits)
  infra-addons/     Protocolo de addons, sobre stremio-core
  infra-meta/       Metadatos: Cinemeta, TMDB y Wikimedia
  infra-player/     Reproductor, con libmpv
  infra-store/      Persistencia en SQLite
  infra-streaming/  Motor de torrents, sobre librqbit
  ui-gpui/          Interfaz GPUI y raíz de composición (binario vttvbox)
docs/               Contexto, alcance, requisitos, arquitectura, calidad y decisiones
experiments/        Pruebas desechables, fuera del producto
vendor/             Copia parcheada de librqbit (ver vendor/README.md)
```

## Servicios externos

La aplicación necesita conexión a internet.

| Servicio | Uso | Cuándo se usa |
| --- | --- | --- |
| Cinemeta (`v3-cinemeta.strem.io` y sus servidores de imágenes) | Catálogo, metadatos y carátulas | Por defecto. No requiere clave. |
| TMDB (`api.themoviedb.org`, `image.tmdb.org`) | Catálogo y metadatos alternativos | Solo si el usuario lo activa con su propia clave. |
| Wikidata y Wikimedia Commons | Fotografías del reparto, con su licencia y fuente | Al mostrar el reparto. |
| OpenSubtitles v3 (`opensubtitles-v3.strem.io`) | Subtítulos de respaldo | Encendido por defecto. |
| Addons instalados por el usuario | Fuentes de vídeo y subtítulos | Solo los que el usuario añada. |
| Red BitTorrent | Reproducción de fuentes torrent | Solo si el usuario activa el motor. |
| GitHub (`flow-vid/flowvid-libmpv-desktop`) | Descarga de libmpv | Solo al compilar, si la biblioteca falta. |

This product uses the TMDB API but is not endorsed or certified by TMDB.

## Requisitos para compilar

- Git.
- [Rust](https://rustup.rs) estable, con soporte para la edición 2024.
- En Windows: Visual Studio Build Tools con la carga de trabajo "Desarrollo para el escritorio con C++" y el Windows SDK.
- `curl` y `tar`, incluidos en Windows 10 o posterior.

En Linux se necesitan además las bibliotecas de desarrollo que exige GPUI. No se ha verificado una lista para este proyecto.

## Descarga y compilación

```sh
git clone https://github.com/Abrahamqb/vttvBox.git
cd vttvBox
cargo build --release
```

El ejecutable queda en `target/release/vttvbox.exe` (Windows) o `target/release/vttvbox` (Linux). Para compilar y abrir en un solo paso:

```sh
cargo run --release -p ui-gpui
```

La primera compilación descarga las dependencias y libmpv (unos 26 MB en Windows y 14 MB en Linux), comprueba su SHA-256 y la deja junto al ejecutable. Si la descarga falla, la compilación termina con un aviso y el vídeo no funciona hasta que se vuelva a compilar con conexión o se indique otra biblioteca con `VTTVBOX_LIBMPV`.

Para copiar la aplicación a otra carpeta, el ejecutable y la biblioteca (`libmpv-2.dll` o `libmpv.so.2`) deben permanecer juntos.

## Configuración

No se requiere configuración para empezar. Opcionalmente se puede copiar `.env.example` a `.env`, que no se versiona.

| Variable | Uso |
| --- | --- |
| `TMDB_API_KEY` | Clave de TMDB (v3) o token de lectura (v4). También se puede introducir en la aplicación, en Configuración, donde se guarda en el almacén de credenciales del sistema. |
| `VTTVBOX_LIBMPV` | Ruta completa a una biblioteca libmpv distinta. |
| `TMDB_IMAGE_BASE` | Servidor de imágenes alternativo. Solo para pruebas. |

Los datos de la aplicación se guardan en una base SQLite:

| Sistema | Ruta |
| --- | --- |
| Windows | `%LOCALAPPDATA%\vttvBox\vttvbox.db` |
| Linux | `$XDG_DATA_HOME/vttvBox/vttvbox.db` o `~/.local/share/vttvBox/vttvbox.db` |
| macOS | `~/Library/Application Support/vttvBox/vttvbox.db` |

## Controles de teclado

| Tecla | Acción |
| --- | --- |
| Flechas | Mover el foco |
| Intro | Activar |
| Esc o Alt + Izquierda | Volver |
| Espacio | Pausar o reanudar |
| F | Pantalla completa |
| M | Silenciar |
| T | Elegir audio y subtítulos |

## Desarrollo

Comprobaciones que ejecuta la integración continua:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check advisories bans sources
cargo audit
```

La cobertura mínima de `domain` y `application` es del 80 % (`cargo llvm-cov`).

Solo existen las ramas `develop` y `main`. El trabajo se hace en `develop` y llega a `main` por pull request. Las reglas completas están en [AGENTS.md](AGENTS.md).

## Documentación

- [Contexto](docs/00-contexto.md)
- [Alcance](docs/01-alcance.md)
- [Requisitos](docs/02-requisitos.md)
- [Arquitectura](docs/03-arquitectura.md)
- [Calidad](docs/04-calidad.md)
- [Features y decisiones](docs/features/)

## Aviso sobre addons y uso responsable

Los addons externos no están asociados a este proyecto, pueden ser peligrosos y se usan bajo la responsabilidad de quien los instala. El usuario es responsable de acceder únicamente a contenido para el que tenga autorización.

Los términos de uso, la política de retiro de contenido y el contacto correspondiente están pendientes y son obligatorios antes de cualquier distribución pública.
