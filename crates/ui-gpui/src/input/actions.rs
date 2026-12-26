//! Acciones comunes de entrada (HU-11). Teclado, y más adelante mando (HU-13), se traducen a
//! ellas; las pantallas solo conocen estas acciones.

use gpui::{KeyBinding, actions};

// shortcut: `Move(dir)` son cuatro acciones unitarias, porque una acción con datos exige
// `serde` y `schemars` en `ui-gpui`; la raíz las traduce a `Dir`. Pasar a una sola acción
// con datos si algún día hace falta enlazar direcciones desde un archivo de teclas.
actions!(
    nav,
    [
        Activate,
        GoBack,
        MoveUp,
        MoveDown,
        MoveLeft,
        MoveRight,
        ToggleFullscreen
    ]
);

/// Contexto de toda la interfaz. Los campos de texto añaden `TextField` y conservan para sí
/// Enter y las flechas horizontales, que son edición.
pub const CONTEXT: &str = "Nav";
/// Contexto de un campo de texto: las letras y las flechas laterales son suyas.
pub const TEXT_FIELD: &str = "Nav TextField";

/// Teclas de navegación de toda la aplicación.
pub fn bindings() -> Vec<KeyBinding> {
    let outside_fields = Some("Nav && !TextField");
    vec![
        KeyBinding::new("up", MoveUp, Some(CONTEXT)),
        KeyBinding::new("down", MoveDown, Some(CONTEXT)),
        KeyBinding::new("left", MoveLeft, outside_fields),
        KeyBinding::new("right", MoveRight, outside_fields),
        KeyBinding::new("enter", Activate, outside_fields),
        KeyBinding::new("escape", GoBack, Some(CONTEXT)),
        // Volver a la vista anterior (diseno.md); no choca con la edición de texto.
        KeyBinding::new("alt-left", GoBack, Some(CONTEXT)),
        KeyBinding::new("f11", ToggleFullscreen, Some(CONTEXT)),
    ]
}
