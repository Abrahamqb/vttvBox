//! Acerca de: el icono, el nombre y la versión de la aplicación (AD-117).

use crate::input::{self, Spot};
use crate::theme;
use gpui::{
    ClickEvent, Context, Div, FontWeight, Global, Image, ImageFormat, accesskit::Role, div, img,
    prelude::*, rems,
};
use std::sync::{Arc, LazyLock};

macro_rules! face {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../../assets/icons/mango/",
            $name,
            "/redondo/192.png"
        ))
        .as_slice()
    };
}

/// Las caras de la mascota; la primera es la del icono de la aplicación.
static FACES: LazyLock<[Arc<Image>; 4]> = LazyLock::new(|| {
    [
        face!("original"),
        face!("amor"),
        face!("estrella"),
        face!("traviesa"),
    ]
    .map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec())))
});

static TMDB: LazyLock<Arc<Image>> = LazyLock::new(|| {
    let svg = include_bytes!("../../assets/tmdb.svg").to_vec();
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg))
});

/// Logotipo que exigen los términos de TMDB, sin modificar (AD-168).
pub(super) fn tmdb_logo() -> Div {
    // Proporción del archivo: 489 × 35,4.
    div()
        .debug_selector(|| "tmdb-logo".into())
        .child(img(TMDB.clone()).w(rems(14.)).h(rems(1.014)))
}

/// La cara que se ve, mientras la aplicación siga abierta.
#[derive(Default)]
struct Face(usize);

impl Global for Face {}

pub(super) fn brand<V: 'static>(cx: &mut Context<V>) -> Div {
    let face = cx.default_global::<Face>().0;
    let icon = input::clickable(
        div()
            .id("about-icon")
            .role(Role::Button)
            .aria_label("Cambiar la cara del icono")
            .flex_none()
            .p_1()
            .rounded(rems(1.5))
            .cursor_pointer()
            .hover(|icon| icon.bg(theme::hover()))
            .debug_selector(move || format!("about-face-{face}"))
            .child(img(FACES[face].clone()).size(rems(4.5))),
        Spot::new("settings/about-icon"),
        cx,
        |_, _: &ClickEvent, _, cx| {
            let face = cx.default_global::<Face>();
            face.0 = (face.0 + 1) % FACES.len();
            cx.notify();
        },
    );
    div()
        .flex()
        .items_center()
        .gap_4()
        // El aire del anillo de foco no saca el icono de su columna.
        .ml(rems(-0.25))
        .child(icon)
        .child(
            div()
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .child("vttvBox"),
                )
                .child(super::note(concat!("Versión ", env!("CARGO_PKG_VERSION")))),
        )
}
