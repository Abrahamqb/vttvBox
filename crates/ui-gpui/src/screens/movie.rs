//! Ficha de película (HU-16, AD-57): foto de fondo, datos del título, reparto y «Más como esta».
//! Solo se pintan las secciones que TMDB entregó. La foto es la banda superior de la página, con
//! el texto encima bajo el oscurecido (`theme::photo_shade`); las filas van sobre el fondo.

use crate::input::{self, Spot};
use crate::screens::profiles::initial;
use crate::theme;
use crate::widgets::button::RING_ROOM;
use crate::widgets::button::button;
use crate::widgets::continue_row::{Resume, left_text, with_bar};
use crate::widgets::icon::{self, glyph};
use crate::widgets::poster_card::{Card, Picture, poster_card};
use crate::widgets::row::scroll_row;
use crate::widgets::side_panel::{SidePanel, fading_list};
use crate::widgets::skeleton;
use application::{BrowseCatalog, CastPhotos, MetadataError, PhotoCredit};
use domain::{Title, TitleDetails, TitleKind};
use gpui::accesskit::Role;
use gpui::{
    AnyElement, App, AsyncApp, ClickEvent, Context, Div, FontWeight, Image, IndentAdjustment,
    LineFragment, ObjectFit, Pixels, Rgba, ScrollHandle, SharedString, Stateful, WeakEntity,
    Window, div, img, prelude::*, px, relative, rems,
};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Lo que la cabecera espera a la ficha y a su foto antes de salir sin ellas, como en Inicio.
const SHEET_WAIT: Duration = Duration::from_secs(4);
/// Diálogo de autor y licencia de las fotos del reparto.
const CREDITS: &str = "photo-credits";

/// Tarjetas de «Más como esta» y personas del reparto que se muestran.
const MAX_MORE: usize = 12;
const MAX_CAST: usize = 6;
/// Líneas de sinopsis antes de «Leer más», y su ancho máximo en rem.
const SYNOPSIS_LINES: usize = 4;
/// Tamaño del nombre en la ficha y ancho mínimo de una columna del reparto (rem).
const SHEET_TITLE: f32 = 4.;
const CAST_WIDTH: f32 = 16.;
const SYNOPSIS_WIDTH: f32 = 40.;

/// Acción de abrir otro título de «Más como esta».
pub(crate) type OpenTitle<V> = fn(&mut V, Title, &mut Window, &mut Context<V>);

/// Controles que pone la vista dueña: Volver, Reproducir y «+» (que ella conoce).
pub(crate) struct Controls {
    /// Botón Volver.
    pub back: AnyElement,
    /// Botón Reproducir.
    pub play: AnyElement,
    /// Botón de favoritos, pendientes y colecciones.
    pub add: Option<AnyElement>,
    /// Avance de lo que se dejó a medias: la barra bajo el botón y lo que queda en los datos.
    pub resume: Option<Resume>,
    /// Contenido propio de la vista (en una serie, temporadas y episodios), tras la cabecera.
    pub body: Option<AnyElement>,
    /// Qué secciones se muestran.
    pub show: Show,
}

/// Secciones de TMDB que se pintan bajo la cabecera.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Show {
    /// Reparto y recomendados.
    All,
    /// Solo el reparto.
    Cast,
    /// Solo los recomendados.
    More,
    /// Ninguna.
    Nothing,
}

/// Aviso a la vista dueña al terminar la carga de la ficha: `Err` con el motivo si falló.
pub(crate) type Loaded<V> = fn(&mut V, Result<(), String>, &mut Context<V>);

