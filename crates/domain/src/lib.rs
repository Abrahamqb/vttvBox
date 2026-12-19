//! Entidades del producto, sin I/O.
#![forbid(unsafe_code)]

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
}

/// Addon instalado por el usuario. Se identifica por la dirección de su manifiesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addon {
    pub manifest_url: String,
    /// Nombre que declara el manifiesto.
    pub name: String,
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
    /// Dirección `http(s)` del medio.
    pub url: String,
    /// Subtítulos externos que el addon ofrece junto con este stream (RF-07.1).
    pub subtitles: Vec<Subtitle>,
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
