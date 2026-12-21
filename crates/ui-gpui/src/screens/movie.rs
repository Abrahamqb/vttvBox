//! Ficha de película (HU-16, AD-57): foto de fondo, datos del título, reparto y «Más como esta».
//! Solo se pintan las secciones que TMDB entregó; el texto va sobre un velo uniforme local
//! (CA-14.3, AD-38), nunca sobre la foto sin más ni sobre un degradado.

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::poster_card::{Card, poster_card};
use crate::widgets::row::scroll_row;
use application::BrowseCatalog;
use domain::{Title, TitleDetails, TitleKind};
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Image, ImageFormat, ObjectFit, ScrollHandle,
    SharedString, Window, div, img, prelude::*, rems,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Tarjetas de «Más como esta» y personas del reparto que se muestran.
const MAX_MORE: usize = 12;
const MAX_CAST: usize = 8;

/// Acción de abrir otro título de «Más como esta».
pub(crate) type OpenTitle<V> = fn(&mut V, Title, &mut Window, &mut Context<V>);

/// Controles que pone la vista dueña: Volver, Reproducir y «+» (que ella conoce).
pub(crate) struct Controls {
    pub back: AnyElement,
    pub play: AnyElement,
    pub add: Option<AnyElement>,
    /// Contenido propio de la vista (en una serie, temporadas y episodios), tras la cabecera.
    pub body: Option<AnyElement>,
    pub show: Show,
}

/// Secciones de TMDB que se pintan bajo la cabecera.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Show {
    All,
    Cast,
    More,
    Nothing,
}

/// Aviso a la vista dueña al terminar la carga de la ficha: `Err` con el motivo si falló.
pub(crate) type Loaded<V> = fn(&mut V, Result<(), String>, &mut Context<V>);

pub(crate) struct Detail {
    details: Option<TitleDetails>,
    backdrop: Option<Arc<Image>>,
    posters: HashMap<String, Arc<Image>>,
    more: ScrollHandle,
    page: ScrollHandle,
}

impl Detail {
    pub fn new() -> Self {
        Self {
            details: None,
            backdrop: None,
            posters: HashMap::new(),
            more: ScrollHandle::new(),
            page: ScrollHandle::new(),
        }
    }

    pub(crate) fn details(&self) -> Option<&TitleDetails> {
        self.details.as_ref()
    }

    pub(crate) fn has_cast(&self) -> bool {
        self.details.as_ref().is_some_and(|d| !d.cast.is_empty())
    }

    pub(crate) fn has_more(&self) -> bool {
        self.details
            .as_ref()
            .is_some_and(|d| !d.recommendations.is_empty())
    }

    #[cfg(test)]
    pub(crate) fn set_for_test(&mut self, details: TitleDetails) {
        self.details = Some(details);
    }

    /// Pide la ficha a TMDB y, después, la foto de fondo y los pósters de las recomendaciones,
    /// una a una: la ficha se pinta con lo que va llegando. Un fallo deja la ficha básica.
    pub fn load<V: 'static>(
        &mut self,
        catalog: BrowseCatalog,
        (kind, id): (TitleKind, u64),
        cx: &mut Context<V>,
        me: fn(&mut V) -> &mut Detail,
        done: Loaded<V>,
    ) {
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
                    this.update(cx, |view, cx| done(view, Err(error.to_string()), cx))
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
                        .recommendations
                        .iter()
                        .take(MAX_MORE)
                        .filter_map(|title| title.poster.clone()),
                )
                .collect();
            let backdrop = details.backdrop.clone();
            this.update(cx, |view, cx| {
                me(view).details = Some(details);
                done(view, Ok(()), cx);
                cx.notify();
            })
            .ok();
            for url in urls {
                let (service, fetch) = (catalog.clone(), url.clone());
                let result = cx
                    .background_executor()
                    .spawn(async move { service.poster(&fetch) })
                    .await;
                let Ok(bytes) = result else {
                    tracing::warn!("no se pudo cargar una imagen de la ficha");
                    continue;
                };
                // TMDB sirve las imágenes en JPEG.
                let image = Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes));
                let is_backdrop = backdrop.as_ref() == Some(&url);
                this.update(cx, |view, cx| {
                    let detail = me(view);
                    if is_backdrop {
                        detail.backdrop = Some(image);
                    } else {
                        detail.posters.insert(url, image);
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    pub fn render<V: 'static>(
        &self,
        title: &Title,
        mut controls: Controls,
        window: &Window,
        cx: &mut Context<V>,
        open: OpenTitle<V>,
    ) -> Div {
        let details = self.details.as_ref();
        let (body, show) = (controls.body.take(), controls.show);
        let title = details.map_or(title, |details| &details.title);
        let page = div()
            .id("movie-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.page)
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .items_start()
            .child(header(title, details, controls))
            .children(body)
            .children(
                details
                    .filter(|_| matches!(show, Show::All | Show::Cast))
                    .and_then(cast),
            )
            .children(
                details
                    .filter(|_| matches!(show, Show::All | Show::More))
                    .and_then(|details| self.more(details, window, cx, open)),
            );
        let backdrop = self.backdrop.clone().map(|image| {
            img(image)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .object_fit(ObjectFit::Cover)
        });
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .children(backdrop)
            .child(page)
    }

    fn more<V: 'static>(
        &self,
        details: &TitleDetails,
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
                let key = format!("movie/more/{i}");
                let chosen = title.clone();
                // shortcut: la ficha se desplaza en vertical solo con la rueda; el foco por
                // teclado no baja la página, subir cuando Spot admita dos listas.
                poster_card(
                    ("more", i),
                    Card {
                        title,
                        genre: None,
                        image: title
                            .poster
                            .as_ref()
                            .and_then(|p| self.posters.get(p))
                            .cloned(),
                        focused: input::is_focused(&key, window, cx),
                    },
                    Spot::new(key).in_list(&self.more, i),
                    cx,
                    move |view, _: &ClickEvent, window, cx| open(view, chosen.clone(), window, cx),
                )
                .into_any_element()
            });
        Some(
            section("movie-more", "Más como esta")
                .w_full()
                .child(scroll_row("movie-more-row", &self.more, cards)),
        )
    }
}

