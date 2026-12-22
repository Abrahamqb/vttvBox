//! Configuración por secciones (HU-27): menú a la izquierda y la sección elegida a la derecha.
//! La sección vive en `CatalogView`, que dura toda la sesión, así que se conserva al volver
//! desde otro destino (CA-27.7). Sin lógica de negocio: cada sección aloja un panel existente.

pub mod addons;
pub mod general;
pub mod metadata;

use crate::input::{self, Spot};
use crate::theme;
use crate::torrent_panel::TorrentPanel;
use crate::widgets::button::button;
use crate::widgets::icon::{self, glyph};
use crate::widgets::selectable::selectable;
use addons::AddonsPanel;
use gpui::{
    ClickEvent, Context, Div, Entity, FontWeight, Global, ScrollHandle, Stateful, Window,
    accesskit::Role, div, prelude::*, rems,
};

/// Aviso que piden los términos de TMDB (AD-19).
pub(crate) const TMDB_NOTICE: &str =
    "This product uses the TMDB API but is not endorsed or certified by TMDB.";

/// Texto provisional de los apartados legales: AGENTS.md §6 exige los definitivos antes de
/// cualquier distribución pública.
const LEGAL_PENDING: &str = "Este texto todavía no está disponible.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    General,
    Profiles,
    Addons,
    Privacy,
    Metadata,
    About,
}

impl Section {
    /// En el orden del menú: lo que se toca para ver algo va arriba (AD-92).
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Metadata,
        Self::Addons,
        Self::Profiles,
        Self::Privacy,
        Self::About,
    ];

    fn icon(self) -> &'static [u8] {
        match self {
            Self::General => icon::SLIDERS,
            Self::Profiles => icon::USERS,
            Self::Addons => icon::PUZZLE,
            Self::Privacy => icon::SHIELD,
            Self::Metadata => icon::LAYOUT_GRID,
            Self::About => icon::INFO,
        }
    }

    fn purpose(self) -> &'static str {
        match self {
            Self::General => "Cómo se organiza la pantalla y si se usan los idiomas.",
            Self::Metadata => "De dónde salen los títulos, las fichas y las imágenes.",
            Self::Addons => "Los addons aportan fuentes y catálogos de terceros.",
            Self::Profiles => "Cambia de perfil o administra los perfiles.",
            Self::Privacy => "Qué se conecta a internet y qué datos recibe.",
            Self::About => "Créditos y textos legales.",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Profiles => "Perfiles",
            Self::Addons => "Addons",
            Self::Privacy => "Privacidad",
            Self::Metadata => "Catálogo",
            Self::About => "Acerca de",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Profiles => "profiles",
            Self::Addons => "addons",
            Self::Privacy => "privacy",
            Self::Metadata => "metadata",
            Self::About => "about",
        }
    }
}

/// El desplazamiento del contenido, y de qué sección es: cada una empieza arriba.
#[derive(Default)]
struct Scroll(Section, ScrollHandle);

impl Global for Scroll {}

/// Entrada del menú: icono y nombre sin caja; la sección en uso, con relleno y en negrita para
/// que se distinga también sin color.
fn entry(section: Section, current: bool) -> Stateful<Div> {
    let row = div()
        .id(format!("settings-{}", section.key()))
        .role(Role::Button)
        .aria_label(section.label())
        .aria_selected(current)
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .h(rems(2.5))
        .px_3()
        .rounded_md()
        .child(glyph(section.icon(), theme::text()))
        .child(section.label());
    if current {
        row.bg(theme::selection_fill())
            .font_weight(FontWeight::SEMIBOLD)
    } else {
        theme::pointer(row)
    }
}

/// Un grupo de ajustes con su título. Entre grupos se deja `gap_6`, el triple que dentro.
pub(crate) fn group(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap_2()
        .child(div().font_weight(FontWeight::BOLD).child(title))
}

