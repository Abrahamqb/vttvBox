//! Inicio (HU-15, AD-68): portada a sangre completa del destacado, fila «Continuar viendo» solo
//! con progreso, filas de populares y, al bajar, una por género (HU-51, AD-89). La cabecera flota
//! sobre la foto y sube con ella. Sin rotación automática: los destacados se cambian con los
//! indicadores. Solo se pintan las filas y tarjetas cercanas a la vista.

use super::browse::{Browse, Feed, Status};
use super::{CatalogView, State, release};
use crate::input::{self, Spot};
use crate::movie_view::MovieView;
use crate::theme;
use crate::widgets::button::named;
use crate::widgets::button::{RING_ROOM, button, glass_button, primary_button};
use crate::widgets::poster_card::{self, Card, Picture, poster_card};
use crate::widgets::row::scroll_row;
use crate::widgets::skeleton;
use application::{CatalogEntry, Home, ProgressEntry, SavedHome};
use domain::{Title, TitleDetails, TitleKind};
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Image, Pixels, ScrollHandle, SharedString,
    Window, canvas, div, prelude::*, px, rems,
};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

/// Ficha de cada título de Inicio, para su foto y sus datos; `None` mientras llega o si falló.
pub(super) type Art = HashMap<(TitleKind, u64), Option<TitleDetails>>;

/// «Continuar viendo» con foto: los demás quedan con su nombre.
// shortcut: cada foto de 1280 px decodificada pesa unos 3,6 MB; reducir el tamaño si hacen falta más.
const RESUME_ART: usize = 8;
/// Lo mismo en Biblioteca, donde la fila es lo único que se ve. Al volver a Inicio se sueltan.
const LIBRARY_ART: usize = 24;
/// Lo que la portada espera a su foto antes de salir sin ella (CA-54.2).
/// Ancho máximo del título sobre la foto (rem).
const TITLE_WIDTH: f32 = 48.;
const HERO_WAIT: Duration = Duration::from_secs(4);
/// Alto de un renglón respecto a su letra: el que pone GPUI por defecto.
const LINE: f32 = 1.62;
/// Medidas de una fila de títulos, en rem: todas miden igual para poder dejar huecos.
const HEADING: f32 = 1.75;
const ROW: f32 = HEADING + 0.5 + poster_card::HEIGHT;
const ROW_GAP: f32 = 1.5;
const CARD_GAP: f32 = 0.5;
/// Tarjetas pintadas fuera de la vista, por lado, para que las flechas lleguen a la siguiente.
const OVERDRAW: usize = 2;
/// Tarjetas que faltan por ver cuando se pide la página siguiente.
const PREFETCH: usize = 4;

fn backdrop(
    art: &Art,
    images: &HashMap<String, Arc<Image>>,
    kind: TitleKind,
    id: u64,
) -> Option<Arc<Image>> {
    let url = art.get(&(kind, id))?.as_ref()?.backdrop.as_ref()?;
    images.get(url).cloned()
}

/// Fichas, imágenes en memoria y títulos sin foto.
type Photos<'a> = (
    &'a Art,
    &'a HashMap<String, Arc<Image>>,
    &'a HashSet<(TitleKind, u64)>,
);

/// Imagen apaisada de una entrada de «Continuar viendo»: su foto, un bloque si es de las `asked`
/// y aún puede llegar, o su nombre.
fn resume_picture(
    (art, images, no_photo): Photos,
    asked: &[(TitleKind, u64)],
    entry: &ProgressEntry,
) -> Picture {
    let key = (entry.title.kind, entry.title.id);
    match backdrop(art, images, key.0, key.1) {
        Some(image) => Picture::Ready(image),
        None if asked.contains(&key) && !no_photo.contains(&key) => Picture::Pending,
        None => Picture::Missing,
    }
}

/// Las tarjetas de una fila que se pintan con su desplazamiento y este ancho.
fn cards_in_view(scroll: &ScrollHandle, width: Pixels, rem: f32, len: usize) -> Range<usize> {
    let pitch = (poster_card::WIDTH + CARD_GAP) * rem;
    let bounds = scroll.bounds().size.width;
    // Antes del primer fotograma no hay medidas: se estima con la ventana.
    let width = f32::from(if bounds > px(0.) { bounds } else { width });
    let left = (-f32::from(scroll.offset().x)).max(0.);
    let first = ((left / pitch) as usize).saturating_sub(OVERDRAW).min(len);
    let last = (((left + width) / pitch).ceil() as usize + OVERDRAW).min(len);
    first..last
}

/// Géneros en el orden de las filas: película, serie, película… hasta agotar los dos.
fn alternate(movies: &[u32], series: &[u32]) -> Vec<(TitleKind, u32)> {
    (0..movies.len().max(series.len()))
        .flat_map(|i| {
            let movie = movies.get(i).map(|&id| (TitleKind::Movie, id));
            let show = series.get(i).map(|&id| (TitleKind::Series, id));
            movie.into_iter().chain(show)
        })
        .collect()
}

/// Una fila que se agotó sin títulos no ocupa sitio (CA-51.2).
fn laid_out(row: &Browse) -> bool {
    !row.entries.is_empty() || row.next.is_some() || matches!(row.status, Status::Failed(_))
}

