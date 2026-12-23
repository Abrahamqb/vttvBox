//! Películas y Series (HU-21, AD-65): chips de género y una rejilla de pósters en orden de
//! popularidad. La rejilla pinta solo las filas a la vista (más una de margen por lado y la de
//! la tarjeta enfocada; las demás son huecos vacíos), pide la página siguiente al acercarse al final y baja los pósters de
//! lo que se ve, con un tope de descargas a la vez y de imágenes en memoria.

use super::CatalogView;
use crate::input::{self, Spot, nav::Dir};
use crate::theme;
use crate::widgets::button::{RING_ROOM, button};
use crate::widgets::poster_card::{self, Card, Picture, poster_card};
use crate::widgets::row::fading_row;
use crate::widgets::selectable::chip;
use crate::widgets::skeleton;
use application::{AddonCatalog, BrowseCatalog, CatalogEntry, CatalogPage, Genre, MetadataError};
use domain::TitleKind;
use gpui::{
    AnyElement, ClickEvent, Context, ScrollHandle, Size, Window, canvas, div, point, prelude::*,
    px, rems,
};
use std::collections::HashSet;
use std::num::NonZeroU16;
use std::sync::Arc;

/// Filas pintadas fuera de la vista, por arriba y por abajo, para que las flechas lleguen a
/// la fila contigua antes de que exista.
const OVERDRAW: usize = 1;
/// Bloques mientras llega la primera página.
const GRID_BLOCKS: usize = 24;
/// Filas que faltan por ver cuando se pide la página siguiente.
const PREFETCH: usize = 2;
/// Descargas de póster a la vez y pósters decodificados que se conservan.
const MAX_INFLIGHT: usize = 6;
const MAX_POSTERS: usize = 120;

/// De quién es una página pedida: la rejilla de Películas o Series, o una fila de Inicio.
#[derive(Clone, Copy)]
pub(super) enum Feed {
    Grid(TitleKind),
    Home(usize),
}

/// Qué se está viendo en una lista: un género del catálogo propio o el catálogo de un addon.
type Choice = (Option<u32>, Option<Arc<AddonCatalog>>);

pub(super) enum Status {
    Idle,
    Loading,
    Failed(String),
}

/// Lo que recuerda una pantalla de catálogo mientras la sesión dura: género, títulos ya
/// cargados y posición, para volver de una ficha donde se estaba (CA-21.6).
pub(super) struct Browse {
    pub(super) genres: Vec<Genre>,
    pub(super) genres_asked: bool,
    /// La consulta de géneros ya respondió, con ellos o con un error.
    pub(super) genres_done: bool,
    pub(super) genre: Option<u32>,
    /// El catálogo de addon elegido, en lugar del propio (HU-35), y los que se ofrecen.
    pub(super) catalog: Option<Arc<AddonCatalog>>,
    pub(super) catalogs: Vec<Arc<AddonCatalog>>,
    pub(super) catalogs_asked: bool,
    pub(super) catalogs_open: bool,
    pub(super) catalogs_scroll: ScrollHandle,
    pub(super) entries: Vec<CatalogEntry>,
    /// Página que falta por pedir; `None` al llegar al final.
    pub(super) next: Option<NonZeroU16>,
    pub(super) status: Status,
    /// IDs ya incorporados: TMDB repite títulos entre páginas.
    pub(super) seen: HashSet<u64>,
    /// Páginas en vuelo: Acción, Drama, Acción comparte la petición.
    pending: HashSet<(Choice, NonZeroU16)>,
    pub(super) scroll: ScrollHandle,
    pub(super) chips: ScrollHandle,
    /// Fila de la tarjeta enfocada, que se sigue pintando aunque la rueda la saque de la vista
    /// (si no, el foco saltaría a otra tarjeta y devolvería el desplazamiento).
    pub(super) focused_row: Option<usize>,
}

impl Browse {
    pub(super) fn new() -> Self {
        Self {
            genres: Vec::new(),
            genres_asked: false,
            genres_done: false,
            genre: None,
            catalog: None,
            catalogs: Vec::new(),
            catalogs_asked: false,
            catalogs_open: false,
            catalogs_scroll: ScrollHandle::new(),
            entries: Vec::new(),
            next: NonZeroU16::new(1),
            status: Status::Idle,
            seen: HashSet::new(),
            pending: HashSet::new(),
            scroll: ScrollHandle::new(),
            chips: ScrollHandle::new(),
            focused_row: None,
        }
    }

    fn choice(&self) -> Choice {
        (self.genre, self.catalog.clone())
    }
}

/// Columnas y filas pintadas con el tamaño y el desplazamiento actuales.
#[derive(Debug, PartialEq)]
struct Layout {
    cols: usize,
    first: usize,
    last: usize,
    row_h: f32,
    gap: f32,
    /// Ancho de la tarjeta (rem): el que hace que las columnas llenen la rejilla.
    card: f32,
}

fn measure(scroll: &ScrollHandle, viewport: Size<gpui::Pixels>, rem: f32, len: usize) -> Layout {
    let gap = rem;
    let bounds = scroll.bounds().size;
    // Antes del primer fotograma no hay medidas: se estima con la ventana y se corrige al pintar.
    let width = if bounds.width > px(0.) {
        f32::from(bounds.width)
    } else {
        // Los márgenes con la barra arriba, menos el aire de las tarjetas, que sobresale.
        f32::from(viewport.width) - 4. * rem
    };
    let height = if bounds.height > px(0.) {
        f32::from(bounds.height)
    } else {
        f32::from(viewport.height)
    };
    let (cols, card) = theme::columns(width / rem, poster_card::WIDTH, gap / rem);
    let row_h = poster_card::height(card) * rem + gap;
    let rows = len.div_ceil(cols);
    let top = (-f32::from(scroll.offset().y)).max(0.);
    let first = (((top / row_h).floor() as usize).saturating_sub(OVERDRAW)).min(rows);
    let last = (((top + height) / row_h).ceil() as usize + OVERDRAW).min(rows);
    Layout {
        cols,
        first,
        last,
        row_h,
        gap,
        card,
    }
}

