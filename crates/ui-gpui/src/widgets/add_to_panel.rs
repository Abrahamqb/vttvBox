//! Diálogo para guardar la ficha actual en las listas y colecciones del perfil (HU-24, HU-26).

use crate::input::{self, Spot};
use crate::screens::library::{ActiveLibrary, SavedList};
use crate::theme;
use crate::widgets::{
    button::round_icon_button,
    collection_name::CollectionName,
    icon::{self, glyph},
    side_panel::{SidePanel, fading_list},
};
use application::Collection;
use domain::Title;
use gpui::{
    AnyElement, Context, Div, ScrollHandle, SharedString, Stateful,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
};

const DIALOG: &str = "add-to";
const NAME_DIALOG: &str = "add-to-collection-name";
const NEW: &str = "add-to/new-collection";
/// Botón que lo abre, al que vuelve el foco.
pub(crate) const TRIGGER: &str = "add-to/open";

/// Fila del panel: el hueco de la marca deja todos los textos en la misma línea.
fn entry(id: impl Into<gpui::ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .rounded_md()
}

/// Casilla con su cuadro siempre a la vista: marcada o no se distingue sin el color (CA-56.3).
fn checkbox(key: String, label: String, marked: bool) -> Stateful<Div> {
    let mark = if marked { "✓" } else { "○" };
    let selector = format!("add-to-{key}-{mark}");
    theme::pointer(entry(SharedString::from(key)))
        .debug_selector(move || selector)
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .aria_toggled(if marked {
            Toggled::True
        } else {
            Toggled::False
        })
        .bg(theme::surface_2())
        .child(
            div()
                .size_5()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_sm()
                .border_1()
                .border_color(theme::text_secondary())
                .children(marked.then(|| glyph(icon::CHECK, theme::text()).size_4())),
        )
        .child(div().min_w_0().truncate().child(label))
}

/// Panel para añadir un título a favoritos, pendientes o una colección.
#[derive(Default)]
pub(crate) struct AddToPanel {
    panel: Option<Panel>,
}

struct Panel {
    destinations: Vec<Destination>,
    error: Option<String>,
    name: Option<CollectionName>,
    scroll: ScrollHandle,
}

struct Destination {
    kind: DestinationKind,
    marked: bool,
}

enum DestinationKind {
    Saved(SavedList),
    Collection(Collection),
}

impl DestinationKind {
    fn key(&self) -> String {
        match self {
            Self::Saved(list) => list.key().to_owned(),
            Self::Collection(collection) => format!("collection/{}", collection.id.0),
        }
    }

    fn label(&self) -> &str {
        match self {
            Self::Saved(list) => list.label(),
            Self::Collection(collection) => &collection.name,
        }
    }

    fn set(&self, title: &Title, marked: bool, cx: &gpui::App) -> Result<(), String> {
        match self {
            Self::Saved(list) => {
                let (profile, service) = ActiveLibrary::get(cx)?;
                if marked {
                    service.add(profile, list.kind(), title)
                } else {
                    service.remove(profile, list.kind(), title.kind, title.id)
                }
                .map_err(crate::messages::library)
            }
            Self::Collection(collection) => {
                let (profile, service) = ActiveLibrary::collections(cx)?;
                if marked {
                    service.add_title(profile, collection.id, title)
                } else {
                    service.remove_title(profile, collection.id, title.kind, title.id)
                }
                .map_err(crate::messages::collection)
            }
        }
    }
}

impl AddToPanel {
    /// Dibuja el botón y, si está abierto, el panel. `state` da este panel dentro de la vista que
    /// lo contiene.
    pub(crate) fn render<V: 'static>(
        &self,
        title: &Title,
        cx: &mut Context<V>,
        state: fn(&mut V) -> &mut Self,
    ) -> (Stateful<Div>, Option<AnyElement>) {
        let opened = title.clone();
        let trigger = input::clickable(
            round_icon_button("add-to", icon::PLUS, "Agregar a", TRIGGER)
                .aria_expanded(self.panel.is_some()),
            Spot::new(TRIGGER),
            cx,
            move |view, _, _, cx| {
                state(view).panel = Some(Panel::load(&opened, cx));
                input::restore_dialog(DIALOG, TRIGGER, cx);
                cx.notify();
            },
        );
        let dialog = self
            .panel
            .as_ref()
            .map(|panel| panel.render(title, cx, state));
        (trigger, dialog)
    }

    fn close<V: 'static>(&mut self, cx: &mut Context<V>) {
        self.panel = None;
        input::close_dialog(DIALOG, cx);
        cx.notify();
    }
}

