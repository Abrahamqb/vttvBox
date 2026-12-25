//! Sección Vídeo (HU-120): cómo llega el vídeo a la pantalla. Se aplica al reiniciar.

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::button;
use crate::widgets::icon::{self, glyph};
use application::VideoPath;
use gpui::{
    App, ClickEvent, Context, Div, Global, Stateful,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
    rems,
};

/// Lo que pasó con la última elección.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    /// Falta reiniciar para usarla.
    Asking,
    /// Se usará la próxima vez que se abra la aplicación.
    Later,
    /// No se pudo guardar.
    Failed,
}

/// La opción con la que se abrió la aplicación y la elegida para la próxima vez.
#[derive(Clone, Copy)]
pub(crate) struct VideoChoice {
    used: VideoPath,
    chosen: VideoPath,
    change: Option<Change>,
}

impl Global for VideoChoice {}

impl VideoChoice {
    /// Anota la opción guardada. La primera vez es también la que está en uso.
    pub(crate) fn load(saved: VideoPath, cx: &mut App) {
        if !cx.has_global::<Self>() {
            cx.set_global(Self {
                used: saved,
                chosen: saved,
                change: None,
            });
        }
    }

    fn of(cx: &App) -> Self {
        cx.try_global().copied().unwrap_or(Self {
            used: VideoPath::Automatic,
            chosen: VideoPath::Automatic,
            change: None,
        })
    }

    /// Elige una opción; `saved` dice si se pudo guardar. Volver a la que está en uso quita el
    /// aviso (CA-120.3).
    pub(crate) fn choose(path: VideoPath, saved: bool, cx: &mut App) {
        let mut choice = Self::of(cx);
        if saved {
            choice.chosen = path;
            choice.change = (path != choice.used).then_some(Change::Asking);
        } else {
            choice.change = Some(Change::Failed);
        }
        cx.set_global(choice);
    }

    /// Deja el cambio para la próxima vez que se abra.
    pub(crate) fn later(cx: &mut App) {
        let mut choice = Self::of(cx);
        choice.change = Some(Change::Later);
        cx.set_global(choice);
    }

    #[cfg(test)]
    pub(crate) fn change(cx: &App) -> Option<Change> {
        Self::of(cx).change
    }
}

const OPTIONS: [(VideoPath, &str, &str, &str); 4] = [
    (
        VideoPath::Automatic,
        "settings/video-automatic",
        "Automático",
        "DirectComposition y, si no se puede iniciar, render por CPU. Recomendado.",
    ),
    (
        VideoPath::Composed,
        "settings/video-composed",
        "DirectComposition",
        "gpu-next sobre Direct3D 11, con la swap chain compuesta bajo la interfaz. Decodificación \
         D3D11VA sin copia a RAM. Al redimensionar, la swap chain se ajusta con retraso.",
    ),
    (
        VideoPath::Window,
        "settings/video-window",
        "Ventana Win32 (HWND)",
        "gpu-next sobre Direct3D 11 en un HWND propio, debajo del principal. Decodificación \
         D3D11VA sin copia a RAM. En la captura por ventana, el vídeo sale negro.",
    ),
    (
        VideoPath::Compatible,
        "settings/video-compatible",
        "Render por CPU (libmpv)",
        "Decodificación por GPU con copia a RAM. La CPU escala y convierte cada fotograma, que se \
         sube como textura. Máximo 1080p y un uso de CPU mucho mayor.",
    ),
];

/// Una opción: su marca, su nombre y qué cambia. Se pulsa toda la fila.
fn option(key: &'static str, name: &'static str, detail: &'static str, on: bool) -> Stateful<Div> {
    div()
        .id(key)
        .role(Role::RadioButton)
        .aria_label(name)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .flex()
        .items_center()
        .gap_3()
        // El anillo de foco no toca el texto, que sigue en su columna.
        .mx(rems(-0.5))
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .child(super::label(name, detail))
        .child(
            div()
                .flex_none()
                .size_5()
                .children(on.then(|| glyph(icon::CHECK, theme::ivory()))),
        )
}

/// El selector y, si hace falta, el aviso para reiniciar.
pub fn path<V: 'static>(
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, VideoPath, &mut Context<V>) + Clone + 'static,
    restart: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Div {
    let VideoChoice { chosen, change, .. } = VideoChoice::of(cx);
    let options = OPTIONS.map(|(path, key, name, detail)| {
        let choose = choose.clone();
        input::clickable(
            option(key, name, detail, path == chosen),
            Spot::new(key),
            cx,
            move |view, _: &ClickEvent, _, cx| choose(view, path, cx),
        )
    });
    let notice = change.map(|change| match change {
        Change::Asking => div()
            .flex()
            .flex_col()
            .gap_2()
            .child("Reinicia vttvBox para aplicar el cambio.")
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(input::clickable(
                        button(
                            "settings-video-restart",
                            "Reiniciar ahora",
                            theme::surface_2(),
                        ),
                        Spot::new("settings/video-restart"),
                        cx,
                        move |view, _: &ClickEvent, _, cx| restart(view, cx),
                    ))
                    .child(input::clickable(
                        button("settings-video-later", "Más tarde", theme::surface_2()),
                        Spot::new("settings/video-later"),
                        cx,
                        |_, _: &ClickEvent, _, cx| {
                            VideoChoice::later(cx);
                            cx.notify();
                        },
                    )),
            ),
        Change::Later => super::note("Se aplicará en el próximo inicio de vttvBox."),
        Change::Failed => super::note("No se pudo guardar el cambio. Elige la opción otra vez."),
    });
    super::group("Salida de vídeo")
        .child(super::rows().children(options))
        .children(notice)
}