/// Ficha de un título: metadatos, fondo, reparto y recomendados. La usan las películas y las
/// series.
pub(crate) struct Detail {
    details: Option<TitleDetails>,
    backdrop: Option<Arc<Image>>,
    /// Tono de la foto, para su oscurecido lateral.
    tint: Rgba,
    /// La ficha está pedida y aún no ha respondido.
    loading: bool,
    /// La foto falló, o venció la espera: la cabecera se pinta sin ella.
    photo_failed: bool,
    overdue: bool,
    /// GPUI ya decodificó la foto: con solo los bytes aún no se ve.
    decoded: Cell<bool>,
    /// Imágenes pequeñas que no llegaron: muestran su sustituto y no un bloque.
    failed: HashSet<String>,
    /// Pósters de las recomendaciones y retratos del reparto, por su dirección.
    images: HashMap<String, Arc<Image>>,
    more: ScrollHandle,
    page: ScrollHandle,
    /// La sinopsis larga se está mostrando entera.
    expanded: Rc<Cell<bool>>,
    /// Cargas pedidas: lo que llegue de una anterior se descarta.
    pub(crate) generation: u64,
    /// Los relacionados los calcula la aplicación, no los da el proveedor (AD-82).
    pub(crate) suggested: bool,
    /// Autor y licencia de cada foto del reparto que se muestra (AD-83).
    photo_credits: Vec<(String, PhotoCredit)>,
    credits_open: bool,
    credits_scroll: ScrollHandle,
}

impl Detail {
    /// Ficha vacía, sin cargar.
    pub fn new() -> Self {
        Self {
            details: None,
            backdrop: None,
            tint: theme::bg(),
            loading: false,
            photo_failed: false,
            overdue: false,
            decoded: Cell::new(false),
            failed: HashSet::new(),
            images: HashMap::new(),
            more: ScrollHandle::new(),
            page: ScrollHandle::new(),
            expanded: Rc::default(),
            generation: 0,
            suggested: false,
            photo_credits: Vec::new(),
            credits_open: false,
            credits_scroll: ScrollHandle::new(),
        }
    }

    /// Si los recomendados los buscó la aplicación y no el proveedor.
    pub(crate) fn suggested(&self) -> bool {
        self.suggested
    }

