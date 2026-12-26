<p align="center"><img src="docs/readme/portada.svg" width="100%" alt="vttvBox, la tele de tu PC. No te pide correo, contraseña ni tarjeta."></p>

Abres la aplicación, eliges quién está viendo y sigues donde te quedaste. vttvBox junta películas y series en un solo catálogo y reproduce las fuentes que tú agregues. Tus perfiles y tu historial se quedan en tu PC.

**En desarrollo.** Todavía no se puede descargar.

[Cómo va](#cómo-va) &nbsp;·&nbsp; [Lo que no hace](#lo-que-no-hace) &nbsp;·&nbsp; [Para quien programa](#para-quien-programa)

<p><img src="docs/readme/biblioteca.webp" width="100%" alt="Biblioteca de vttvBox: una fila para continuar viendo, con el avance de cada película, y debajo los pósteres de las pendientes."></p>

## Sigue justo donde te quedaste

<img src="assets/icons/mango/original/redondo/192.png" width="52" align="left" alt="">
Pausaste a mitad de la película y te fuiste a dormir. Mañana estará primera en la fila, con lo que falta a la vista.<br clear="left"><br>

<p><img src="docs/readme/ficha.webp" width="100%" alt="Ficha de la película Spring. El botón Continuar lleva debajo una barra con el avance, y arriba se lee que quedan 3 minutos."></p>

## Primero la película, después los botones

<img src="assets/icons/mango/estrella/redondo/192.png" width="52" align="left" alt="">
Los controles se esconden mientras miras. Elige audio y subtítulos sin salir del video: si la fuente trae tu idioma, empieza en él desde el primer segundo.<br clear="left"><br>

<p><img src="docs/readme/reproductor.webp" width="100%" alt="Reproductor de vttvBox con un tráiler de Sintel en pausa y los controles debajo."></p>

¿La ves desde el sofá? El modo Televisión agranda todo, y puedes moverte con las flechas del teclado o con un mando.

## Cada quien con lo suyo

<img src="assets/icons/mango/amor/redondo/192.png" width="52" align="left" alt="">
Tu historial no se mezcla con el de tu hermano. Cada perfil guarda su idioma, sus favoritos y sus colecciones. No hay cuentas: escribes un nombre y entras.<br clear="left"><br>

<p><img src="docs/readme/perfiles.webp" width="100%" alt="Selector de perfiles con Ana, Leo e Invitados, cada uno con un avatar de cuadros de colores."></p>

## Lo que no hace

<img src="assets/icons/mango/traviesa/redondo/192.png" width="52" align="left" alt="">
vttvBox pone la pantalla. Lo que se ve en ella lo eliges tú.<br clear="left"><br>

- **No trae películas.** Muestra un catálogo, pero para reproducir hacen falta fuentes, y esas vienen de los addons que instales.
- **No recomienda addons.** No incluye ninguno que entregue contenido, ni listas ni enlaces para encontrarlos.
- **No enciende los torrents.** El motor viene apagado, te pide permiso y vuelve a apagarse al cerrar la aplicación.
- **No tiene anuncios ni registro.** Tampoco un servidor propio que guarde lo que ves. Sí consulta [otros servicios](#para-quien-programa), por ejemplo para traer pósteres y subtítulos.

Los addons son de terceros, no están asociados a este proyecto y pueden ser peligrosos: instala solo los que conozcas, bajo tu responsabilidad. Úsalos únicamente con contenido para el que tengas autorización, como las películas libres de las capturas.

## Cómo va

vttvBox es la versión 0.1.0 y aún no hay instalador. Lo publicaremos aquí cuando esté listo.

| Plataforma     | Situación                                                                     |
| -------------- | ----------------------------------------------------------------------------- |
| Windows x86_64 | Objetivo principal.                                                           |
| Linux x86_64   | Funciona en una distribución basada en Arch con Wayland. El mando no.          |
| macOS          | Sin verificar. libmpv se debe instalar a mano.                                |

El mando funciona en las pruebas automáticas, pero falta probarlo con más modelos reales. Si algo falla, [cuéntalo en un issue](https://github.com/vttvteam/vttvBox/issues).

## Para quien programa

Rust de principio a fin: interfaz nativa con GPUI, video con libmpv y el protocolo de addons de Stremio, todo en un solo proceso. Abre lo que necesites.

<details>
<summary><b>Atajos de teclado</b></summary>

| Tecla | Acción |
| --- | --- |
| Flechas | Mover el foco |
| Intro | Activar |
| Esc o Alt + Izquierda | Volver |
| Espacio | Pausar o reanudar |
| F11 | Pantalla completa |
| F | Pantalla completa, en el reproductor |
| M | Silenciar |
| T | Elegir audio y subtítulos |
| P y N | Episodio anterior y siguiente |

</details>

<details>
<summary><b>Compilar y mover la aplicación</b></summary>

Necesitas:

- Git.
- [Rust](https://rustup.rs) estable, con soporte para la edición 2024.
- En Windows: Visual Studio Build Tools con la carga de trabajo "Desarrollo para el escritorio con C++" y el Windows SDK.
- `curl` y `tar`, incluidos en Windows 10 o posterior.
- Una clave de API de TMDB propia. El repositorio no incluye ninguna; se pide gratis, para uso no comercial, en [themoviedb.org](https://www.themoviedb.org/settings/api).

En Linux se necesitan además las bibliotecas de desarrollo que exige GPUI. No se ha verificado una lista para este proyecto.

```sh
git clone https://github.com/vttvteam/vttvBox.git
cd vttvBox
cp .env.example .env
```

Escribe tu clave en `.env`, que Git ignora, como valor de `TMDB_API_KEY`. Después compila:

```sh
cargo build --release
```

La clave queda integrada en el ejecutable y quien lo reciba puede extraerla. Sin clave también compila, pero el catálogo no carga hasta poner una en **Configuración → Catálogo**.

El ejecutable queda en `target/release/vttvbox.exe` (Windows) o `target/release/vttvbox` (Linux). Para compilar y abrir en un solo paso:

```sh
cargo run --release -p ui-gpui
```

La primera compilación descarga las dependencias y libmpv (unos 26 MB en Windows y 14 MB en Linux), comprueba su SHA-256 y la deja junto al ejecutable. Si la descarga falla, la compilación termina con un aviso y el vídeo no funciona hasta que se vuelva a compilar con conexión o se indique otra biblioteca con `VTTVBOX_LIBMPV`.

Para copiar la aplicación a otra carpeta, el ejecutable y la biblioteca (`libmpv-2.dll` o `libmpv.so.2`) deben permanecer juntos.

</details>

<details>
<summary><b>Configuración y datos guardados</b></summary>

La versión publicada trae una clave de TMDB y el catálogo funciona sin configurar nada. Se puede usar una propia en **Configuración → Catálogo**. Si compilas la aplicación, necesitas una clave propia: mira «Compilar y mover la aplicación».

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

Las imágenes y el vídeo temporal van a la misma carpeta en Windows, a `$XDG_CACHE_HOME/vttvBox` o `~/.cache/vttvBox` en Linux y a `~/Library/Caches/vttvBox` en macOS. En **Configuración → Almacenamiento** se puede elegir otra carpeta para ellos, o activar el modo portable, que guarda todo en `vttvBox-datos`, junto a la aplicación.

</details>

<details>
<summary><b>Servicios externos que usa</b></summary>

La aplicación necesita conexión a internet.

| Servicio | Uso | Cuándo se usa |
| --- | --- | --- |
| TMDB (`api.themoviedb.org`, `image.tmdb.org`) | Catálogo, metadatos y carátulas | Siempre. Admite una clave propia. |
| OpenSubtitles v3 (`opensubtitles-v3.strem.io`) | Subtítulos de respaldo | Encendido por defecto. |
| [TheIntroDB](https://theintrodb.org) (`api.theintrodb.org`) | Tiempos para omitir intros | Al reproducir. Encendido por defecto; se apaga en Configuración. |
| Addons instalados por el usuario | Fuentes de vídeo y subtítulos | Solo los que el usuario añada. |
| Red BitTorrent | Reproducción de fuentes torrent | Solo si el usuario activa el motor. |
| GitHub (`flow-vid/flowvid-libmpv-desktop`) | Descarga de libmpv | Solo al compilar, si la biblioteca falta. |

</details>

<details>
<summary><b>Estructura del código</b></summary>

Arquitectura en capas (hexagonal). La dirección de dependencias es `domain` <- `application` <- `infra-*` <- `ui-gpui`.

```
crates/
  domain/           Entidades puras, sin entrada ni salida
  application/      Casos de uso y puertos (traits)
  infra-addons/     Protocolo de addons, sobre stremio-core
  infra-meta/       Metadatos: TMDB y TheIntroDB
  infra-player/     Reproductor, con libmpv
  infra-store/      Persistencia en SQLite
  infra-streaming/  Motor de torrents, sobre librqbit
  ui-gpui/          Interfaz GPUI y raíz de composición (binario vttvbox)
docs/               Contexto, alcance, requisitos, arquitectura, calidad y decisiones
experiments/        Pruebas desechables, fuera del producto
vendor/             Copia parcheada de librqbit (ver vendor/README.md)
```

</details>

<details>
<summary><b>Desarrollo y comprobaciones</b></summary>

Comprobaciones que ejecuta la integración continua:

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo doc --locked --workspace --no-deps --document-private-items
cargo test --locked --workspace
cargo deny check advisories bans sources
cargo audit
```

La cobertura mínima de `domain` y `application` es del 80 % (`cargo llvm-cov`).

Solo existen las ramas `develop` y `main`. El trabajo se hace en `develop` y llega a `main` por pull request. Las reglas completas están en [AGENTS.md](AGENTS.md).

</details>

<details>
<summary><b>Documentación del proyecto</b></summary>

- [Contexto](docs/00-contexto.md)
- [Alcance](docs/01-alcance.md)
- [Requisitos](docs/02-requisitos.md)
- [Arquitectura](docs/03-arquitectura.md)
- [Calidad](docs/04-calidad.md)
- [Features y decisiones](docs/features/)
- [Criterios verificados y pendientes](docs/04-calidad.md)

</details>

## Licencia

vttvBox usa la licencia [PolyForm Noncommercial 1.0.0](LICENSE.md). Puedes usar, modificar y compartir el código, también en un fork, siempre que no sea con fines comerciales. Manda el texto de la licencia, no este resumen.

Quien comparta el código debe conservar esta línea:

    Required Notice: Copyright vttvteam (https://github.com/vttvteam/vttvBox)

Las partes de terceros conservan su propia licencia: `vendor/librqbit` ([Apache 2.0](vendor/LICENSE-APACHE-2.0), © Igor Katson), la letra, los iconos y los avatares ([crates/ui-gpui/assets](crates/ui-gpui/assets/)) y las dependencias.

## Créditos

Las películas de las capturas son proyectos abiertos de [Blender Studio](https://studio.blender.org/films/): *Sintel*, *Charge*, *Spring*, *Cosmos Laundromat*, *Tears of Steel*, *Sprite Fright*, *Big Buck Bunny* y *Elephants Dream*. © Blender Foundation, con licencia [Creative Commons Atribución 4.0](https://creativecommons.org/licenses/by/4.0/deed.es).

This product uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB. La letra es [Inter](https://rsms.me/inter/) (SIL OFL 1.1) y los iconos son de [Hugeicons](https://hugeicons.com) (MIT).

Los términos de uso, la política de retiro de contenido y el contacto correspondiente están pendientes y son obligatorios antes de cualquier distribución pública.
