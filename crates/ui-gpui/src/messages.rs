//! Mensajes visibles para errores tipados. El detalle técnico se registra en el punto de fallo.

use application::{
    AddonError, MetadataError, PlayerError, ProfileError, StreamsError, TorrentError,
};
use infra_meta::ConfigError;

pub const OFFLINE: &str = "No hay conexión. Revisa tu red e inténtalo de nuevo.";
pub const TITLES: &str = "No se pudieron cargar los títulos. Inténtalo de nuevo en unos minutos.";
pub const PLAY: &str = "No se pudo reproducir esta fuente. Prueba con otra.";
pub const START_TORRENTS: &str = "No se pudo activar el motor de torrents. Inténtalo de nuevo.";
pub const STORE: &str =
    "No se pudieron abrir tus datos. Cierra otras ventanas de vttvBox e inténtalo de nuevo.";
const TMDB: &str = "Revisa tu clave de TMDB en Configuración → Catálogo o elige Cinemeta.";
pub const NO_KEY: &str = "Pega tu clave de TMDB para activarlo.";
pub const VAULT: &str =
    "No se pudo acceder al almacén de claves de tu sistema. Tu clave no se guardó en otro sitio.";

/// Respuesta a la comprobación de una clave recién escrita.
pub fn key_check(error: &MetadataError) -> &'static str {
    match error {
        MetadataError::Unauthorized => "TMDB no aceptó esa clave. Revísala e inténtalo de nuevo.",
        error => metadata(
            error,
            "No se pudo comprobar la clave. Inténtalo de nuevo en unos minutos.",
        ),
    }
}

pub fn metadata(error: &MetadataError, unavailable: &'static str) -> &'static str {
    match error {
        MetadataError::Offline(_) => OFFLINE,
        MetadataError::Unauthorized => TMDB,
        MetadataError::Unavailable(_) | MetadataError::InvalidResponse(_) => unavailable,
    }
}

pub fn metadata_config(error: &ConfigError) -> &'static str {
    match error {
        ConfigError::MissingKey => TMDB,
        ConfigError::Client(_) => TITLES,
    }
}

pub fn player(error: &PlayerError) -> &'static str {
    tracing::warn!(kind = ?std::mem::discriminant(error), "fallo del reproductor");
    PLAY
}

pub fn player_start(error: &PlayerError) -> &'static str {
    match error {
        PlayerError::MissingLibrary if cfg!(target_os = "linux") => {
            "Falta el reproductor. Copia libmpv.so.2 junto a vttvbox y vuelve a abrir la app."
        }
        PlayerError::MissingLibrary => {
            "Falta el reproductor. Copia libmpv-2.dll junto a vttvbox.exe y vuelve a abrir la app."
        }
        _ => PLAY,
    }
}

pub fn torrent(error: &TorrentError) -> &'static str {
    match error {
        TorrentError::NotFound => {
            "No se encontró a nadie compartiendo esta fuente. Prueba con una que tenga más semillas."
        }
        TorrentError::NoVideo => "Esta fuente no trae ningún video. Prueba con otra.",
        TorrentError::NoSpace => {
            "No hay espacio suficiente en el disco para reproducir. Libera espacio e inténtalo de nuevo."
        }
        TorrentError::Start(_) => START_TORRENTS,
        TorrentError::Off | TorrentError::Open(_) => PLAY,
    }
}

pub fn streams(error: &StreamsError) -> &'static str {
    match error {
        StreamsError::Metadata(error) => metadata(error, SOURCES),
        StreamsError::NoImdbId => "Los addons no reconocen este título. Prueba con otro.",
        _ => SOURCES,
    }
}

const SOURCES: &str = "No se pudieron cargar las fuentes. Inténtalo de nuevo en unos minutos.";

pub const ADDONS: &str = "No se pudieron leer tus addons. Cierra y vuelve a abrir vttvBox.";
pub const REMOVE_ADDON: &str = "No se pudo quitar el addon. Inténtalo de nuevo.";

pub fn addon(error: &AddonError) -> &'static str {
    match error {
        AddonError::InvalidAddress(_) => {
            "Escribe una dirección completa que termine en /manifest.json."
        }
        AddonError::Unavailable(_) => {
            "El addon no responde. Revisa la dirección o inténtalo más tarde."
        }
        AddonError::NotAnAddon(_) => "Esta dirección no es de un addon. Revisa que esté completa.",
        AddonError::WarningNotAccepted => "Marca «Entiendo los riesgos» para instalar.",
        _ => "No se pudo instalar el addon. Inténtalo de nuevo.",
    }
}

/// Fallo al exportar o importar la lista de addons.
pub fn addon_file(error: &AddonError, importing: bool) -> &'static str {
    match error {
        AddonError::WarningNotAccepted => "Marca «Entiendo los riesgos» para importar.",
        AddonError::InvalidFile(_) => "Ese archivo no es una lista de addons de vttvBox.",
        _ if importing => "No se pudo importar el archivo. Inténtalo de nuevo.",
        _ => "No se pudo guardar el archivo. Prueba en otra carpeta.",
    }
}