    /// Título de la sección de recomendados.
    pub(crate) fn more_heading(&self) -> &'static str {
        if self.suggested {
            "También te puede gustar"
        } else {
            "Más como esta"
        }
    }

    /// Pone los relacionados que llegaron después, si aún son de la carga a la vista.
    pub(crate) fn suggest(&mut self, generation: u64, titles: Vec<Title>) -> bool {
        let current = self.generation == generation;
        if let Some(details) = self.details.as_mut().filter(|_| current) {
            details.recommendations = titles;
        }
        current
    }

    /// Pone el reparto con fotos que llegó después, si aún es de la carga a la vista.
    pub(crate) fn portray(&mut self, generation: u64, found: CastPhotos) -> bool {
        let current = self.generation == generation;
        if let Some(details) = self.details.as_mut().filter(|_| current) {
            details.cast = found.cast;
            self.photo_credits.clear();
            for photo in found.photos {
                let image = Arc::new(crate::widgets::picture(photo.bytes));
                self.images.insert(photo.url, image);
                self.photo_credits.push((photo.name, photo.credit));
            }
        }
        current
    }

    /// Lo que el proveedor no trae y se busca tras pintar la ficha (AD-82, AD-83). El reparto
    /// se aplica antes que los relacionados, que van debajo: así no desplaza nada ya pintado.
    /// Un fallo no se avisa.
    fn load_extras<V: 'static>(
        catalog: BrowseCatalog,
        details: TitleDetails,
        generation: u64,
        cx: &mut Context<V>,
        me: fn(&mut V) -> &mut Detail,
    ) {
        cx.spawn(async move |this, cx| {
            let (source, sheet) = (catalog.clone(), details.clone());
            let cast = cx
                .background_executor()
                .spawn(async move { source.cast_photos(&sheet, MAX_CAST) });
            let source = catalog.clone();
            let related = cx
                .background_executor()
                .spawn(async move { source.related(&details) });
            match cast.await {
                Ok(Some(found)) => {
                    let shown = this.update(cx, |view, cx| {
                        cx.notify();
                        me(view).portray(generation, found)
                    });
                    if !shown.unwrap_or(false) {
                        return;
                    }
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "no se pudieron cargar las fotos del reparto"),
            }
            let titles = match related.await {
                Ok(titles) => titles,
                Err(error) => {
                    tracing::warn!(%error, "no se pudieron calcular los relacionados");
                    return;
                }
            };
            let urls: Vec<String> = titles
                .iter()
                .take(MAX_MORE)
                .filter_map(|title| title.poster.clone())
                .collect();
            let shown = this.update(cx, |view, cx| {
                cx.notify();
                me(view).suggest(generation, titles)
            });
            if shown.unwrap_or(false) {
                load_images(&this, cx, catalog, urls, me).await;
            }
        })
        .detach();
    }
    /// Metadatos, cuando ya se cargaron.
    pub(crate) fn details(&self) -> Option<&TitleDetails> {
        self.details.as_ref()
    }

    /// Si hay reparto que mostrar.
    pub(crate) fn has_cast(&self) -> bool {
        self.details.as_ref().is_some_and(|d| !d.cast.is_empty())
    }

    /// Si hay recomendados que mostrar.
    pub(crate) fn has_more(&self) -> bool {
        self.details
            .as_ref()
            .is_some_and(|d| !d.recommendations.is_empty())
    }

    /// Cuánto ha subido la página; la cabecera, que pinta la ventana, sube con ella.
    pub(crate) fn scroll_y(&self) -> Pixels {
        self.page.offset().y
    }

    /// Todavía no hay con qué pintar la cabecera completa (CA-54.4).
    pub(crate) fn waiting(&self) -> bool {
        let photo_due = self.details.as_ref().is_some_and(|d| d.backdrop.is_some())
            && !self.decoded.get()
            && !self.photo_failed;
        !self.overdue && (self.loading || photo_due)
    }

    /// Una portada que no existe saca su título de los recomendados (CA-47.2); con un fallo de
    /// red pasajero se queda, con su nombre.
    pub(crate) fn picture_failed(&mut self, url: String, error: &MetadataError) {
        if *error == MetadataError::NotFound
            && let Some(details) = &mut self.details
        {
            // Cortados antes: no debe asomar uno cuya portada no se pidió.
            details.recommendations.truncate(MAX_MORE);
            (details.recommendations).retain(|title| title.poster.as_ref() != Some(&url));
        }
        self.failed.insert(url);
    }

    fn picture_of(&self, url: Option<&String>) -> Picture {
        let Some(url) = url else {
            return Picture::Missing;
        };
        match self.images.get(url) {
            Some(image) => Picture::Ready(image.clone()),
            None if self.failed.contains(url) => Picture::Missing,
            None => Picture::Pending,
        }
    }

    /// La foto de fondo, si ya llegó.
    pub(crate) fn backdrop(&self) -> Option<Arc<Image>> {
        self.backdrop.clone()
    }

    /// La foto de la serie, para la vista de uno de sus episodios, que no tiene ficha propia.
    pub(crate) fn borrow_backdrop(&mut self, series: &Detail) {
        self.backdrop = series.backdrop.clone();
        self.tint = series.tint;
    }

    #[cfg(test)]
    pub(crate) fn set_for_test(&mut self, details: TitleDetails) {
        self.details = Some(details);
    }

    /// Pide la ficha a TMDB y, después, la foto de fondo, los retratos y los pósters de las
    /// recomendaciones, una a una: la ficha se pinta con lo que va llegando. Un fallo deja la ficha básica.
    pub fn load<V: 'static>(
        &mut self,
        catalog: BrowseCatalog,
        (kind, id): (TitleKind, u64),
        cx: &mut Context<V>,
        me: fn(&mut V) -> &mut Detail,
        done: Loaded<V>,
    ) {
        self.generation += 1;
        self.photo_credits.clear();
        self.failed.clear();
        self.decoded.set(false);
        (self.loading, self.photo_failed, self.overdue) = (true, false, false);
        let generation = self.generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHEET_WAIT).await;
            this.update(cx, |view, cx| {
                let detail = me(view);
                if detail.generation == generation && detail.waiting() {
                    detail.overdue = true;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        self.suggested = catalog.suggests_related();
        cx.spawn(async move |this, cx| {
            let service = catalog.clone();
            let result = cx
                .background_executor()
                .spawn(async move { service.details(kind, id) })
                .await;
            let details = match result {
                Ok(details) => details,
                Err(error) => {
                    tracing::warn!(%error, "no se pudo cargar la ficha del título");
                    this.update(cx, |view, cx| {
                        me(view).loading = false;
                        cx.notify();
                        done(view, Err(crate::messages::metadata(&error, match kind {
                            TitleKind::Series => "No se pudieron cargar las temporadas. Inténtalo de nuevo en unos minutos.",
                            TitleKind::Movie => "No se pudo cargar este título. Inténtalo de nuevo en unos minutos.",
                        }).into()), cx)
                    })
                    .ok();
                    return;
                }
            };
            let urls: Vec<String> = details
                .backdrop
                .iter()
                .cloned()
                .chain(
                    details
                        .cast
                        .iter()
                        .take(MAX_CAST)
                        .filter_map(|member| member.portrait.clone()),
                )
                .chain(
                    details
                        .recommendations
                        .iter()
                        .take(MAX_MORE)
                        .filter_map(|title| title.poster.clone()),
                )
                .collect();
            let backdrop = details.backdrop.clone();
            this.update(cx, |view, cx| {
                if me(view).generation != generation {
                    return;
                }
                me(view).loading = false;
                if catalog.suggests_related() || catalog.shows_portraits() {
                    Self::load_extras(catalog.clone(), details.clone(), generation, cx, me);
                }
                me(view).details = Some(details);
                done(view, Ok(()), cx);
                cx.notify();
            })
            .ok();
            let service = catalog.clone();
            let urls = cx
                .background_executor()
                .spawn(async move { service.saved_first(urls) })
                .await;
            for url in urls {
                let (service, fetch) = (catalog.clone(), url.clone());
                let is_backdrop = backdrop.as_ref() == Some(&url);
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        service
                            .poster(&fetch)
                            .map(|bytes| (is_backdrop.then(|| theme::photo_tint(&bytes)), bytes))
                    })
                    .await;
                let (tint, bytes) = match result {
                    Ok(found) => found,
                    Err(error) => {
                        tracing::warn!("no se pudo cargar una imagen de la ficha");
                        this.update(cx, |view, cx| {
                            let detail = me(view);
                            if is_backdrop {
                                detail.photo_failed = true;
                            } else {
                                detail.picture_failed(url, &error);
                            }
                            cx.notify();
                        })
                        .ok();
                        continue;
                    }
                };
                let image = Arc::new(crate::widgets::picture(bytes));
                this.update(cx, |view, cx| {
                    let detail = me(view);
                    match tint {
                        Some(tint) => (detail.backdrop, detail.tint) = (Some(image), tint),
                        None => {
                            detail.images.insert(url, image);
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Dibuja la ficha de `title`. `me` da esta ficha dentro de la vista que la contiene y `open`
    /// abre un recomendado.
    pub fn render<V: 'static>(
        &self,
        title: &Title,
        mut controls: Controls,
        window: &mut Window,
        cx: &mut Context<V>,
        open: OpenTitle<V>,
        me: fn(&mut V) -> &mut Detail,
    ) -> Stateful<Div> {
        let details = self.details.as_ref();
        let (body, show) = (controls.body.take(), controls.show);
        let title = details.map_or(title, |details| &details.title);
        // En una pestaña el título ya lo pone ella.
        let headed = show == Show::All;
        let page = div()
            .id("movie-page")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col();
        if let Some(photo) = self.backdrop.clone() {
            self.decoded
                .set(photo.get_render_image(window, cx).is_some());
        }
        let waiting = self.waiting();
        let header = if waiting {
            header_blocks(controls.back)
        } else {
            let synopsis = self.synopsis(&title.synopsis, window, cx);
            let column = window.viewport_size().width * theme::text_edge(window, cx)
                - rems(theme::left(cx)).to_pixels(window.rem_size());
            let size = theme::title_size(&title.name, SHEET_TITLE, column, window, cx);
            header((title, size), details, synopsis, controls)
        };
        let hero = self.hero(header, window, waiting, cx);
        let rows = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap_6()
            .items_start()
            .pl(rems(theme::left(cx)))
            .pr(rems(theme::right(cx)))
            .pt_4()
            .pb_6();
        let cast = details
            .filter(|_| matches!(show, Show::All | Show::Cast))
            .and_then(|details| self.cast(details, headed, window, cx, me));
        let more = details
            .filter(|_| !waiting && matches!(show, Show::All | Show::More))
            .and_then(|details| self.more(details, headed, window, cx, open));
        let page = input::page(page, &self.page, |page| {
            let rows = if waiting {
                rows.child(row_blocks())
            } else {
                rows.children(body).children(cast).children(more)
            };
            page.child(hero).child(rows)
        });
        div()
            .id("sheet")
            .size_full()
            .relative()
            .child(page)
            .children(self.credits_dialog(title.name.clone(), cx, me))
    }

    /// La banda con la foto, bajo el oscurecido, y la cabecera del título encima.
    fn hero(&self, header: Div, window: &Window, waiting: bool, cx: &App) -> Div {
        let edge = theme::text_edge(window, cx);
        let photo = (self.backdrop.clone().filter(|_| !waiting))
            .map(|image| theme::photo(image, self.tint, edge));
        div()
            .debug_selector(|| "sheet-hero".into())
            .relative()
            .flex_shrink_0()
            .w_full()
            .min_h(window.viewport_size().height * theme::HERO_HEIGHT)
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_end()
            .children(photo)
            .child(
                header
                    .relative()
                    .w(relative(edge))
                    .pl(rems(theme::left(cx)))
                    // Deja libre la cabecera de la ventana, que flota encima.
                    .pt(rems(5.5))
                    .pb_4(),
            )
    }

    /// La sinopsis en cuatro líneas como mucho; si no cabe, con «Leer más» para verla entera.
    fn synopsis<V: 'static>(
        &self,
        text: &str,
        window: &Window,
        cx: &mut Context<V>,
    ) -> Option<Div> {
        if text.is_empty() {
            return None;
        }
        let rem = window.rem_size();
        let column = window.viewport_size().width * theme::text_edge(window, cx)
            - rems(theme::left(cx)).to_pixels(rem);
        let width = column.min(rems(SYNOPSIS_WIDTH).to_pixels(rem));
        let cut = cut_at(
            text,
            cx.text_system()
                .line_wrapper(window.text_style().font(), rem)
                .wrap_line(
                    &[LineFragment::text(text)],
                    width,
                    IndentAdjustment::NoIndent,
                )
                .nth(SYNOPSIS_LINES - 1)
                .map(|boundary| boundary.ix),
        );
        let long = cut.is_some();
        let expanded = self.expanded.get();
        let shown = cut.filter(|_| !expanded).unwrap_or_else(|| text.to_owned());
        let more = long.then(|| {
            let flag = self.expanded.clone();
            input::clickable(
                theme::pointer(div().id("synopsis-more"))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(if expanded { "Leer menos" } else { "Leer más" })
                    .px_2()
                    .py_1()
                    .ml(rems(-0.5))
                    .rounded_md()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(if expanded { "Leer menos" } else { "Leer más" }),
                Spot::new("sheet/synopsis-more"),
                cx,
                move |_, _, _, cx| {
                    flag.set(!flag.get());
                    cx.notify();
                },
            )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(
                    div()
                        .debug_selector(|| "sheet-synopsis".into())
                        .w(width)
                        .when(!expanded, |text| text.line_clamp(SYNOPSIS_LINES))
                        .child(SharedString::from(shown)),
                )
                .children(more),
        )
    }

    fn cast<V: 'static>(
        &self,
        details: &TitleDetails,
        headed: bool,
        window: &Window,
        cx: &mut Context<V>,
        me: fn(&mut V) -> &mut Detail,
    ) -> Option<Div> {
        if details.cast.is_empty() {
            return None;
        }
        let people = details.cast.iter().take(MAX_CAST).map(|member| {
            let portrait = member.portrait.as_ref().and_then(|p| self.images.get(p));
            let pending = matches!(self.picture_of(member.portrait.as_ref()), Picture::Pending);
            let circle = div()
                .size(rems(5.5))
                .flex_none()
                .rounded_full()
                .when(!pending, |circle| circle.bg(theme::surface_2()))
                .flex()
                .items_center()
                .justify_center()
                .map(|circle| match portrait {
                    None if pending => circle.child(skeleton::pill().size_full()),
                    Some(image) => circle.child(
                        img(image.clone())
                            .size_full()
                            .rounded_full()
                            .object_fit(ObjectFit::Cover),
                    ),
                    None => circle
                        .text_2xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(initial(&member.name))),
                });
            let character = member.character.clone().filter(|c| !c.is_empty());
            div()
                .debug_selector(|| "cast-member".into())
                .min_w_0()
                .flex()
                .items_center()
                .gap_3()
                .child(circle)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .line_clamp(2)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(SharedString::from(member.name.clone())),
                        )
                        .children(
                            character.map(|c| div().line_clamp(2).child(SharedString::from(c))),
                        ),
                )
        });
        let credits = (!self.photo_credits.is_empty()).then(|| {
            input::clickable(
                theme::pointer(div().id("photo-credits"))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label("Créditos de las fotos")
                    .px_2()
                    .py_1()
                    .ml(rems(-0.5))
                    .rounded_md()
                    .text_sm()
                    .child("Créditos de las fotos"),
                Spot::new("sheet/photo-credits"),
                cx,
                move |view, _, _, cx| {
                    input::open_dialog(CREDITS, cx);
                    me(view).credits_open = true;
                    cx.notify();
                },
            )
        });
        // Las columnas se reparten todo el ancho de la fila (CA-57.5).
        let width = f32::from(window.viewport_size().width) / f32::from(window.rem_size())
            - theme::left(cx)
            - theme::right(cx);
        let (columns, _) = theme::columns(width, CAST_WIDTH, 1.);
        Some(
            section("movie-cast", headed.then_some("Reparto"))
                .items_start()
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(columns as u16)
                        .gap_4()
                        .children(people),
                )
                .children(credits),
        )
    }

    fn close_credits(&mut self, cx: &mut App) {
        input::close_dialog(CREDITS, cx);
        self.credits_open = false;
    }

    /// Autor y licencia de cada foto, con los enlaces que abre el navegador.
    fn credits_dialog<V: 'static>(
        &self,
        subject: String,
        cx: &mut Context<V>,
        me: fn(&mut V) -> &mut Detail,
    ) -> Option<AnyElement> {
        if !self.credits_open {
            return None;
        }
        let link =
            |key: String, label: &'static str, url: &str, row: usize, cx: &mut Context<V>| {
                let url = url.to_owned();
                let spot = Spot::new(key.clone())
                    .in_dialog(CREDITS)
                    .in_list(&self.credits_scroll, row);
                let spot = if key == "credits/license/0" {
                    spot.initial()
                } else {
                    spot
                };
                input::clickable(
                    button(SharedString::from(key), label, theme::surface_2()),
                    spot,
                    cx,
                    move |_, _, _, cx| cx.open_url(&url),
                )
            };
        let rows: Vec<_> = self
            .photo_credits
            .iter()
            .enumerate()
            .map(|(i, (name, credit))| {
                let license = link(
                    format!("credits/license/{i}"),
                    "Ver licencia",
                    &credit.license_url,
                    i,
                    cx,
                );
                let source = link(
                    format!("credits/source/{i}"),
                    "Ver original",
                    &credit.source_url,
                    i,
                    cx,
                );
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(name.clone())),
                    )
                    .child(div().text_sm().child(SharedString::from(format!(
                        "Foto: {}  ·  {}",
                        credit.author, credit.license
                    ))))
                    .child(div().flex().gap_2().child(license).child(source))
            })
            .collect();
        let list = div()
            .id("credits")
            .debug_selector(|| "credits-list".into())
            .track_scroll(&self.credits_scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .children(rows);
        let note = div()
            .flex_shrink_0()
            .text_sm()
            .child("Fotos de Wikimedia Commons, recortadas en círculo.");
        Some(
            SidePanel {
                dialog: CREDITS,
                subject,
                title: "Créditos de las fotos",
                close_key: "credits/close",
                note: None,
            }
            .render(
                vec![
                    note.into_any_element(),
                    fading_list(&self.credits_scroll, list, cx).into_any_element(),
                ],
                move |view, cx| {
                    me(view).close_credits(cx);
                    cx.notify();
                },
                cx,
            ),
        )
    }

    fn more<V: 'static>(
        &self,
        details: &TitleDetails,
        headed: bool,
        window: &Window,
        cx: &mut Context<V>,
        open: OpenTitle<V>,
    ) -> Option<Div> {
        if details.recommendations.is_empty() {
            return None;
        }
        let cards = details
            .recommendations
            .iter()
            .take(MAX_MORE)
            .enumerate()
            .map(|(i, title)| {
                // Por título y no por posición: si se va uno, el foco sigue en el suyo.
                let key = format!("movie/more/{}", title.id);
                let chosen = title.clone();
                poster_card(
                    ("more", title.id),
                    Card {
                        title,
                        genre: None,
                        image: self.picture_of(title.poster.as_ref()),
                        focused: input::is_focused(&key, window, cx),
                        width: crate::widgets::poster_card::WIDTH,
                    },
                    Spot::new(key).in_list(&self.more, i),
                    cx,
                    move |view, _: &ClickEvent, window, cx| open(view, chosen.clone(), window, cx),
                )
                .into_any_element()
            });
        Some(
            section("movie-more", headed.then_some(self.more_heading())).child(
                // El relleno de la tarjeta queda fuera: el póster se alinea con el título.
                div()
                    .ml(rems(-0.25))
                    .child(scroll_row("movie-more-row", &self.more, cards)),
            ),
        )
    }
}

