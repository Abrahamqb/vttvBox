//! Fila horizontal desplazable con la rueda y con botones para avanzar y retroceder
//! (CA-12.2). Los botones son solo para el ratón: el teclado y el mando se mueven por los
//! elementos de la fila (`Spot::in_list`), que la desplaza hasta mostrarlos.

use crate::theme;
use crate::widgets::button::icon_button;
use crate::widgets::icon;
use gpui::{
    AnyElement, Div, Rgba, ScrollHandle, SharedString, canvas, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, rems,
};

/// Fracción del ancho visible que avanza cada pulsación; deja a la vista parte del último.
const PAGE: f32 = 0.8;

/// `id` único de la pantalla; `scroll` es el mismo que usan los `Spot::in_list` de los hijos.
pub fn scroll_row(
    id: &'static str,
    scroll: &ScrollHandle,
    items: impl IntoIterator<Item = AnyElement>,
) -> Div {
    row(id, scroll, None, items)
}

/// `scroll_row` sobre un fondo `surface`, con el borde difuminado mientras quede algo por ver.
pub fn fading_row(
    id: &'static str,
    scroll: &ScrollHandle,
    surface: Rgba,
    items: impl IntoIterator<Item = AnyElement>,
) -> Div {
    row(id, scroll, Some(surface), items)
}

fn row(
    id: &'static str,
    scroll: &ScrollHandle,
    surface: Option<Rgba>,
    items: impl IntoIterator<Item = AnyElement>,
) -> Div {
    let shown = reach(scroll);
    // Las flechas se superponen a los extremos para no desplazar los elementos. La que no puede
    // mover no se pinta.
    let arrow =
        |data: &'static [u8], name: &'static str, id_end: &str, towards: f32, enabled: bool| {
            enabled.then(|| {
                let scroll = scroll.clone();
                div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .map(|side| {
                        if towards < 0. {
                            side.left_0()
                        } else {
                            side.right_0()
                        }
                    })
                    .child(
                        icon_button(
                            SharedString::from(format!("{id}-{id_end}")),
                            data,
                            name,
                            None,
                            theme::text(),
                        )
                        // Sobre pósteres, sin este velo el icono no llegaría a 3:1 en uno claro. Con
                        // el borde difuminado ya tiene fondo.
                        .when(surface.is_none(), |arrow| arrow.bg(theme::video_glass()))
                        .occlude()
                        .on_click(move |_, window, _| {
                            page(&scroll, towards);
                            window.refresh();
                        }),
                    )
            })
        };
    // El estado de las flechas sale del fotograma anterior; si el diseño o la rueda lo
    // cambian, esta capa pide otro fotograma y se corrige (también en el primero, sin medidas).
    let watch = {
        let scroll = scroll.clone();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                if reach(&scroll) != shown {
                    window.refresh();
                }
            },
        )
        .absolute()
        .size_0()
    };
    // Va bajo las flechas.
    let fade = |surface: Rgba, angle: f32, more: bool| {
        more.then(|| {
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(rems(4.))
                .map(|edge| {
                    if angle < 180. {
                        edge.right_0()
                    } else {
                        edge.left_0()
                    }
                })
                .bg(linear_gradient(
                    angle,
                    linear_color_stop(Rgba { a: 0., ..surface }, 0.),
                    linear_color_stop(surface, 0.5),
                ))
        })
    };
    div()
        .relative()
        .flex()
        .items_center()
        .child(
            div()
                .id(id)
                .track_scroll(scroll)
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                // La rueda vertical es de la página; de lado, Mayús + rueda o el panel táctil.
                .restrict_scroll_to_axis()
                .flex()
                .gap_2()
                .children(items),
        )
        .children(surface.and_then(|surface| fade(surface, 270., shown.0)))
        .children(surface.and_then(|surface| fade(surface, 90., shown.1)))
        .children(arrow(icon::CHEVRON_LEFT, "Anterior", "prev", -1., shown.0))
        .children(arrow(icon::CHEVRON_RIGHT, "Siguiente", "next", 1., shown.1))
        .child(watch)
}

/// Si la fila puede retroceder y si puede avanzar con el tamaño y el desplazamiento actuales.
fn reach(scroll: &ScrollHandle) -> (bool, bool) {
    // Medio píxel de margen: el desplazamiento a un elemento no siempre cae justo en el borde.
    let at = -f32::from(scroll.offset().x);
    (at > 0.5, at < f32::from(scroll.max_offset().x) - 0.5)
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

    /// Tarjetas de 200 px en una fila de 500 px.
    struct Row(ScrollHandle, usize);

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let cards = (0..self.1).map(|_| {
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

    fn row(cx: &mut TestAppContext, cards: usize) -> (ScrollHandle, &mut gpui::VisualTestContext) {
        let scroll = ScrollHandle::new();
        let handle = scroll.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Row(handle, cards));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        (scroll, cx)
    }

    /// Las flechas caen en los extremos de la fila de 500 px.
    const PREV: f32 = 15.;
    const NEXT: f32 = 485.;

    #[gpui::test]
    fn the_arrows_page_the_row_and_stop_at_both_ends(cx: &mut TestAppContext) {
        let (scroll, cx) = row(cx, 10);
        let click = |cx: &mut gpui::VisualTestContext, x: f32| {
            cx.simulate_click(point(px(x), px(20.)), Modifiers::default());
        };
        assert_eq!(offset(&scroll), 0.);

        click(cx, PREV);
        assert_eq!(offset(&scroll), 0., "no retrocede más allá del inicio");

        click(cx, NEXT);
        let one_page = offset(&scroll);
        let visible = f32::from(scroll.bounds().size.width);
        assert!(
            (one_page + visible * PAGE).abs() < 0.01,
            "avanza el 80 % del ancho visible: {one_page} de {visible}"
        );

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
    fn an_arrow_is_disabled_when_the_row_cannot_move_that_way(cx: &mut TestAppContext) {
        let (scroll, _) = row(cx, 10);
        assert_eq!(reach(&scroll), (false, true), "al inicio solo avanza");

        scroll.set_offset(point(px(-100.), px(0.)));
        assert_eq!(reach(&scroll), (true, true), "a mitad va a ambos lados");

        scroll.set_offset(point(-scroll.max_offset().x, px(0.)));
        assert_eq!(reach(&scroll), (true, false), "al final solo retrocede");
    }

    #[gpui::test]
    fn both_arrows_are_disabled_when_everything_fits(cx: &mut TestAppContext) {
        let (scroll, _) = row(cx, 1);
        assert_eq!(reach(&scroll), (false, false));
    }

    #[gpui::test]
    fn only_a_sideways_wheel_moves_the_row(cx: &mut TestAppContext) {
        let (scroll, cx) = row(cx, 10);
        let wheel = |cx: &mut gpui::VisualTestContext, x: f32, y: f32| {
            cx.simulate_event(ScrollEvent {
                position: point(px(250.), px(20.)),
                delta: ScrollDelta::Pixels(point(px(x), px(y))),
                ..ScrollEvent::default()
            });
        };

        wheel(cx, 0., -120.);
        assert_eq!(offset(&scroll), 0., "la rueda vertical es de la página");
        wheel(cx, -120., 0.);
        assert!(offset(&scroll) < 0.);
    }
}