/// Lo que se importó, y aparte lo que falló, si algo falló.
pub fn imported(result: &application::Imported) -> (String, Option<String>) {
    let mut done = match result.added {
        0 => "No se agregó ningún addon.".to_owned(),
        1 => "Se agregó 1 addon.".to_owned(),
        n => format!("Se agregaron {n} addons."),
    };
    match result.kept {
        0 => {}
        1 => done.push_str(" 1 ya estaba instalado."),
        n => done.push_str(&format!(" {n} ya estaban instalados.")),
    }
    let names: Vec<_> = (result.failed.iter())
        .map(|name| if name.is_empty() { "sin nombre" } else { name })
        .collect();
    let failed = (!names.is_empty()).then(|| {
        let names = names.join(", ");
        format!("No se pudieron agregar: {names}. Revisa sus direcciones o inténtalo más tarde.")
    });
    (done, failed)
}

pub fn store(error: &AddonError) -> &'static str {
    match error {
        AddonError::NewerDatabase(_) => {
            "Estos datos son de una versión más nueva de vttvBox. Actualiza la app para abrirlos."
        }
        _ => STORE,
    }
}

pub fn library(error: application::LibraryError) -> String {
    tracing::warn!(%error, "fallo al leer o guardar la biblioteca");
    "No se pudo leer o guardar la biblioteca. Inténtalo de nuevo.".into()
}

pub fn progress(error: application::ProgressError) -> String {
    tracing::warn!(%error, "fallo en el historial de reproducción");
    "No se pudo actualizar el historial. Inténtalo de nuevo.".into()
}

pub fn collection(error: application::CollectionError) -> String {
    use application::CollectionError;
    match error {
        CollectionError::EmptyName => "Escribe un nombre para la colección.".into(),
        CollectionError::InvalidName => "Escribe un nombre sin caracteres de control.".into(),
        CollectionError::NameTooLong => format!(
            "El nombre de la colección admite hasta {} caracteres.",
            domain::NAME_MAX_CHARS
        ),
        CollectionError::DuplicateName => "Ya existe una colección con ese nombre.".into(),
        CollectionError::NotFound => "La colección no existe en este perfil.".into(),
        CollectionError::Storage(_) => {
            tracing::warn!(%error, "fallo al leer o guardar una colección");
            "No se pudo leer o guardar la colección. Inténtalo de nuevo.".into()
        }
    }
}

pub fn profile(error: &ProfileError) -> String {
    match error {
        ProfileError::EmptyName => "El nombre del perfil está vacío.".into(),
        ProfileError::InvalidName => "Escribe un nombre sin caracteres de control.".into(),
        ProfileError::NameTooLong => format!(
            "El nombre del perfil admite hasta {} caracteres.",
            domain::NAME_MAX_CHARS
        ),
        ProfileError::DuplicateName => "Ya existe un perfil con ese nombre.".into(),
        ProfileError::NotFound => "El perfil no existe.".into(),
        ProfileError::UnsupportedLanguage => "Ese idioma no se puede elegir.".into(),
        ProfileError::Storage(_) => {
            tracing::warn!(%error, "fallo al leer o guardar un perfil");
            "No se pudo leer o guardar el perfil. Inténtalo de nuevo.".into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_depend_on_the_error_type_and_do_not_expose_details() {
        let detail = "HTTP 503 https://example.invalid/C:/private/video".to_owned();
        let cases = [
            (
                metadata(&MetadataError::Offline(detail.clone()), TITLES),
                OFFLINE,
            ),
            (
                metadata(&MetadataError::Unavailable(detail.clone()), TITLES),
                TITLES,
            ),
            (metadata(&MetadataError::Unauthorized, TITLES), TMDB),
            (player(&PlayerError::Rejected(detail.clone())), PLAY),
            (torrent(&TorrentError::Open(detail.clone())), PLAY),
            (
                torrent(&TorrentError::NotFound),
                "No se encontró a nadie compartiendo esta fuente. Prueba con una que tenga más semillas.",
            ),
            (
                torrent(&TorrentError::NoVideo),
                "Esta fuente no trae ningún video. Prueba con otra.",
            ),
            (
                torrent(&TorrentError::NoSpace),
                "No hay espacio suficiente en el disco para reproducir. Libera espacio e inténtalo de nuevo.",
            ),
            (
                addon(&AddonError::InvalidAddress(detail.clone())),
                "Escribe una dirección completa que termine en /manifest.json.",
            ),
            (
                addon(&AddonError::Unavailable(detail.clone())),
                "El addon no responde. Revisa la dirección o inténtalo más tarde.",
            ),
            (
                addon(&AddonError::NotAnAddon(detail.clone())),
                "Esta dirección no es de un addon. Revisa que esté completa.",
            ),
            (
                addon(&AddonError::Storage(detail.clone())),
                "No se pudo instalar el addon. Inténtalo de nuevo.",
            ),
            (store(&AddonError::Storage(detail)), STORE),
            (
                store(&AddonError::NewerDatabase(9)),
                "Estos datos son de una versión más nueva de vttvBox. Actualiza la app para abrirlos.",
            ),
        ];
        for (message, expected) in cases {
            assert_eq!(message, expected);
            for technical in ["http", "503", "c:/", "private"] {
                assert!(!message.to_lowercase().contains(technical));
            }
        }
    }
}