/// Descarga una a una las imágenes pequeñas de la ficha; la que falle se queda sin pintar.
async fn load_images<V: 'static>(
    this: &WeakEntity<V>,
    cx: &mut AsyncApp,
    catalog: BrowseCatalog,
    urls: Vec<String>,
    me: fn(&mut V) -> &mut Detail,
) {
    for url in urls {
        let (service, wanted) = (catalog.clone(), url.clone());
        let fetched = cx
            .background_executor()
            .spawn(async move { service.poster(&wanted) })
            .await;
        let bytes = match fetched {
            Ok(bytes) => bytes,
            Err(error) => {
                tracing::warn!("no se pudo cargar una imagen de la ficha");
                let marked = this.update(cx, |view, cx| {
                    me(view).picture_failed(url, &error);
                    cx.notify();
                });
                if marked.is_err() {
                    return;
                }
                continue;
            }
        };
        let image = Arc::new(crate::widgets::picture(bytes));
        let shown = this.update(cx, |view, cx| {
            me(view).images.insert(url, image);
            cx.notify();
        });
        if shown.is_err() {
            return;
        }
    }
}

/// La cabecera por venir, con la forma de la real; «Volver» ya funciona.
fn header_blocks(back: AnyElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .items_start()
        .child(back)
        .child(
            skeleton::zone("sheet-loading")
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(skeleton::line(20., 4.4))
                .child(skeleton::line(14., 1.5))
                .child(skeleton::line(32., 1.))
                .child(skeleton::line(30., 1.))
                .child(skeleton::line(24., 1.))
                .child(skeleton::pill().mt_2().w(rems(9.)).h(rems(2.75))),
        )
}

