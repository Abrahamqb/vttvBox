//! Diálogo para guardar la ficha actual en las listas y colecciones del perfil (HU-24, HU-26).

use crate::input::{self, Spot, actions::GoBack};
use crate::screens::library::{ActiveLibrary, SavedList};
use crate::theme;
use crate::widgets::{button::button, collection_name::CollectionName, selectable::selectable};
use application::Collection;
use domain::Title;
use gpui::{
    AnyElement, Context, Div, FontWeight, ScrollHandle, Stateful,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
    rems,
};

const DIALOG: &str = "add-to";
const NAME_DIALOG: &str = "add-to-collection-name";
const NEW: &str = "add-to/new-collection";
pub(crate) const TRIGGER: &str = "add-to/open";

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
                .map_err(|error| error.to_string())
            }
            Self::Collection(collection) => {
                let (profile, service) = ActiveLibrary::collections(cx)?;
                if marked {
                    service.add_title(profile, collection.id, title)
                } else {
                    service.remove_title(profile, collection.id, title.kind, title.id)
                }
                .map_err(|error| error.to_string())
            }
        }
    }
}

impl AddToPanel {
    pub(crate) fn render<V: 'static>(
        &self,
        title: &Title,
        cx: &mut Context<V>,
        state: fn(&mut V) -> &mut Self,
    ) -> (Stateful<Div>, Option<AnyElement>) {
        let opened = title.clone();
        let trigger = input::clickable(
            button("add-to", "+", theme::surface_2())
                .role(Role::Button)
                .aria_label("Agregar a")
                .aria_expanded(self.panel.is_some())
                .min_w(rems(2.75)),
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
                        .map_err(|error| error.to_string())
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
            load().map_err(|error| error.to_string())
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
                .map_err(|error| error.to_string())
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
        let close = input::clickable(
            button("add-to-close", "Cerrar", theme::surface_2()).role(Role::Button),
            Spot::new("add-to/close").in_dialog(DIALOG).initial(),
            cx,
            move |view, _, _, cx| state(view).close(cx),
        );
        let on_back = cx.listener(move |view, _: &GoBack, _, cx| state(view).close(cx));
        let destinations: Vec<_> = self
            .destinations
            .iter()
            .enumerate()
            .map(|(index, destination)| {
                let key = destination.kind.key();
                let label = destination.kind.label();
                let spot = Spot::new(format!("add-to/{key}"))
                    .in_dialog(DIALOG)
                    .in_list(&self.scroll, index);
                let marker = if destination.marked { "✓" } else { "○" };
                let chosen = title.clone();
                input::clickable(
                    selectable(
                        key.clone(),
                        format!("{marker}  {label}"),
                        destination.marked,
                    )
                    .role(Role::CheckBox)
                    .aria_label(label)
                    .aria_toggled(if destination.marked {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .debug_selector(move || format!("add-to-{key}-{marker}"))
                    .px_4()
                    .py_2(),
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
            button(
                "add-to-new-collection",
                "Nueva colección",
                theme::surface_2(),
            )
            .role(Role::Button),
            Spot::new(NEW).in_dialog(DIALOG),
            cx,
            move |view, _, _, cx| {
                if let Some(panel) = state(view).panel.as_mut() {
                    panel.name = Some(CollectionName::new(NAME_DIALOG, "", submit, cx));
                    input::restore_dialog(NAME_DIALOG, NEW, cx);
                    cx.notify();
                }
            },
        );
        let dialog = input::dialog(
            DIALOG,
            div()
                .absolute()
                .inset_0()
                .px_4()
                .flex()
                .items_center()
                .justify_center()
                .on_action(on_back)
                .child(
                    div()
                        .w_full()
                        .max_w(rems(24.))
                        .max_h(gpui::relative(0.9))
                        .rounded_lg()
                        .p_5()
                        .bg(theme::glass_panel())
                        .border_1()
                        .border_color(theme::border())
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .flex_1()
                                        .text_xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Agregar a"),
                                )
                                .child(close),
                        )
                        .child(
                            div()
                                .id("add-to-destinations")
                                .track_scroll(&self.scroll)
                                .overflow_y_scroll()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .children(destinations),
                        )
                        .child(create)
                        .children(self.error.as_ref().map(|error| {
                            div()
                                .debug_selector(|| format!("add-to-error:{error}"))
                                .text_color(theme::error())
                                .child(error.clone())
                        })),
                ),
            cx,
        );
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
