//! Pestañas de Biblioteca y acciones del perfil activo.

mod collections;
mod summary;

use super::{catalog::CatalogView, library_history};
use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::icon_button;
use crate::widgets::collection_name::{actions, card, scrim};
use crate::widgets::icon;
use crate::widgets::{
    button::{RING_ROOM, button},
    continue_row,
    selectable::chip,
};
use application::{
    BrowseCatalog, LibraryList, ManageCollections, ManageLibrary, ManageProgress, ManageSettings,
    ProgressEntry, SavedTitle, SourcePrefs,
};
pub(super) use collections::DIALOG as COLLECTION_DIALOG;
use domain::{Preferences, ProfileId, Title};
use gpui::{
    App, Context, Div, FontWeight, Global, Image, ObjectFit, Rems, ScrollHandle, Window,
    accesskit::Role, div, img, prelude::*, px, rems,
};
use std::{collections::HashMap, sync::Arc};

/// Servicio y perfil de la ventana activa, compartidos por la biblioteca y las fichas.
pub(crate) struct ActiveLibrary(pub Option<LibrarySession>);

/// Lo que las pantallas necesitan del perfil activo.
pub(crate) struct LibrarySession {
    /// Perfil activo.
    pub profile: ProfileId,
    /// Audio y subtítulos del perfil (HU-64, HU-60).
    pub preferences: Preferences,
    /// Favoritos y pendientes.
    pub service: Result<ManageLibrary, String>,
    /// Colecciones.
    pub collections: Result<ManageCollections, String>,
    /// Catálogo, para las imágenes de las tarjetas.
    pub catalog: Option<BrowseCatalog>,
    /// Donde se guarda lo que el perfil eligió en «Elegir fuente» (HU-66).
    pub settings: Option<ManageSettings>,
}

impl Global for ActiveLibrary {}

/// Si la persona usa lo del idioma de audio y subtítulos (HU-61). Apagado, nada de ello se ve
/// ni actúa, y lo elegido en los perfiles se conserva.
pub(crate) struct Languages(pub bool);

impl Global for Languages {}

impl Languages {
    /// Si se usa todo lo del idioma de audio y subtítulos (HU-61).
    pub(crate) fn on(cx: &App) -> bool {
        cx.try_global::<Self>().is_none_or(|languages| languages.0)
    }
}

/// Si se ofrece omitir las intros (HU-102).
pub(crate) struct SkipIntros(pub bool);

impl Global for SkipIntros {}

impl SkipIntros {
    /// Encendido mientras no se apague.
    pub(crate) fn on(cx: &App) -> bool {
        cx.try_global::<Self>().is_none_or(|skip| skip.0)
    }
}

/// Si se prueban solas las primeras fuentes al abrir la lista (HU-122).
pub(crate) struct TestSources(pub bool);

impl Global for TestSources {}

impl TestSources {
    /// Apagado mientras no se encienda.
    pub(crate) fn on(cx: &App) -> bool {
        cx.try_global::<Self>().is_some_and(|test| test.0)
    }
}

/// Si las que no cargan van al final de la lista (HU-124).
pub(crate) struct DiscardSilent(pub bool);

impl Global for DiscardSilent {}

impl DiscardSilent {
    /// Encendido mientras no se apague.
    pub(crate) fn on(cx: &App) -> bool {
        cx.try_global::<Self>().is_none_or(|discard| discard.0)
    }
}

/// Cuántas fuentes se prueban solas (CA-122.10).
pub(crate) struct TestCount(pub u32);

impl Global for TestCount {}

impl TestCount {
    /// Las de partida mientras no se elija otra cosa.
    pub(crate) fn get(cx: &App) -> u32 {
        cx.try_global::<Self>()
            .map_or(application::DEFAULT_TEST_COUNT, |count| count.0)
    }
}

impl ActiveLibrary {
    /// Perfil activo y su biblioteca, o el texto que explica por qué no hay.
    pub(crate) fn get(cx: &App) -> Result<(ProfileId, ManageLibrary), String> {
        let session =
            Self::session(cx).ok_or_else(|| "Elige un perfil para guardar títulos.".to_owned())?;
        Ok((session.profile, session.service.clone()?))
    }

