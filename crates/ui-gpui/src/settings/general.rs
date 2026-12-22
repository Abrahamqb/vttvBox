//! Sección General (HU-10): selector de modo de pantalla, con una vista previa de cada uno.

use crate::input::{self, Spot};
use crate::theme;
use application::DisplayMode;
use gpui::{ClickEvent, Context, Div, FontWeight, Window, div, prelude::*, px};

fn block(w: f32, h: f32) -> Div {
    div().w(px(w)).h(px(h)).rounded_sm().bg(theme::hover())
}

/// Maqueta de la disposición: columna lateral en escritorio, barra arriba en televisión.
fn preview(mode: DisplayMode) -> Div {
    let content = div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .child(block(60., 8.))
        .child(block(110., 30.));
    let frame = div().w(px(190.)).h(px(100.)).p_2().gap_2().bg(theme::bg());
    match mode {
        DisplayMode::Desktop => frame
            .flex()
            .child(div().w(px(10.)).h_full().rounded_full().bg(theme::border()))
            .child(content),
        DisplayMode::Television => frame
            .flex()
            .flex_col()
            .child(div().h(px(10.)).w_full().rounded_full().bg(theme::border()))
            .child(content),
    }
}

/// `choose` recibe el modo elegido, por clic, Enter o mando.
pub fn general<V: 'static>(
    mode: DisplayMode,
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, DisplayMode, &mut Window, &mut Context<V>) + Clone + 'static,
) -> Div {
    let cards = [
        (DisplayMode::Desktop, "desktop", "Escritorio"),
        (DisplayMode::Television, "television", "Televisión"),
    ]
    .map(|(option, key, label)| {
        let on = option == mode;
        let card = div()
            .id(format!("settings-mode-{key}"))
            .p_2()
            .gap_2()
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(if on { theme::accent() } else { theme::border() })
            .bg(if on {
                theme::selection_fill()
            } else {
                theme::surface_color()
            })
            .child(preview(option))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(div().font_weight(FontWeight::BOLD).child(label))
                    .children(
                        on.then(|| div().text_sm().text_color(theme::accent()).child("Activo")),
                    ),
            );
        let card = if on { card } else { theme::pointer(card) };
        let choose = choose.clone();
        input::clickable(
            card,
            Spot::new(format!("settings/mode-{key}")),
            cx,
            move |this, _: &ClickEvent, window, cx| choose(this, option, window, cx),
        )
    });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .child("Modo de pantalla"),
        )
        .child(div().flex().flex_wrap().gap_3().children(cards))
}

/// Interruptor de todo lo del idioma de audio y subtítulos (HU-61).
pub fn languages<V: 'static>(
    on: bool,
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, bool, &mut Context<V>) + Clone + 'static,
) -> Div {
    super::group("Idioma de audio y subtítulos")
        .child(super::switch(
            "settings/languages",
            "Idioma de audio y subtítulos",
            on,
            cx,
            choose,
        ))
        .child(super::note(if on {
            "Cada perfil elige su audio y sus subtítulos. Se cambia al editar el perfil."
        } else {
            "Las fuentes van por semillas y el vídeo empieza con su audio por defecto y sin \
             subtítulos. Lo que eligió cada perfil se conserva."
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    struct Host(DisplayMode);

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mode = self.0;
            input::root(
                div()
                    .size_full()
                    .child(general(mode, cx, |this, to, _, cx| {
                        this.0 = to;
                        cx.notify();
                    })),
                cx,
            )
        }
    }

    /// Cambiar de modo con Enter cambia la disposición sin soltar el foco, en ambos sentidos.
    #[gpui::test]
    fn enter_switches_the_mode_in_both_directions_and_keeps_the_focus(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (host, cx) = cx.add_window_view(|_, _| Host(DisplayMode::Desktop));
        for (key, expected) in [
            ("settings/mode-television", DisplayMode::Television),
            ("settings/mode-desktop", DisplayMode::Desktop),
        ] {
            cx.update(|window, cx| input::focus_for_test(key, window, cx));
            cx.simulate_keystrokes("enter");
            assert_eq!(host.read_with(cx, |h, _| h.0), expected);
            cx.update(|window, cx| assert!(input::is_focused(key, window, cx), "{key}"));
        }
    }
}
