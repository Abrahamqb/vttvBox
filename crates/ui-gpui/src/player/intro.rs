//! El botón «Omitir intro» (HU-101).

use super::controls::Command;
use super::next::{EDGE, Motion, Shape, go_button};
use super::view::PlayerView;
use application::Intro;
use gpui::{
    AnyElement, ClickEvent, Context, Window, accesskit::Role, deferred, div, prelude::*, rems,
};

/// Lo que se sabe de las intros del medio en curso.
#[derive(Default)]
pub(super) struct IntroSkip {
    /// Ya se avisó de cuánto dura, que es cuando se piden.
    pub asked: bool,
    known: Vec<Intro>,
    /// La persona quitó el botón: en este medio no vuelve.
    dismissed: bool,
    motion: Motion,
}

impl PlayerView {
    /// Las intros de lo que se ve.
    pub(crate) fn offer_intros(&mut self, intros: Vec<Intro>, cx: &mut Context<Self>) {
        self.intro.known = intros;
        cx.notify();
    }

    /// La intro que se puede omitir ahora; `None` si no toca enseñar el botón.
    pub(super) fn intro_now(&self) -> Option<Intro> {
        if self.intro.dismissed
            || !self.started
            || self.tracks.open
            || self.message.is_some()
            || !self.can_seek()
            || self.noticing()
        {
            return None;
        }
        let (at, duration) = (self.info.position_secs?, self.duration()?);
        self.intro
            .known
            .iter()
            .find(|intro| (intro.start_secs..intro.end_secs).contains(&at))
            // De otra versión más larga: saltaría al final.
            .filter(|intro| intro.end_secs < duration)
            .copied()
    }

    /// Quita el botón sin salir.
    pub(super) fn keep_intro(&mut self, cx: &mut Context<Self>) {
        self.intro.dismissed = true;
        cx.notify();
    }

    /// La píldora del siguiente episodio con otro texto, que se llena según pasa la intro. Va en
    /// la esquina y sube sobre la banda cuando se ven los controles.
    pub(super) fn intro_button(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some((intro, at)) = self.intro_now().zip(self.info.position_secs) else {
            self.intro.motion = Motion::default();
            return None;
        };
        let band = if self.visible {
            self.upnext.band.get() / window.rem_size()
        } else {
            0.
        };
        let shape = self.intro.motion.step(Shape::pill(band), window, cx);
        let done = (at - intro.start_secs) / (intro.end_secs - intro.start_secs);
        let button = go_button(
            "player-skip-intro",
            "Omitir intro",
            self.visible,
            Some(done as f32),
        )
        .w_full()
        .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
            view.perform(Command::SkipIntro, window, cx);
        }));
        let announce = div()
            .id("player-intro-status")
            .role(Role::Status)
            .aria_label("Se puede omitir la intro");
        let place = div()
            .absolute()
            .right(rems(EDGE))
            .bottom(rems(shape.bottom))
            .w(rems(shape.width))
            .opacity(shape.alpha)
            .occlude()
            .child(announce)
            .child(button);
        Some(deferred(place).with_priority(2).into_any_element())
    }
}
