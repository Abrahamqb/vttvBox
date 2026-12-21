//! Panel de addons (HU-02): agregar por dirección de manifiesto, ver la lista y quitar.
//! Sin lógica de negocio: el aviso, la validación y el guardado viven en `application`.

use crate::input::{self, Spot};
use crate::theme;
use application::{ADDON_WARNING, AddonError, ManageAddons};
use domain::Addon;
use gpui::{
    App, ClickEvent, Context, FocusHandle, FontWeight, KeyDownEvent, ScrollHandle, SharedString,
    Window, div, prelude::*, px,
};

/// Nombre del diálogo del aviso, para contener el foco en él.
pub(crate) const DIALOG: &str = "addons";

pub struct AddonsPanel {
    service: Result<ManageAddons, String>,
    addons: Vec<Addon>,
    input: String,
    focus: FocusHandle,
    list_scroll: ScrollHandle,
    /// Dirección que espera a que el usuario acepte o rechace el aviso (CA-02.7).
    pending: Option<String>,
    busy: bool,
    message: Option<String>,
}

impl AddonsPanel {
    pub fn new(service: Result<ManageAddons, String>, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let mut panel = Self {
            service,
            addons: Vec::new(),
            input: String::new(),
            focus,
            list_scroll: ScrollHandle::new(),
            pending: None,
            busy: false,
            message: None,
        };
        panel.run(cx, |service| service.list());
        panel
    }

    /// Ejecuta una operación del caso de uso en el executor de fondo y muestra su resultado.
    fn run(
        &mut self,
        cx: &mut Context<Self>,
        op: impl FnOnce(&ManageAddons) -> Result<Vec<Addon>, AddonError> + Send + 'static,
    ) {
        let service = match &self.service {
            Ok(service) => service.clone(),
            Err(message) => {
                self.message = Some(message.clone());
                return;
            }
        };
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { op(&service) })
                .await;
            this.update(cx, |panel, cx| {
                panel.busy = false;
                match result {
                    Ok(addons) => {
                        panel.addons = addons;
                        panel.message = None;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "operación de addons fallida");
                        panel.message = Some(format!("No se pudo completar: {error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn request_add(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.pending.is_some() {
            return;
        }
        let url = self.input.trim();
        self.message = if url.is_empty() {
            Some("Escribe la dirección del manifiesto del addon.".into())
        } else {
            self.pending = Some(url.to_owned());
            input::open_dialog(DIALOG, cx);
            None
        };
        cx.notify();
    }

    fn accept(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(url) = self.pending.take() else {
            return;
        };
        input::close_dialog(DIALOG, cx);
        self.input.clear();
        self.run(cx, move |service| service.add(&url, true));
        cx.notify();
    }

    pub(crate) fn decline(&mut self, cx: &mut Context<Self>) {
        if self.pending.take().is_some() {
            input::close_dialog(DIALOG, cx);
            self.message = Some("No se agregó el addon: no se aceptó el aviso.".into());
            cx.notify();
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if input::top_dialog(cx).is_some() {
            return;
        }
        match event.keystroke.key.as_str() {
            "enter" => self.request_add(cx),
            _ if self.pending.is_some() || self.busy => {}
            _ => edit_text(&mut self.input, event, cx),
        }
        cx.notify();
    }

    fn row(
        &self,
        index: usize,
        addon: &Addon,
        scroll: &ScrollHandle,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let url = addon.manifest_url.clone();
        div()
            .flex()
            .gap_2()
            .items_center()
            .p_2()
            .rounded_md()
            .bg(theme::surface_color())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(addon.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::text_secondary())
                            .truncate()
                            .child(addon.manifest_url.clone()),
                    ),
            )
            .child(input::clickable(
                button(("remove", index), "Quitar", theme::surface_2()).text_color(theme::error()),
                // La identidad del addon, no su posición: al quitar otro el foco no pasa a su vecino.
                Spot::new(format!("addons/remove/{}", addon.manifest_url)).in_list(scroll, index),
                cx,
                move |panel, _: &ClickEvent, _, cx| {
                    let url = url.clone();
                    panel.run(cx, move |service| service.remove(&url));
                },
            ))
    }
}

// shortcut: campo de texto mínimo (teclas, retroceso y pegar), sin cursor ni IME; HU-28 lo
// reemplaza por el campo reutilizable (`EntityInputHandler`, como `examples/input.rs` de gpui).
pub(crate) fn edit_text(text: &mut String, event: &KeyDownEvent, cx: &mut App) {
    let keystroke = &event.keystroke;
    let mods = &keystroke.modifiers;
    match keystroke.key.as_str() {
        "backspace" => {
            text.pop();
        }
        "v" if mods.control || mods.platform => {
            if let Some(clip) = cx.read_from_clipboard().and_then(|item| item.text()) {
                text.push_str(clip.trim());
            }
        }
        _ if mods.control || mods.platform => {}
        _ => {
            if let Some(typed) = &keystroke.key_char {
                text.push_str(typed);
            }
        }
    }
}

pub(crate) fn button(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    color: gpui::Rgba,
) -> gpui::Stateful<gpui::Div> {
    theme::pointer(plain_button(id, label, color))
}

/// Botón sin puntero ni resaltado: el aspecto de uno que no se puede pulsar.
pub(crate) fn plain_button(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    color: gpui::Rgba,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_md()
        .bg(color)
        .border_1()
        .border_color(theme::border())
        .child(label)
}

impl Render for AddonsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let field_text = if self.input.is_empty() {
            div()
                .text_color(theme::text_disabled())
                .child("http://…/manifest.json")
        } else {
            div().child(SharedString::from(self.input.clone()))
        };
        let field = div()
            .id("manifest-url")
            .on_key_down(cx.listener(Self::on_key))
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(if focused {
                theme::accent()
            } else {
                theme::border()
            })
            .bg(theme::bg())
            .truncate()
            .child(field_text);
        let field = input::field(field, Spot::new("addons/field"), &self.focus, cx);

        let action = match &self.pending {
            Some(_) => input::dialog(
                DIALOG,
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded_md()
                    .bg(theme::surface_2())
                    .border_1()
                    .border_color(theme::warning())
                    .child(div().font_weight(FontWeight::BOLD).child("Aviso"))
                    .child(ADDON_WARNING)
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(input::clickable(
                                button("accept", "Acepto, agregar", theme::selection_fill()),
                                Spot::new("addons/accept").in_dialog(DIALOG),
                                cx,
                                Self::accept,
                            ))
                            // La acción segura es el foco de partida del diálogo.
                            .child(input::clickable(
                                button("decline", "No acepto", theme::surface_2()),
                                Spot::new("addons/decline").in_dialog(DIALOG).initial(),
                                cx,
                                |panel, _: &ClickEvent, _, cx| panel.decline(cx),
                            )),
                    ),
                cx,
            ),
            None => input::clickable(
                button("add", "Agregar addon", theme::selection_fill()),
                Spot::new("addons/add"),
                cx,
                |panel, _: &ClickEvent, _, cx| panel.request_add(cx),
            )
            .into_any_element(),
        };

