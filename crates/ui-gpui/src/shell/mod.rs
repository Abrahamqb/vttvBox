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

    /// Clave de foco del destino: la misma en la barra lateral y en la superior (HU-09, HU-10).
    pub(crate) fn spot_key(self) -> String {
        format!("shell/{}", self.key())
    }

    /// Destinos que ya tienen pantalla: el resto muestra `empty_state`.
    pub fn has_screen(self) -> bool {
        matches!(self, Self::Home | Self::Movies | Self::Series)
    }
}

/// Un destino de navegación, común a la barra lateral y a la superior: botón accesible con
/// su nombre, clave de foco y acción de selección compartidas para que no diverjan.
pub(crate) fn nav_item<V: 'static>(
    destination: Destination,
    name: &'static str,
    el: Stateful<Div>,
    cx: &mut Context<V>,
    select: impl Fn(&mut V, Destination, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    input::clickable(
        el.role(gpui::accesskit::Role::Button).aria_label(name),
        Spot::new(destination.spot_key()),
        cx,
        move |this, _: &ClickEvent, window, cx| select(this, destination, window, cx),
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext};

    struct Bar {
        top: bool,
        picked: Option<Destination>,
    }

    impl Render for Bar {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let select =
                |this: &mut Self, to, _: &mut Window, _: &mut Context<Self>| this.picked = Some(to);
            if self.top {
                let profile = Profile {
                    id: domain::ProfileId(1),
                    name: "Ana".into(),
                };
                topbar(Destination::Home, &profile, cx, select, |_, _, _, _| {})
            } else {
                sidebar(Destination::Home, cx, select)
            }
        }
    }

    /// La barra lateral y la superior comparten clave de foco y acción (HU-09): cada destino
    /// que pinta una responde a la clave `Destination::spot_key` y elige ese mismo destino.
    fn check(top: bool, cx: &mut TestAppContext) {
        {
            let (bar, cx) = cx.add_window_view(|_, _| Bar { top, picked: None });
            let painted: Vec<_> = Destination::ALL
                .into_iter()
                .filter(|d| cx.update(|_, cx| input::is_painted_for_test(&d.spot_key(), cx)))
                .collect();
            assert!(painted.len() >= 5, "barra superior={top}: {painted:?}");
            for d in painted {
                let at = cx.update(|_, cx| input::center_for_test(&d.spot_key(), cx));
                cx.simulate_click(at, Modifiers::default());
                assert_eq!(
                    bar.read_with(cx, |b, _| b.picked),
                    Some(d),
                    "superior={top}"
                );
            }
        }
    }
    #[gpui::test]
    fn the_side_bar_registers_each_destination_under_its_shared_spot(cx: &mut TestAppContext) {
        check(false, cx);
    }

    #[gpui::test]
    fn the_top_bar_registers_each_destination_under_its_shared_spot(cx: &mut TestAppContext) {
        check(true, cx);
    }
}