pub(super) fn names(kind: TitleKind) -> (&'static str, &'static str) {
    match kind {
        TitleKind::Movie => ("movie", "Películas"),
        TitleKind::Series => ("series", "Series"),
    }
}

/// «Reintentar»: vuelve a pedir la página que falló.
fn retry_button(kind: TitleKind, cx: &mut Context<CatalogView>) -> impl IntoElement {
    let (id, _) = names(kind);
    input::clickable(
        button("retry", "Reintentar", theme::surface_2()),
        Spot::new(format!("catalog/{id}/retry")),
        cx,
        move |this, _: &ClickEvent, _, cx| {
            this.browse_mut(kind).status = Status::Idle;
            cx.notify();
        },
    )
}

/// Pósters por pedir ahora: sin los ya pedidos o fallidos, para que el cupo no se lo coman.
fn to_request(missing: Vec<String>, requested: &HashSet<String>, inflight: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    missing
        .into_iter()
        .filter(|url| !requested.contains(url) && seen.insert(url.clone()))
        .take(MAX_INFLIGHT.saturating_sub(inflight))
        .collect()
}

impl CatalogView {
    pub(super) fn browse_mut(&mut self, kind: TitleKind) -> &mut Browse {
        match kind {
            TitleKind::Movie => &mut self.movies,
            TitleKind::Series => &mut self.series,
        }
    }

    pub(super) fn browse_ref(&self, kind: TitleKind) -> &Browse {
        match kind {
            TitleKind::Movie => &self.movies,
            TitleKind::Series => &self.series,
        }
    }

    fn pick_genre(&mut self, kind: TitleKind, genre: Option<u32>, cx: &mut Context<Self>) {
        self.pick(kind, genre, None, cx);
    }