/// La primera fila bajo la cabecera, mientras no se sabe cuál será.
fn row_blocks() -> impl IntoElement {
    skeleton::zone("sheet-rows-loading")
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .overflow_hidden()
        .child(skeleton::line(8., 1.75))
        .child(
            div()
                .flex()
                .gap_2()
                .children((0..8).map(|_| skeleton::poster())),
        )
}

/// «Volver» discreto, sin caja, con su flecha.
pub(crate) fn back_link() -> Stateful<Div> {
    theme::pointer(div().id("back"))
        .role(Role::Button)
        .aria_label("Volver")
        // El dibujo empieza en el borde de la columna, con el título (CA-57.8).
        .ml(rems(-0.5))
        .px_2()
        .py_1()
        .rounded_md()
        .flex()
        .items_center()
        .gap_2()
        .child(glyph(icon::ARROW_LEFT, theme::text()))
        .child("Volver")
}

/// El principio de `text` hasta donde empieza la línea que ya no cabe (`end`), sin la última
/// palabra para dejar sitio a los puntos suspensivos. `None` si cabe entero.
fn cut_at(text: &str, end: Option<usize>) -> Option<String> {
    let head = text.get(..end?)?.trim_end();
    let words = head
        .rfind(char::is_whitespace)
        .map_or(head, |at| &head[..at]);
    Some(format!(
        "{}…",
        words.trim_end_matches([',', ';', ':', '.', ' ', '\n'])
    ))
}

