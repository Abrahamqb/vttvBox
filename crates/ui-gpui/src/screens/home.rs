//! Inicio (HU-15, AD-65): destacado con Reproducir y «Más información», fila «Continuar
//! viendo» solo con progreso, y filas de populares con la tarjeta de póster. Sin rotación
//! automática: los destacados se cambian con los indicadores.

use super::{CatalogView, State};
use crate::input::{self, Spot};
use crate::movie_view::MovieView;
use crate::theme;
use crate::widgets::button::{button, glass_button, primary_button};
use crate::widgets::poster_card::{Card, poster_card};
use crate::widgets::row::scroll_row;
use domain::Title;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, ScrollHandle, SharedString, Window, div,
    prelude::*, rems,
};

impl CatalogView {
    pub(super) fn home(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        // «Continuar viendo» es local: también se ve sin conexión.
        let (resume, confirm) = self.library.home_row(cx);
        let mut body = div().flex().flex_col().gap_4();
        match &self.state {
            State::Loading => body = body.child("Cargando títulos…").children(resume),
            State::Failed(message) => {
                body = body
                    .child(self.offline(message.clone(), cx))
                    .children(resume);
            }
            State::Ready(catalog) => {
                let (movies, series) = (catalog.movies.clone(), catalog.series.clone());
                let featured = self.featured.get(self.featured_at).cloned();
                let first_row = featured.is_none() && resume.is_none();
                body = body
                    .children(featured.map(|title| self.hero(&title, cx)))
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
                    ));
            }
        }
        body = body.children(confirm);
        let page = div().id("home").size_full().overflow_y_scroll();
        input::page(page, &self.home_scroll, |page| page.child(body)).into_any_element()
    }

    /// Sin conexión: el mensaje y Reintentar; el resto de la aplicación sigue funcionando.
    fn offline(&self, message: String, cx: &mut Context<Self>) -> gpui::Div {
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

    fn hero(&self, title: &Title, cx: &mut Context<Self>) -> gpui::Div {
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
                .flex()
                .gap_2()
                .children((0..self.featured.len()).map(|i| {
                    let on = i == self.featured_at;
                    input::clickable(
                        crate::widgets::selectable::selectable(
                            ("home-dot", i),
                            format!("{}", i + 1),
                            on,
                        ),
                        Spot::new(format!("home/dot/{i}")),
                        cx,
                        move |this, _: &ClickEvent, _, cx| {
                            this.featured_at = i;
                            cx.notify();
                        },
                    )
                }))
        });
        let year = title.year.map(|year| year.to_string());
        div()
            .debug_selector(|| "home-hero".into())
            .w_full()
            .p_5()
            .rounded_lg()
            .bg(theme::backdrop_veil())
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(
                div()
                    .text_3xl()
                    .font_weight(FontWeight::BOLD)
                    .child(SharedString::from(title.name.clone())),
            )
            .children(year.map(|year| div().text_color(theme::text_secondary()).child(year)))
            .child(
                div()
                    .max_w(rems(44.))
                    .line_clamp(4)
                    .child(SharedString::from(title.synopsis.clone())),
            )
            .child(div().flex().gap_2().child(play).child(info))
            .children(dots)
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
    ) -> Option<gpui::Div> {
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
                .child(scroll_row(
                    if id == "movie" {
                        "home-movies"
                    } else {
                        "home-series"
                    },
                    scroll,
                    cards,
                )),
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
