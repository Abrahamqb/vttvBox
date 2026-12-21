//! Panel de addons (HU-02): agregar por dirección de manifiesto, ver la lista y quitar.
//! Sin lógica de negocio: el aviso, la validación y el guardado viven en `application`.

use crate::input::{self, Spot, actions::Back};
use crate::theme;
use application::{ADDON_WARNING, AddonError, ManageAddons};
use domain::Addon;
use gpui::{
    ClickEvent, Context, FocusHandle, FontWeight, KeyDownEvent, ScrollHandle, SharedString, Window,
    div, prelude::*, px,
};

/// Nombre del diálogo del aviso, para contener el foco en él.
const DIALOG: &str = "addons";

pub struct AddonsPanel {
    service: Result<ManageAddons, String>,
    addons: Vec<Addon>,
    input: String,
    focus: FocusHandle,
    /// Dirección que espera a que el usuario acepte o rechace el aviso (CA-02.7).
    pending: Option<String>,
    busy: bool,
    message: Option<String>,
}

impl AddonsPanel {
    pub fn new(
        service: Result<ManageAddons, String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let mut panel = Self {
            service,
            addons: Vec::new(),
            input: String::new(),
            focus,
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

    // shortcut: campo de texto mínimo (teclas, retroceso y pegar), sin cursor ni IME;
    // pasar a un `EntityInputHandler` como `examples/input.rs` de gpui si hace falta editar.
    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let mods = &keystroke.modifiers;
        match keystroke.key.as_str() {
            "enter" => self.request_add(cx),
            "escape" => self.decline(cx),
            _ if self.pending.is_some() || self.busy => {}
            "backspace" => {
                self.input.pop();
            }
            "v" if mods.control || mods.platform => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.input.push_str(text.trim());
                }
            }
            _ if mods.control || mods.platform => {}
            _ => {
                if let Some(text) = &keystroke.key_char {
                    self.input.push_str(text);
                }
            }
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
                Spot::new(format!("addons/remove/{index}")).in_list(scroll, index),
                cx,
                move |panel, _: &ClickEvent, _, cx| {
                    let url = url.clone();
                    panel.run(cx, move |service| service.remove(&url));
                },
            ))
    }
}

pub(crate) fn button(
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
        .cursor_pointer()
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
        let field = input::field(field, Spot::new("addons/field"), &self.focus);

        let action = match &self.pending {
            Some(_) => input::dialog(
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
            ),
            None => input::clickable(
                button("add", "Agregar addon", theme::selection_fill()),
                Spot::new("addons/add"),
                cx,
                |panel, _: &ClickEvent, _, cx| panel.request_add(cx),
            )
            .into_any_element(),
        };

        let scroll = input::scroll("addon-list", cx);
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
            .on_action(cx.listener(|panel, _: &Back, _, cx| {
                if panel.pending.is_some() {
                    panel.decline(cx);
                } else {
                    cx.propagate();
                }
            }))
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
