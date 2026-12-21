//! Barra lateral flotante y compacta de escritorio (HU-09, diseno.md): un icono por destino,
//! el activo con relleno sólido. Sin expandir: la versión de 208 px no tiene historia aún.

use super::Destination;
use crate::input::{self, Spot};
use crate::theme;
use gpui::{ClickEvent, Context, Div, Window, div, prelude::*, px, svg};

/// Nombre accesible al pasar el ratón o enfocar con el puntero (CA-09.1).
struct Hint(&'static str);

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(theme::surface_2())
            .border_1()
            .border_color(theme::border())
            .text_color(theme::text())
            .text_sm()
            .child(self.0)
    }
}

/// Iconos de línea (Lucide, ISC). GPUI los pinta como máscara con el color del texto.
fn icon(destination: Destination) -> &'static [u8] {
    macro_rules! lucide {
        ($body:literal) => {
            concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</svg>"
            )
            .as_bytes()
        };
    }
    match destination {
        Destination::Home => lucide!(
            r#"<path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/><path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#
        ),
        Destination::Search => {
            lucide!(r#"<path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/>"#)
        }
        Destination::Movies => lucide!(
            r#"<path d="M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3Z"/><path d="m6.2 5.3 3.1 3.9"/><path d="m12.4 3.4 3.1 4"/><path d="M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>"#
        ),
        Destination::Series => lucide!(
            r#"<rect width="20" height="15" x="2" y="7" rx="2" ry="2"/><polyline points="17 2 12 7 7 2"/>"#
        ),
        Destination::Library => {
            lucide!(r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z"/>"#)
        }
        Destination::Settings => lucide!(
            r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#
        ),
    }
}

/// La barra con los seis destinos. `select` recibe el elegido, por clic, Enter o mando.
pub fn sidebar<V: 'static>(
    active: Destination,
    cx: &mut Context<V>,
    select: impl Fn(&mut V, Destination, &mut Window, &mut Context<V>) + Clone + 'static,
) -> Div {
    let items = Destination::ALL.map(|destination| {
        let on = destination == active;
        let name = destination.label();
        let item = div()
            .id(destination.key())
            .size(px(44.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .tooltip(move |_, cx| cx.new(|_| Hint(name)).into())
            .when(on, |el| el.bg(theme::accent()))
            .child(
                svg()
                    .data(icon(destination))
                    .size(px(22.))
                    .text_color(if on { theme::bg() } else { theme::text() }),
            );
        // El activo conserva su relleno al pasar el ratón.
        let item = if on { item } else { theme::pointer(item) };
        let select = select.clone();
        input::clickable(
            item,
            Spot::new(format!("shell/{}", destination.key())),
            cx,
            move |this, _: &ClickEvent, window, cx| select(this, destination, window, cx),
        )
    });
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .p_2()
        .rounded_full()
        .bg(theme::surface_color())
        .border_1()
        .border_color(theme::border())
        .children(items)
}
