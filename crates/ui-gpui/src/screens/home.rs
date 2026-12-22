//! Inicio (HU-15, AD-68): portada a sangre completa del destacado, fila «Continuar viendo» solo
//! con progreso, filas de populares y, al final, el crédito de TMDB. La cabecera flota sobre la
//! foto y sube con ella. Sin rotación automática: los destacados se cambian con los indicadores.

use super::{CatalogView, State, credit};
use crate::input::{self, Spot};
use crate::movie_view::MovieView;
use crate::theme;
use crate::widgets::button::{RING_ROOM, button, glass_button, primary_button};
use crate::widgets::poster_card::{Card, poster_card};
use crate::widgets::row::scroll_row;
use domain::{Title, TitleDetails, TitleKind};
use gpui::accesskit::Role;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Image, ObjectFit, ScrollHandle, SharedString,
    Window, div, img, prelude::*, px, rems,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Ficha de cada título de Inicio, para su foto y sus datos; `None` mientras llega o si falló.
pub(super) type Art = HashMap<(TitleKind, u64), Option<TitleDetails>>;

/// «Continuar viendo» con foto: los demás quedan con su nombre.
// shortcut: cada foto de 1280 px decodificada pesa unos 3,6 MB; reducir el tamaño si hacen falta más.
const RESUME_ART: usize = 8;

fn backdrop(
    art: &Art,
    images: &HashMap<String, Arc<Image>>,
    kind: TitleKind,
    id: u64,
) -> Option<Arc<Image>> {
    let url = art.get(&(kind, id))?.as_ref()?.backdrop.as_ref()?;
    images.get(url).cloned()
}

impl CatalogView {
    pub(super) fn home(
        &mut self,
        header: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let viewport = window.viewport_size();
        let rem = f32::from(window.rem_size());
        let left = theme::content_left(window);
        if self.art_ready {
            let featured = self.featured.iter().map(|title| (title.kind, title.id));
            let resume = self.library.home_entries().iter().take(RESUME_ART);
            let wanted: Vec<_> = featured
                .chain(resume.map(|entry| (entry.title.kind, entry.title.id)))
                .collect();
            self.drop_art(&wanted, window, cx);
            for (kind, id) in wanted {
                self.want_art(kind, id, cx);
            }
        }
        // Unas cuatro tarjetas apaisadas y el asomo de la siguiente.
        let width = rems(((f32::from(viewport.width) / rem - 8.) / 4.4).clamp(14., 24.));
        // «Continuar viendo» es local: también se ve sin conexión.
        let (art, images) = (&self.art, &self.posters);
        let (resume, confirm) = self.library.home_row(
            &|entry| backdrop(art, images, entry.title.kind, entry.title.id),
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
                .pr_6()
                .pt_5()
                .pb_4()
        };
        let mut body = div().relative().flex().flex_col();
        let mut add_dialog = None;
        match &self.state {
            State::Loading => {
                body = body.child(
                    rows()
                        .pt(rems(6.))
                        .child("Cargando títulos…")
                        .children(resume),
                );
            }
            State::Failed(message) => {
                let message = message.clone();
                body = body.child(
                    rows()
                        .pt(rems(6.))
                        .child(self.offline(message, cx))
                        .children(resume),
                );
            }
            State::Ready(catalog) => {
                let (movies, series) = (catalog.movies.clone(), catalog.series.clone());
                let featured = self.featured.get(self.featured_at).cloned();
                let first_row = featured.is_none() && resume.is_none();
                let hero = featured.map(|title| {
                    let height = px(f32::from(viewport.height) * theme::HERO_HEIGHT);
                    let wide = f32::from(viewport.width) >= 1500.;
                    let edge = theme::text_edge(window);
                    let (add, dialog) = self.add_to.render(&title, cx, |view| &mut view.add_to);
                    add_dialog = dialog;
                    self.hero(&title, (left, edge), height, wide, add, cx)
                });
                let top = if hero.is_some() { rems(1.25) } else { rems(6.) };
                body = body.children(hero).child(
                    rows()
                        .pt(top)
                        .children(resume)
                        .children(self.titles(
                            "movie",
                            "Películas populares",
                            &movies,
                            first_row,
                            window,
                            cx,
                        ))
                        .children(self.titles(
                            "series",
                            "Series populares",
                            &series,
                            false,
                            window,
                            cx,
                        )),
                );
            }
        }
        body = body
            .child(credit(self.metadata.read(cx).source).pl(left).pr_6().pb_4())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .px_6()
                    .pt_4()
                    .child(header),
            );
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