/// Las dos fichas de algo que se enciende o se apaga; `name` es lo que oye un lector de pantalla.
pub(crate) fn switch<V: 'static>(
    prefix: &'static str,
    name: &'static str,
    on: bool,
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, bool, &mut Context<V>) + Clone + 'static,
) -> Div {
    let options =
        [(true, "on", "Activado"), (false, "off", "Desactivado")].map(|(value, key, label)| {
            let choose = choose.clone();
            input::clickable(
                selectable(format!("{prefix}-{key}"), label.to_owned(), value == on)
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(format!("{name}: {label}"))
                    .aria_selected(value == on),
                Spot::new(format!("{prefix}/{key}")),
                cx,
                move |view, _: &ClickEvent, _, cx| choose(view, value, cx),
            )
        });
    div().flex().gap_2().children(options)
}

fn note(text: &'static str) -> Div {
    div()
        .text_sm()
        .text_color(theme::text_secondary())
        .child(text)
}

fn legal(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().font_weight(FontWeight::BOLD).child(title))
        .child(note(LEGAL_PENDING))
}

/// Menú de secciones y la elegida. `select` recibe la sección (clic, Enter o mando);
/// `switch_profile` lleva a la gestión de perfiles de HU-23.
pub fn screen<V: 'static>(
    section: Section,
    general: Div,
    (addons, metadata): (&Entity<AddonsPanel>, &Entity<metadata::MetadataPanel>),
    torrents: &Entity<TorrentPanel>,
    cx: &mut Context<V>,
    select: impl Fn(&mut V, Section, &mut Window, &mut Context<V>) + Clone + 'static,
    switch_profile: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Div {
    let menu = Section::ALL.map(|s| {
        let select = select.clone();
        input::clickable(
            entry(s, s == section),
            Spot::new(format!("settings/{}", s.key())).in_menu(s == section),
            cx,
            move |this, _: &ClickEvent, window, cx| select(this, s, window, cx),
        )
        .when(s == Section::About, |row| row.mt_6())
    });
    let body = match section {
        Section::General => general,
        Section::Profiles => div()
            .flex()
            .flex_col()
            .items_start()
            .child(input::clickable(
                button(
                    "settings-switch-profile",
                    "Cambiar de perfil",
                    theme::selection_fill(),
                ),
                Spot::new("settings/switch-profile"),
                cx,
                move |this, _: &ClickEvent, _, cx| switch_profile(this, cx),
            )),
        Section::Addons => div().w_full().child(addons.clone()),
        Section::Privacy => div()
            .flex()
            .flex_col()
            .gap_6()
            .child(torrents.update(cx, |panel, cx| panel.control(cx)))
            .child(group("Subtítulos").child(note("Si una fuente no trae subtítulos, o ninguno en el idioma de tu perfil, vttvBox los busca en OpenSubtitles. El servicio recibe tu dirección IP y el título o episodio.")))
            .when(
                metadata.read(cx).source == application::MetadataSource::Cinemeta,
                |view| view.child(group("Fotos del reparto").child(note("Las fotos del reparto se piden a Wikidata y Wikimedia Commons. Reciben tu dirección IP y qué ficha abres."))),
            ),
        Section::Metadata => div().w_full().child(metadata.clone()),
        Section::About => div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child("Metadatos e imágenes"),
                    )
                    .when(
                        metadata.read(cx).source == application::MetadataSource::Cinemeta,
                        |view| view.child(div().debug_selector(|| "cinemeta-credit".into()).child(note("Catálogo y fichas de Cinemeta. Imágenes de MetaHub. Fotos del reparto de Wikidata y Wikimedia Commons."))),
                    )
                    .when(
                        metadata.read(cx).source == application::MetadataSource::Tmdb,
                        |view| {
                            view.child(div().text_sm().child("TMDB (The Movie Database)."))
                                // Sin logotipo: no se pudo leer la licencia de los recursos aprobados (AD-39).
                                .child(
                                    div()
                                        .debug_selector(|| "tmdb-credit".into())
                                        .text_sm()
                                        .child(TMDB_NOTICE),
                                )
                        },
                    ),
            )
            .child(legal("Términos de uso"))
            .child(legal("Retiro de contenido"))
            .child(legal("Contacto")),
    };
    let scroll = cx.default_global::<Scroll>();
    if scroll.0 != section {
        scroll.0 = section;
        scroll.1.set_offset(gpui::Point::default());
    }
    let scroll = scroll.1.clone();
    let header = div()
        .flex()
        .flex_none()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(section.label()),
        )
        .child(note(section.purpose()));
    let content = input::page(
        div()
            .id("settings-content")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll(),
        &scroll,
        |area| area.child(body),
    );
    div()
        .size_full()
        .flex()
        .gap_6()
        .child(
            div()
                .flex_none()
                .w(rems(13.))
                .flex()
                .flex_col()
                .gap_1()
                .child(theme::screen_title("Configuración").pb_2())
                // El icono de cada entrada empieza en el borde del título (CA-57.8).
                .child(
                    div()
                        .ml(rems(-0.75))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(menu),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .max_w(rems(40.))
                .flex()
                .flex_col()
                .gap_4()
                .child(header)
                .child(content),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    struct Host {
        section: Section,
        addons: Entity<AddonsPanel>,
        metadata: Entity<metadata::MetadataPanel>,
        torrents: Entity<TorrentPanel>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let general = general::general(
                application::DisplayMode::Desktop,
                cx,
                |_: &mut Self, _, _, _| {},
            );
            let screen = screen(
                self.section,
                general,
                (&self.addons, &self.metadata),
                &self.torrents,
                cx,
                |this, section, _, cx| {
                    this.section = section;
                    cx.notify();
                },
                |_, _| {},
            );
            input::root(div().size_full().child(screen), cx)
        }
    }

    /// Derecha entra en el contenido e izquierda vuelve a la sección en uso, esté a la altura
    /// que esté (CA-53.5).
    #[gpui::test]
    fn right_enters_the_content_and_left_returns_to_the_current_section(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (_, cx) = cx.add_window_view(|_, cx| Host {
            section: Section::Profiles,
            addons: cx.new(|cx| AddonsPanel::new(Err("sin almacén".into()), cx)),
            metadata: cx.new(|cx| metadata::MetadataPanel::new(None, cx)),
            torrents: cx.new(|_| TorrentPanel::new(Err("sin motor".into()))),
        });
        let focused = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| assert!(input::is_focused(key, window, cx), "{key}"));
        };
        cx.update(|window, cx| input::focus_for_test("settings/profiles", window, cx));
        cx.simulate_keystrokes("right");
        focused("settings/switch-profile", cx);
        // El botón queda a la altura de la cabecera, lejos de «Perfiles» en el menú.
        cx.simulate_keystrokes("left");
        focused("settings/profiles", cx);
        cx.simulate_keystrokes("up right");
        focused("settings/switch-profile", cx);
        cx.simulate_keystrokes("left");
        focused("settings/profiles", cx);
    }

    /// Lo que no cabe en una sección se alcanza desplazando (CA-57.2).
    #[gpui::test]
    fn the_catalog_section_scrolls_when_it_does_not_fit(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, cx| Host {
            section: Section::Metadata,
            addons: cx.new(|cx| AddonsPanel::new(Err("sin almacén".into()), cx)),
            metadata: cx.new(|cx| metadata::MetadataPanel::new(None, cx)),
            torrents: cx.new(|_| TorrentPanel::new(Err("sin motor".into()))),
        });
        cx.simulate_resize(gpui::size(gpui::px(700.), gpui::px(300.)));
        cx.run_until_parked();
        let max = cx.update(|_, cx| cx.default_global::<Scroll>().1.max_offset().y);
        assert!(max > gpui::px(0.), "no se desplaza");
    }
}
