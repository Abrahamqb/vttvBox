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
    Movie,
    Series,
}

/// Película o serie con los metadatos que se muestran en el catálogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    /// Identificador del título en el proveedor de metadatos (TMDB).
    pub id: u64,
    pub kind: TitleKind,
    pub name: String,
    /// Año de estreno (películas) o de primera emisión (series), si el proveedor lo conoce.
    pub year: Option<u16>,
    pub synopsis: String,
    /// Dirección de la imagen del póster, si el proveedor la tiene.
    pub poster: Option<String>,
    /// Idioma en que se hizo, si el proveedor lo da (CA-60.2). No se guarda en la biblioteca.
    pub original_language: Option<Language>,
}

/// Metadatos de una ficha de película o serie (RF-01.2, RF-08.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleDetails {
    pub title: Title,
    pub backdrop: Option<String>,
    pub genres: Vec<String>,
    pub runtime_minutes: Option<u16>,
    pub directors: Vec<String>,
    pub cast: Vec<CastMember>,
    pub recommendations: Vec<Title>,
    /// Número de temporadas declarado por el proveedor, para una serie.
    pub season_count: Option<u16>,
    pub seasons: Vec<Season>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastMember {
    pub name: String,
    pub character: Option<String>,
    pub portrait: Option<String>,
}

/// Addon instalado por el usuario. Se identifica por la dirección de su manifiesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addon {
    pub manifest_url: String,
    /// Nombre que declara el manifiesto.
    pub name: String,
    /// Versión del manifiesto, ausente en instalaciones migradas.
    pub version: Option<String>,
    /// Nombres de los recursos y tipos globales que declara el manifiesto.
    pub resources: Vec<String>,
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
    pub season: u16,
    pub number: u16,
    /// Nombre del episodio; puede venir vacío.
    pub name: String,
    pub runtime_minutes: Option<u16>,
    pub thumbnail: Option<String>,
    /// Ya se emitió, según la fecha del proveedor; sin fecha cuenta como no emitido.
    pub aired: bool,
}
