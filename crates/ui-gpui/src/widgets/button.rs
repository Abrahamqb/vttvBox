//! Botones de la interfaz.

use crate::input::Dir;
use crate::widgets::icon::glyph;
use crate::{input, theme};
use gpui::{
    AnyView, App, AvailableSpace, Context, Div, ElementId, FontWeight, Rgba, SharedString,
    Stateful, Svg, Window, accesskit::Role, canvas, div, point, prelude::*, px, rems, svg,
};

/// Aire transparente alrededor de un botón en píldora: el anillo de foco de `input` se pinta por
/// dentro del elemento y en color de texto, así que sin él caería sobre el marfil y no se vería
/// (CA-50.8). Deja tanto hueco como mide el anillo. Quien alinee el botón con un texto lo
/// compensa con un margen negativo de este tamaño.
pub(crate) const RING_ROOM: f32 = 5.;

const GROUP: &str = "pill";

/// Triángulo de reproducir, pintado como máscara con el color del texto.
const PLAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="white"><path d="M6 3l15 9-15 9z"/></svg>"#;

/// Acción principal: píldora marfil con texto oscuro e icono de reproducir. Se envuelve en
/// `input::clickable` como cualquier botón.
pub(crate) fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();
    ringed(
        id,
        label.clone(),
        face()
            .px_8()
            .gap_3()
            .bg(theme::ivory())
            .text_color(theme::on_ivory())
            .group_hover(GROUP, |style| style.bg(theme::ivory_hover()))
            .child(svg().data(PLAY).size_5().text_color(theme::on_ivory()))
            .child(label),
    )
}

/// Acción principal sin icono: píldora marfil (HU-80).
pub(crate) fn ivory_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();
    ringed(
        id,
        label.clone(),
        face()
            .px_8()
            .bg(theme::ivory())
            .text_color(theme::on_ivory())
            .group_hover(GROUP, |style| style.bg(theme::ivory_hover()))
            .child(label),
    )
}

/// Acción secundaria de cristal: píldora con texto.
pub(crate) fn glass_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();
    ringed(id, label.clone(), glass().px_6().child(label))
}

/// Acción secundaria sin texto junto a las píldoras: redonda y sin caja hasta el puntero.
pub(crate) fn round_icon_button(
    id: impl Into<ElementId>,
    data: &'static [u8],
    name: impl Into<SharedString>,
    spot: &str,
) -> Stateful<Div> {
    let face = face()
        .w_12()
        .group_hover(GROUP, |style| style.bg(theme::hover()))
        .child(glyph(data, theme::text()).size_6());
    let name = name.into();
    named(ringed(id, name.clone(), face), name, Some(spot))
}

fn glass() -> Div {
    face()
        .bg(theme::video_glass())
        .border_1()
        .border_color(theme::glass_border())
        .text_color(theme::text())
        .group_hover(GROUP, |style| style.bg(theme::hover()))
}

/// Botón de solo icono: cuadrado de 44 px sin caja en reposo (CA-50.7); el fondo aparece bajo el
/// puntero. `spot` es la clave de su `Spot`, si toma el foco.
pub(crate) fn icon_button(
    id: impl Into<ElementId>,
    data: &'static [u8],
    name: impl Into<SharedString>,
    spot: Option<&str>,
    tint: Rgba,
) -> Stateful<Div> {
    named(theme::pointer(square(id, glyph(data, tint))), name, spot)
}

/// La zona pulsable de un botón de solo icono, con lo que se ve dentro.
pub(crate) fn square(id: impl Into<ElementId>, icon: Svg) -> Stateful<Div> {
    div()
        .id(id)
        .size(rems(2.75))
        .flex_none()
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .child(icon)
}

/// Botón con icono y texto.
pub(crate) fn icon_text_button(
    id: impl Into<ElementId>,
    data: &'static [u8],
    label: impl Into<SharedString>,
    color: Rgba,
    tint: Rgba,
) -> Stateful<Div> {
    let label = label.into();
    theme::pointer(plain_face(id, color))
        .role(Role::Button)
        .aria_label(label.clone())
        .px_3()
        .py_1()
        .flex()
        .items_center()
        .gap_2()
        .text_color(tint)
        .child(glyph(data, tint))
        .child(label)
}

/// Botón que abre una lista y dice qué hay elegido.
pub(crate) fn dropdown(id: impl Into<ElementId>, label: String) -> Stateful<Div> {
    theme::pointer(div().id(id))
        .role(Role::Button)
        .aria_label(label.clone())
        .max_w_full()
        .px_4()
        .py_1()
        .rounded_full()
        .border_1()
        .border_color(theme::glass_border())
        .bg(theme::video_glass())
        .flex()
        .items_center()
        .gap_3()
        .child(div().min_w_0().truncate().child(SharedString::from(label)))
        .child(glyph(super::icon::CHEVRON_DOWN, theme::text()))
}

