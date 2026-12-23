//! Resumen de Biblioteca (CA-70.9): lo que está a medias y, si los hay, pendientes, favoritos y
//! colecciones. Lo que no tiene nada no sale.

use super::{ActiveLibrary, Library, OpenTitle, SavedList, collections::Content, openable};
use crate::input::{self, Spot};
use crate::screens::catalog::CatalogView;
use crate::theme;
use crate::widgets::poster_card::{self, Card, Picture, poster_card};
use crate::widgets::row::scroll_row;
use application::{Collection, SavedTitle};
use gpui::{AnyElement, Context, Div, FontWeight, ScrollHandle, div, prelude::*, rems};

/// Títulos por fila: la lista entera está en su pestaña.
const ROW: usize = 20;

pub(super) struct Summary {
    saved: Vec<(SavedList, Vec<SavedTitle>, ScrollHandle)>,
    collections: Vec<(Collection, Option<String>)>,
    collections_scroll: ScrollHandle,
}

impl Summary {
    /// Lo que no se puede leer no sale aquí; su pestaña dice el error.
    fn load(cx: &gpui::App) -> Self {
        let saved = [SavedList::Watchlist, SavedList::Favorites]
            .into_iter()
            .filter_map(|list| {
                let (profile, service) = ActiveLibrary::get(cx).ok()?;
                let mut titles = service
                    .list(profile, list.kind())
                    .inspect_err(|error| tracing::warn!(%error, "no se pudo leer una lista"))
                    .ok()?;
                titles.truncate(ROW);
                (!titles.is_empty()).then(|| (list, titles, ScrollHandle::new()))
            })
            .collect();
        let collections = match Content::load(None, cx) {
            Ok(Content::Index(cards)) => cards,
            _ => Vec::new(),
        };
        Self {
            saved,
            collections,
            collections_scroll: ScrollHandle::new(),
        }
    }

    fn posters(&self) -> Vec<String> {
        let titles = self.saved.iter().flat_map(|(_, titles, _)| titles);
        (titles.filter_map(|title| title.poster.clone()))
            .chain(
                self.collections
                    .iter()
                    .filter_map(|(_, cover)| cover.clone()),
            )
            .collect()
    }
}

fn section(title: &'static str, row: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        // El relleno de las tarjetas queda fuera: la imagen se alinea con el título.
        .child(div().ml(rems(-0.25)).child(row))
}

impl Library {
    pub(super) fn load_summary(&mut self, cx: &mut Context<CatalogView>) {
        if self.summary.is_none() {
            let summary = Summary::load(cx);
            self.load_posters(summary.posters(), cx);
            self.summary = Some(summary);
        }
    }

    pub(super) fn render_summary(
        &self,
        resume: Option<Div>,
        open: OpenTitle,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let Some(summary) = &self.summary else {
            return div();
        };
        let mut sections: Vec<Div> = resume.into_iter().collect();
        for (list, titles, scroll) in &summary.saved {
            let cards: Vec<_> = (titles.iter().enumerate())
                .map(|(index, title)| self.summary_card(*list, title, index, scroll, open, cx))
                .collect();
            sections.push(section(list.label(), scroll_row(list.key(), scroll, cards)));
        }
        if !summary.collections.is_empty() {
            let scroll = &summary.collections_scroll;
            let cards: Vec<_> = (summary.collections.iter().enumerate())
                .map(|(index, (collection, cover))| {
                    self.collection_card(index, collection, cover.as_deref(), scroll, cx)
                        .flex_none()
                        .into_any_element()
                })
                .collect();
            sections.push(section(
                "Colecciones",
                scroll_row("summary-collections", scroll, cards),
            ));
        }
        if sections.is_empty() {
            return div()
                .debug_selector(|| "summary-empty".into())
                .text_color(theme::text_secondary())
                .child("Las reproducciones que dejes a medias aparecerán aquí.");
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(input::page(
                div()
                    .id("library-summary")
                    .flex_1()
                    .min_h_0()
                    // Sitio para la línea de foco de la primera tarjeta, que la página recortaría.
                    .ml(rems(-0.25))
                    .pl(rems(0.25))
                    .overflow_y_scroll(),
                &self.summary_scroll,
                |page| page.child(div().flex().flex_col().gap_6().pb_4().children(sections)),
            ))
    }

    fn summary_card(
        &self,
        list: SavedList,
        title: &SavedTitle,
        index: usize,
        scroll: &ScrollHandle,
        open: OpenTitle,
        cx: &mut Context<CatalogView>,
    ) -> AnyElement {
        let chosen = openable(title);
        let key = format!(
            "library/summary/{}/{:?}/{}",
            list.key(),
            title.kind,
            title.id
        );
        let image = (title.poster.as_ref())
            .and_then(|url| self.posters.get(url)?.clone())
            .map_or(Picture::Missing, Picture::Ready);
        poster_card(
            (list.key(), index),
            Card {
                title: &openable(title),
                genre: None,
                image,
                focused: false,
                width: poster_card::WIDTH,
            },
            Spot::new(key).in_list(scroll, index),
            cx,
            move |view, _, window, cx| open(view, chosen.clone(), window, cx),
        )
        .into_any_element()
    }
}
