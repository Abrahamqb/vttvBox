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
