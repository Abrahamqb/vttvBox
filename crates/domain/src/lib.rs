//! Entidades del producto, sin I/O.
#![forbid(unsafe_code)]

mod language;
mod media;
mod profiles;
mod stream_language;
mod stream_text;

pub use language::{Language, is_commentary, is_forced, is_sdh};
pub use media::{is_known_non_media, is_video_file};
pub use profiles::{
    AudioPreference, NAME_MAX_CHARS, Preferences, Profile, ProfileId, ProfileNameError,
    validate_profile_name,
};

/// Tipo de título del catálogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TitleKind {
    /// Película.
    Movie,
    /// Serie, con temporadas y episodios.
    Series,
}

/// Película o serie con los metadatos que se muestran en el catálogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    /// Identificador del título en el proveedor de metadatos (TMDB).
    pub id: u64,
    /// Si es película o serie.
    pub kind: TitleKind,
    /// Nombre con el que se muestra.
    pub name: String,
    /// Año de estreno (películas) o de primera emisión (series), si el proveedor lo conoce.
    pub year: Option<u16>,
    /// Resumen del argumento; puede venir vacío.
    pub synopsis: String,
    /// Dirección de la imagen del póster, si el proveedor la tiene.
    pub poster: Option<String>,
    /// Idioma en que se hizo, si el proveedor lo da (CA-60.2). No se guarda en la biblioteca.
    pub original_language: Option<Language>,
}

/// Metadatos de una ficha de película o serie (RF-01.2, RF-08.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleDetails {
    /// Los datos que ya se veían en su tarjeta.
    pub title: Title,
    /// Dirección de la imagen de fondo, si el proveedor la tiene.
    pub backdrop: Option<String>,
    /// Nombres de los géneros.
    pub genres: Vec<String>,
    /// Duración en minutos, si se conoce.
    pub runtime_minutes: Option<u16>,
    /// Nombres de quienes la dirigieron.
    pub directors: Vec<String>,
    /// Reparto, en el orden del proveedor.
    pub cast: Vec<CastMember>,
    /// Títulos que el proveedor recomienda a partir de este.
    pub recommendations: Vec<Title>,
    /// Número de temporadas declarado por el proveedor, para una serie.
    pub season_count: Option<u16>,
    /// Temporadas de una serie; vacío en una película.
    pub seasons: Vec<Season>,
}

/// Persona del reparto de un título.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastMember {
    /// Nombre de la persona.
    pub name: String,
    /// Personaje que interpreta, si se conoce.
    pub character: Option<String>,
    /// Dirección de su foto, si la hay.
    pub portrait: Option<String>,
}

/// Addon instalado por el usuario. Se identifica por la dirección de su manifiesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addon {
    /// Dirección del manifiesto. Puede llevar claves: no se registra.
    pub manifest_url: String,
    /// Nombre que declara el manifiesto.
    pub name: String,
    /// Versión del manifiesto, ausente en instalaciones migradas.
    pub version: Option<String>,
    /// Nombres de los recursos y tipos globales que declara el manifiesto.
    pub resources: Vec<String>,
    /// Tipos de contenido que declara, como `movie` o `series`.
    pub types: Vec<String>,
}

/// Stream reproducible que ofrece un addon para una película (RF-04.1).
///
/// La dirección puede llevar credenciales: no se registra ni se muestra completa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    /// Nombre del addon que lo ofrece.
    pub addon: String,
    /// Nombre que le da el addon (calidad, formato, etc.); puede venir vacío.
    pub name: String,
    /// Descripción libre del addon, de la que se leen idiomas, semillas y tamaño; puede venir
    /// vacía.
    pub description: String,
    /// Tamaño del vídeo en bytes, cuando el addon lo declara.
    pub size_bytes: Option<u64>,
    /// `behaviorHints.bingeGroup`: el addon lo repite en la fuente equivalente de otro episodio.
    pub binge_group: Option<String>,
    /// De dónde se lee el medio.
    pub source: StreamSource,
    /// Subtítulos externos que el addon ofrece junto con este stream (RF-07.1).
    pub subtitles: Vec<Subtitle>,
}

/// De dónde se lee un stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamSource {
    /// Dirección `http(s)` del medio.
    Url(String),
    /// Archivo de un torrent; lo reproduce el motor de torrents (RF-11.2, AD-34).
    Torrent(TorrentFile),
}

/// Archivo de un torrent que ofrece un addon (`infoHash`, `fileIdx` y `sources`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentFile {
    /// Hash del torrent: 40 caracteres hexadecimales en minúscula.
    pub info_hash: String,
    /// Índice del archivo dentro del torrent; sin él, o si no es un video, se elige el video
    /// más grande (HU-40).
    pub file_index: Option<u32>,
    /// Trackers que sugiere el addon (`udp://`, `http://`…).
    pub trackers: Vec<String>,
}

/// Subtítulo externo que ofrece un addon. Su dirección es dato de un tercero: no se
/// registra ni se muestra completa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtitle {
    /// Dirección `http(s)` del archivo de subtítulos.
    pub url: String,
    /// Idioma que declara el addon (por ejemplo `spa`); puede venir vacío.
    pub lang: String,
}

/// Temporada de una serie (RF-08.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Season {
    /// Número de la temporada; la 0 son los especiales.
    pub number: u16,
    /// Nombre que da el proveedor de metadatos (por ejemplo "Temporada 1").
    pub name: String,
    /// Episodios que tiene según el proveedor.
    pub episode_count: u16,
}

/// Episodio de una temporada (RF-08.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Episode {
    /// Número de la temporada a la que pertenece.
    pub season: u16,
    /// Número del episodio dentro de la temporada.
    pub number: u16,
    /// Nombre del episodio; puede venir vacío.
    pub name: String,
    /// Duración en minutos, si se conoce.
    pub runtime_minutes: Option<u16>,
    /// Dirección de su miniatura, si la hay.
    pub thumbnail: Option<String>,
    /// Ya se emitió, según la fecha del proveedor; sin fecha cuenta como no emitido.
    pub aired: bool,
}
