//! Fila horizontal desplazable con la rueda y con botones para avanzar y retroceder
//! (CA-12.2). Los botones son solo para el ratón: el teclado y el mando se mueven por los
//! elementos de la fila (`Spot::in_list`), que la desplaza hasta mostrarlos.

use crate::addons_panel::button;
use crate::theme;
use gpui::{AnyElement, Div, ScrollHandle, SharedString, div, point, prelude::*, px};

/// Fracción del ancho visible que avanza cada pulsación; deja a la vista parte del último.
const PAGE: f32 = 0.8;

/// `id` único de la pantalla; `scroll` es el mismo que usan los `Spot::in_list` de los hijos.
pub fn scroll_row(
    id: &'static str,
    scroll: &ScrollHandle,
    items: impl IntoIterator<Item = AnyElement>,
) -> Div {
    let arrow = |label: &'static str, name: &str, towards: f32| {
        let scroll = scroll.clone();
        button(
            SharedString::from(format!("{id}-{name}")),
            label,
            theme::surface_2(),
        )
        .on_click(move |_, window, _| {
            page(&scroll, towards);
            window.refresh();
        })
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(arrow("‹", "prev", -1.))
        .child(
            div()
                .id(id)
                .track_scroll(scroll)
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                .flex()
                .gap_2()
                .children(items),
        )
        .child(arrow("›", "next", 1.))
}

/// Mueve la fila una página hacia `towards` (1 avanza, -1 retrocede) sin salirse de sus límites.
fn page(scroll: &ScrollHandle, towards: f32) {
    let at = scroll.offset();
    let step = f32::from(scroll.bounds().size.width) * PAGE * towards;
    let x = (f32::from(at.x) - step).clamp(-f32::from(scroll.max_offset().x), 0.);
    scroll.set_offset(point(px(x), at.y));
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Modifiers, ScrollDelta, ScrollEvent, TestAppContext, Window, point};

    /// Diez tarjetas de 200 px en una fila de 500 px.
    struct Row(ScrollHandle);

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let cards = (0..10).map(|_| {
                div()
                    .w(px(200.))
                    .h(px(40.))
                    .flex_shrink_0()
                    .into_any_element()
            });
            div()
                .w(px(500.))
                .child(scroll_row("test-row", &self.0, cards))
        }
    }

    fn offset(scroll: &ScrollHandle) -> f32 {
        f32::from(scroll.offset().x)
    }

    fn row(cx: &mut TestAppContext) -> (ScrollHandle, &mut gpui::VisualTestContext) {
        let scroll = ScrollHandle::new();
        let handle = scroll.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Row(handle));
        cx.update(|window, _| window.refresh());
        (scroll, cx)
    }

    /// Las flechas caen en los extremos de la fila de 500 px.
    const PREV: f32 = 15.;
    const NEXT: f32 = 485.;

    #[gpui::test]
    fn the_arrows_page_the_row_and_stop_at_both_ends(cx: &mut TestAppContext) {
        let (scroll, cx) = row(cx);
        let click = |cx: &mut gpui::VisualTestContext, x: f32| {
            cx.simulate_click(point(px(x), px(20.)), Modifiers::default());
        };
        assert_eq!(offset(&scroll), 0.);

        click(cx, PREV);
        assert_eq!(offset(&scroll), 0., "no retrocede más allá del inicio");

        click(cx, NEXT);
        assert!(offset(&scroll) < 0., "avanza una página");
        let one_page = offset(&scroll);

        click(cx, PREV);
        assert_eq!(offset(&scroll), 0., "retrocede lo que avanzó");

        for _ in 0..10 {
            click(cx, NEXT);
        }
        let end = -f32::from(scroll.max_offset().x);
        assert_eq!(offset(&scroll), end, "se detiene en el último elemento");
        assert!(end < one_page);
    }

    #[gpui::test]
    fn the_wheel_scrolls_the_row_sideways(cx: &mut TestAppContext) {
        let (scroll, cx) = row(cx);

        cx.simulate_event(ScrollEvent {
            position: point(px(250.), px(20.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-120.))),
            ..ScrollEvent::default()
        });

        assert!(offset(&scroll) < 0.);
    }
}