    /// Perfil activo y sus colecciones, o el texto que explica por qué no hay.
    pub(crate) fn collections(cx: &App) -> Result<(ProfileId, ManageCollections), String> {
        let session =
            Self::session(cx).ok_or_else(|| "Elige un perfil para guardar títulos.".to_owned())?;
        Ok((session.profile, session.collections.clone()?))
    }

    /// Idiomas del perfil activo; sin preferencia si esa función está apagada.
    pub(crate) fn preferences(cx: &App) -> Preferences {
        Self::session(cx)
            .filter(|_| Languages::on(cx))
            .map_or_else(Preferences::default, |session| session.preferences)
    }

    /// Si no se puede leer, rige el audio del perfil.
    pub(crate) fn source_prefs(cx: &App) -> SourcePrefs {
        let saved = Self::session(cx).and_then(|session| {
            let settings = session.settings.as_ref()?;
            settings
                .source_prefs(session.profile)
                .inspect_err(|error| tracing::warn!(%error, "no se pudo leer la pestaña"))
                .ok()?
        });
        saved.unwrap_or_default()
    }

    /// Si no se puede guardar, rige mientras el panel siga abierto.
    pub(crate) fn set_source_prefs(prefs: SourcePrefs, cx: &App) {
        if let Some(session) = Self::session(cx)
            && let Some(settings) = &session.settings
            && let Err(error) = settings.set_source_prefs(session.profile, prefs)
        {
            tracing::warn!(%error, "no se pudo guardar la pestaña");
        }
    }

    /// Rige al instante aunque no se pueda guardar (CA-122.1).
    pub(crate) fn set_test_sources(on: bool, cx: &mut App) {
        cx.set_global(TestSources(on));
        if let Some(settings) = Self::session(cx).and_then(|session| session.settings.as_ref())
            && let Err(error) = settings.set_test_sources(on)
        {
            tracing::warn!(%error, "no se pudo guardar si se prueban las fuentes");
        }
    }

    /// Como `set_test_sources`.
    pub(crate) fn set_discard_silent(on: bool, cx: &mut App) {
        cx.set_global(DiscardSilent(on));
        if let Some(settings) = Self::session(cx).and_then(|session| session.settings.as_ref())
            && let Err(error) = settings.set_discard_silent(on)
        {
            tracing::warn!(%error, "no se pudo guardar si se descartan las fuentes");
        }
    }

    /// Como `set_test_sources`.
    pub(crate) fn set_test_count(count: u32, cx: &mut App) {
        cx.set_global(TestCount(count));
        if let Some(settings) = Self::session(cx).and_then(|session| session.settings.as_ref())
            && let Err(error) = settings.set_test_count(count)
        {
            tracing::warn!(%error, "no se pudo guardar cuántas fuentes se prueban");
        }
    }

    fn session(cx: &App) -> Option<&LibrarySession> {
        cx.try_global::<Self>()?.0.as_ref()
    }
}

/// Listas fijas de la biblioteca.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SavedList {
    /// Favoritos.
    Favorites,
    /// Pendientes.
    Watchlist,
}

impl SavedList {
    /// Todas, en el orden en que se muestran.
    pub(crate) const ALL: [Self; 2] = [Self::Favorites, Self::Watchlist];

    /// La lista correspondiente de los casos de uso.
    pub(crate) fn kind(self) -> LibraryList {
        match self {
            Self::Favorites => LibraryList::Favorites,
            Self::Watchlist => LibraryList::Watchlist,
        }
    }

    /// Identificador para el foco y los elementos.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Favorites => "favorites",
            Self::Watchlist => "watchlist",
        }
    }

    /// Nombre que se muestra.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Favorites => "Favoritos",
            Self::Watchlist => "Pendientes",
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Self::Favorites => "Aún no tienes favoritos. Agrégalos con el botón + de cada título.",
            Self::Watchlist => "Aún no tienes pendientes. Agrégalos con el botón + de cada título.",
        }
    }
}

type OpenTitle = fn(&mut CatalogView, Title, &mut Window, &mut Context<CatalogView>);

pub(super) const REMOVE: &str = "library-remove";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Summary,
    Saved(SavedList),
    Collections,
    History,
}