fn header(title: &Title, details: Option<&TitleDetails>, controls: Controls) -> Div {
    let mut facts = vec![];
    facts.extend(title.year.map(|year| year.to_string()));
    facts.extend(details.and_then(|d| d.season_count).map(seasons_label));
    facts.extend(details.and_then(|d| d.runtime_minutes).map(runtime));
    let genres = details.map_or_else(String::new, |d| d.genres.join(", "));
    let directors = details.map_or_else(String::new, |d| d.directors.join(", "));
    let secondary = |text: String| {
        div()
            .text_color(theme::text_secondary())
            .child(SharedString::from(text))
    };
    div()
        .w(rems(44.))
        .max_w_full()
        .p_5()
        .rounded_lg()
        .bg(theme::backdrop_veil())
        .flex()
        .flex_col()
        .gap_3()
        .items_start()
        .child(controls.back)
        .child(
            div()
                .text_3xl()
                .font_weight(FontWeight::BOLD)
                .child(SharedString::from(title.name.clone())),
        )
        .children((!facts.is_empty()).then(|| secondary(facts.join(" · "))))
        .children((!genres.is_empty()).then(|| secondary(genres)))
        .children(
            (!title.synopsis.is_empty())
                .then(|| div().child(SharedString::from(title.synopsis.clone()))),
        )
        .children((!directors.is_empty()).then(|| secondary(format!("Dirección: {directors}"))))
        .child(
            div()
                .flex()
                .gap_2()
                .child(controls.play)
                .children(controls.add),
        )
}

fn cast(details: &TitleDetails) -> Option<Div> {
    if details.cast.is_empty() {
        return None;
    }
    let people = details.cast.iter().take(MAX_CAST).map(|member| {
        div()
            .w(rems(8.))
            .flex_none()
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(member.name.clone())),
            )
            .children(
                member
                    .character
                    .as_ref()
                    .filter(|c| !c.is_empty())
                    .map(|c| {
                        div()
                            .truncate()
                            .text_sm()
                            .text_color(theme::text_secondary())
                            .child(SharedString::from(c.clone()))
                    }),
            )
    });
    Some(section("movie-cast", "Reparto").child(div().flex().flex_wrap().gap_3().children(people)))
}

/// Sección con título y velo propio: solo existe si tiene contenido.
fn section(selector: &'static str, heading: &'static str) -> Div {
    div()
        .debug_selector(|| selector.into())
        .max_w_full()
        .p_5()
        .rounded_lg()
        .bg(theme::backdrop_veil())
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading),
        )
}

fn seasons_label(count: u16) -> String {
    match count {
        1 => "1 temporada".into(),
        n => format!("{n} temporadas"),
    }
}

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
    fn runtime_reads_as_hours_and_minutes() {
        assert_eq!(runtime(45), "45 min");
        assert_eq!(runtime(120), "2 h");
        assert_eq!(runtime(112), "1 h 52 min");
    }
}