/// Nombre de un control sin texto: accesible, y visible con el ratón encima o con el foco.
pub(crate) fn named(
    el: Stateful<Div>,
    name: impl Into<SharedString>,
    spot: Option<&str>,
) -> Stateful<Div> {
    let name = name.into();
    el.role(Role::Button)
        .aria_label(name.clone())
        .tooltip(tooltip_of(name.clone(), spot))
        .children(spot.map(|key| focus_hint(key, name, None)))
}

/// El nombre al pasar el ratón.
pub(crate) fn tooltip(name: SharedString) -> impl Fn(&mut Window, &mut App) -> AnyView {
    tooltip_of(name, None)
}

/// `owner` es la clave del `Spot` del control, para saber si un diálogo lo tapa.
fn tooltip_of(
    name: SharedString,
    owner: Option<&str>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static + use<> {
    let owner = owner.map(|key| SharedString::from(key.to_owned()));
    move |_, cx| {
        cx.new(|_| Hint {
            name: name.clone(),
            owner: owner.clone(),
        })
        .into()
    }
}

struct Hint {
    name: SharedString,
    owner: Option<SharedString>,
}

impl Render for Hint {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI no cancela con el clic el aviso que aún esperaba: si ese clic abrió un diálogo
        // encima de su botón, saldría sobre él (CA-56.6).
        if input::behind_dialog(self.owner.as_ref(), window.mouse_position(), cx) {
            return div();
        }
        let selector = self.name.clone();
        hint(self.name.clone()).debug_selector(move || format!("tooltip-{selector}"))
    }
}

/// Aviso con el nombre de un botón, bajo el puntero.
pub(crate) fn hint(name: SharedString) -> Div {
    // El aviso del ratón se pinta fuera de la raíz, que es quien pone la fuente.
    theme::typeface(div())
        .px_2()
        .py_1()
        .rounded_md()
        .bg(theme::surface_2())
        .border_1()
        .border_color(theme::border())
        .text_color(theme::text())
        .text_sm()
        .child(name)
}

/// Encima de cualquier diálogo y por debajo de la pasada que asigna el foco.
const HINT_LAYER: usize = usize::MAX - 1;

/// El mismo nombre mientras `key` tiene el foco, que el aviso de GPUI no cubre. Se pinta aparte:
/// no mueve nada, no lo recorta una lista, no captura clics y no se sale de la ventana. Va
/// debajo del control (o encima si no cabe); con `beside`, a ese lado.
pub(crate) fn focus_hint(
    key: &str,
    name: SharedString,
    beside: Option<Dir>,
) -> impl IntoElement + use<> {
    let key = SharedString::from(key.to_owned());
    hint_while(
        move |window, cx| input::is_focused(&key, window, cx),
        name,
        beside,
    )
}

/// `focus_hint` para un control cuyo foco no lleva `Spot`.
pub(crate) fn hint_while<F: Fn(&mut Window, &mut App) -> bool + 'static>(
    focused: F,
    name: SharedString,
    beside: Option<Dir>,
) -> impl IntoElement + use<F> {
    canvas(
        move |bounds, window, cx| {
            if !input::ring_visible(cx) || !focused(window, cx) {
                return;
            }
            let selector = name.clone();
            let view = window.viewport_size();
            let gap = px(4.);
            // Un título largo se parte en líneas en vez de salirse de la ventana.
            let mut hint = hint(name)
                .max_w(view.width - gap * 2.)
                .debug_selector(move || format!("hint-{selector}"))
                .into_any_element();
            let size = hint.layout_as_root(AvailableSpace::min_size(), window, cx);
            let middle = bounds.center().y - size.height / 2.;
            let at = if beside == Some(Dir::Right) {
                point(bounds.right() + gap, middle)
            } else if beside == Some(Dir::Left) {
                point(bounds.left() - gap - size.width, middle)
            } else {
                let below = bounds.bottom() + gap;
                let y = if below + size.height <= view.height {
                    below
                } else {
                    bounds.top() - gap - size.height
                };
                point(bounds.center().x - size.width / 2., y)
            };
            let at = point(
                at.x.min(view.width - size.width - gap).max(gap),
                at.y.min(view.height - size.height - gap).max(gap),
            );
            window.defer_draw(hint, at, HINT_LAYER, None);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Lo que se ve de un botón en píldora, de 48 px de alto (en rem: crece en televisión).
fn face() -> Div {
    div()
        .h_12()
        .text_lg()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .font_weight(FontWeight::SEMIBOLD)
}

/// Elemento enfocable de un botón en píldora: `face` más el aire del anillo. `name` es lo que oye
/// un lector de pantalla.
fn ringed(id: impl Into<ElementId>, name: SharedString, face: Div) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .flex_none()
        .p(px(RING_ROOM))
        .rounded_full()
        .cursor_pointer()
        .group(GROUP)
        .child(face)
}

/// Botón con texto, con el cursor de enlace.
pub(crate) fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    color: gpui::Rgba,
) -> gpui::Stateful<gpui::Div> {
    theme::pointer(plain_button(id, label, color))
}

/// Botón sin puntero ni resaltado: el aspecto de uno que no se puede pulsar.
pub(crate) fn plain_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    color: gpui::Rgba,
) -> gpui::Stateful<gpui::Div> {
    let label = label.into();
    plain_face(id, color)
        .role(Role::Button)
        .aria_label(label.clone())
        .px_4()
        .py_1()
        .child(label)
}

