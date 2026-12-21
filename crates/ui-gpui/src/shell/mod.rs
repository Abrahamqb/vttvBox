//! Navegación de escritorio (HU-09): destinos, estado vacío y avatar del perfil. La barra
//! lateral vive en `sidebar`; el catálogo guarda el destino activo y decide cuándo se oculta
//! (selector de perfiles y reproductor no la pintan).

mod sidebar;
mod topbar;

pub use sidebar::sidebar;
pub use topbar::topbar;

use crate::input::{self, Spot};
use crate::screens::profiles::initial;
use crate::theme;
use domain::Profile;
use gpui::{ClickEvent, Context, Div, FontWeight, Stateful, Window, div, prelude::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    Home,
    Search,
    Movies,
    Series,
    Library,
    Settings,
}

impl Destination {
    /// En el orden de la barra (CA-09.1).
    pub const ALL: [Self; 6] = [
        Self::Home,
        Self::Search,
        Self::Movies,
        Self::Series,
        Self::Library,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Inicio",
            Self::Search => "Buscar",
            Self::Movies => "Películas",
            Self::Series => "Series",
            Self::Library => "Biblioteca",
            Self::Settings => "Configuración",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Search => "search",
            Self::Movies => "movies",
            Self::Series => "series",
            Self::Library => "library",
            Self::Settings => "settings",
        }
    }

    /// Destinos que ya tienen pantalla: el resto muestra `empty_state`.
    pub fn has_screen(self) -> bool {
        matches!(self, Self::Home | Self::Movies | Self::Series)
    }
}

/// Destino sin pantalla propia todavía (HU-15, HU-22, HU-24 a HU-27): lo dice con su nombre
/// en lugar de aparentar contenido.
pub fn empty_state(destination: Destination) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .child(destination.label()),
        )
        .child(
            div()
                .text_color(theme::text_secondary())
                .child("Esta sección aún no tiene pantalla."),
        )
}

/// Avatar del perfil activo, arriba a la derecha: abre el cambio de perfil (CA-09.4).
pub fn avatar<V: 'static>(
    profile: &Profile,
    cx: &mut Context<V>,
    on_click: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let circle = div()
        .id("avatar")
        .size_10()
        .rounded_full()
        .bg(theme::avatar(profile.id.0))
        .flex()
        .items_center()
        .justify_center()
        .font_weight(FontWeight::BOLD)
        .child(initial(&profile.name));
    input::clickable(
        circle
            .cursor_pointer()
            .hover(|el| el.border_2().border_color(theme::text_secondary())),
        Spot::new("shell/avatar"),
        cx,
        on_click,
    )
}
