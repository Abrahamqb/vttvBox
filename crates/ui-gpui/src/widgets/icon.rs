//! Iconos de línea (Lucide, ISC). GPUI los pinta como máscara con el color del texto.

macro_rules! lucide {
    ($body:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
        .as_bytes()
    };
}
pub(crate) use lucide;

/// Un icono de 20 px (en rem: crece en televisión) pintado con `tint`.
pub(crate) fn glyph(data: &'static [u8], tint: gpui::Rgba) -> gpui::Svg {
    use gpui::prelude::*;
    gpui::svg().data(data).size_5().flex_none().text_color(tint)
}

pub(crate) const PAUSE: &[u8] = lucide!(
    r#"<rect width="5" height="18" x="14" y="3" rx="1"/><rect width="5" height="18" x="5" y="3" rx="1"/>"#
);
pub(crate) const PLAY: &[u8] = lucide!(
    r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>"#
);
pub(crate) const ROTATE_CCW: &[u8] =
    lucide!(r#"<path d="M3 12a9 9 0 1 0 9-9a9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#);
pub(crate) const ROTATE_CW: &[u8] = lucide!(
    r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>"#
);
pub(crate) const VOLUME: &[u8] = lucide!(
    r#"<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298zM16 9a5 5 0 0 1 0 6m3.364 3.364a9 9 0 0 0 0-12.728"/>"#
);
/// Micrófono: la fuente está doblada (CA-66.10).
pub(crate) const MIC: &[u8] = lucide!(
    r#"<path d="M12 19v3m7-12v2a7 7 0 0 1-14 0v-2"/><rect width="6" height="13" x="9" y="2" rx="3"/>"#
);
/// Altavoz con lupa: comprobar el idioma, que no parezca una descarga (CA-65.2).
pub(crate) const VOLUME_SEARCH: &[u8] = lucide!(
    r#"<path d="M10 4.702a.705.705 0 0 0-1.203-.498L5.413 7.587A1.4 1.4 0 0 1 4.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h1.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 10 19.298z"/><circle cx="17" cy="11" r="4"/><path d="m20 14 2.5 2.5"/>"#
);
pub(crate) const VOLUME_OFF: &[u8] = lucide!(
    r#"<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298zM22 9l-6 6m0-6l6 6"/>"#
);
pub(crate) const MAXIMIZE: &[u8] = lucide!(
    r#"<path d="M8 3H5a2 2 0 0 0-2 2v3m18 0V5a2 2 0 0 0-2-2h-3M3 16v3a2 2 0 0 0 2 2h3m8 0h3a2 2 0 0 0 2-2v-3"/>"#
);
pub(crate) const MINIMIZE: &[u8] = lucide!(
    r#"<path d="M8 3v3a2 2 0 0 1-2 2H3m18 0h-3a2 2 0 0 1-2-2V3M3 16h3a2 2 0 0 1 2 2v3m8 0v-3a2 2 0 0 1 2-2h3"/>"#
);
pub(crate) const CAPTIONS: &[u8] = lucide!(
    r#"<rect width="18" height="14" x="3" y="5" rx="2" ry="2"/><path d="M7 15h4m4 0h2M7 11h2m4 0h4"/>"#
);
pub(crate) const ARROW_LEFT: &[u8] = lucide!(r#"<path d="m12 19l-7-7l7-7m7 7H5"/>"#);
pub(crate) const CLOSE: &[u8] = lucide!(r#"<path d="M18 6L6 18M6 6l12 12"/>"#);
pub(crate) const CHEVRON_LEFT: &[u8] = lucide!(r#"<path d="m15 18l-6-6l6-6"/>"#);
pub(crate) const CHEVRON_RIGHT: &[u8] = lucide!(r#"<path d="m9 18l6-6l-6-6"/>"#);
pub(crate) const CHEVRON_DOWN: &[u8] = lucide!(r#"<path d="m6 9l6 6l6-6"/>"#);
pub(crate) const PLUS: &[u8] = lucide!(r#"<path d="M5 12h14m-7-7v14"/>"#);
pub(crate) const CHECK: &[u8] = lucide!(r#"<path d="M20 6L9 17l-5-5"/>"#);
pub(crate) const TRASH: &[u8] = lucide!(
    r#"<path d="M10 11v6m4-6v6m5-11v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M3 6h18M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#
);
pub(crate) const PENCIL: &[u8] = lucide!(
    r#"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497zM15 5l4 4"/>"#
);
pub(crate) const BACKSPACE: &[u8] = lucide!(
    r#"<path d="M10 5a2 2 0 0 0-1.344.519l-6.328 5.74a1 1 0 0 0 0 1.481l6.328 5.741A2 2 0 0 0 10 19h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2zm2 4l6 6m0-6l-6 6"/>"#
);
pub(crate) const USERS: &[u8] = lucide!(
    r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M16 3.128a4 4 0 0 1 0 7.744M22 21v-2a4 4 0 0 0-3-3.87"/><circle cx="9" cy="7" r="4"/>"#
);
pub(crate) const SLIDERS: &[u8] =
    lucide!(r#"<path d="M10 5H3m9 14H3M14 3v4m2 10v4m5-9h-9m9 7h-5m5-14h-7m-6 5v4m0-2H3"/>"#);
pub(crate) const LAYOUT_GRID: &[u8] = lucide!(
    r#"<rect width="7" height="7" x="3" y="3" rx="1"/><rect width="7" height="7" x="14" y="3" rx="1"/><rect width="7" height="7" x="14" y="14" rx="1"/><rect width="7" height="7" x="3" y="14" rx="1"/>"#
);
pub(crate) const PUZZLE: &[u8] = lucide!(
    r#"<path d="M15.39 4.39a1 1 0 0 0 1.68-.474a2.5 2.5 0 1 1 3.014 3.015a1 1 0 0 0-.474 1.68l1.683 1.682a2.414 2.414 0 0 1 0 3.414L19.61 15.39a1 1 0 0 1-1.68-.474a2.5 2.5 0 1 0-3.014 3.015a1 1 0 0 1 .474 1.68l-1.683 1.682a2.414 2.414 0 0 1-3.414 0L8.61 19.61a1 1 0 0 0-1.68.474a2.5 2.5 0 1 1-3.014-3.015a1 1 0 0 0 .474-1.68l-1.683-1.682a2.414 2.414 0 0 1 0-3.414L4.39 8.61a1 1 0 0 1 1.68.474a2.5 2.5 0 1 0 3.014-3.015a1 1 0 0 1-.474-1.68l1.683-1.682a2.414 2.414 0 0 1 3.414 0z"/>"#
);
pub(crate) const SHIELD: &[u8] = lucide!(
    r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/>"#
);
pub(crate) const INFO: &[u8] =
    lucide!(r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4m0-4h.01"/>"#);
pub(crate) const ARROW_UP: &[u8] = lucide!(r#"<path d="m5 12 7-7 7 7M12 19V5"/>"#);
pub(crate) const ARROW_DOWN: &[u8] = lucide!(r#"<path d="M12 5v14m7-7-7 7-7-7"/>"#);