/// La acción que confirma un formulario o un diálogo: marfil, como la principal de una ficha
/// (AD-118). El aire del anillo de foco se descuenta para alinearla con los demás botones.
pub(crate) fn confirm_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();
    let face = div()
        .px_4()
        .py_1()
        .rounded_full()
        .border_1()
        .border_color(theme::ivory())
        .bg(theme::ivory())
        .text_color(theme::on_ivory())
        .group_hover(GROUP, |style| style.bg(theme::ivory_hover()))
        .child(label.clone());
    ringed(id, label, face).m(px(-RING_ROOM))
}

fn plain_face(id: impl Into<ElementId>, color: Rgba) -> Stateful<Div> {
    div()
        .id(id)
        .rounded_full()
        .bg(color)
        .border_1()
        .border_color(theme::border())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Spot;
    use crate::input::actions::MoveLeft;
    use crate::widgets::icon;
    use gpui::{Modifiers, TestAppContext, size};

    const LONG: &str = "Quitar Un título larguísimo que no cabe en una sola línea de la ventana · T1 E2 de Continuar viendo";

    /// Un botón de solo icono pegado a la esquina inferior derecha.
    struct Corner;

    impl Render for Corner {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let button = icon_button("b", icon::TRASH, LONG, Some("b"), theme::text());
            let button = input::clickable(button, Spot::new("b").initial(), cx, |_, _, _, _| {});
            input::root(
                div()
                    .size_full()
                    .flex()
                    .justify_end()
                    .items_end()
                    .child(button),
                cx,
            )
        }
    }

    /// Un botón de solo icono que abre un diálogo vacío encima de sí mismo.
    struct Opener;

    impl Render for Opener {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let button = icon_button("o", icon::PLUS, "Abrir", Some("o"), theme::text());
            let button = input::clickable(button, Spot::new("o"), cx, |_, _, _, cx| {
                input::open_dialog("d", cx);
                cx.notify();
            });
            let open = input::last_dialog(cx).is_some();
            let dialog = open.then(|| {
                let close = icon_button("c", icon::CLOSE, "Cerrar", None, theme::text());
                let close =
                    input::clickable(close, Spot::new("c").in_dialog("d"), cx, |_, _, _, _| {});
                // Justo encima del botón que abrió el diálogo, como una fila del panel.
                let row = div().id("u").size(rems(2.75));
                let row = input::clickable(row, Spot::new("u").in_dialog("d"), cx, |_, _, _, _| {});
                let overlay = div().absolute().size_full().flex().justify_between();
                input::dialog("d", overlay.child(row).child(close), cx)
            });
            input::root(div().size_full().child(button).children(dialog), cx)
        }
    }

    /// CA-56.6: el clic llega antes que el aviso, que GPUI no cancela.
    #[gpui::test]
    fn a_name_does_not_show_over_the_dialog_its_button_opened(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Opener);
        cx.run_until_parked();
        let at = cx.update(|_, cx| input::center_for_test("o", cx));
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.simulate_click(at, Modifiers::default());
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("d")));
        assert!(cx.debug_bounds("tooltip-Abrir").is_none());

        // El de un control del propio diálogo sí sale.
        let close = cx.update(|_, cx| input::center_for_test("c", cx));
        cx.simulate_mouse_move(close, None, Modifiers::default());
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        assert!(cx.debug_bounds("tooltip-Cerrar").is_some());
    }

    #[gpui::test]
    fn a_long_name_stays_inside_the_window_without_becoming_a_column(cx: &mut TestAppContext) {
        let selector: &'static str = format!("hint-{LONG}").leak();
        let (_, cx) = cx.add_window_view(|_, _| Corner);
        for width in [1600., 320.] {
            cx.simulate_resize(size(px(width), px(400.)));
            cx.run_until_parked();
            let hint = cx.debug_bounds(selector).expect("el nombre");
            assert!(
                hint.left() >= px(0.) && hint.right() <= px(width),
                "{hint:?}"
            );
            assert!(
                hint.top() >= px(0.) && hint.bottom() <= px(400.),
                "{hint:?}"
            );
            assert!(hint.size.width > px(width / 4.), "{hint:?}");
        }
        // CA-50.8: el nombre se va con el ratón y vuelve con una acción como la del mando.
        for x in [10., 20.] {
            cx.simulate_mouse_move(point(px(x), px(10.)), None, Modifiers::default());
        }
        cx.run_until_parked();
        assert!(cx.debug_bounds(selector).is_none());
        cx.dispatch_action(MoveLeft);
        cx.run_until_parked();
        assert!(cx.debug_bounds(selector).is_some());
    }
}
