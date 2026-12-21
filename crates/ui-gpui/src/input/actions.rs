//! Acciones comunes de entrada (HU-11). Teclado, y más adelante mando (HU-13), se traducen a
//! ellas; las pantallas solo conocen estas acciones.

use gpui::{KeyBinding, actions};

// shortcut: `Move(dir)` son cuatro acciones unitarias, porque una acción con datos exige
// `serde` y `schemars` en `ui-gpui`; la raíz las traduce a `Dir`. Pasar a una sola acción
// con datos si algún día hace falta enlazar direcciones desde un archivo de teclas.
actions!(nav, [Activate, Back, MoveUp, MoveDown, MoveLeft, MoveRight]);

/// Contexto de toda la interfaz. Los campos de texto añaden `TextField` y conservan para sí
/// Enter, Escape y las flechas horizontales, que son edición.
pub const CONTEXT: &str = "Nav";
pub const TEXT_FIELD: &str = "Nav TextField";

pub fn bindings() -> Vec<KeyBinding> {
    let outside_fields = Some("Nav && !TextField");
    vec![
        KeyBinding::new("up", MoveUp, Some(CONTEXT)),
        KeyBinding::new("down", MoveDown, Some(CONTEXT)),
        KeyBinding::new("left", MoveLeft, outside_fields),
        KeyBinding::new("right", MoveRight, outside_fields),
        KeyBinding::new("enter", Activate, outside_fields),
        KeyBinding::new("escape", Back, outside_fields),
        // Volver a la vista anterior (diseno.md); no choca con la edición de texto.
        KeyBinding::new("alt-left", Back, Some(CONTEXT)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keymap_binds_every_key() {
        assert_eq!(bindings().len(), 7);
    }
}
