//! Navegación (HU-72): destinos, barra y avatar del perfil. El catálogo guarda el destino
//! activo; el selector de perfiles y el reproductor no la pintan.

mod topbar;

pub use topbar::topbar;

use crate::input::{self, Dir, Spot};
use crate::player::controls::Step;
use crate::theme;
use crate::widgets::{
    avatar::{Life, ringed_avatar},
    button::{RING_ROOM, named},
};
use application::NavPlace;
use domain::Profile;
use gpui::{ClickEvent, Context, Div, Stateful, Window, prelude::*, px, rems};

/// Pantallas a las que lleva la barra de navegación.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    /// Inicio.
    Home,
    /// Búsqueda.
    Search,
    /// Películas.
    Movies,
    /// Series.
    Series,
    /// Biblioteca del perfil.
    Library,
    /// Configuración.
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

    /// El de al lado en la barra; tras el último vuelve el primero (CA-121.1).
    pub(crate) fn beside(self, step: Step) -> Self {
        let last = Self::ALL.len() - 1;
        let at = Self::ALL.iter().position(|&to| to == self).unwrap_or(0);
        Self::ALL[match step {
            Step::Previous => at.checked_sub(1).unwrap_or(last),
            Step::Next if at == last => 0,
            Step::Next => at + 1,
        }]
    }

    /// Nombre que se muestra.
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

    /// Identificador para el foco y los elementos.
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

    /// Clave de foco del destino.
    pub(crate) fn spot_key(self) -> String {
        format!("shell/{}", self.key())
    }
}

/// El lado de la ventana en el que está la barra, si es vertical.
fn side(place: NavPlace) -> Option<Dir> {
    match place {
        NavPlace::Top => None,
        NavPlace::Left => Some(Dir::Left),
        NavPlace::Right => Some(Dir::Right),
    }
}

/// Avatar del perfil activo, al final de la barra: abre el cambio de perfil (CA-09.4).
pub fn avatar<V: 'static>(
    profile: &Profile,
    cx: &mut Context<V>,
    on_click: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let circle = named(
        ringed_avatar(profile.id.0, rems(2.5), px(RING_ROOM), Life::Eyes).id("avatar"),
        format!("Perfil: {}", profile.name),
        Some("shell/avatar"),
    );
    input::clickable(
        input::hover_ring(circle.cursor_pointer(), cx),
        Spot::new("shell/avatar").in_bar(side(theme::nav(cx))),
        cx,
        on_click,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext};

    struct Bar(Option<Destination>);

    impl Render for Bar {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let profile = Profile {
                id: domain::ProfileId(1),
                name: "Ana".into(),
                preferences: Default::default(),
            };
            topbar(
                Destination::Home,
                &profile,
                cx,
                |this, to, _, _| this.0 = Some(to),
                |_, _, _, _| {},
            )
        }
    }

    #[gpui::test]
    fn every_destination_is_in_the_bar_and_a_click_picks_it(cx: &mut TestAppContext) {
        let (bar, cx) = cx.add_window_view(|_, _| Bar(None));
        for to in Destination::ALL {
            let at = cx.update(|_, cx| input::center_for_test(&to.spot_key(), cx));
            cx.simulate_click(at, Modifiers::default());
            assert_eq!(bar.read_with(cx, |bar, _| bar.0), Some(to));
        }
    }
}