        let scroll = self.list_scroll.clone();
        let rows: Vec<_> = (self.addons.clone().iter().enumerate())
            .map(|(i, a)| self.row(i, a, &scroll, cx).into_any_element())
            .collect();
        let list = if rows.is_empty() {
            div()
                .text_color(theme::text_secondary())
                .child("No hay addons instalados.")
                .into_any_element()
        } else {
            div()
                .id("addon-list")
                .track_scroll(&scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_2()
                .children(rows)
                .into_any_element()
        };

        div()
            .w(px(360.))
            .flex_shrink_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .child("Addons"),
            )
            .child(field)
            .child(action)
            .children(self.busy.then(|| div().child("Un momento…")))
            .children(self.message.clone().map(|m| {
                div()
                    .p_2()
                    .rounded_md()
                    .bg(theme::surface_2())
                    .border_1()
                    .border_color(theme::error())
                    .child(m)
            }))
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Entity, TestAppContext};

    struct Page(Entity<AddonsPanel>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            input::root(div().size_full().child(self.0.clone()), cx)
        }
    }

    fn addon(name: &str) -> Addon {
        Addon {
            manifest_url: format!("https://{name}.invalid/manifest.json"),
            name: name.into(),
        }
    }

    #[gpui::test]
    fn removing_an_addon_keeps_the_focus_on_the_one_that_had_it(cx: &mut TestAppContext) {
        let (page, cx) = cx.add_window_view(|_, cx| {
            Page(cx.new(|cx| {
                let mut panel = AddonsPanel::new(Err("sin almacén".into()), cx);
                panel.addons = vec![addon("a"), addon("b"), addon("c")];
                panel
            }))
        });
        let remove_b = format!("addons/remove/{}", addon("b").manifest_url);
        cx.update(|window, cx| input::focus_for_test(&remove_b, window, cx));

        let panel = page.read_with(cx, |page, _| page.0.clone());
        panel.update(cx, |panel, cx| {
            panel.addons.remove(0);
            cx.notify();
        });
        cx.run_until_parked();

        cx.update(|window, cx| assert!(input::is_focused_for_test(&remove_b, window, cx)));
    }
}
