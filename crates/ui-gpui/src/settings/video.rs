//! Sección Vídeo (HU-120): cómo llega el vídeo a la pantalla. Se aplica al reiniciar.

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::{button, confirm_button};
use crate::widgets::collection_name::{actions, card, scrim};
use crate::widgets::icon::{self, glyph};
use crate::widgets::side_panel::over_window;
use application::VideoPath;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, Global, Rgba, Stateful, Window,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
    rems,
};

/// Diálogo que propone reiniciar.
pub(crate) const DIALOG: &str = "video-restart";

/// Lo que pasó con la última elección.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    /// Se pregunta si reiniciar ahora.
    Asking,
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

    /// Elige una opción; `saved` dice si se pudo guardar. Con una distinta de la que está en uso
    /// propone reiniciar (CA-120.3).
    pub(crate) fn choose(path: VideoPath, saved: bool, cx: &mut App) {
        let mut choice = Self::of(cx);
        if saved {
            choice.chosen = path;
            choice.change = (path != choice.used).then_some(Change::Asking);
        } else {
            choice.change = Some(Change::Failed);
        }
        cx.set_global(choice);
        if choice.change == Some(Change::Asking) {
            input::open_dialog(DIALOG, cx);
        }
    }

    /// Cierra el diálogo y deja el cambio para la próxima vez que se abra.
    pub(crate) fn later(cx: &mut App) {
        let mut choice = Self::of(cx);
        choice.change = None;
        cx.set_global(choice);
        input::close_dialog(DIALOG, cx);
    }

    // Solo los usa el mando, que hoy es de Windows.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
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
        "DirectComposition. Render por CPU si no está disponible.",
    ),
    (
        VideoPath::Composed,
        "settings/video-composed",
        "DirectComposition",
        "Render con Direct3D 11 y decodificación D3D11VA en la GPU. Una sola ventana.",
    ),
    (
        VideoPath::Window,
        "settings/video-window",
        "Ventana aparte",
        "Render con Direct3D 11 y decodificación D3D11VA en la GPU. La captura por ventana no \
         incluye el vídeo.",
    ),
    (
        VideoPath::Compatible,
        "settings/video-compatible",
        "Render por CPU",
        "Decodificación en la GPU; escalado y conversión de color en la CPU. Hasta 1080p.",
    ),
];

/// El nombre de una opción.
fn name(path: VideoPath) -> &'static str {
    OPTIONS
        .iter()
        .find(|option| option.0 == path)
        .map_or("", |option| option.2)
}

