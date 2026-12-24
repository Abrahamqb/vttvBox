//! Formulario de nombre compartido por la biblioteca y «Agregar a».

use crate::input::{self, Spot, actions::GoBack};
use crate::theme;
use crate::widgets::{
    button::{button, confirm_button},
    text_field::{Submit, TextField},
};
use gpui::{AnyElement, Context, Div, Entity, FontWeight, accesskit::Role, div, prelude::*, rems};

/// Formulario del nombre de una colección.
pub(crate) struct CollectionName {
    field: Entity<TextField>,
    /// Por qué no se aceptó el nombre.
    pub error: Option<String>,
}

impl CollectionName {
    /// Crea el formulario con `name` escrito. `submit` se llama al pulsar Intro.
    pub fn new<V: 'static>(
        dialog: &'static str,
        name: &str,
        submit: impl Fn(&mut V, &mut Context<V>) + 'static,
        cx: &mut Context<V>,
    ) -> Self {
        let field = cx.new(|cx| {
            let mut field = TextField::new("collection-name/field", "Nombre", cx);
            field.dialog = Some(dialog);
            field.initial = true;
            field.set_text(name, cx);
            field
        });
        cx.subscribe(&field, move |view, _, _: &Submit, cx| submit(view, cx))
            .detach();
        Self { field, error: None }
    }

    /// Texto escrito.
    pub fn name<'a>(&self, cx: &'a gpui::App) -> &'a str {
        self.field.read(cx).text()
    }

    /// Dibuja el formulario con sus botones de guardar y cancelar.
    pub fn render<V: 'static>(
        &self,
        dialog: &'static str,
        title: &'static str,
        submit: impl Fn(&mut V, &mut Context<V>) + 'static,
        cancel: impl Fn(&mut V, &mut Context<V>) + Copy + 'static,
        cx: &mut Context<V>,
    ) -> AnyElement {
        modal(
            dialog,
            title.into(),
            self.field.clone().into_any_element(),
            "Guardar",
            false,
            self.error.as_deref(),
            submit,
            cancel,
            cx,
        )
    }
}

// Marco de todos los diálogos centrados: mismo velo, ancho, relleno y botones (CA-57.10).

/// Velo que centra su tarjeta sobre lo que haya detrás.
pub(crate) fn scrim() -> Div {
    div()
        .debug_selector(|| "dialog-scrim".into())
        .absolute()
        .inset_0()
        .px_4()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::scrim())
}

/// Tarjeta de un diálogo pequeño.
pub(crate) fn card() -> Div {
    div()
        .w_full()
        .max_w(rems(28.))
        .p_5()
        .rounded_lg()
        // Opaco: detrás hay texto, y a través del cristal se leía encima del formulario.
        .bg(gpui::Rgba {
            a: 1.,
            ..theme::glass_panel()
        })
        .text_color(theme::text())
        .border_1()
        .border_color(theme::border())
        .flex()
        .flex_col()
        .gap_3()
}

/// Botones al borde derecho: «Cancelar» primero y la acción principal al final.
pub(crate) fn actions() -> Div {
    div()
        .debug_selector(|| "dialog-actions".into())
        .flex()
        .flex_wrap()
        .justify_end()
        .gap_2()
}

/// Diálogo con un botón de confirmar y otro de cancelar. `deletes` marca los que borran.
#[allow(clippy::too_many_arguments)]
pub(crate) fn modal<V: 'static>(
    dialog: &'static str,
    title: String,
    body: AnyElement,
    label: &'static str,
    deletes: bool,
    error: Option<&str>,
    submit: impl Fn(&mut V, &mut Context<V>) + 'static,
    cancel: impl Fn(&mut V, &mut Context<V>) + Copy + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    let cancel_button = input::clickable(
        button("collection-cancel", "Cancelar", theme::surface_2()).role(Role::Button),
        Spot::new("collection-dialog/cancel")
            .in_dialog(dialog)
            .initial(),
        cx,
        move |view, _, _, cx| cancel(view, cx),
    );
    let submit_button = input::clickable(
        if deletes {
            button("collection-submit", label, theme::surface_2()).text_color(theme::error())
        } else {
            confirm_button("collection-submit", label)
        }
        .role(Role::Button),
        Spot::new("collection-dialog/submit").in_dialog(dialog),
        cx,
        move |view, _, _, cx| submit(view, cx),
    );
    input::dialog(
        dialog,
        scrim()
            .on_action(cx.listener(move |view, _: &GoBack, _, cx| cancel(view, cx)))
            .child(
                card()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(body)
                    .children(error.map(|error| {
                        div()
                            .debug_selector(|| format!("collection-name-error:{error}"))
                            .text_color(theme::error())
                            .child(error.to_owned())
                    }))
                    .child(actions().child(cancel_button).child(submit_button)),
            ),
        cx,
    )
}
