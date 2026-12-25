//! Configuración por secciones (HU-27): menú a la izquierda y la sección elegida a la derecha.
//! La sección vive en `CatalogView`, que dura toda la sesión, así que se conserva al volver
//! desde otro destino (CA-27.7). Sin lógica de negocio: cada sección aloja un panel existente.

mod about;
pub mod addons;
pub mod general;
pub mod metadata;
pub mod performance;
pub mod storage;
pub mod video;

use crate::input::{self, Spot};
use crate::theme;
use crate::torrent_panel::TorrentPanel;
use crate::widgets::button::button;
use crate::widgets::icon::{self, glyph};
use addons::AddonsPanel;
use gpui::{
    ClickEvent, Context, Div, Entity, FontWeight, Global, ScrollHandle, SharedString, Stateful,
    Window,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
    rems,
};

/// Aviso que piden los términos de TMDB (AD-19).
pub(crate) const TMDB_NOTICE: &str =
    "This product uses the TMDB API but is not endorsed or certified by TMDB.";

/// Texto provisional de los apartados legales: AGENTS.md §6 exige los definitivos antes de
/// cualquier distribución pública.
const LEGAL_PENDING: &str = "Este texto todavía no está disponible.";

/// Secciones de Configuración.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    /// Pantalla, navegación e idiomas.
    #[default]
    General,
    /// Perfiles.
    Profiles,
    /// De dónde sale lo que se ve: addons y torrents (AD-123).
    Sources,
    /// Proveedor de metadatos.
    Metadata,
    /// Carpetas de los datos y de lo descargado.
    Storage,
    /// Cómo se muestra el vídeo.
    Video,
    /// Lo que se puede apagar para que el equipo trabaje menos.
    Performance,
    /// Versión y avisos.
    About,
}

impl Section {
    /// En el orden del menú: lo que se toca para ver algo va arriba (AD-92).
    const ALL: [Self; 8] = [
        Self::General,
        Self::Metadata,
        Self::Sources,
        Self::Storage,
        Self::Video,
        Self::Performance,
        Self::Profiles,
        Self::About,
    ];

    /// Las que tienen algo que ofrecer en este sistema: fuera de Windows solo hay una forma de
    /// mostrar el vídeo (CA-120.6).
    pub fn shown() -> impl Iterator<Item = Self> {
        (Self::ALL.into_iter()).filter(|&s| s != Self::Video || cfg!(target_os = "windows"))
    }

    fn icon(self) -> &'static [u8] {
        match self {
            Self::General => icon::SLIDERS,
            Self::Profiles => icon::USERS,
            Self::Sources => icon::PUZZLE,
            Self::Metadata => icon::LAYOUT_GRID,
            Self::Storage => icon::HARD_DRIVE,
            Self::Video => icon::VIDEO,
            Self::Performance => icon::GAUGE,
            Self::About => icon::INFO,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Profiles => "Perfiles",
            Self::Sources => "Fuentes",
            Self::Metadata => "Catálogo",
            Self::Storage => "Almacenamiento",
            Self::Video => "Vídeo",
            Self::Performance => "Rendimiento",
            Self::About => "Acerca de",
        }
    }

    /// Identificador para el foco y los elementos.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Profiles => "profiles",
            Self::Sources => "sources",
            Self::Metadata => "metadata",
            Self::Storage => "storage",
            Self::Video => "video",
            Self::Performance => "performance",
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
        .child(glyph(
            section.icon(),
            if current {
                theme::ivory()
            } else {
                theme::text()
            },
        ))
        .child(section.label());
    if current {
        row.bg(theme::surface_2())
            .text_color(theme::ivory())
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

/// Superficie de las filas de un grupo.
pub(crate) fn rows() -> Div {
    div()
        .self_stretch()
        .flex()
        .flex_col()
        .px_4()
        .py_1()
        .rounded_lg()
        .bg(theme::surface_color())
}

/// El nombre de una fila y, debajo, qué hace o cómo está.
pub(crate) fn label(name: impl Into<SharedString>, detail: impl Into<SharedString>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .py_2()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(name.into()))
        .child(
            div()
                .text_sm()
                .text_color(theme::text_secondary())
                .child(detail.into()),
        )
}

/// Una casilla dentro de un diálogo. Se pulsa toda la fila.
pub(crate) fn checkbox<V: 'static>(
    key: &'static str,
    dialog: &'static str,
    name: &'static str,
    detail: Option<&'static str>,
    on: bool,
    cx: &mut Context<V>,
    toggle: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let mark = div()
        .flex_none()
        .size(rems(1.375))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .border_2()
        .border_color(if on {
            theme::ivory()
        } else {
            theme::text_secondary()
        })
        .when(on, |mark| {
            mark.bg(theme::ivory())
                .child(glyph(icon::CHECK, theme::on_ivory()))
        });
    input::clickable(
        div()
            .id(key)
            .role(Role::CheckBox)
            .aria_label(name)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .min_h(rems(2.75))
            .flex()
            .items_center()
            .gap_3()
            // El anillo de foco no toca el texto, que sigue en su columna.
            .mx(rems(-0.5))
            .px_2()
            .rounded_md()
            .cursor_pointer()
            .child(mark)
            .child(div().flex_1().min_w_0().child(name).children(
                detail.map(|text| div().text_color(theme::text_secondary()).child(text)),
            )),
        Spot::new(key).in_dialog(dialog),
        cx,
        move |view, _: &ClickEvent, _, cx| toggle(view, cx),
    )
}