/// La fila de populares, con la lista ya cargada como principio.
fn popular(titles: &[Title], scroll: &ScrollHandle) -> Browse {
    let mut row = Browse::new();
    row.seen = titles.iter().map(|title| title.id).collect();
    row.entries = titles
        .iter()
        .map(|title| CatalogEntry {
            title: title.clone(),
            primary_genre_id: None,
        })
        .collect();
    row.scroll = scroll.clone();
    if titles.is_empty() {
        row.next = None;
    }
    row
}

/// Filas y portada por venir, con la forma y el tamaño de las reales.
fn row_blocks() -> Div {
    div()
        .h(rems(ROW))
        .flex_none()
        .flex()
        .flex_col()
        .gap_2()
        .overflow_hidden()
        .child(
            div()
                .h(rems(HEADING))
                .flex()
                .items_center()
                .child(skeleton::line(12., 1.25)),
        )
        .child(
            div()
                .ml(rems(-0.25))
                .flex()
                .gap_2()
                .children((0..12).map(|_| skeleton::poster())),
        )
}

/// Caja del alto de `lines` renglones de un texto de `size` rem, con un bloque en cada uno.
fn text_blocks(size: f32, lines: &[f32]) -> Div {
    div().flex().flex_col().children(lines.iter().map(|&width| {
        div()
            .h(rems(size * LINE))
            .flex()
            .items_center()
            .child(skeleton::line(width, size))
    }))
}

/// Las cajas miden como el texto y los botones de `hero`, para que al llegar no se mueva nada.
fn hero_blocks(left: gpui::Rems, height: Pixels, wide: bool) -> Div {
    let (text, title) = if wide { (1.25, 4.5) } else { (1., 3.) };
    let button = |width: f32| {
        div()
            .p(px(RING_ROOM))
            .child(skeleton::pill().w(rems(width)).h(rems(3.)))
    };
    div()
        .debug_selector(|| "home-hero-loading".into())
        .flex_shrink_0()
        .w_full()
        .min_h(height)
        .flex()
        .flex_col()
        .justify_end()
        .items_start()
        .pl(left)
        .pt(rems(6.))
        .pb(rems(2.75))
        .gap_3()
        .child(skeleton::line(24., title * 1.1))
        .child(text_blocks(text, &[14.]))
        .child(text_blocks(text, &[34., 32., 20.]))
        .child(
            div()
                .flex()
                .gap_1()
                .pt_2()
                .ml(px(-RING_ROOM))
                .child(button(9.))
                .child(button(11.)),
        )
}

/// Ancho desde el que la portada usa las letras grandes (px).
const WIDE: f32 = 1500.;

/// Tamaño (rem) del título de la portada: el de siempre, o menor si así cabe entero (CA-57.2).
pub(super) fn hero_title_size(name: &str, window: &Window, cx: &gpui::App) -> f32 {
    let width = hero_column(window, cx).min(rems(TITLE_WIDTH).to_pixels(window.rem_size()));
    let big = if f32::from(window.viewport_size().width) >= WIDE {
        4.5
    } else {
        3.
    };
    theme::title_size(name, big, width, window, cx)
}

/// Ancho de la columna de texto de la portada: la parte densa del oscurecido menos el margen.
fn hero_column(window: &Window, cx: &gpui::App) -> Pixels {
    window.viewport_size().width * theme::text_edge(window, cx)
        - rems(theme::left(cx)).to_pixels(window.rem_size())
}

/// Unas cuatro tarjetas apaisadas y el asomo de la siguiente.
fn resume_width(window: &Window) -> gpui::Rems {
    let width = f32::from(window.viewport_size().width) / f32::from(window.rem_size());
    rems(((width - 8.) / 4.4).clamp(14., 24.))
}

impl CatalogView {
    /// Los primeros `max` títulos de «Continuar viendo».
    fn resume_keys(&self, max: usize) -> Vec<(TitleKind, u64)> {
        (self.library.home_entries().iter().take(max))
            .map(|entry| (entry.title.kind, entry.title.id))
            .collect()
    }

    /// Biblioteca, con las mismas fotos apaisadas que Inicio en «Continuar viendo».
    pub(super) fn library_screen(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut resume = Vec::new();
        if self.service.is_some() && self.library.shows_resume() {
            resume = self.resume_keys(LIBRARY_ART);
            // Si Inicio falló no hay medida de la conexión que esperar.
            if self.art_ready || matches!(self.state, State::Failed(_)) {
                for &(kind, id) in &resume {
                    self.want_art(kind, id, cx);
                }
            }
        }
        let photos = (&self.art, &self.posters, &self.no_photo);
        let picture = |entry: &ProgressEntry| resume_picture(photos, &resume, entry);
        let width = resume_width(window);
        self.library
            .render(window, cx, Self::open, (&picture, width))
    }

