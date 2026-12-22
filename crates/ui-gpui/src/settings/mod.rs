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
use crate::widgets::selectable::selectable;
use addons::AddonsPanel;
use gpui::{ClickEvent, Context, Div, Entity, FontWeight, Window, div, prelude::*, px};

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
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Profiles,
        Self::Addons,
        Self::Privacy,
        Self::Metadata,
        Self::About,
    ];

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
            selectable(
                format!("settings-{}", s.key()),
                s.label().into(),
                s == section,
            ),
            Spot::new(format!("settings/{}", s.key())),
            cx,
            move |this, _: &ClickEvent, window, cx| select(this, s, window, cx),
        )
    });
    let body = match section {
        Section::General => general,
        Section::Profiles => div()
            .flex()
            .flex_col()
            .gap_2()
            .child(note("Cambia de perfil o administra los perfiles."))
            .child(input::clickable(
                button(
                    "settings-switch-profile",
                    "Cambiar de perfil",
                    theme::selection_fill(),
                ),
                Spot::new("settings/switch-profile"),
                cx,
                move |this, _: &ClickEvent, _, cx| switch_profile(this, cx),
            ))
            .w_full(),
        Section::Addons => div().size_full().child(addons.clone()),
        Section::Privacy => div()
            .flex()
            .flex_col()
            .gap_2()
            .child(note(
                "Reproduce fuentes de torrent. Está apagado hasta que lo actives.",
            ))
            .child(torrents.update(cx, |panel, cx| panel.control(cx)))
            .child(note("Si una fuente no trae subtítulos, vttvBox los busca en OpenSubtitles. El servicio recibe tu dirección IP y el título o episodio."))
            .when(
                metadata.read(cx).source == application::MetadataSource::Cinemeta,
                |view| view.child(note("Las fotos del reparto se piden a Wikidata y Wikimedia Commons. Reciben tu dirección IP y qué ficha abres.")),
            ),
        Section::Metadata => div().size_full().child(metadata.clone()),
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
    div()
        .size_full()
        .flex()
        .gap_4()
        .child(
            div()
                .flex_none()
                .w(px(200.))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .child("Configuración"),
                )
                .children(menu),
        )
        .child(div().flex_1().min_w_0().child(body))
}