/// Algo que se enciende o se apaga: su nombre y un interruptor, y se pulsa toda la fila. `name` es
/// lo que oye un lector de pantalla.
pub(crate) fn switch<V: 'static>(
    key: &'static str,
    name: &'static str,
    label: Div,
    on: bool,
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, bool, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let knob = div().size(rems(1.125)).rounded_full().bg(if on {
        theme::on_ivory()
    } else {
        theme::text_secondary()
    });
    let track = div()
        .flex_none()
        .flex()
        .items_center()
        .w(rems(2.75))
        .h(rems(1.5))
        .px(rems(0.1875))
        .rounded_full()
        .when(on, |track| track.justify_end())
        .bg(if on { theme::ivory() } else { theme::hover() })
        .child(knob);
    input::clickable(
        div()
            .id(key)
            .role(Role::Switch)
            .aria_label(name)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .self_stretch()
            .min_h(rems(2.75))
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            // El anillo de foco no toca el texto ni el interruptor, que siguen en su columna.
            .mx(rems(-0.5))
            .px_2()
            .rounded_md()
            .cursor_pointer()
            .child(label)
            .child(track),
        Spot::new(key),
        cx,
        move |view, _: &ClickEvent, _, cx| choose(view, !on, cx),
    )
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
    (general, video, performance): (Div, Div, Div),
    (addons, metadata): (&Entity<AddonsPanel>, &Entity<metadata::MetadataPanel>),
    (torrents, storage): (&Entity<TorrentPanel>, &Entity<storage::StoragePanel>),
    cx: &mut Context<V>,
    select: impl Fn(&mut V, Section, &mut Window, &mut Context<V>) + Clone + 'static,
    switch_profile: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Div {
    let menu: Vec<_> = Section::shown()
        .map(|s| {
            let select = select.clone();
            input::clickable(
                entry(s, s == section),
                Spot::new(format!("settings/{}", s.key())).in_menu(s == section),
                cx,
                move |this, _: &ClickEvent, window, cx| select(this, s, window, cx),
            )
            .when(s == Section::About, |row| row.mt_6())
        })
        .collect();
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
                    theme::surface_2(),
                ),
                Spot::new("settings/switch-profile"),
                cx,
                move |this, _: &ClickEvent, _, cx| switch_profile(this, cx),
            )),
        Section::Sources => div()
            .flex()
            .flex_col()
            .gap_6()
            .child(addons.clone())
            .child(torrents.update(cx, |panel, cx| panel.control(cx))),
        Section::Metadata => div().w_full().child(metadata.clone()),
        Section::Storage => div().w_full().child(storage.clone()),
        Section::Video => video,
        Section::Performance => performance,
        Section::About => div()
            .flex()
            .flex_col()
            .gap_6()
            .child(about::brand(cx))
            .child(group("Subtítulos").child(note("Se piden a tus addons que los ofrecen. Si aun así falta el idioma de tu perfil, vttvBox los busca en OpenSubtitles. Quien los sirve recibe tu dirección IP y el título o episodio.")))
            .when(
                metadata.read(cx).source == application::MetadataSource::Cinemeta,
                |view| view.child(group("Fotos del reparto").child(note("Las fotos del reparto se piden a Wikidata y Wikimedia Commons. Reciben tu dirección IP y qué ficha abres."))),
            )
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
            .child(group("Tipografía, iconos y avatares").child(note("Inter, de The Inter Project Authors, con licencia SIL OFL 1.1. Iconos de Hugeicons y avatares de blobatar, © 2026 Alain, ambos con licencia MIT.")))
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
        .flex_none()
        .text_2xl()
        .font_weight(FontWeight::SEMIBOLD)
        .child(section.label());
    let content = input::page(
        div()
            .id("settings-content")
            .flex_1()
            .min_h_0()
            // Sitio para la línea de foco de lo que empieza en el borde, que se recortaría.
            .mx(rems(-0.5))
            .px(rems(0.5))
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
        storage: Entity<storage::StoragePanel>,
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
                (general, div(), div()),
                (&self.addons, &self.metadata),
                (&self.torrents, &self.storage),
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
            storage: cx.new(|_| storage::StoragePanel::new(None)),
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

    /// CA-71.6: Enter recorre las cuatro caras y vuelve a la del icono.
    #[gpui::test]
    fn the_icon_in_about_changes_its_face_and_comes_back(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (_, cx) = cx.add_window_view(|_, cx| Host {
            section: Section::About,
            addons: cx.new(|cx| AddonsPanel::new(Err("sin almacén".into()), cx)),
            metadata: cx.new(|cx| metadata::MetadataPanel::new(None, cx)),
            torrents: cx.new(|_| TorrentPanel::new(Err("sin motor".into()))),
            storage: cx.new(|_| storage::StoragePanel::new(None)),
        });
        cx.update(|window, cx| input::focus_for_test("settings/about-icon", window, cx));
        for face in [
            "about-face-1",
            "about-face-2",
            "about-face-3",
            "about-face-0",
        ] {
            cx.simulate_keystrokes("enter");
            assert!(cx.debug_bounds(face).is_some(), "{face}");
        }
    }

    /// Lo que no cabe en una sección se alcanza desplazando (CA-57.2).
    #[gpui::test]
    fn the_catalog_section_scrolls_when_it_does_not_fit(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, cx| Host {
            section: Section::Metadata,
            addons: cx.new(|cx| AddonsPanel::new(Err("sin almacén".into()), cx)),
            metadata: cx.new(|cx| metadata::MetadataPanel::new(None, cx)),
            torrents: cx.new(|_| TorrentPanel::new(Err("sin motor".into()))),
            storage: cx.new(|_| storage::StoragePanel::new(None)),
        });
        cx.simulate_resize(gpui::size(gpui::px(700.), gpui::px(300.)));
        cx.run_until_parked();
        let max = cx.update(|_, cx| cx.default_global::<Scroll>().1.max_offset().y);
        assert!(max > gpui::px(0.), "no se desplaza");
    }
}