impl Tab {
    fn key(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Saved(list) => list.key(),
            Self::Collections => "collections",
            Self::History => "history",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Summary => "Resumen",
            Self::Saved(list) => list.label(),
            Self::Collections => "Colecciones",
            Self::History => "Historial",
        }
    }
}

pub(super) struct Library {
    service: Result<ManageProgress, String>,
    profile: ProfileId,
    tab: Tab,
    entries: Result<Vec<ProgressEntry>, String>,
    saved: Option<Result<Vec<SavedTitle>, String>>,
    summary: Option<summary::Summary>,
    summary_scroll: ScrollHandle,
    collections: collections::Collections,
    posters: HashMap<String, Option<Arc<Image>>>,
    removal: Option<ProgressEntry>,
    remove_error: Option<String>,
    scroll: ScrollHandle,
    /// «Continuar viendo» de Inicio (HU-15): la misma fila, con su propia lista y desplazamiento.
    home: Vec<ProgressEntry>,
    home_scroll: ScrollHandle,
}

impl Library {
    pub fn new(service: Result<ManageProgress, String>, profile: ProfileId) -> Self {
        let mut library = Self {
            service,
            profile,
            tab: Tab::Summary,
            entries: Ok(Vec::new()),
            saved: None,
            summary: None,
            summary_scroll: ScrollHandle::new(),
            collections: collections::Collections::default(),
            posters: HashMap::new(),
            removal: None,
            remove_error: None,
            scroll: ScrollHandle::new(),
            home: Vec::new(),
            home_scroll: ScrollHandle::new(),
        };
        library.reload_home();
        library
    }

    pub fn reload_home(&mut self) {
        self.home = self
            .service
            .as_ref()
            .ok()
            .and_then(|service| service.continue_watching(self.profile).ok())
            .unwrap_or_default();
    }

    /// Si se ve la pestaña con «Continuar viendo».
    pub fn shows_resume(&self) -> bool {
        self.tab == Tab::Summary
    }

    /// Entradas de «Continuar viendo» de Inicio.
    pub fn home_entries(&self) -> &[ProgressEntry] {
        &self.home
    }

    /// Fila «Continuar viendo» de Inicio y, si hay una baja pendiente, su confirmación. Sin
    /// progreso no hay fila ni título (CA-15.6).
    pub fn home_row(
        &self,
        art: continue_row::ArtOf,
        width: gpui::Rems,
        window: &gpui::Window,
        cx: &mut Context<CatalogView>,
    ) -> (Option<Div>, Option<gpui::AnyElement>) {
        let row = continue_row::row(
            &self.home,
            &self.home_scroll,
            art,
            width,
            window,
            cx,
            (CatalogView::open_unfinished, Self::request_remove),
        );
        (
            row,
            self.removal.as_ref().map(|entry| self.confirm(entry, cx)),
        )
    }

    pub fn progress(&self) -> Option<(ManageProgress, ProfileId)> {
        Some((self.service.as_ref().ok()?.clone(), self.profile))
    }