/// Una opción: su nombre, qué hace y su estado. Se pulsa toda la fila.
fn option(
    (path, key, name, detail): (VideoPath, &'static str, &'static str, &'static str),
    VideoChoice { used, chosen, .. }: VideoChoice,
) -> Stateful<Div> {
    let on = path == chosen;
    let state = if used == chosen {
        None
    } else if on {
        Some(PENDING)
    } else {
        (path == used).then_some(IN_USE)
    };
    div()
        .id(key)
        .role(Role::RadioButton)
        .aria_label(state.map_or(name.into(), |state| format!("{name}. {state}")))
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
        .children(state.map(|state| div().flex_none().text_sm().child(state)))
        .child(
            div()
                .flex_none()
                .size_5()
                .children(on.then(|| glyph(icon::CHECK, theme::ivory()))),
        )
}

const IN_USE: &str = "En uso";
const PENDING: &str = "Al reiniciar";

/// Dibujo de una salida: dónde queda el vídeo, en `color`, respecto a la ventana de la aplicación.
fn drawing(path: VideoPath, color: Rgba) -> Div {
    let window = |x: f32, y: f32| {
        div()
            .absolute()
            .left(rems(x))
            .top(rems(y))
            .w(rems(5.))
            .h(rems(3.))
            .p(rems(0.25))
            .rounded_md()
            .border_1()
            .border_color(theme::text_secondary())
            .bg(theme::bg())
    };
    let video = || div().size_full().rounded_sm().bg(color);
    // La barra de controles, que siempre va encima.
    let controls = || {
        div()
            .absolute()
            .left(rems(0.75))
            .bottom(rems(0.625))
            .w(rems(3.4))
            .h(rems(0.25))
            .rounded_full()
            .bg(theme::bg())
    };
    let canvas = div().relative().w(rems(6.)).h(rems(4.));
    let canvas = match path {
        VideoPath::Automatic | VideoPath::Composed => {
            canvas.child(window(0.5, 0.5).child(video()).child(controls()))
        }
        VideoPath::Window => canvas
            .child(window(1., 0.).child(video()))
            .child(window(0., 1.).child(controls().bg(theme::text_secondary()))),
        // Fotogramas que la CPU prepara por partes.
        VideoPath::Compatible => canvas.child(window(0.5, 0.5).flex().flex_col().gap_1().children(
            (0..2).map(|_| {
                div()
                    .flex_1()
                    .flex()
                    .gap_1()
                    .children((0..4).map(|_| div().flex_1().rounded_sm().bg(color)))
            }),
        )),
    };
    div()
        .w_full()
        .h(rems(6.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .bg(theme::surface_2())
        .child(canvas)
}

/// El diálogo: la salida en uso, la nueva y cuándo cambiarla.
fn restart_dialog<V: 'static>(
    VideoChoice { used, chosen, .. }: VideoChoice,
    window: &Window,
    cx: &mut Context<V>,
    restart: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> AnyElement {
    let side = |path, state, color| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(drawing(path, color))
            .child(
                div()
                    .mt_3()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name(path)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child(state),
            )
    };
    let later = input::clickable(
        button("settings-video-later", "Más tarde", theme::surface_2()),
        // Un segundo Enter seguido no reinicia.
        Spot::new("settings/video-later")
            .in_dialog(DIALOG)
            .initial(),
        cx,
        |_, _: &ClickEvent, _, cx| {
            VideoChoice::later(cx);
            cx.notify();
        },
    );
    let now = input::clickable(
        confirm_button("settings-video-restart", "Reiniciar ahora"),
        Spot::new("settings/video-restart").in_dialog(DIALOG),
        cx,
        move |view, _: &ClickEvent, _, cx| restart(view, cx),
    );
    let card = card()
        .gap_5()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Reiniciar para cambiar la salida de vídeo"),
        )
        .child(
            div()
                .flex()
                .gap_3()
                .child(side(used, IN_USE, theme::text_disabled()))
                .child(
                    div()
                        .flex_none()
                        .h(rems(6.))
                        .flex()
                        .items_center()
                        .child(glyph(icon::CHEVRON_RIGHT, theme::text_secondary())),
                )
                .child(side(chosen, PENDING, theme::ivory())),
        )
        .child(actions().child(later).child(now));
    input::dialog(DIALOG, over_window(scrim().child(card), window), cx)
}

/// El selector y, si hace falta, el diálogo para reiniciar.
pub fn path<V: 'static>(
    window: &Window,
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, VideoPath, &mut Context<V>) + Clone + 'static,
    restart: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Div {
    let choice = VideoChoice::of(cx);
    let options = OPTIONS.map(|row| {
        let choose = choose.clone();
        input::clickable(
            option(row, choice),
            Spot::new(row.1),
            cx,
            move |view, _: &ClickEvent, _, cx| choose(view, row.0, cx),
        )
    });
    let notice = choice.change.map(|change| match change {
        Change::Asking => restart_dialog(choice, window, cx, restart),
        Change::Failed => div()
            .text_color(theme::error())
            .child("No se pudo guardar el cambio. Inténtalo de nuevo.")
            .into_any_element(),
    });
    super::group("Salida de vídeo")
        .child(super::rows().children(options))
        .children(notice)
}