    /// Tono del destacado que se ve; `None` mientras su foto no ha llegado.
    pub(super) fn featured_tint(&self) -> Option<gpui::Rgba> {
        let title = self.featured.get(self.featured_at)?;
        let details = self.art.get(&(title.kind, title.id))?.as_ref()?;
        match &details.backdrop {
            Some(url) => self.tints.get(url).copied(),
            None => Some(theme::bg()),
        }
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
            let Some(url) = self.art.remove(&key).flatten().and_then(|d| d.backdrop) else {
                continue;
            };
            self.tints.remove(&url);
            if let Some(image) = self.posters.remove(&url) {
                if let Some(decoded) = image.clone().get_render_image(window, cx) {
                    cx.drop_image(decoded, Some(window));
                }
                image.remove_asset(cx);
            }
        }
    }

    /// Pide una vez la ficha de un título y, con ella, su foto de fondo.
    fn want_art(&mut self, kind: TitleKind, id: u64, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone() else {
            return;
        };
        if self.art.contains_key(&(kind, id)) {
            return;
        }
        self.art.insert((kind, id), None);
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
                    return;
                }
            };
            let url = details.backdrop.clone();
            // Si el título salió de Inicio mientras tanto, nada de lo suyo se guarda.
            let wanted = this.update(cx, |view, cx| {
                let slot = view.art.get_mut(&(kind, id))?;
                *slot = Some(details);
                cx.notify();
                Some(())
            });
            if !matches!(wanted, Ok(Some(()))) {
                return;
            }
            let Some(url) = url else { return };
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
                    this.update(cx, |view, cx| {
                        if !view.art.contains_key(&(kind, id)) {
                            return;
                        }
                        view.tints.insert(url, theme::bg());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// Sin conexión: el mensaje y Reintentar; el resto de la aplicación sigue funcionando.
    fn offline(&self, message: String, cx: &mut Context<Self>) -> Div {
        let retry = self.service.is_some().then(|| {
            input::clickable(
                button("home-retry", "Reintentar", theme::selection_fill()),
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
        (left, edge): (gpui::Rems, f32),
        height: gpui::Pixels,
        wide: bool,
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
                .right_6()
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
            div()
                .absolute()
                .inset_0()
                .child(img(image).size_full().object_fit(ObjectFit::Cover))
                .children(theme::photo_shade(theme::page_color(cx), edge))
        });
        let text = if wide { rems(1.25) } else { rems(1.) };
        let big = if wide { 4.5 } else { 3. };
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
            .bg(theme::surface_color())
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
                            .max_w(rems(48.))
                            .line_clamp(2)
                            .text_size(rems(big))
                            .line_height(gpui::relative(1.1))
                            .pb(descent)
                            .mb(-descent)
                            .font_weight(FontWeight::BOLD)
                            .child(SharedString::from(title.name.clone())),
                    )
                    .children((!facts.is_empty()).then(|| div().child(facts)))
                    .child(
                        div()
                            .debug_selector(|| "home-synopsis".into())
                            .max_w(rems(if wide { 40. } else { 34. }))
                            .line_clamp(3)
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
                .role(Role::Button)
                .aria_label(format!("Destacado {}: {name}", i + 1))
                .child(face),
            Spot::new(format!("home/dot/{i}")),
            cx,
            move |this, _: &ClickEvent, _, cx| {
                this.featured_at = i;
                cx.notify();
            },
        )
    }

    /// Fila de populares. `first` da el foco de partida a su primera tarjeta cuando no hay destacado.
    fn titles(
        &self,
        id: &'static str,
        heading: &'static str,
        titles: &[Title],
        first: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if titles.is_empty() {
            return None;
        }
        let scroll: &ScrollHandle = match id {
            "movie" => &self.movies_scroll,
            _ => &self.series_scroll,
        };
        let cards = titles.iter().enumerate().map(|(i, title)| {
            let key = format!("catalog/{id}/{i}");
            let spot = Spot::new(key.clone()).in_list(scroll, i);
            let opened = title.clone();
            poster_card(
                (id, i),
                Card {
                    title,
                    genre: None,
                    image: title
                        .poster
                        .as_ref()
                        .and_then(|url| self.posters.get(url).cloned()),
                    focused: input::is_focused(&key, window, cx),
                },
                if first && i == 0 {
                    spot.initial()
                } else {
                    spot
                },
                cx,
                move |this, _: &ClickEvent, window, cx| this.open(opened.clone(), window, cx),
            )
            .into_any_element()
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(heading),
                )
                // El relleno de la tarjeta queda fuera: el póster se alinea con el título.
                .child(div().ml(rems(-0.25)).child(scroll_row(
                    if id == "movie" {
                        "home-movies"
                    } else {
                        "home-series"
                    },
                    scroll,
                    cards,
                ))),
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