    pub fn reload(&mut self) {
        self.reload_home();
        self.saved = None;
        self.summary = None;
        self.remove_error = None;
        self.collections.data = None;
        if matches!(self.tab, Tab::Saved(_) | Tab::Collections) {
            return;
        }
        self.entries = self
            .service
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|service| {
                match self.tab {
                    Tab::Summary => service.continue_watching(self.profile),
                    Tab::History => service.history(self.profile),
                    Tab::Saved(_) | Tab::Collections => Ok(Vec::new()),
                }
                .map_err(crate::messages::progress)
            });
    }

    pub(super) fn request_remove(
        view: &mut CatalogView,
        entry: ProgressEntry,
        _: &mut Window,
        cx: &mut Context<CatalogView>,
    ) {
        view.library.removal = Some(entry);
        view.library.remove_error = None;
        input::open_dialog(REMOVE, cx);
        cx.notify();
    }

    fn remove(&mut self, cx: &mut Context<CatalogView>) {
        let (Some(entry), Ok(service)) = (&self.removal, &self.service) else {
            return;
        };
        match service.remove(
            self.profile,
            entry.title.kind,
            entry.title.id,
            entry.season,
            entry.episode,
        ) {
            Ok(()) => {
                self.dismiss(cx);
                self.reload();
            }
            Err(error) => self.remove_error = Some(crate::messages::progress(error)),
        }
        cx.notify();
    }

    pub fn dismiss(&mut self, cx: &mut Context<CatalogView>) {
        self.removal = None;
        input::close_dialog(REMOVE, cx);
        cx.notify();
    }

    pub fn render(
        &mut self,
        window: &gpui::Window,
        cx: &mut Context<CatalogView>,
        open: OpenTitle,
        (photo, width): (continue_row::ArtOf, Rems),
    ) -> Div {
        let tabs = [Tab::Summary]
            .into_iter()
            .chain(SavedList::ALL.map(Tab::Saved))
            .chain([Tab::Collections, Tab::History])
            .map(|tab| {
                input::clickable(
                    chip(tab.key(), tab.label().into(), self.tab == tab)
                        .role(Role::Tab)
                        .aria_selected(self.tab == tab),
                    Spot::new(format!("library/{}", tab.key())),
                    cx,
                    move |view, _, _, cx| {
                        if view.library.tab != tab {
                            view.library.leave_collections(cx);
                            view.library.tab = tab;
                            view.library.scroll = ScrollHandle::new();
                            view.library.reload();
                            cx.notify();
                        }
                    },
                )
            });
        let tabs: Vec<_> = tabs.collect();
        if self.tab == Tab::Summary {
            self.load_summary(cx);
        }
        let body = match (self.tab, &self.entries) {
            (Tab::Collections, _) => self.render_collections(cx),
            (Tab::Saved(list), _) => self.saved_list(list, open, cx),
            (_, Err(error)) => div().text_color(theme::error()).child(error.clone()),
            (Tab::Summary, Ok(entries)) => {
                let resume = continue_row::row(
                    entries,
                    &self.scroll,
                    photo,
                    width,
                    window,
                    cx,
                    (CatalogView::open_unfinished, Self::request_remove),
                );
                self.render_summary(resume, open, cx)
            }
            (Tab::History, Ok(entries)) => {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(library_history::history(
                        entries,
                        &self.scroll,
                        cx,
                        CatalogView::resume,
                        Self::request_remove,
                    ))
            }
        };
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .child(theme::screen_title("Biblioteca"))
            .child(div().flex().flex_wrap().ml(px(-RING_ROOM)).children(tabs))
            .child(body)
            .children(self.removal.as_ref().map(|entry| self.confirm(entry, cx)))
            .children(self.collection_dialog(cx))
    }

    fn saved_list(
        &mut self,
        list: SavedList,
        open: OpenTitle,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        if self.saved.is_none() {
            let saved = ActiveLibrary::get(cx).and_then(|(profile, service)| {
                service
                    .list(profile, list.kind())
                    .map_err(crate::messages::library)
            });
            if let Ok(entries) = &saved {
                self.load_posters(entries.iter().filter_map(|title| title.poster.clone()), cx);
            }
            self.saved = Some(saved);
        }
        let Some(entries) = &self.saved else {
            return div();
        };
        let entries = match entries {
            Ok(entries) if entries.is_empty() => {
                return div()
                    .debug_selector(|| "saved-empty".into())
                    .text_color(theme::text_secondary())
                    .child(list.empty());
            }
            Ok(entries) => entries,
            Err(error) => return div().text_color(theme::error()).child(error.clone()),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .children(
                self.remove_error
                    .as_ref()
                    .map(|error| div().text_color(theme::error()).child(error.clone())),
            )
            .child(
                div()
                    .id("saved-list")
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(
                        entries
                            .iter()
                            .enumerate()
                            .map(|(index, title)| self.saved_row(list, title, index, open, cx)),
                    ),
            )
    }

    fn load_posters(
        &mut self,
        urls: impl IntoIterator<Item = String>,
        cx: &mut Context<CatalogView>,
    ) {
        if let Some(catalog) =
            ActiveLibrary::session(cx).and_then(|session| session.catalog.clone())
        {
            for url in urls {
                self.posters.entry(url.clone()).or_insert_with(|| {
                    let catalog = catalog.clone();
                    cx.spawn(async move |this, cx| {
                        let fetched = url.clone();
                        let result = cx
                            .background_executor()
                            .spawn(async move { catalog.poster(&fetched) })
                            .await;
                        if let Ok(bytes) = result {
                            this.update(cx, |view, cx| {
                                let image = Arc::new(crate::widgets::picture(bytes));
                                view.library.posters.insert(url, Some(image));
                                cx.notify();
                            })
                            .ok();
                        }
                    })
                    .detach();
                    None
                });
            }
        }
    }

    fn cover(&self, url: Option<&str>) -> Div {
        let image = url
            .and_then(|url| self.posters.get(url))
            .and_then(Option::as_ref);
        div()
            .flex_shrink_0()
            .rounded_md()
            .overflow_hidden()
            .bg(theme::surface_2())
            .children(
                image.map(|image| img(image.clone()).size_full().object_fit(ObjectFit::Cover)),
            )
    }

    fn saved_row(
        &self,
        list: SavedList,
        title: &SavedTitle,
        index: usize,
        open: OpenTitle,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let cover = self.cover(title.poster.as_deref()).w(rems(3.)).h(rems(4.5));
        let key = format!("library/{}/{:?}/{}", list.key(), title.kind, title.id);
        let chosen = openable(title);
        let card = input::clickable(
            theme::pointer(div().id(("saved-title", index)))
                .role(Role::Button)
                .aria_label(title.name.clone())
                .flex()
                .items_center()
                .flex_1()
                .min_w_0()
                .gap_3()
                .p_2()
                .rounded_md()
                .child(cover)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_clamp(2)
                        .child(title.name.clone()),
                ),
            Spot::new(key.clone()).in_list(&self.scroll, index),
            cx,
            move |view, _, window, cx| open(view, chosen.clone(), window, cx),
        );
        let (kind, id) = (title.kind, title.id);
        let remove = input::clickable(
            icon_button(
                ("saved-remove", index),
                icon::TRASH,
                format!("Quitar {} de {}", title.name, list.label()),
                Some(&format!("{key}/remove")),
                theme::text(),
            ),
            Spot::new(format!("{key}/remove")).in_list(&self.scroll, index),
            cx,
            move |view, _, _, cx| {
                let result = ActiveLibrary::get(cx).and_then(|(profile, service)| {
                    service
                        .remove(profile, list.kind(), kind, id)
                        .map_err(crate::messages::library)
                });
                match result {
                    Ok(()) => view.library.reload(),
                    Err(error) => view.library.remove_error = Some(error),
                }
                cx.notify();
            },
        );
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .rounded_md()
            .pr_3()
            .bg(theme::surface_color())
            .border_1()
            .border_color(theme::border())
            .child(card)
            .child(remove)
    }

    fn confirm(&self, entry: &ProgressEntry, cx: &mut Context<CatalogView>) -> gpui::AnyElement {
        let cancel = input::clickable(
            button("library-cancel", "Cancelar", theme::surface_2()),
            Spot::new("library/cancel").in_dialog(REMOVE).initial(),
            cx,
            |view, _, _, cx| view.library.dismiss(cx),
        );
        let remove = input::clickable(
            button("library-confirm", "Quitar título", theme::surface_2())
                .text_color(theme::error()),
            Spot::new("library/confirm").in_dialog(REMOVE),
            cx,
            |view, _, _, cx| view.library.remove(cx),
        );
        input::dialog(
            REMOVE,
            scrim().child(
                card()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("¿Quitar «{}»?", continue_row::title(entry))),
                    )
                    .child(
                        div()
                            .text_color(theme::text_secondary())
                            .child("Se borrarán el avance y la marca de visto de este perfil."),
                    )
                    .children(
                        self.remove_error
                            .as_ref()
                            .map(|error| div().text_color(theme::error()).child(error.clone())),
                    )
                    .child(actions().child(cancel).child(remove)),
            ),
            cx,
        )
    }
}

pub(super) fn openable(title: &SavedTitle) -> Title {
    Title {
        original_language: None,
        kind: title.kind,
        id: title.id,
        name: title.name.clone(),
        poster: title.poster.clone(),
        synopsis: String::new(),
        year: None,
    }
}