    pub(super) fn home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let viewport = window.viewport_size();
        let (left, right) = (rems(theme::left(cx)), rems(theme::right(cx)));
        let featured = self.featured.iter().map(|title| (title.kind, title.id));
        let resume = self.resume_keys(RESUME_ART);
        let shown: Vec<_> = featured.chain(resume.iter().copied()).collect();
        if self.art_ready {
            self.drop_art(&shown, window, cx);
            for &(kind, id) in &shown {
                self.want_art(kind, id, cx);
            }
            self.save_home(cx);
        }
        let width = resume_width(window);
        let height = px(f32::from(viewport.height) * theme::HERO_HEIGHT);
        let wide = f32::from(viewport.width) >= WIDE;
        // «Continuar viendo» es local: también se ve sin conexión. Mientras carga son bloques.
        let waiting_art = matches!(self.state, State::Ready(_)) && self.service.is_some();
        let photos = (&self.art, &self.posters, &self.no_photo);
        let asked = if waiting_art { &resume[..] } else { &[] };
        let (resume_row, confirm) = self.library.home_row(
            &|entry| resume_picture(photos, asked, entry),
            width,
            window,
            cx,
        );
        let rows = || {
            div()
                .flex()
                .flex_col()
                .gap_6()
                .pl(left)
                .pr(right)
                .pt_5()
                .pb_4()
        };
        let mut body = div().relative().flex().flex_col();
        let mut add_dialog = None;
        let mut wanted = Vec::new();
        match &self.state {
            State::Loading => {
                let resume = (!self.library.home_entries().is_empty()).then(|| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(text_blocks(1.25, &[10.]))
                        .child(div().flex().gap_2().overflow_hidden().children(
                            (0..self.library.home_entries().len().min(6)).map(|_| {
                                // La imagen y, debajo, sitio para su nombre y su avance.
                                div()
                                    .w(rems(width.0 + 0.5))
                                    .h(rems(width.0 * 9. / 16. + 3.5))
                                    .flex_none()
                                    .p_1()
                                    .child(skeleton::block().w_full().h(rems(width.0 * 9. / 16.)))
                            }),
                        ))
                });
                body = body.child(
                    skeleton::zone("home-loading")
                        .flex()
                        .flex_col()
                        .child(hero_blocks(left, height, wide))
                        .child(
                            rows()
                                .pt(rems(1.25))
                                .children(resume)
                                .child(row_blocks())
                                .child(row_blocks()),
                        ),
                );
            }
            State::Failed(message) => {
                let message = message.clone();
                body = body.child(
                    rows()
                        .pt(rems(6.))
                        .child(self.offline(message, cx))
                        .children(resume_row),
                );
            }
            State::Ready(catalog) => {
                if self.home_rows.is_empty() {
                    self.home_rows = vec![
                        (
                            TitleKind::Movie,
                            popular(&catalog.movies, &self.movies_scroll),
                        ),
                        (
                            TitleKind::Series,
                            popular(&catalog.series, &self.series_scroll),
                        ),
                    ];
                }
                // Con los bytes no basta: la foto se ve cuando GPUI termina de decodificarla.
                let photo = (self.featured.get(self.featured_at))
                    .and_then(|t| backdrop(&self.art, &self.posters, t.kind, t.id));
                let decoded = photo.is_none_or(|p| p.get_render_image(window, cx).is_some());
                if self.hero_overdue || (decoded && self.photo_settled(self.featured_at)) {
                    self.hero_at = Some(self.featured_at);
                }
                let has_featured = !self.featured.is_empty();
                let featured = self.hero_at.and_then(|i| self.featured.get(i)).cloned();
                let first_row = !has_featured && resume_row.is_none();
                let hero = match featured {
                    Some(title) => {
                        let edge = theme::text_edge(window, cx);
                        let (add, dialog) = self.add_to.render(&title, cx, |view| &mut view.add_to);
                        add_dialog = dialog;
                        let big = hero_title_size(&title.name, window, cx);
                        let column = (hero_column(window, cx), window.rem_size());
                        Some(
                            self.hero(&title, (left, edge, column), height, (wide, big), add, cx)
                                .into_any_element(),
                        )
                    }
                    None => has_featured.then(|| {
                        skeleton::zone("hero-loading")
                            .child(hero_blocks(left, height, wide))
                            .into_any_element()
                    }),
                };
                let top = if hero.is_some() { rems(1.25) } else { rems(6.) };
                let feed = self.feed(first_row, &mut wanted, window, cx);
                body = body
                    .children(hero)
                    .child(rows().pt(top).children(resume_row).child(feed));
            }
        }
        self.in_view = wanted.iter().cloned().collect();
        // Primero se mide la conexión y luego se descarga en masa (AD-25). Lo guardado no usa la
        // red y no espera.
        if self.art_ready {
            self.fetch_posters(wanted, cx);
        } else {
            self.load_saved(wanted, cx);
        }
        let page = div().id("home").size_full().overflow_y_scroll();
        div()
            .size_full()
            .child(input::page(page, &self.home_scroll, |page| {
                page.child(body)
            }))
            .children(confirm)
            .children(add_dialog)
            .into_any_element()
    }

    /// Si ya no hay que esperar la foto del destacado `i`: llegó, no tiene o falló.
    fn photo_settled(&self, i: usize) -> bool {
        let Some(title) = self.featured.get(i) else {
            return false;
        };
        let key = (title.kind, title.id);
        self.service.is_none()
            || self.no_photo.contains(&key)
            || backdrop(&self.art, &self.posters, key.0, key.1).is_some()
    }

    /// Empieza el plazo de la foto del destacado elegido; el anterior plazo deja de contar.
    pub(super) fn start_hero_wait(&mut self, cx: &mut Context<Self>) {
        self.hero_overdue = false;
        self.hero_wait += 1;
        let wait = self.hero_wait;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HERO_WAIT).await;
            this.update(cx, |view, cx| {
                if view.hero_wait == wait {
                    view.hero_overdue = true;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Añade filas por género mientras la vista se acerque al final de las que hay.
    fn grow_feed(&mut self, bottom: f32, pitch: f32, cx: &mut Context<Self>) {
        loop {
            let laid = self
                .home_rows
                .iter()
                .filter(|(_, row)| laid_out(row))
                .count();
            if laid as f32 * pitch >= bottom || self.discover.is_err() {
                return;
            }
            self.ask_genres(TitleKind::Movie, cx);
            self.ask_genres(TitleKind::Series, cx);
            // Con las dos respuestas, el orden de las filas ya no cambia.
            if !(self.movies.genres_done && self.series.genres_done) {
                return;
            }
            let ids = |row: &Browse| row.genres.iter().map(|g| g.id).collect::<Vec<_>>();
            let order = alternate(&ids(&self.movies), &ids(&self.series));
            let Some(&(kind, genre)) = order.get(self.home_rows.len() - 2) else {
                return;
            };
            let mut row = Browse::new();
            row.genre = Some(genre);
            self.home_rows.push((kind, row));
        }
    }

    /// Las filas de títulos: las cercanas a la vista se pintan y las demás son huecos iguales.
    fn feed(
        &mut self,
        first: bool,
        wanted: &mut Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let rem = f32::from(window.rem_size());
        let viewport = window.viewport_size();
        let pitch = (ROW + ROW_GAP) * rem;
        let offset = self.home_scroll.offset().y;
        let scrolled = -f32::from(offset);
        // La rueda puede pasarse del final hasta que la página lo recorta al disponer; sin
        // este tope se calcularían solo huecos.
        let max = f32::from(self.home_scroll.max_offset().y);
        let scrolled = if max > 0. {
            scrolled.min(max)
        } else {
            scrolled
        };
        let seen = self.home_scroll.bounds().size.height;
        let seen = f32::from(if seen > px(0.) { seen } else { viewport.height });
        let feed_top = self.feed_top.get();
        let feed_top = if feed_top > 0. {
            feed_top
        } else {
            f32::from(viewport.height) * theme::HERO_HEIGHT
        };
        // La vista, medida desde la primera fila, con una fila de margen por lado.
        let (from, to) = (
            scrolled - feed_top - pitch,
            scrolled - feed_top + seen + pitch,
        );
        self.grow_feed(to, pitch, cx);

        let focused = input::focused(window, cx);
        let (mut children, mut more, mut at) = (Vec::new(), Vec::new(), 0.);
        for ix in 0..self.home_rows.len() {
            let (kind, row) = &self.home_rows[ix];
            if !laid_out(row) {
                continue;
            }
            let near = at < to && at + ROW * rem > from;
            at += pitch;
            let prefix = row_prefix(*kind, row.genre);
            let card = focused
                .as_ref()
                .and_then(|key| key.strip_prefix(&prefix)?.strip_prefix('/'));
            if !near && card.is_none() {
                children.push(div().h(rems(ROW)).flex_none().into_any_element());
                continue;
            }
            let card = card.and_then(|key| key.parse().ok());
            let (element, needs_more) =
                self.title_row(ix, card, first && ix == 0, wanted, window, cx);
            children.push(element);
            if needs_more {
                more.push(ix);
            }
        }
        for ix in more {
            self.fetch_page(Feed::Home(ix), cx);
        }
        // Dónde quedó la primera fila, para saber qué hay a la vista en el siguiente fotograma.
        let (top, page) = (self.feed_top.clone(), self.home_scroll.clone());
        let probe = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let at = bounds.origin.y - page.bounds().origin.y - page.offset().y;
                if (f32::from(at) - top.get()).abs() > 1. {
                    top.set(f32::from(at));
                    window.request_animation_frame();
                }
                // La página recortó el desplazamiento: hay que volver a elegir las filas.
                if page.offset().y != offset {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_0();
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(rems(ROW_GAP))
            .child(probe)
            .children(children)
    }

    /// Una fila y si hay que pedirle la página siguiente. `focused` es su tarjeta con foco, que
    /// se pinta aunque quede fuera de la vista; `first` le da el foco de partida a la primera.
    fn title_row(
        &self,
        ix: usize,
        focused: Option<usize>,
        first: bool,
        wanted: &mut Vec<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, bool) {
        let (kind, row) = &self.home_rows[ix];
        let kind = *kind;
        let (id, plural) = match kind {
            TitleKind::Movie => ("movie", "Películas"),
            TitleKind::Series => ("series", "Series"),
        };
        let genres = match kind {
            TitleKind::Movie => &self.movies.genres,
            TitleKind::Series => &self.series.genres,
        };
        let heading = match row.genre {
            None => format!("{plural} populares"),
            Some(genre) => {
                let name = genres.iter().find(|g| g.id == genre);
                format!("{plural} · {}", name.map_or("", |g| g.name.as_str()))
            }
        };
        let prefix = row_prefix(kind, row.genre);
        let width = window.viewport_size().width;
        let rem = f32::from(window.rem_size());
        let len = row.entries.len();
        let range = cards_in_view(&row.scroll, width, rem, len);
        let mut cards = Vec::with_capacity(len + 1);
        for (i, entry) in row.entries.iter().enumerate() {
            // Un hueco por tarjeta: el hijo número `i` sigue siendo la tarjeta `i`
            // (lo que espera `Spot::in_list`).
            if !range.contains(&i) && focused != Some(i) {
                cards.push(
                    div()
                        .w(rems(poster_card::WIDTH))
                        .h(rems(poster_card::HEIGHT))
                        .flex_none()
                        .into_any_element(),
                );
                continue;
            }
            let title = &entry.title;
            let key = format!("{prefix}/{i}");
            let spot = Spot::new(key.clone()).in_list(&row.scroll, i);
            wanted.extend(title.poster.clone());
            let opened = title.clone();
            cards.push(
                poster_card(
                    (id, i),
                    Card {
                        title,
                        genre: None,
                        image: self.picture_of(title.poster.as_ref()),
                        focused: input::is_focused(&key, window, cx),
                        width: poster_card::WIDTH,
                    },
                    if first && i == 0 {
                        spot.initial()
                    } else {
                        spot
                    },
                    cx,
                    move |this, _: &ClickEvent, window, cx| this.open(opened.clone(), window, cx),
                )
                .into_any_element(),
            );
        }
        // Al final de la fila: los bloques de lo que viene o el fallo con su reintento.
        match &row.status {
            Status::Failed(message) => cards.push(
                div()
                    .w(rems(18.))
                    .h(rems(poster_card::HEIGHT))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_start()
                    .justify_center()
                    .gap_3()
                    .child(div().child(message.clone()))
                    .child(input::clickable(
                        button("row-retry", "Reintentar", theme::surface_2()),
                        Spot::new(format!("{prefix}/retry")).in_list(&row.scroll, len),
                        cx,
                        move |this, _: &ClickEvent, _, cx| {
                            if let Some((_, row)) = this.feed_mut(Feed::Home(ix)) {
                                row.status = Status::Idle;
                                cx.notify();
                            }
                        },
                    ))
                    .into_any_element(),
            ),
            _ if row.next.is_some() && (len == 0 || matches!(row.status, Status::Loading)) => {
                let blocks = if len == 0 {
                    cards_in_view(&row.scroll, width, rem, usize::MAX).len()
                } else {
                    3
                };
                cards.push(
                    skeleton::zone(("row-loading", ix))
                        .flex()
                        .flex_none()
                        .gap_2()
                        .children((0..blocks).map(|_| skeleton::poster()))
                        .into_any_element(),
                );
            }
            _ => {}
        }
        let needs_more = matches!(row.status, Status::Idle)
            && row.next.is_some()
            && self.discover.is_ok()
            && range.end + PREFETCH >= len;
        let scroll = row.scroll.clone();
        // La fila se desplazó al pintar (rueda o foco): otro fotograma con sus tarjetas.
        let watch = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                if cards_in_view(&scroll, width, rem, len) != range {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .size_0();
        let strip = match (row.genre, kind) {
            (None, TitleKind::Movie) => "home-movies",
            (None, TitleKind::Series) => "home-series",
            _ => "home-genre",
        };
        let element = div()
            .id(("home-row", ix))
            .h(rems(ROW))
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .h(rems(HEADING))
                    .flex()
                    .items_center()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .map(|line| {
                        if len == 0 && !matches!(row.status, Status::Failed(_)) {
                            line.child(skeleton::line(12., 1.25))
                        } else {
                            line.child(SharedString::from(heading))
                        }
                    }),
            )
            // El relleno de la tarjeta queda fuera: el póster se alinea con el título.
            .child(
                div()
                    .ml(rems(-0.25))
                    .child(scroll_row(strip, &row.scroll, cards))
                    .child(watch),
            )
            .into_any_element();
        (element, needs_more)
    }

    /// Suelta la foto, su textura y su tono de los títulos que ya no se muestran en Inicio.
    fn drop_art(
        &mut self,
        wanted: &[(TitleKind, u64)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let gone: Vec<_> = (self.art.keys())
            .filter(|key| !wanted.contains(key))
            .copied()
            .collect();
        for key in gone {
            self.no_photo.remove(&key);
            self.saved_art.remove(&key);
            let Some(url) = self.art.remove(&key).flatten().and_then(|d| d.backdrop) else {
                continue;
            };
            self.tints.remove(&url);
            if let Some(image) = self.posters.remove(&url) {
                release(image, window, cx);
            }
        }
    }

    /// Pide una vez la ficha de un título y, con ella, su foto de fondo.
    fn want_art(&mut self, kind: TitleKind, id: u64, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone() else {
            return;
        };
        // Una ficha guardada se sigue viendo mientras llega la nueva.
        if !self.saved_art.remove(&(kind, id)) {
            if self.art.contains_key(&(kind, id)) {
                return;
            }
            self.art.insert((kind, id), None);
        }
        cx.spawn(async move |this, cx| {
            let metadata = service.clone();
            let details = cx
                .background_executor()
                .spawn(async move { metadata.details(kind, id) })
                .await;
            let details = match details {
                Ok(details) => details,
                Err(error) => {
                    tracing::warn!(%error, "no se pudo cargar la ficha de un título de Inicio");
                    this.update(cx, |view, cx| view.give_up_photo((kind, id), cx))
                        .ok();
                    return;
                }
            };
            let url = details.backdrop.clone();
            // Si el título salió de Inicio mientras tanto, nada de lo suyo se guarda.
            let wanted = this.update(cx, |view, cx| {
                let old = view.art.get_mut(&(kind, id))?.replace(details);
                let new = url.as_ref();
                if let Some(old) = (old.and_then(|d| d.backdrop)).filter(|old| Some(old) != new) {
                    view.tints.remove(&old);
                    view.stale.extend(view.posters.remove(&old));
                }
                view.home_unsaved = true;
                view.save_home(cx);
                cx.notify();
                Some(new.is_some_and(|url| view.posters.contains_key(url)))
            });
            // `true`: la foto guardada sigue siendo la suya.
            if !matches!(wanted, Ok(Some(false))) {
                return;
            }
            let Some(url) = url else {
                this.update(cx, |view, cx| view.give_up_photo((kind, id), cx))
                    .ok();
                return;
            };
            let fetched = url.clone();
            let bytes = cx
                .background_executor()
                .spawn(async move {
                    service
                        .poster(&fetched)
                        .map(|bytes| (theme::photo_tint(&bytes), bytes))
                })
                .await;
            match bytes {
                Ok((tint, bytes)) => {
                    this.update(cx, |view, cx| {
                        if !view.art.contains_key(&(kind, id)) {
                            return;
                        }
                        view.tints.insert(url.clone(), tint);
                        let image = crate::widgets::picture(bytes);
                        view.posters.insert(url, Arc::new(image));
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    tracing::warn!(%error, "no se pudo cargar una foto de fondo");
                    this.update(cx, |view, cx| view.give_up_photo((kind, id), cx))
                        .ok();
                }
            }
        })
        .detach();
    }

    /// Ese título no tendrá foto: la portada y su tarjeta no la esperan más.
    fn give_up_photo(&mut self, key: (TitleKind, u64), cx: &mut Context<Self>) {
        if self.art.contains_key(&key) {
            self.no_photo.insert(key);
            self.save_home(cx);
            cx.notify();
        }
    }

    /// Muestra `home`. Si reemplaza a otro, conserva el destacado elegido si sigue en la lista.
    pub(super) fn show_home(&mut self, home: Home, cx: &mut Context<Self>) {
        if matches!(&self.state, State::Ready(shown) if *shown == home.popular) {
            return;
        }
        let kept = (self.featured.get(self.featured_at)).and_then(|old| {
            (home.featured.iter()).position(|t| (t.kind, t.id) == (old.kind, old.id))
        });
        self.hero_at = kept.filter(|_| self.hero_at == Some(self.featured_at));
        self.featured_at = kept.unwrap_or(0);
        self.featured = home.featured;
        if self.hero_at.is_none() {
            self.start_hero_wait(cx);
        }
        // Las filas por género no dependen de estas listas.
        let lists = [&home.popular.movies, &home.popular.series];
        for ((_, row), list) in self.home_rows.iter_mut().zip(lists) {
            *row = popular(list, &row.scroll);
        }
        self.state = State::Ready(home.popular);
        cx.notify();
    }

    /// El último Inicio, con las fotos que haya en el disco; las demás esperan a la red.
    pub(super) fn show_saved(
        &mut self,
        home: Home,
        art: Vec<TitleDetails>,
        cx: &mut Context<Self>,
    ) {
        let mut urls = Vec::new();
        for details in art {
            let key = (details.title.kind, details.title.id);
            urls.extend(details.backdrop.clone().map(|url| (key, url)));
            self.saved_art.insert(key);
            self.art.insert(key, Some(details));
        }
        self.show_home(home, cx);
        let Some(service) = self.service.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            for (key, url) in urls {
                let (service, wanted) = (service.clone(), url.clone());
                let saved = cx
                    .background_executor()
                    .spawn(async move {
                        let bytes = service.saved_poster(&wanted)?;
                        Some((theme::photo_tint(&bytes), bytes))
                    })
                    .await;
                let Some((tint, bytes)) = saved else { continue };
                let shown = this.update(cx, |view, cx| {
                    // Pudo salir de Inicio, o cambiar de foto, mientras se leía.
                    let current = view.art.get(&key).and_then(Option::as_ref);
                    if current.is_some_and(|details| details.backdrop.as_ref() == Some(&url)) {
                        view.tints.insert(url.clone(), tint);
                        let image = Arc::new(crate::widgets::picture(bytes));
                        view.posters.entry(url).or_insert(image);
                        cx.notify();
                    }
                });
                if shown.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Guarda Inicio cuando sus listas y todas sus fichas son de esta sesión: así la fecha del
    /// archivo es la de todo lo que contiene.
    // shortcut: un archivo por proveedor y no por perfil; con varios perfiles, las fotos de
    // «Continuar viendo» del otro perfil se piden otra vez. Separarlo si se nota.
    fn save_home(&mut self, cx: &mut Context<Self>) {
        let pending = |(key, details): (_, &Option<TitleDetails>)| {
            details.is_none() && !self.no_photo.contains(key)
        };
        if !(self.home_fresh && self.home_unsaved && self.art_ready)
            || !self.saved_art.is_empty()
            || self.art.iter().any(pending)
        {
            return;
        }
        let (Some(service), State::Ready(popular)) = (self.service.clone(), &self.state) else {
            return;
        };
        // Primero los destacados: sus fotos son las primeras que se ven al abrir.
        let featured = |key: &(TitleKind, u64)| {
            let at = (self.featured.iter()).position(|t| (t.kind, t.id) == *key);
            at.unwrap_or(usize::MAX)
        };
        let resume = self.resume_keys(RESUME_ART);
        // Sin las que fallaron: su ficha puede ser todavía la guardada. Tampoco las que solo se
        // ven en Biblioteca.
        let mut art: Vec<_> = (self.art.iter())
            .filter(|(key, _)| !self.no_photo.contains(key))
            .filter(|(key, _)| featured(key) != usize::MAX || resume.contains(key))
            .filter_map(|(key, details)| Some((featured(key), details.clone()?)))
            .collect();
        art.sort_by_key(|(at, _)| *at);
        let home = SavedHome {
            popular: popular.clone(),
            art: art.into_iter().map(|(_, details)| details).collect(),
        };
        self.home_unsaved = false;
        cx.background_executor()
            .spawn(async move { service.save_home(&home) })
            .detach();
    }

    /// Sin conexión: el mensaje y Reintentar; el resto de la aplicación sigue funcionando.
    fn offline(&self, message: String, cx: &mut Context<Self>) -> Div {
        let retry = self.service.is_some().then(|| {
            input::clickable(
                button("home-retry", "Reintentar", theme::surface_2()),
                Spot::new("home/retry").initial(),
                cx,
                |this, _, _, cx| this.start_load(cx),
            )
        });
        div()
            .p_4()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .rounded_md()
            .bg(theme::surface_2())
            .border_1()
            .border_color(theme::error())
            .child(message)
            .children(retry)
    }

    /// La portada: la foto a todo el ancho bajo el oscurecido y, encima, título, datos,
    /// resumen, acciones e indicadores.
    fn hero(
        &self,
        title: &Title,
        (left, edge, (column, rem)): (gpui::Rems, f32, (Pixels, Pixels)),
        height: gpui::Pixels,
        (wide, big): (bool, f32),
        add: gpui::Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (play, info) = (title.clone(), title.clone());
        let play = input::clickable(
            primary_button("home-play", "Reproducir"),
            Spot::new("home/play").initial(),
            cx,
            move |this, _, window, cx| this.play(play.clone(), window, cx),
        );
        let info = input::clickable(
            glass_button("home-info", "Más información"),
            Spot::new("home/info"),
            cx,
            move |this, _, window, cx| this.open(info.clone(), window, cx),
        );
        let dots = (self.featured.len() > 1).then(|| {
            div()
                .absolute()
                .right(rems(theme::right(cx)))
                .bottom_4()
                .flex()
                .items_center()
                .children((0..self.featured.len()).map(|i| self.dot(i, cx)))
        });
        let details = self
            .art
            .get(&(title.kind, title.id))
            .and_then(Option::as_ref);
        let facts = facts(title.year, details);
        let photo = backdrop(&self.art, &self.posters, title.kind, title.id).map(|image| {
            let tint = details
                .and_then(|details| details.backdrop.as_ref())
                .and_then(|url| self.tints.get(url).copied())
                .unwrap_or_else(theme::bg);
            theme::photo(image, tint, edge)
        });
        let text = if wide { rems(1.25) } else { rems(1.) };
        // `line_clamp` recorta a la caja, más baja que las letras: el relleno deja ver los
        // descendentes y el margen negativo lo descuenta de la disposición.
        let descent = rems(big * 0.2);
        div()
            .debug_selector(|| "home-hero".into())
            .relative()
            .flex_shrink_0()
            .w_full()
            .min_h(height)
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_end()
            .bg(theme::bg())
            .children(photo)
            .child(
                div()
                    .relative()
                    .w(gpui::relative(edge))
                    .pl(left)
                    .pt(rems(6.))
                    .pb(rems(2.75))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_3()
                    .text_size(text)
                    .child(
                        div()
                            .debug_selector(|| "home-title".into())
                            // Con ancho propio: con solo un máximo el texto se mide más ancho que
                            // la columna y se corta (CA-57.2).
                            .w(column.min(rems(TITLE_WIDTH).to_pixels(rem)))
                            .line_clamp(2)
                            .text_size(rems(big))
                            .line_height(gpui::relative(1.1))
                            .pb(descent)
                            .mb(-descent)
                            .font_weight(FontWeight::BOLD)
                            .child(SharedString::from(title.name.clone())),
                    )
                    .children((!facts.is_empty()).then(|| div().w(column).child(facts)))
                    .child(
                        div()
                            .debug_selector(|| "home-synopsis".into())
                            .w(column.min(rems(if wide { 40. } else { 34. }).to_pixels(rem)))
                            .line_clamp(3)
                            .text_ellipsis()
                            .child(summary(&title.synopsis)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .pt_2()
                            .ml(px(-RING_ROOM))
                            .child(play)
                            .child(info)
                            .child(add),
                    ),
            )
            .children(dots)
    }

    /// Indicador de un destacado: un punto, alargado si es el que se muestra.
    fn dot(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let on = i == self.featured_at;
        let face = div().h(px(8.)).rounded_full();
        let face = if on {
            face.w(px(28.)).bg(theme::ivory())
        } else {
            face.w(px(8.)).bg(theme::dot_idle())
        };
        let name = &self.featured[i].name;
        input::clickable(
            div()
                .id(("home-dot", i))
                .h(px(24.))
                .px(px(6.))
                .flex()
                .items_center()
                .rounded_full()
                .cursor_pointer()
                .child(face)
                .map(|dot| {
                    let spot = format!("home/dot/{i}");
                    named(dot, format!("Destacado {}: {name}", i + 1), Some(&spot))
                }),
            Spot::new(format!("home/dot/{i}")),
            cx,
            move |this, _: &ClickEvent, _, cx| {
                if this.featured_at != i {
                    this.featured_at = i;
                    this.start_hero_wait(cx);
                }
                cx.notify();
            },
        )
    }

    /// Reproducir: abre la ficha con el diálogo de fuentes a la vista (HU-17). Al cerrarlo
    /// vuelve a Inicio, como al reanudar desde la biblioteca.
    fn play(&mut self, title: Title, window: &mut Window, cx: &mut Context<Self>) {
        self.open(title, window, cx);
        if let Some(movie) = self.opened_movie() {
            movie.update(cx, MovieView::open_from_library);
        }
    }
}

/// Raíz de las claves de foco de una fila: las de populares son las del catálogo.
fn row_prefix(kind: TitleKind, genre: Option<u32>) -> String {
    let id = match kind {
        TitleKind::Movie => "movie",
        TitleKind::Series => "series",
    };
    match genre {
        None => format!("catalog/{id}"),
        Some(genre) => format!("home/{id}/{genre}"),
    }
}

/// «año · duración · género», solo con los datos que haya.
fn facts(year: Option<u16>, details: Option<&TitleDetails>) -> String {
    let runtime = details
        .and_then(|details| details.runtime_minutes)
        .map(|minutes| match (minutes / 60, minutes % 60) {
            (0, minutes) => format!("{minutes} min"),
            (hours, minutes) => format!("{hours} h {minutes} min"),
        });
    let genre = details.and_then(|details| details.genres.first().cloned());
    [year.map(|year| year.to_string()), runtime, genre]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  ·  ")
}

/// Las primeras frases de la sinopsis que caben en unas tres líneas, sin cortar una palabra.
fn summary(synopsis: &str) -> String {
    const MAX: usize = 180;
    let Some((cut, _)) = synopsis.char_indices().nth(MAX) else {
        return synopsis.to_owned();
    };
    let head = &synopsis[..cut];
    match head.rfind(['.', '!', '?']) {
        Some(end) if end > MAX / 3 => head[..=end].to_owned(),
        _ => {
            let words = &head[..head.rfind(' ').unwrap_or(head.len())];
            format!("{}…", words.trim_end_matches([',', ';', ':', ' ']))
        }
    }
}

#[cfg(test)]
#[path = "home_tests.rs"]
mod feed_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_keeps_whole_sentences_or_whole_words() {
        assert_eq!(summary("Corta."), "Corta.");
        let first = format!("{}.", "palabra ".repeat(12).trim_end());
        let long = format!("{first} {}", "otra ".repeat(40));
        assert_eq!(summary(&long), first);
        let endless = "niño, ".repeat(60);
        let cut = summary(&endless);
        assert!(
            cut.ends_with("niño…") && cut.chars().count() <= 181,
            "{cut}"
        );
    }

    #[test]
    fn the_facts_show_only_what_is_known() {
        let mut details = TitleDetails {
            title: Title {
                original_language: None,
                id: 1,
                kind: TitleKind::Movie,
                name: "A".into(),
                year: Some(2026),
                synopsis: String::new(),
                poster: None,
            },
            backdrop: None,
            genres: vec!["Aventura".into(), "Drama".into()],
            runtime_minutes: Some(108),
            directors: Vec::new(),
            cast: Vec::new(),
            recommendations: Vec::new(),
            season_count: None,
            seasons: Vec::new(),
        };
        assert_eq!(
            facts(Some(2026), Some(&details)),
            "2026  ·  1 h 48 min  ·  Aventura"
        );
        details.runtime_minutes = Some(48);
        details.genres.clear();
        assert_eq!(facts(None, Some(&details)), "48 min");
        assert_eq!(facts(None, None), "");
    }
}
