//! Pestañas de Mi biblioteca y acciones sobre el progreso del perfil.

use super::{catalog::CatalogView, library_history};
use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::{button::button, continue_row, selectable::selectable};
use application::{ManageProgress, ProgressEntry};
use domain::ProfileId;
use gpui::{Context, Div, FontWeight, ScrollHandle, Window, div, prelude::*, rems};

pub(super) const REMOVE: &str = "library-remove";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Summary,
    History,
}

impl Tab {
    fn key(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::History => "history",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Summary => "Resumen",
            Self::History => "Historial",
        }
    }
}

pub(super) struct Library {
    service: Result<ManageProgress, String>,
    profile: ProfileId,
    tab: Tab,
    entries: Result<Vec<ProgressEntry>, String>,
    removal: Option<ProgressEntry>,
    remove_error: Option<String>,
    scroll: ScrollHandle,
}

impl Library {
    pub fn new(service: Result<ManageProgress, String>, profile: ProfileId) -> Self {
        Self {
            service,
            profile,
            tab: Tab::Summary,
            entries: Ok(Vec::new()),
            removal: None,
            remove_error: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn progress(&self) -> Option<(ManageProgress, ProfileId)> {
        Some((self.service.as_ref().ok()?.clone(), self.profile))
    }

    pub fn reload(&mut self) {
        self.entries = self
            .service
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|service| {
                match self.tab {
                    Tab::Summary => service.continue_watching(self.profile),
                    Tab::History => service.history(self.profile),
                }
                .map_err(|error| error.to_string())
            });
    }

    fn request_remove(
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
            Err(error) => self.remove_error = Some(error.to_string()),
        }
        cx.notify();
    }

    pub fn dismiss(&mut self, cx: &mut Context<CatalogView>) {
        self.removal = None;
        input::close_dialog(REMOVE, cx);
        cx.notify();
    }

    pub fn render(&self, cx: &mut Context<CatalogView>) -> Div {
        let tabs = [Tab::Summary, Tab::History].map(|tab| {
            input::clickable(
                selectable(tab.key(), tab.label().into(), self.tab == tab)
                    .px_4()
                    .py_2(),
                Spot::new(format!("library/{}", tab.key())),
                cx,
                move |view, _, _, cx| {
                    if view.library.tab != tab {
                        view.library.tab = tab;
                        view.library.scroll = ScrollHandle::new();
                        view.library.reload();
                        cx.notify();
                    }
                },
            )
        });
        let body =
            match &self.entries {
                Err(error) => div().text_color(theme::error()).child(error.clone()),
                Ok(entries) => {
                    match self.tab {
                        Tab::Summary => continue_row::row(
                            entries,
                            &self.scroll,
                            cx,
                            CatalogView::resume,
                            Self::request_remove,
                        )
                        .unwrap_or_else(|| {
                            div()
                                .text_color(theme::text_secondary())
                                .child("Las reproducciones que dejes a medias aparecerán aquí.")
                        }),
                        Tab::History => div().flex_1().min_h_0().flex().flex_col().child(
                            library_history::history(
                                entries,
                                &self.scroll,
                                cx,
                                CatalogView::resume,
                                Self::request_remove,
                            ),
                        ),
                    }
                }
            };
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_3xl()
                    .font_weight(FontWeight::BOLD)
                    .child("Mi biblioteca"),
            )
            .child(div().flex().gap_2().children(tabs))
            .child(body)
            .children(self.removal.as_ref().map(|entry| self.confirm(entry, cx)))
    }

    fn confirm(&self, entry: &ProgressEntry, cx: &mut Context<CatalogView>) -> gpui::AnyElement {
        let cancel = input::clickable(
            button("library-cancel", "Cancelar", theme::selection_fill()),
            Spot::new("library/cancel").in_dialog(REMOVE).initial(),
            cx,
            |view, _, _, cx| view.library.dismiss(cx),
        );
        let remove = input::clickable(
            button("library-confirm", "Quitar", theme::surface_2()).text_color(theme::error()),
            Spot::new("library/confirm").in_dialog(REMOVE),
            cx,
            |view, _, _, cx| view.library.remove(cx),
        );
        input::dialog(
            REMOVE,
            div()
                .absolute()
                .inset_0()
                .px_4()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w_full()
                        .max_w(rems(28.))
                        .p_5()
                        .rounded_lg()
                        .bg(theme::glass_panel())
                        .border_1()
                        .border_color(theme::border())
                        .flex()
                        .flex_col()
                        .gap_3()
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
                        .child(div().flex().gap_2().child(cancel).child(remove)),
                ),
            cx,
        )
    }
}
