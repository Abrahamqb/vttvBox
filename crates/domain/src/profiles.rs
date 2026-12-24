//! Perfiles locales: nombre, idiomas elegidos y reglas de validación (HU-23).

use crate::Language;

/// Identificador local de un perfil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProfileId(pub i64);

/// Perfil local del espectador (HU-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// Identificador con que se guarda.
    pub id: ProfileId,
    /// Nombre visible, único en el dispositivo.
    pub name: String,
    /// Idiomas elegidos.
    pub preferences: Preferences,
}

/// Audio que prefiere un perfil (CA-60.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioPreference {
    /// El del título, según el proveedor de metadatos (CA-60.2).
    Original,
    /// Siempre el idioma indicado.
    Language(Language),
}

/// Idiomas que elige un perfil; `None` es sin preferencia o, en subtítulos, ninguno.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Preferences {
    /// Audio preferido; `None` es sin preferencia.
    pub audio: Option<AudioPreference>,
    /// Subtítulos que se activan solos; `None` es ninguno.
    pub subtitles: Option<Language>,
}

/// Motivo por el que no vale un nombre de perfil o de colección.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileNameError {
    /// Vacío o solo con espacios.
    Empty,
    /// Contiene caracteres de control.
    ControlCharacter,
    /// Pasa de [`NAME_MAX_CHARS`] caracteres.
    TooLong,
}

/// Máximo de caracteres de un nombre de perfil o de colección (AD-49).
pub const NAME_MAX_CHARS: usize = 24;

/// Valida el nombre y devuelve el texto sin espacios exteriores (AD-49).
///
/// # Errors
///
/// [`ProfileNameError`] con el motivo: vacío, con caracteres de control o demasiado largo.
pub fn validate_profile_name(name: &str) -> Result<&str, ProfileNameError> {
    // shortcut: Sin normalización Unicode (NFC/NFD) ni filtrado de caracteres de ancho cero,
    // pueden coexistir nombres visualmente iguales. Se revisará si ocurre en el uso real.
    if name.chars().any(char::is_control) {
        return Err(ProfileNameError::ControlCharacter);
    }
    let name = name.trim();
    if name.is_empty() {
        return Err(ProfileNameError::Empty);
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(ProfileNameError::TooLong);
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_outer_spaces_and_preserves_unicode_and_inner_spaces() {
        assert_eq!(
            validate_profile_name(" \u{2003}Ángela 李  "),
            Ok("Ángela 李")
        );
    }

    #[test]
    fn rejects_empty_names_and_control_characters() {
        for name in ["", " \u{2003} "] {
            assert_eq!(validate_profile_name(name), Err(ProfileNameError::Empty));
        }
        for name in ["Ana\0María", "\tAna", "Ana\u{0085}"] {
            assert_eq!(
                validate_profile_name(name),
                Err(ProfileNameError::ControlCharacter)
            );
        }
    }

    #[test]
    fn counts_unicode_characters_instead_of_bytes() {
        let limit = "á".repeat(24);
        assert_eq!(validate_profile_name(&limit), Ok(limit.as_str()));
        assert_eq!(
            validate_profile_name(&format!("{limit}🦀")),
            Err(ProfileNameError::TooLong)
        );
    }
}