impl Panel {
    fn load(title: &Title, cx: &gpui::App) -> Self {
        let saved = ActiveLibrary::get(cx).and_then(|(profile, service)| {
            SavedList::ALL
                .into_iter()
                .map(|list| {
                    service
                        .contains(profile, list.kind(), title.kind, title.id)
                        .map(|marked| Destination {
                            kind: DestinationKind::Saved(list),
                            marked,
                        })
                        .map_err(crate::messages::library)
                })
                .collect::<Result<Vec<_>, _>>()
        });
        let collections = ActiveLibrary::collections(cx).and_then(|(profile, service)| {
            let load = || {
                service
                    .list(profile)?
                    .into_iter()
                    .map(|collection| {
                        let marked = collection.title_count != 0
                            && service
                                .list_titles(profile, collection.id)?
                                .iter()
                                .any(|entry| (entry.kind, entry.id) == (title.kind, title.id));
                        Ok(Destination {
                            kind: DestinationKind::Collection(collection),
                            marked,
                        })
                    })
                    .collect::<Result<Vec<_>, application::CollectionError>>()
            };
            load().map_err(crate::messages::collection)
        });
        let error = saved
            .as_ref()
            .err()
            .or_else(|| collections.as_ref().err())
            .cloned();
        let destinations = saved
            .unwrap_or_default()
            .into_iter()
            .chain(collections.unwrap_or_default())
            .collect();
        Self {
            destinations,
            error,
            name: None,
            scroll: ScrollHandle::new(),
        }
    }

    fn toggle(&mut self, index: usize, title: &Title, cx: &gpui::App) {
        let destination = &mut self.destinations[index];
        match destination.kind.set(title, !destination.marked, cx) {
            Ok(()) => {
                destination.marked = !destination.marked;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn create(&mut self, cx: &mut gpui::App) {
        let Some(form) = &mut self.name else {
            return;
        };
        let name = form.name(cx);
        let result = ActiveLibrary::collections(cx).and_then(|(profile, service)| {
            service
                .create(profile, name)
                .map_err(crate::messages::collection)
        });
        match result {
            Ok(id) => {
                self.destinations.push(Destination {
                    kind: DestinationKind::Collection(Collection {
                        id,
                        name: domain::validate_profile_name(name)
                            .unwrap_or(name)
                            .to_owned(),
                        title_count: 0,
                    }),
                    marked: false,
                });
                self.close_name(cx);
                self.scroll.scroll_to_item(self.destinations.len() - 1);
            }
            Err(error) => form.error = Some(error),
        }
    }

    fn close_name(&mut self, cx: &mut gpui::App) {
        self.name = None;
        input::close_dialog(NAME_DIALOG, cx);
    }

    fn render<V: 'static>(
        &self,
        title: &Title,
        cx: &mut Context<V>,
        state: fn(&mut V) -> &mut AddToPanel,
    ) -> AnyElement {
        let destinations: Vec<_> = self
            .destinations
            .iter()
            .enumerate()
            .map(|(index, destination)| {
                let key = destination.kind.key();
                let label = destination.kind.label().to_owned();
                let spot = Spot::new(format!("add-to/{key}"))
                    .in_dialog(DIALOG)
                    .in_list(&self.scroll, index);
                let spot = if index == 0 { spot.initial() } else { spot };
                let chosen = title.clone();
                input::clickable(
                    checkbox(key, label, destination.marked),
                    spot,
                    cx,
                    move |view, _, _, cx| {
                        if let Some(panel) = state(view).panel.as_mut() {
                            panel.toggle(index, &chosen, cx);
                            cx.notify();
                        }
                    },
                )
            })
            .collect();
        let submit = move |view: &mut V, cx: &mut Context<V>| {
            if let Some(panel) = state(view).panel.as_mut() {
                panel.create(cx);
                cx.notify();
            }
        };
        let create = input::clickable(
            theme::pointer(entry("add-to-new-collection"))
                .debug_selector(|| "add-to-new".into())
                .role(Role::Button)
                .aria_label("Nueva colección")
                .child(
                    div()
                        .debug_selector(|| "add-to-new-icon".into())
                        .size_5()
                        .flex_none()
                        .child(glyph(icon::PLUS, theme::text()).size_5()),
                )
                .child("Nueva colección"),
            if self.destinations.is_empty() {
                Spot::new(NEW).in_dialog(DIALOG).initial()
            } else {
                Spot::new(NEW).in_dialog(DIALOG)
            },
            cx,
            move |view, _, _, cx| {
                if let Some(panel) = state(view).panel.as_mut() {
                    panel.name = Some(CollectionName::new(NAME_DIALOG, "", submit, cx));
                    input::restore_dialog(NAME_DIALOG, NEW, cx);
                    cx.notify();
                }
            },
        );
        let list = div()
            .id("add-to-destinations")
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1p5()
            .children(destinations);
        let mut content = vec![
            fading_list(&self.scroll, list, cx).into_any_element(),
            create.into_any_element(),
        ];
        content.extend(self.error.as_ref().map(|error| {
            div()
                .debug_selector(|| format!("add-to-error:{error}"))
                .flex_shrink_0()
                .text_color(theme::error())
                .child(error.clone())
                .into_any_element()
        }));
        let dialog = SidePanel {
            dialog: DIALOG,
            subject: title.name.clone(),
            title: "Agregar a",
            close_key: "add-to/close",
            note: None,
        }
        .render(content, move |view, cx| state(view).close(cx), cx);
        div()
            .absolute()
            .inset_0()
            .child(dialog)
            .children(self.name.as_ref().map(|form| {
                form.render(
                    NAME_DIALOG,
                    "Nueva colección",
                    submit,
                    move |view, cx| {
                        if let Some(panel) = state(view).panel.as_mut() {
                            panel.close_name(cx);
                            cx.notify();
                        }
                    },
                    cx,
                )
            }))
            .into_any_element()
    }
}
