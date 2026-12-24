//! Sección General (HU-10): selector de modo de pantalla, con una vista previa de cada uno.

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::RING_ROOM;
use crate::widgets::selectable::chip;
use application::{DisplayMode, NavPlace};
use gpui::{
    App, ClickEvent, Context, Div, FontWeight, Window,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
    px,
};

/// Maqueta de la disposición: es la misma en los dos modos, y en Televisión todo es más grande.
fn preview(mode: DisplayMode, cx: &App) -> Div {
    let size = match mode {
        DisplayMode::Desktop => 1.,
        DisplayMode::Television => 1.5,
    };
    let block = |w: f32, h: f32| {
        div()
            .flex_none()
            .w(px(w * size))
            .h(px(h * size))
            .rounded_sm()
            .bg(theme::hover())
    };
    let place = theme::nav(cx);
    let pill = |w, h| block(w, h).rounded_full().bg(theme::border());
    let name = match mode {
        DisplayMode::Desktop => "desktop",
        DisplayMode::Television => "television",
    };
    let bar = match place {
        NavPlace::Top => div()
            .flex()
            .justify_between()
            .child(block(8., 8.))
            .child(pill(48., 8.)),
        _ => div()
            .absolute()
            .top_0()
            .bottom_0()
            .map(|bar| match place {
                NavPlace::Left => bar.left_2(),
                _ => bar.right_2(),
            })
            .flex()
            .items_center()
            .child(pill(8., 48.).debug_selector(move || format!("preview-{name}-bar"))),
    };
    let margin = px(8. + 13. * size);
    // Solo las tarjetas que caben enteras: las demás pasarían por encima de la barra lateral.
    let room = match place {
        NavPlace::Top => px(190. - 16.),
        NavPlace::Left | NavPlace::Right => px(190. - 8.) - margin,
    };
    let (card, gap) = (px(24. * size), px(5. * size));
    let cards = (0..6u8).take_while(|&n| (card + gap) * f32::from(n) + card <= room);
    div()
        .relative()
        .w(px(190.))
        .h(px(100.))
        // En píxeles, como el resto de la maqueta.
        .p(px(8.))
        .when(place == NavPlace::Left, |page| page.pl(margin))
        .when(place == NavPlace::Right, |page| page.pr(margin))
        .flex()
        .flex_col()
        .gap(px(8. * size))
        .overflow_hidden()
        .bg(theme::bg())
        .child(bar)
        .child(block(50., 7.))
        .child(div().flex().gap(gap).children(
            cards.map(|n| block(24., 34.).debug_selector(move || format!("preview-{name}-{n}"))),
        ))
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
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .p_2()
            .gap_2()
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(if on { theme::ivory() } else { theme::border() })
            .bg(theme::surface_color())
            .child(preview(option, cx))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(div().font_weight(FontWeight::BOLD).child(label))
                    .children(
                        on.then(|| div().text_sm().text_color(theme::ivory()).child("Activo")),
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

/// Dónde va la barra de navegación (HU-73).
pub fn nav_place<V: 'static>(
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, NavPlace, &mut Context<V>) + Clone + 'static,
) -> Div {
    let chosen = theme::nav(cx);
    let choices = [
        (NavPlace::Top, "settings/nav-top", "Arriba"),
        (NavPlace::Left, "settings/nav-left", "Izquierda"),
        (NavPlace::Right, "settings/nav-right", "Derecha"),
    ]
    .map(|(place, key, label)| {
        let choose = choose.clone();
        input::clickable(
            chip(key, label.into(), place == chosen),
            Spot::new(key),
            cx,
            move |this, _: &ClickEvent, _, cx| choose(this, place, cx),
        )
    });
    super::group("Barra de navegación")
        .child(
            div()
                .flex()
                .flex_wrap()
                .ml(px(-RING_ROOM))
                .children(choices),
        )
        .child(super::note(
            "A los lados es vertical y solo muestra los iconos.",
        ))
}

/// Interruptor de todo lo del idioma de audio y subtítulos (HU-61).
pub fn languages<V: 'static>(
    on: bool,
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, bool, &mut Context<V>) + Clone + 'static,
) -> Div {
    let name = "Idioma de audio y subtítulos";
    let title = div().font_weight(FontWeight::BOLD).child(name);
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(super::switch(
            "settings/languages",
            name,
            title,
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

/// Interruptor del botón «Omitir intro» (HU-102).
pub fn skip_intros<V: 'static>(
    on: bool,
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, bool, &mut Context<V>) + Clone + 'static,
) -> Div {
    let name = "Omitir intros";
    let title = div().font_weight(FontWeight::BOLD).child(name);
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(super::switch(
            "settings/skip-intros",
            name,
            title,
            on,
            cx,
            choose,
        ))
        .child(super::note(
            "Durante la intro sale un botón para saltarla. Los tiempos son de TheIntroDB \
             (theintrodb.org), que recibe qué película o episodio ves.",
        ))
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

    /// HU-73: con la barra a un lado, las tarjetas de muestra le dejan sitio.
    #[gpui::test]
    fn the_preview_cards_leave_room_for_a_side_bar(cx: &mut TestAppContext) {
        for place in [NavPlace::Left, NavPlace::Right] {
            cx.update(|cx| cx.set_global(theme::Nav(place)));
            let (_, cx) = cx.add_window_view(|_, _| Host(DisplayMode::Desktop));
            for (bar, cards) in [
                (
                    "preview-desktop-bar",
                    [
                        "preview-desktop-0",
                        "preview-desktop-1",
                        "preview-desktop-2",
                        "preview-desktop-3",
                        "preview-desktop-4",
                        "preview-desktop-5",
                    ],
                ),
                (
                    "preview-television-bar",
                    [
                        "preview-television-0",
                        "preview-television-1",
                        "preview-television-2",
                        "preview-television-3",
                        "preview-television-4",
                        "preview-television-5",
                    ],
                ),
            ] {
                let bar = cx.debug_bounds(bar).expect("la barra");
                let cards: Vec<_> = cards
                    .into_iter()
                    .filter_map(|c| cx.debug_bounds(c))
                    .collect();
                assert!(!cards.is_empty());
                for card in cards {
                    // La maqueta mide 190 px; fuera de ella la tarjeta también saldría cortada.
                    let clear = match place {
                        NavPlace::Left => {
                            card.left() >= bar.right() && card.right() <= bar.left() + px(174.)
                        }
                        _ => card.right() <= bar.left(),
                    };
                    assert!(clear, "{place:?}: {card:?} sobre {bar:?}");
                }
            }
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