    pub(super) fn pick(
        &mut self,
        kind: TitleKind,
        genre: Option<u32>,
        catalog: Option<Arc<AddonCatalog>>,
        cx: &mut Context<Self>,
    ) {
        let browse = self.browse_mut(kind);
        let choice = (genre, catalog);
        if browse.choice() == choice {
            return;
        }
        (browse.genre, browse.catalog) = choice;
        browse.entries.clear();
        browse.seen.clear();
        browse.next = NonZeroU16::new(1);
        browse.status = Status::Idle;
        browse.focused_row = None;
        browse.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    pub(super) fn ask_genres(&mut self, kind: TitleKind, cx: &mut Context<Self>) {
        let Ok(service) = self.discover.clone() else {
            return;
        };
        if std::mem::replace(&mut self.browse_mut(kind).genres_asked, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.genres(kind) })
                .await;
            this.update(cx, |view, cx| {
                let browse = view.browse_mut(kind);
                browse.genres_done = true;
                match result {
                    Ok(genres) => browse.genres = genres,
                    // Sin géneros quedan «Todo» y las filas de populares.
                    Err(error) => tracing::warn!(%error, "no se pudieron cargar los géneros"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// El tipo y la lista paginada de `feed`; una fila de Inicio puede haber dejado de existir.
    pub(super) fn feed_mut(&mut self, feed: Feed) -> Option<(TitleKind, &mut Browse)> {
        match feed {
            Feed::Grid(kind) => Some((kind, self.browse_mut(kind))),
            Feed::Home(row) => (self.home_rows.get_mut(row)).map(|(kind, browse)| (*kind, browse)),
        }
    }

    pub(super) fn fetch_page(&mut self, feed: Feed, cx: &mut Context<Self>) {
        let service = self.discover.clone();
        let Some((kind, browse)) = self.feed_mut(feed) else {
            return;
        };
        let Some(page) = browse.next else { return };
        let choice = browse.choice();
        let service = match service {
            Ok(service) => service,
            Err(message) => {
                browse.status = Status::Failed(message);
                return;
            }
        };
        browse.status = Status::Loading;
        if !browse.pending.insert((choice.clone(), page)) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let asked = choice.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    match asked {
                        (_, Some(catalog)) => service.addon_page(&catalog, page),
                        (genre, None) => service.page(kind, genre, page),
                    }
                })
                .await;
            this.update(cx, |view, cx| {
                if let Some((_, browse)) = view.feed_mut(feed) {
                    browse.pending.remove(&(choice.clone(), page));
                }
                view.page_loaded(feed, &choice, page, result, cx)
            })
            .ok();
        })
        .detach();
    }

    fn page_loaded(
        &mut self,
        feed: Feed,
        choice: &Choice,
        asked: NonZeroU16,
        result: Result<CatalogPage, MetadataError>,
        cx: &mut Context<Self>,
    ) {
        let Some((kind, browse)) = self.feed_mut(feed) else {
            return;
        };
        // Una respuesta que ya no es la página esperada (otra elección u otra página) se descarta.
        if browse.choice() != *choice || browse.next != Some(asked) {
            return;
        }
        match result {
            Ok(page) => {
                let seen = &mut browse.seen;
                let fresh = page.entries.into_iter().filter(|e| seen.insert(e.title.id));
                browse.entries.extend(fresh);
                browse.next = page.next_page;
                browse.status = Status::Idle;
                tracing::info!(
                    ?kind,
                    titles = browse.entries.len(),
                    "página del catálogo cargada"
                );
            }
            Err(error) => {
                tracing::warn!(%error, "no se pudo cargar una página del catálogo");
                browse.status = Status::Failed(
                    crate::messages::metadata(&error, crate::messages::TITLES).into(),
                );
            }
        }
        cx.notify();
    }

    /// Cómo pintar el póster de `url` ahora mismo.
    pub(in crate::screens) fn picture_of(&self, url: Option<&String>) -> Picture {
        let Some(url) = url else {
            return Picture::Missing;
        };
        match self.posters.get(url) {
            Some(image) => Picture::Ready(image.clone()),
            None if self.service.is_none() || self.failed.contains(url) => Picture::Missing,
            None => Picture::Pending,
        }
    }

    /// Trae los pósters ya guardados en el dispositivo, sin esperar turno entre las descargas ni a
    /// que se mida la conexión (CA-49.6). Devuelve los que hay que descargar.
    pub(in crate::screens) fn load_saved(
        &mut self,
        urls: Vec<String>,
        cx: &mut Context<Self>,
    ) -> Vec<String> {
        let Some(service) = self.service.clone().filter(BrowseCatalog::keeps_images) else {
            return urls;
        };
        let (unsaved, unknown): (Vec<_>, Vec<_>) = (urls.into_iter())
            .filter(|url| !self.requested.contains(url))
            .partition(|url| self.unsaved.contains(url));
        if unknown.is_empty() {
            return unsaved;
        }
        self.requested.extend(unknown.iter().cloned());
        cx.spawn(async move |this, cx| {
            // Todas a la vez y en un solo repintado: son solo las que se ven.
            let reads: Vec<_> = (unknown.into_iter())
                .map(|url| {
                    let service = service.clone();
                    cx.background_executor().spawn(async move {
                        let saved = service.saved_poster(&url);
                        (url, saved)
                    })
                })
                .collect();
            let mut read = Vec::with_capacity(reads.len());
            for task in reads {
                read.push(task.await);
            }
            this.update(cx, |view, cx| {
                for (url, saved) in read {
                    match saved {
                        Some(bytes) => view.show_poster(url, bytes, cx),
                        None => {
                            view.requested.remove(&url);
                            view.unsaved.insert(url);
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        unsaved
    }

    fn show_poster(&mut self, url: String, bytes: Vec<u8>, cx: &mut Context<Self>) {
        let image = Arc::new(crate::widgets::picture(bytes));
        self.posters.insert(url.clone(), image);
        self.poster_order.push_back(url);
        self.evict_posters(cx);
    }

    /// Pide los pósters que faltan: primero al disco y, los demás, sin pasar del tope de
    /// descargas a la vez.
    pub(in crate::screens) fn fetch_posters(&mut self, urls: Vec<String>, cx: &mut Context<Self>) {
        let urls = self.load_saved(urls, cx);
        for url in to_request(urls, &self.requested, self.inflight) {
            self.fetch_poster(url, cx);
        }
    }

    /// Baja un póster en segundo plano. Un póster pedido no se vuelve a pedir, aunque falle,
    /// hasta que se retire de la memoria.
    fn fetch_poster(&mut self, url: String, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone() else {
            return;
        };
        if self.posters.contains_key(&url) || !self.requested.insert(url.clone()) {
            return;
        }
        self.inflight += 1;
        cx.spawn(async move |this, cx| {
            let fetch_url = url.clone();
            let result = cx
                .background_executor()
                .spawn(async move { service.poster(&fetch_url) })
                .await;
            this.update(cx, |view, cx| {
                view.inflight -= 1;
                match result {
                    Ok(bytes) => {
                        // Ya quedó guardado.
                        view.unsaved.remove(&url);
                        view.show_poster(url, bytes, cx);
                    }
                    // Un póster fallido ocupa un lugar del tope: al salir se puede pedir de nuevo.
                    Err(error) => {
                        tracing::warn!(%error, "no se pudo cargar un póster");
                        view.failed.insert(url.clone());
                        view.poster_order.push_back(url);
                        view.evict_posters(cx);
                    }
                }
                // Con el hueco libre, la rejilla pide los pósters que esperaban.
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Libera los pósters más antiguos que no estén a la vista.
    fn evict_posters(&mut self, cx: &mut Context<Self>) {
        let mut at = 0;
        while self.poster_order.len() > MAX_POSTERS && at < self.poster_order.len() {
            if self.in_view.contains(&self.poster_order[at]) {
                at += 1;
                continue;
            }
            let Some(url) = self.poster_order.remove(at) else {
                return;
            };
            self.requested.remove(&url);
            self.failed.remove(&url);
            if let Some(image) = self.posters.remove(&url) {
                self.stale.push(image);
                cx.notify();
            }
        }
    }

    /// Chips de género; «Todo» quita el filtro (CA-21.2).
    fn genre_chips(&self, kind: TitleKind, cx: &mut Context<Self>) -> AnyElement {
        let (id, _) = names(kind);
        let browse = self.browse_ref(kind);
        let all = std::iter::once((None, "Todo".to_owned()))
            .chain(browse.genres.iter().map(|g| (Some(g.id), g.name.clone())));
        let chips = all.enumerate().map(|(ix, (genre, name))| {
            let on = browse.catalog.is_none() && browse.genre == genre;
            let key = genre.map_or_else(|| "all".to_owned(), |genre| genre.to_string());
            input::clickable(
                chip(("genre", ix), name, on),
                Spot::new(format!("catalog/{id}/genre/{key}")).in_list(&browse.chips, ix),
                cx,
                move |this, _: &ClickEvent, _, cx| this.pick_genre(kind, genre, cx),
            )
            .flex_shrink_0()
            .max_w_full()
            // «Todo» queda bajo la primera tarjeta, a la que lleva la flecha Arriba.
            .min_w(rems(5.))
            // La fila ya separa sus elementos: así quedan como los filtros de Biblioteca.
            .mr(px(-8.))
            .into_any_element()
        });
        let row = match kind {
            TitleKind::Movie => "movie-genres",
            TitleKind::Series => "series-genres",
        };
        div()
            .ml(px(-RING_ROOM))
            .child(fading_row(row, &browse.chips, theme::bg(), chips))
            .into_any_element()
    }

    /// Mensaje en lugar de la rejilla: carga, error con reintento o vacío con salida.
    fn browse_message(&self, kind: TitleKind, card: f32, cx: &mut Context<Self>) -> AnyElement {
        let (id, _) = names(kind);
        let browse = self.browse_ref(kind);
        let panel = div().flex().flex_col().items_start().gap_3();
        match &browse.status {
            Status::Failed(message) => panel
                .child(
                    div()
                        .p_4()
                        .rounded_md()
                        .bg(theme::surface_2())
                        .border_1()
                        .border_color(theme::error())
                        .child(message.clone()),
                )
                .child(retry_button(kind, cx))
                .into_any_element(),
            _ if browse.next.is_none() => {
                let panel = panel.child(match browse.catalog {
                    Some(_) => "Este catálogo no tiene títulos que se puedan abrir.",
                    None => "No hay títulos para mostrar con este filtro.",
                });
                match browse.choice() {
                    (Some(_), _) | (_, Some(_)) => panel.child(input::clickable(
                        button("clear-genre", "Ver todo", theme::surface_2()),
                        Spot::new(format!("catalog/{id}/clear")),
                        cx,
                        move |this, _: &ClickEvent, _, cx| this.pick_genre(kind, None, cx),
                    )),
                    (None, None) => panel,
                }
                .into_any_element()
            }
            _ => skeleton::zone("grid-loading")
                .flex()
                .flex_wrap()
                .gap_4()
                // Lo que cabe en la ventana; el resto queda recortado.
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .content_start()
                .mx(rems(-0.25))
                // Un pelo menos, para que el redondeo no baje la última columna.
                .children((0..GRID_BLOCKS).map(|_| skeleton::poster_sized(card - 0.05)))
                .into_any_element(),
        }
    }

    /// Película o serie del catálogo: encabezado, chips y rejilla.
    pub(super) fn browse(
        &mut self,
        kind: TitleKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.ask_genres(kind, cx);
        self.ask_catalogs(kind, cx);
        let (id, heading) = names(kind);
        let rem = f32::from(window.rem_size());
        let browse = self.browse_ref(kind);
        let len = browse.entries.len();
        let layout = measure(&browse.scroll, window.viewport_size(), rem, len);
        let Layout {
            cols,
            first,
            last,
            row_h,
            gap,
            card,
        } = layout;
        let rows = len.div_ceil(cols);

        let (mut children, mut focused_row, mut wanted) = (Vec::new(), None, Vec::new());
        for row in 0..rows {
            // Fuera de la ventana la fila es un hueco vacío: así el hijo número `row` es siempre
            // la fila `row` (lo que espera `Spot::in_list`) aunque la ventana se desplace.
            if !(first..last).contains(&row) && browse.focused_row != Some(row) {
                children.push(div().h(px(row_h)).flex_none().into_any_element());
                continue;
            }
            let mut cards = Vec::new();
            for i in row * cols..((row + 1) * cols).min(len) {
                let entry = &browse.entries[i];
                let key = format!("catalog/{id}/{i}");
                let focused = input::is_focused(&key, window, cx);
                if focused {
                    focused_row = Some(row);
                }
                let url = entry.title.poster.clone();
                let image = self.picture_of(url.as_ref());
                wanted.extend(url);
                let genre = entry
                    .primary_genre_id
                    .and_then(|id| browse.genres.iter().find(|genre| genre.id == id))
                    .map(|genre| genre.name.as_str());
                let title = entry.title.clone();
                let spot = Spot::new(key).in_list(&browse.scroll, row);
                // Según el ancho, el segundo género puede quedar más cerca que «Todo».
                let spot = if i == 0 {
                    spot.toward(Dir::Up, format!("catalog/{id}/genre/all"))
                } else {
                    spot
                };
                cards.push(
                    poster_card(
                        (id, i),
                        Card {
                            title: &entry.title,
                            genre,
                            image,
                            focused,
                            width: card,
                        },
                        spot,
                        cx,
                        move |this, _: &ClickEvent, window, cx| {
                            this.open(title.clone(), window, cx)
                        },
                    )
                    .into_any_element(),
                );
            }
            children.push(
                div()
                    .flex()
                    .items_start()
                    .gap(px(gap))
                    .h(px(row_h))
                    .flex_none()
                    .children(cards)
                    .into_any_element(),
            );
        }
        let footer = match &browse.status {
            Status::Loading if len > 0 => Some(
                skeleton::zone("grid-more")
                    .flex()
                    .flex_none()
                    .gap(px(gap))
                    .h(px(row_h))
                    .children((0..cols).map(|_| skeleton::poster_sized(card)))
                    .into_any_element(),
            ),
            Status::Failed(message) if len > 0 => Some(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_3()
                    .child(message.clone())
                    .child(retry_button(kind, cx))
                    .into_any_element(),
            ),
            _ => None,
        };
        let more = browse.next.is_some()
            && matches!(browse.status, Status::Idle)
            && last + PREFETCH >= rows;

        let scroll = browse.scroll.clone();
        let viewport = window.viewport_size();
        // El desplazamiento o el ancho cambiaron al pintar: otro fotograma con las filas nuevas.
        let watch = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                // `refresh` no hace nada mientras se pinta: se pide en el fotograma siguiente.
                if measure(&scroll, viewport, rem, len) != layout {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .size_0();
        let body = if len == 0 {
            self.browse_message(kind, card, cx)
        } else {
            div()
                .id(match kind {
                    TitleKind::Movie => "movie-grid",
                    TitleKind::Series => "series-grid",
                })
                .track_scroll(&self.browse_ref(kind).scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                // El relleno de la tarjeta queda fuera: los pósters llegan a los bordes.
                .mx(rems(-0.25))
                .children(children)
                .children(footer)
                .child(watch)
                .into_any_element()
        };
        let chips = self.genre_chips(kind, cx);
        self.browse_mut(kind).focused_row = focused_row;
        if more {
            self.fetch_page(Feed::Grid(kind), cx);
        }
        self.in_view = wanted.iter().cloned().collect();
        self.fetch_posters(wanted, cx);
        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(theme::screen_title(heading))
                    .children(self.catalog_button(kind, cx)),
            )
            .child(chips)
            .child(body)
            .children(self.catalog_panel(kind, window, cx))
            .into_any_element()
    }
}

#[cfg(test)]
pub(super) mod fake {
    use application::{CatalogEntry, CatalogPage, CatalogProvider, DiscoverCatalog, Genre};
    use application::{MetadataError, MetadataProvider};
    use domain::{Episode, Title, TitleDetails, TitleKind};
    use std::num::NonZeroU16;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    pub const PAGE: u64 = 20;
    pub const DRAMA: u32 = 18;
    /// Género sin títulos, para el estado vacío.
    pub const EMPTY: u32 = 99;

    /// Proveedor de prueba: `total` títulos sin filtro y 25 por género.
    pub struct Fake {
        pub total: u64,
        pub offline: AtomicBool,
        pub calls: Mutex<Vec<(Option<u32>, u16)>>,
        pub posters: AtomicUsize,
    }

    impl Fake {
        pub fn new(total: u64) -> Arc<Self> {
            Arc::new(Self {
                total,
                offline: AtomicBool::new(false),
                calls: Mutex::new(Vec::new()),
                posters: AtomicUsize::new(0),
            })
        }

        pub fn discover(self: &Arc<Self>) -> DiscoverCatalog {
            DiscoverCatalog::new(self.clone())
        }
    }

    impl CatalogProvider for Fake {
        fn genres(&self, _: TitleKind) -> Result<Vec<Genre>, MetadataError> {
            Ok([(28, "Acción"), (DRAMA, "Drama"), (EMPTY, "Vacío")]
                .map(|(id, name)| Genre {
                    id,
                    name: name.into(),
                })
                .to_vec())
        }

        fn discover(
            &self,
            kind: TitleKind,
            genre: Option<u32>,
            page: NonZeroU16,
        ) -> Result<CatalogPage, MetadataError> {
            self.calls.lock().unwrap().push((genre, page.get()));
            if self.offline.load(Ordering::SeqCst) {
                return Err(MetadataError::Offline("sin red".into()));
            }
            let count = match genre {
                None => self.total,
                Some(EMPTY) => 0,
                Some(_) => 25,
            };
            let prefix = genre.map_or("T".to_owned(), |genre| format!("G{genre}-"));
            let from = (u64::from(page.get()) - 1) * PAGE;
            let to = (from + PAGE).min(count);
            let entries = (from..to)
                .map(|id| CatalogEntry {
                    title: Title {
                        original_language: None,
                        id,
                        kind,
                        name: format!("{prefix}{id}"),
                        year: Some(2026),
                        synopsis: format!("Sinopsis {id}"),
                        poster: Some(format!("poster-{id}")),
                    },
                    primary_genre_id: Some(28),
                })
                .collect();
            Ok(CatalogPage {
                entries,
                next_page: (to < count).then(|| page.saturating_add(1)),
            })
        }

        fn identify(
            &self,
            _: TitleKind,
            _: &str,
            tmdb_id: Option<u64>,
        ) -> Result<Option<u64>, MetadataError> {
            Ok(tmdb_id)
        }
    }

    impl MetadataProvider for Fake {
        fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
            Ok(Vec::new())
        }

        fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
            self.posters.fetch_add(1, Ordering::SeqCst);
            Err(MetadataError::Unavailable("sin póster de prueba".into()))
        }

        fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
            Ok(None)
        }

        fn details(&self, _: TitleKind, _: u64) -> Result<TitleDetails, MetadataError> {
            Err(MetadataError::Unauthorized)
        }

        fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
            Ok(Vec::new())
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::fake::{self, Fake};
    use super::*;
    use crate::compose::Services;
    use crate::shell::Destination;
    use application::ImageCache;
    use domain::Profile;
    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, size};
    use std::sync::atomic::Ordering;

    pub(in crate::screens::catalog) type Cx = VisualTestContext;

    fn open_unparked<'a>(
        fake: &Arc<Fake>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<CatalogView>, &'a mut Cx) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let fake = fake.clone();
        let (catalog, cx) = cx.add_window_view(move |_, cx| {
            let services = Services {
                catalog: Ok(BrowseCatalog::new(fake.clone())),
                discover: Ok(fake.discover()),
                store: Err("sin almacén".into()),
                search: Err("sin búsqueda".into()),
                player: Err("sin reproductor".into()),
                torrents: Err("sin motor".into()),
            };
            let profile = Profile {
                id: domain::ProfileId(1),
                name: "Ana".into(),
                preferences: Default::default(),
            };
            CatalogView::new(services, profile, cx)
        });
        (catalog, cx)
    }

    /// Películas ya abierta y con su primera página.
    pub(in crate::screens::catalog) fn open<'a>(
        fake: &Arc<Fake>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<CatalogView>, &'a mut Cx) {
        let (catalog, cx) = open_unparked(fake, cx);
        click("shell/movies", cx);
        cx.run_until_parked();
        (catalog, cx)
    }

    pub(in crate::screens::catalog) fn click(key: &str, cx: &mut Cx) {
        let at = cx.update(|_, cx| input::center_for_test(key, cx));
        cx.simulate_click(at, Modifiers::default());
    }

    pub(in crate::screens::catalog) fn painted(key: &str, cx: &mut Cx) -> bool {
        cx.update(|_, cx| input::is_painted_for_test(key, cx))
    }

    pub(in crate::screens::catalog) fn focused(key: &str, cx: &mut Cx) {
        cx.update(|window, cx| {
            assert!(input::is_focused(key, window, cx), "foco esperado: {key}");
        });
    }

    pub(in crate::screens::catalog) fn movies<T>(
        catalog: &Entity<CatalogView>,
        cx: &mut Cx,
        f: impl FnOnce(&Browse) -> T,
    ) -> T {
        catalog.read_with(cx, |view, _| f(&view.movies))
    }

    /// Entrega los fotogramas que el programa pide al pintar (las pruebas no tienen bucle).
    fn settle(cx: &mut Cx) {
        for _ in 0..3 {
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
            });
            cx.run_until_parked();
        }
    }

    fn scroll_to(catalog: &Entity<CatalogView>, y: f32, cx: &mut Cx) {
        let scroll = movies(catalog, cx, |b| b.scroll.clone());
        scroll.set_offset(point(px(0.), px(-y)));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        settle(cx);
    }

    fn cols(catalog: &Entity<CatalogView>, cx: &mut Cx) -> usize {
        let (scroll, len) = movies(catalog, cx, |b| (b.scroll.clone(), b.entries.len()));
        cx.update(|window, _| {
            let rem = f32::from(window.rem_size());
            measure(&scroll, window.viewport_size(), rem, len).cols
        })
    }

    #[test]
    fn the_window_covers_the_visible_rows_plus_one_on_each_side() {
        let scroll = ScrollHandle::new();
        let viewport = size(px(1000.), px(700.));
        // 5 columnas de 174 px con 16 px de separación y filas de 329 px.
        let at_top = measure(&scroll, viewport, 16., 1000);
        assert_eq!((at_top.cols, at_top.first, at_top.last), (5, 0, 4));
        scroll.set_offset(point(px(0.), px(-3080.)));
        let middle = measure(&scroll, viewport, 16., 1000);
        assert_eq!((middle.first, middle.last), (8, 13));
        // Una lista corta se pinta entera y una vacía no pinta filas.
        assert_eq!(measure(&scroll, viewport, 16., 3).last, 1);
        assert_eq!(measure(&scroll, viewport, 16., 0).last, 0);
    }

    #[gpui::test]
    fn the_grid_fills_the_width_from_the_title_to_the_right_margin(cx: &mut TestAppContext) {
        let fake = Fake::new(100);
        let (catalog, cx) = open(&fake, cx);
        for (width, height) in [(1920., 1080.), (1137., 700.), (960., 600.)] {
            cx.simulate_resize(size(px(width), px(height)));
            cx.run_until_parked();
            settle(cx);
            let count = cols(&catalog, cx);
            let x = |ix: usize, cx: &mut Cx| {
                let key = format!("catalog/movie/{ix}");
                f32::from(cx.update(|_, cx| input::center_for_test(&key, cx)).x)
            };
            // Simétricas respecto a los dos márgenes: 3 rem a la izquierda y 1,5 a la derecha,
            // salvo medio píxel de redondeo por columna.
            let sum = x(0, cx) + x(count - 1, cx);
            assert!(
                (sum - (width + 48. - 24.)).abs() <= count as f32 / 2.,
                "{width}: {sum} con {count} columnas"
            );
        }
    }

    #[gpui::test]
    fn the_chips_filter_the_grid_and_all_clears_the_filter(cx: &mut TestAppContext) {
        let fake = Fake::new(100);
        let (catalog, cx) = open(&fake, cx);
        for key in ["all", "28", "18"] {
            assert!(painted(&format!("catalog/movie/genre/{key}"), cx), "{key}");
        }
        assert!(painted("catalog/movie/0", cx));
        assert_eq!(
            movies(&catalog, cx, |b| b.entries[0].title.name.clone()),
            "T0"
        );

        click("catalog/movie/genre/18", cx);
        cx.run_until_parked();

        assert_eq!(
            movies(&catalog, cx, |b| (b.genre, b.entries[0].title.name.clone())),
            (Some(fake::DRAMA), "G18-0".to_owned())
        );
        assert!(fake.calls.lock().unwrap().contains(&(Some(fake::DRAMA), 1)));

        click("catalog/movie/genre/all", cx);
        cx.run_until_parked();

        assert_eq!(
            movies(&catalog, cx, |b| (b.genre, b.entries[0].title.name.clone())),
            (None, "T0".to_owned())
        );
    }

    #[gpui::test]
    fn the_next_page_loads_near_the_end_and_never_twice(cx: &mut TestAppContext) {
        let fake = Fake::new(200);
        let (catalog, cx) = open(&fake, cx);
        let loaded = movies(&catalog, cx, |b| b.entries.len());
        assert!(
            (20..200).contains(&loaded),
            "solo lo cercano a la vista: {loaded}"
        );

        let scroll = movies(&catalog, cx, |b| b.scroll.clone());
        scroll_to(&catalog, f32::from(scroll.max_offset().y), cx);

        assert!(movies(&catalog, cx, |b| b.entries.len()) > loaded);
        // Inicio pide sus filas por género; aquí importan las de «Todo».
        let mut calls = fake.calls.lock().unwrap().clone();
        calls.retain(|(genre, _)| genre.is_none());
        let mut unique = calls.clone();
        unique.dedup();
        assert_eq!(calls, unique, "cada página se pide una vez");
    }

    #[gpui::test]
    fn the_genre_and_the_position_survive_opening_a_sheet(cx: &mut TestAppContext) {
        let fake = Fake::new(100);
        let (catalog, cx) = open(&fake, cx);
        click("catalog/movie/genre/28", cx);
        cx.run_until_parked();
        scroll_to(&catalog, 400., cx);
        let offset = movies(&catalog, cx, |b| b.scroll.offset());

        click("catalog/movie/10", cx);
        assert!(catalog.read_with(cx, |view, _| view.opened.is_some()));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();

        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        assert_eq!(movies(&catalog, cx, |b| b.genre), Some(28));
        assert_eq!(movies(&catalog, cx, |b| b.scroll.offset()), offset);
        focused("catalog/movie/10", cx);
        // Cambiar de destino y volver tampoco pierde el sitio.
        click("shell/series", cx);
        click("shell/movies", cx);
        assert_eq!(movies(&catalog, cx, |b| b.scroll.offset()), offset);
    }

    #[gpui::test]
    fn arrows_walk_the_grid_and_the_wheel_does_not_steal_the_focus(cx: &mut TestAppContext) {
        let fake = Fake::new(200);
        let (catalog, cx) = open(&fake, cx);
        let cols = cols(&catalog, cx);
        cx.update(|window, cx| input::focus_for_test("catalog/movie/0", window, cx));

        cx.simulate_keystrokes("right");
        focused("catalog/movie/1", cx);
        cx.simulate_keystrokes("left down");
        focused(&format!("catalog/movie/{cols}"), cx);
        // Bajar más allá de lo visible revela la fila siguiente.
        for _ in 0..4 {
            cx.simulate_keystrokes("down");
            settle(cx);
        }
        focused(&format!("catalog/movie/{}", cols * 5), cx);
        assert!(movies(&catalog, cx, |b| b.scroll.offset().y) < px(0.));

        // Subir hasta las pestañas de género y volver a bajar a la primera tarjeta.
        for _ in 0..5 {
            cx.simulate_keystrokes("up");
            settle(cx);
        }
        focused("catalog/movie/0", cx);
        cx.simulate_keystrokes("up");
        focused("catalog/movie/genre/all", cx);
        cx.simulate_keystrokes("down");
        focused("catalog/movie/0", cx);
    }

    #[gpui::test]
    fn the_wheel_moves_the_grid_without_taking_the_focus_back(cx: &mut TestAppContext) {
        let fake = Fake::new(200);
        let (catalog, cx) = open(&fake, cx);
        cx.update(|window, cx| input::focus_for_test("catalog/movie/0", window, cx));
        // La rueda aleja la tarjeta enfocada, pero se sigue pintando y conserva el foco.
        scroll_to(&catalog, 1200., cx);
        focused("catalog/movie/0", cx);
        assert_eq!(movies(&catalog, cx, |b| b.scroll.offset().y), px(-1200.));
        // El foco sigue en la tarjeta: Arriba sale hacia los géneros.
        scroll_to(&catalog, 0., cx);
        cx.simulate_keystrokes("up");
        focused("catalog/movie/genre/all", cx);
    }

    #[gpui::test]
    fn posters_are_requested_only_for_what_is_in_view(cx: &mut TestAppContext) {
        let fake = Fake::new(200);
        let (catalog, cx) = open_unparked(&fake, cx);
        cx.simulate_resize(size(px(1024.), px(400.)));
        click("shell/movies", cx);
        cx.run_until_parked();

        let (loaded, requested) = catalog.read_with(cx, |view, _| {
            (view.movies.entries.len(), view.requested.len())
        });
        assert!(loaded >= 20 && requested > 0 && requested < loaded);
        assert_eq!(fake.posters.load(Ordering::SeqCst), requested);
        assert_eq!(catalog.read_with(cx, |view, _| view.inflight), 0);
    }

    /// CA-49.6: con todas las descargas ocupadas, lo guardado se ve igual y lo demás espera.
    #[gpui::test]
    fn a_saved_poster_does_not_wait_for_the_downloads(cx: &mut TestAppContext) {
        struct Saved;
        impl ImageCache for Saved {
            fn get(&self, url: &str) -> Option<Vec<u8>> {
                (url == "guardado").then(Vec::new)
            }
            fn put(&self, _: &str, _: &[u8]) {}
            fn set_limit(&self, _: u64) {}
        }
        let fake = Fake::new(0);
        let (catalog, cx) = open(&fake, cx);
        let urls = || ["nuevo", "guardado"].map(String::from).to_vec();
        catalog.update(cx, |view, cx| {
            let service = BrowseCatalog::new(fake.clone()).with_images(Arc::new(Saved));
            view.service = Some(service);
            view.inflight = MAX_INFLIGHT;
            view.fetch_posters(urls(), cx);
        });
        cx.run_until_parked();
        catalog.update(cx, |view, cx| {
            assert!(view.posters.contains_key("guardado"));
            view.fetch_posters(urls(), cx);
            assert!(!view.requested.contains("nuevo"), "espera su turno");
            view.inflight = 0;
            view.fetch_posters(urls(), cx);
            assert!(view.requested.contains("nuevo"));
        });
    }

    #[gpui::test]
    fn the_oldest_posters_are_released_past_the_limit(cx: &mut TestAppContext) {
        let fake = Fake::new(20);
        let (catalog, cx) = open(&fake, cx);
        catalog.update(cx, |view, cx| {
            for n in 0..=MAX_POSTERS + 5 {
                let url = format!("p{n}");
                let image = Arc::new(crate::widgets::picture(Vec::new()));
                view.requested.insert(url.clone());
                view.posters.insert(url.clone(), image);
                view.poster_order.push_back(url);
            }
            view.evict_posters(cx);
            assert_eq!(view.poster_order.len(), MAX_POSTERS);
            assert!(!view.posters.contains_key("p0") && !view.requested.contains("p5"));
            assert!(view.posters.contains_key(&format!("p{}", MAX_POSTERS + 5)));
        });
    }

    #[test]
    fn failed_posters_do_not_eat_the_quota_of_the_next_ones() {
        let requested: HashSet<String> = (0..6).map(|n| format!("bad{n}")).collect();
        let missing = (0..6)
            .map(|n| format!("bad{n}"))
            .chain(["ok".into()])
            .collect();
        assert_eq!(to_request(missing, &requested, 0), ["ok"]);
        // El cupo sigue contando lo que está en vuelo.
        let many = (0..9).map(|n| format!("p{n}")).collect();
        assert_eq!(to_request(many, &HashSet::new(), 4).len(), 2);
    }

    #[gpui::test]
    fn failed_posters_are_bounded_and_can_be_asked_again_after_leaving(cx: &mut TestAppContext) {
        let fake = Fake::new(20);
        let (catalog, cx) = open(&fake, cx);
        catalog.update(cx, |view, cx| {
            for n in 0..MAX_POSTERS + 30 {
                view.fetch_poster(format!("f{n}"), cx);
            }
        });
        cx.run_until_parked();
        catalog.read_with(cx, |view, _| {
            assert!(
                view.requested.len() <= MAX_POSTERS + 20,
                "{}",
                view.requested.len()
            );
            assert!(view.poster_order.len() <= MAX_POSTERS);
            assert!(!view.requested.contains("f0"));
        });
    }

    #[gpui::test]
    fn a_failed_later_page_offers_retry_in_the_footer(cx: &mut TestAppContext) {
        let fake = Fake::new(200);
        let (catalog, cx) = open(&fake, cx);
        let loaded = movies(&catalog, cx, |b| b.entries.len());
        fake.offline.store(true, Ordering::SeqCst);
        let scroll = movies(&catalog, cx, |b| b.scroll.clone());
        scroll_to(&catalog, f32::from(scroll.max_offset().y), cx);
        assert!(movies(&catalog, cx, |b| matches!(
            b.status,
            Status::Failed(_)
        )));
        assert_eq!(movies(&catalog, cx, |b| b.entries.len()), loaded);
        assert!(painted("catalog/movie/retry", cx));

        fake.offline.store(false, Ordering::SeqCst);
        // El pie recién apareció: se baja hasta él para que el botón quede a la vista.
        scroll_to(&catalog, f32::from(scroll.max_offset().y), cx);
        click("catalog/movie/retry", cx);
        settle(cx);
        assert!(movies(&catalog, cx, |b| b.entries.len()) > loaded);
    }

    #[gpui::test]
    fn titles_repeated_between_pages_are_added_once(cx: &mut TestAppContext) {
        let fake = Fake::new(20);
        let (catalog, cx) = open_unparked(&fake, cx);
        let entry = |id| CatalogEntry {
            title: domain::Title {
                original_language: None,
                id,
                kind: TitleKind::Movie,
                name: format!("t{id}"),
                year: None,
                synopsis: String::new(),
                poster: None,
            },
            primary_genre_id: None,
        };
        let page = |ids: &[u64], next| {
            Ok(CatalogPage {
                entries: ids.iter().map(|id| entry(*id)).collect(),
                next_page: NonZeroU16::new(next),
            })
        };
        catalog.update(cx, |view, cx| {
            let one = NonZeroU16::new(1).unwrap();
            view.page_loaded(
                Feed::Grid(TitleKind::Movie),
                &(None, None),
                one,
                page(&[1, 2, 2, 3], 2),
                cx,
            );
            view.page_loaded(
                Feed::Grid(TitleKind::Movie),
                &(None, None),
                NonZeroU16::new(2).unwrap(),
                page(&[4, 2, 5, 1], 0),
                cx,
            );
            let ids: Vec<u64> = view.movies.entries.iter().map(|e| e.title.id).collect();
            assert_eq!(ids, [1, 2, 3, 4, 5]);
        });
    }

    #[gpui::test]
    fn leaving_a_genre_and_coming_back_shares_the_pending_page(cx: &mut TestAppContext) {
        let fake = Fake::new(100);
        let (catalog, cx) = open_unparked(&fake, cx);
        // Todo en una sola actualización: la respuesta no llega entre un paso y otro.
        catalog.update(cx, |view, cx| {
            view.fetch_page(Feed::Grid(TitleKind::Movie), cx);
            view.pick_genre(TitleKind::Movie, Some(28), cx);
            view.pick_genre(TitleKind::Movie, None, cx);
            view.fetch_page(Feed::Grid(TitleKind::Movie), cx);
        });
        cx.run_until_parked();
        let asked = fake
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| **c == (None, 1))
            .count();
        assert_eq!(asked, 1);
        assert_eq!(movies(&catalog, cx, |b| b.entries.len()), 20);
    }

    #[gpui::test]
    fn loading_failure_empty_and_offline_are_shown_without_stopping_the_app(
        cx: &mut TestAppContext,
    ) {
        let fake = Fake::new(100);
        fake.offline.store(true, Ordering::SeqCst);
        let (catalog, cx) = open_unparked(&fake, cx);
        // Mientras llega la página se dice que carga, sin tarjetas falsas.
        catalog.update(cx, |view, cx| {
            view.destination = Destination::Movies;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(movies(&catalog, cx, |b| matches!(
            b.status,
            Status::Loading
        )));
        assert!(!painted("catalog/movie/0", cx));
        cx.run_until_parked();

        // Sin conexión: mensaje, reintento y la barra sigue en pie (CA-21.7).
        let message = movies(&catalog, cx, |b| match &b.status {
            Status::Failed(message) => message.clone(),
            _ => String::new(),
        });
        assert_eq!(message, crate::messages::OFFLINE);
        assert!(painted("catalog/movie/retry", cx) && painted("shell/home", cx));
        assert!(!painted("catalog/movie/0", cx));

        fake.offline.store(false, Ordering::SeqCst);
        click("catalog/movie/retry", cx);
        cx.run_until_parked();
        assert!(painted("catalog/movie/0", cx));

        // Un género sin títulos explica el motivo y ofrece quitar el filtro.
        click(&format!("catalog/movie/genre/{}", fake::EMPTY), cx);
        cx.run_until_parked();
        assert!(!painted("catalog/movie/0", cx));
        click("catalog/movie/clear", cx);
        cx.run_until_parked();
        assert!(painted("catalog/movie/0", cx));
    }

    #[cfg(target_os = "windows")]
    #[gpui::test]
    fn the_gamepad_walks_the_grid_and_opens_a_title(cx: &mut TestAppContext) {
        use crate::input::gamepad::{Command, connect_for_test};
        let fake = Fake::new(100);
        let (catalog, cx) = open(&fake, cx);
        let mut send = connect_for_test(cx);
        cx.update(|window, cx| input::focus_for_test("catalog/movie/0", window, cx));

        send(Command::Right, cx);
        focused("catalog/movie/1", cx);
        send(Command::Activate, cx);
        assert!(catalog.read_with(cx, |view, _| view.opened.is_some()));
        send(Command::Back, cx);
        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        focused("catalog/movie/1", cx);
    }
}
