//! Panel lateral para elegir (AD-90, AD-96): «Elegir fuente», «Temporadas» y «Agregar a».

use crate::input::{self, Spot, actions::GoBack};
use crate::theme;
use crate::widgets::button::icon_button;
use crate::widgets::help::{Button, help};
use crate::widgets::icon;
use gpui::{
    AnyElement, App, Context, Div, FontWeight, ScrollHandle, Stateful, Window, anchored, canvas,
    div, linear_color_stop, linear_gradient, point, prelude::*, px, rems,
};

/// Panel lateral con título, botón de cerrar y contenido.
pub(crate) struct SidePanel {
    /// Nombre del diálogo.
    pub dialog: &'static str,
    /// Título de la obra, en pequeño sobre el del panel; vacío si no va de ninguna.
    pub subject: String,
    /// Título del panel.
    pub title: &'static str,
    /// Clave de foco del botón de cerrar.
    pub close_key: &'static str,
    /// Aviso detrás del nombre de la obra, en su línea: no mueve nada.
    pub note: Option<&'static str>,
}

impl SidePanel {
    /// `close` atiende el botón, Esc o el mando y el clic en el velo.
    pub fn render<V: 'static>(
        self,
        body: Vec<AnyElement>,
        close: impl Fn(&mut V, &mut Context<V>) + Copy + 'static,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let dialog = self.dialog;
        // Sin nombre al enfocarla: bajo la X parecería un segundo botón de cerrar. El foco de
        // partida lo pone el cuerpo; si no hay nada que enfocar, cae aquí.
        let button = input::clickable(
            icon_button(self.close_key, icon::CLOSE, "Cerrar", None, theme::text()),
            Spot::new(self.close_key).in_dialog(dialog),
            cx,
            move |view, _, _, cx| close(view, cx),
        );
        let on_back = cx.listener(move |view, _: &GoBack, _, cx| close(view, cx));
        let outside = div()
            .id("side-panel-scrim")
            .debug_selector(move || format!("{dialog}-scrim"))
            .absolute()
            .inset_0()
            .on_click(cx.listener(move |view, _, _, cx| {
                if input::top_dialog(cx) == Some(dialog) {
                    close(view, cx);
                }
            }));
        let header = div()
            .flex()
            .flex_shrink_0()
            .items_start()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .children((!self.subject.is_empty()).then(|| {
                        div()
                            .flex()
                            .gap_3()
                            .text_sm()
                            .text_color(theme::text_secondary())
                            .child(div().min_w_0().truncate().child(self.subject))
                            .children(self.note.map(|note| {
                                div()
                                    .debug_selector(move || format!("{dialog}-more"))
                                    .flex_none()
                                    .child(note)
                            }))
                    }))
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title),
                    ),
            )
            .child(button);
        // Con el ratón no hay pie ni hueco: la lista crece por abajo y ninguna fila se mueve.
        let footer = input::help_state(cx).1.then(|| {
            div()
                .mt_auto()
                .flex()
                .flex_wrap()
                .flex_shrink_0()
                .gap_x_5()
                .gap_y_2()
                .border_t_1()
                .border_color(theme::border())
                .pt_2()
                .text_sm()
                .text_color(theme::text_secondary())
                .child(hint(Button::Navigate, "Navegar", cx))
                .child(hint(Button::Choose, "Elegir", cx))
                .child(hint(Button::Back, "Cerrar", cx))
        });
        let panel = div()
            .debug_selector(move || format!("{dialog}-panel"))
            // Un clic dentro no llega al velo.
            .occlude()
            .w(rems(32.5))
            .max_w_full()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(theme::surface_color())
            .text_color(theme::text())
            .border_l_1()
            .border_color(theme::border())
            .child(header)
            .children(body)
            .children(footer);
        input::dialog(
            dialog,
            div()
                .absolute()
                .inset_0()
                .flex()
                .justify_end()
                .bg(theme::scrim())
                .on_action(on_back)
                .child(outside)
                .child(panel),
            cx,
        )
    }
}

/// Una entrada del pie: la tecla o el botón y lo que hace.
fn hint(button: Button, label: &'static str, cx: &mut App) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(help(button, cx))
        .child(label)
}

/// La lista del panel, con el borde de abajo difuminado mientras quede algo por ver (CA-56.4).
/// `list` ya lleva `overflow_y_scroll` y `track_scroll(scroll)`.
pub(crate) fn fading_list(scroll: &ScrollHandle, list: Stateful<Div>, cx: &mut App) -> Div {
    let more = |scroll: &ScrollHandle| scroll.max_offset().y + scroll.offset().y > px(1.);
    let shown = more(scroll);
    let surface = theme::surface_color();
    // Con teclado o mando la fila enfocada queda en este borde: solo se difumina su margen.
    let height = if input::help_state(cx).1 { 0.5 } else { 1.5 };
    // Las medidas salen del fotograma anterior: si cambian, se pide otro.
    let watch = {
        let scroll = scroll.clone();
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                if more(&scroll) != shown {
                    window.refresh();
                }
            },
        )
    };
    div()
        .relative()
        .flex()
        .flex_col()
        .min_h_0()
        .child(list.min_h_0())
        .children(shown.then(|| {
            div()
                .debug_selector(|| "list-more".into())
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(rems(height))
                .bg(linear_gradient(
                    0.,
                    linear_color_stop(surface, 0.),
                    linear_color_stop(gpui::Rgba { a: 0., ..surface }, 1.),
                ))
        }))
        .child(watch.absolute().size_0())
}

/// Para lo que flota desde dentro de una página con márgenes o desplazamiento: se ancla a la
/// ventana para taparla entera, y fuera del flujo, para no empujar la página.
pub(crate) fn over_window(view: Div, window: &Window) -> Div {
    let size = window.viewport_size();
    div().absolute().child(
        anchored().position(point(px(0.), px(0.))).child(
            div()
                .relative()
                .w(size.width)
                .h(size.height)
                .occlude()
                .child(view),
        ),
    )
}