fn header(
    (title, size): (&Title, f32),
    details: Option<&TitleDetails>,
    synopsis: Option<Div>,
    controls: Controls,
) -> Div {
    let mut facts = vec![];
    facts.extend(title.year.map(|year| year.to_string()));
    facts.extend(details.and_then(|d| d.season_count).map(seasons_label));
    // Lo que queda sustituye a la duración: juntas partían la línea en Televisión.
    facts.extend(match controls.resume {
        Some(resume) => Some(left_text(resume)),
        None => (details.filter(|d| d.season_count.is_none()))
            .and_then(|d| d.runtime_minutes)
            .map(runtime),
    });
    facts.extend(
        details
            .filter(|d| !d.genres.is_empty())
            .map(|d| d.genres.join(", ")),
    );
    let directors = details.map_or_else(String::new, |d| d.directors.join(", "));
    div()
        .flex()
        .flex_col()
        .gap_3()
        .items_start()
        .child(controls.back)
        .child(
            div()
                .debug_selector(|| "sheet-title".into())
                .text_size(rems(size))
                .line_height(relative(1.1))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(title.name.clone())),
        )
        .children((!facts.is_empty()).then(|| {
            div()
                .text_lg()
                .child(SharedString::from(facts.join("  ·  ")))
        }))
        .children(synopsis)
        .children((!directors.is_empty()).then(|| {
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::BOLD)
                        .child("Dirección"),
                )
                .child(SharedString::from(directors))
        }))
        .child(
            div()
                .mt_2()
                // El aire del anillo de foco no desalinea el botón con el texto.
                .ml(px(-RING_ROOM))
                .flex()
                .items_start()
                .gap_2()
                .child(with_bar(controls.play, controls.resume))
                .children(controls.add),
        )
}

/// Sección de la ficha: solo existe si tiene contenido.
fn section(selector: &'static str, heading: Option<&'static str>) -> Div {
    div()
        .debug_selector(|| selector.into())
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .children(heading.map(|heading| {
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading)
        }))
}

fn seasons_label(count: u16) -> String {
    match count {
        1 => "1 temporada".into(),
        n => format!("{n} temporadas"),
    }
}

/// Duración para mostrar, por ejemplo «1 h 45 min».
pub(crate) fn runtime(minutes: u16) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_synopsis_is_cut_between_words() {
        assert_eq!(cut_at("Corta.", None), None);
        assert_eq!(
            cut_at("uno dos, tres cuatro", Some(14)),
            Some("uno dos…".into())
        );
    }

    #[test]
    fn runtime_reads_as_hours_and_minutes() {
        assert_eq!(runtime(45), "45 min");
        assert_eq!(runtime(120), "2 h");
        assert_eq!(runtime(112), "1 h 52 min");
    }
}
