//! Diálogo para guardar la ficha actual en las listas del perfil (HU-24).

use crate::input::{self, Spot, actions::GoBack};
use crate::screens::library::{ActiveLibrary, SavedList};
use crate::theme;
use crate::widgets::{button::button, selectable::selectable};
use application::ManageLibrary;
use domain::{ProfileId, Title};
use gpui::{
    AnyElement, Context, Div, FontWeight, Stateful,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
    rems,
};

const DIALOG: &str = "add-to";
pub(crate) const TRIGGER: &str = "add-to/open";

#[derive(Default)]
pub(crate) struct AddToPanel {
    panel: Option<Panel>,
}

struct Panel {
    destinations: Vec<Destination>,
    error: Option<String>,
}

struct Destination {
    list: SavedList,
    marked: bool,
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
    fn load<V: 'static>(title: &Title, cx: &Context<V>) -> Self {
        let destinations = ActiveLibrary::get(cx).and_then(|(profile, service)| {
            SavedList::ALL
                .into_iter()
                .map(|list| {
                    service
                        .contains(profile, list.kind(), title.kind, title.id)
                        .map(|marked| Destination { list, marked })
                        .map_err(|error| error.to_string())
                })
                .collect()
        });
        match destinations {
            Ok(destinations) => Self {
                destinations,
                error: None,
            },
            Err(error) => Self {
                destinations: Vec::new(),
                error: Some(error),
            },
        }
    }

    fn toggle(
        &mut self,
        index: usize,
        title: &Title,
        service: Result<(ProfileId, ManageLibrary), String>,
    ) {
        let destination = &mut self.destinations[index];
        let result = service.and_then(|(profile, service)| {
            let list = destination.list.kind();
            if destination.marked {
                service.remove(profile, list, title.kind, title.id)
            } else {
                service.add(profile, list, title)
            }
            .map_err(|error| error.to_string())
        });
        match result {
            Ok(()) => {
                destination.marked = !destination.marked;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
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
        let destinations = self
            .destinations
            .iter()
            .enumerate()
            .map(|(index, destination)| {
                let key = destination.list.key();
                let label = destination.list.label();
                let marker = if destination.marked { "✓" } else { "○" };
                let chosen = title.clone();
                input::clickable(
                    selectable(key, format!("{marker}  {label}"), destination.marked)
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
                    Spot::new(format!("add-to/{key}")).in_dialog(DIALOG),
                    cx,
                    move |view, _, _, cx| {
                        if let Some(panel) = state(view).panel.as_mut() {
                            panel.toggle(index, &chosen, ActiveLibrary::get(cx));
                            cx.notify();
                        }
                    },
                )
            });
        input::dialog(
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
                        .children(destinations)
                        .children(self.error.as_ref().map(|error| {
                            div()
                                .debug_selector(|| format!("add-to-error:{error}"))
                                .text_color(theme::error())
                                .child(error.clone())
                        })),
                ),
            cx,
        )
    }
}
