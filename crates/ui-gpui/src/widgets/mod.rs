//! Piezas de interfaz reutilizables entre pantallas (HU-12).

pub mod add_to_panel;
pub mod avatar;
pub mod button;
pub(crate) mod collection_name;
pub mod continue_row;
pub(crate) mod help;
pub(crate) mod icon;
pub(crate) mod motion;
pub mod osk;
pub mod poster_card;
/// Filas de tarjetas que se desplazan a los lados.
pub mod row;
/// Opciones que se marcan al elegirlas.
pub mod selectable;
pub(crate) mod side_panel;
pub mod skeleton;
pub mod text_field;
pub(crate) mod waves;

/// Imagen descargada, con el formato que dicen sus bytes: MetaHub sirve JPEG y WebP.
pub fn picture(bytes: Vec<u8>) -> gpui::Image {
    let format = match image::guess_format(&bytes) {
        Ok(image::ImageFormat::WebP) => gpui::ImageFormat::Webp,
        Ok(image::ImageFormat::Png) => gpui::ImageFormat::Png,
        _ => gpui::ImageFormat::Jpeg,
    };
    gpui::Image::from_bytes(format, bytes)
}

#[cfg(test)]
mod picture_tests {
    #[test]
    fn the_format_comes_from_the_bytes() {
        let webp = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
        assert_eq!(super::picture(webp).format(), gpui::ImageFormat::Webp);
        assert_eq!(super::picture(Vec::new()).format(), gpui::ImageFormat::Jpeg);
    }
}
