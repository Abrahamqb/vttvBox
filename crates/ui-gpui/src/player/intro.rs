//! El botón «Omitir intro» (HU-101).

use super::controls::Command;
use super::next::EDGE;
use super::view::PlayerView;
use crate::widgets::button::{RING_ROOM, glass_button};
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
}

impl PlayerView {
    /// Las intros de lo que se ve.
    pub(crate) fn offer_intros(&mut self, intros: Vec<Intro>, cx: &mut Context<Self>) {
        self.intro.known = intros;
        cx.notify();
    }

    /// A dónde salta el botón; `None` si no toca enseñarlo.
    pub(super) fn intro_end(&self) -> Option<f64> {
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
            .map(|intro| intro.end_secs)
            // De otra versión más larga: saltaría al final.
            .filter(|end| *end < duration)
    }

    /// Quita el botón sin salir.
    pub(super) fn keep_intro(&mut self, cx: &mut Context<Self>) {
        self.intro.dismissed = true;
        cx.notify();
    }

    pub(super) fn intro_button(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.intro_end()?;
        // Siempre por encima de la banda: si subiera al aparecer esta, se escaparía del clic.
        let bottom = self.upnext.band.get() / window.rem_size() + EDGE - RING_ROOM / 16.;
        let button = glass_button("player-skip-intro", "Omitir intro")
            .debug_selector(|| "player-skip-intro".into())
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                view.perform(Command::SkipIntro, window, cx);
            }));
        let announce = div()
            .id("player-intro-status")
            .role(Role::Status)
            .aria_label("Se puede omitir la intro");
        let place = div()
            .absolute()
            .right(rems(EDGE - RING_ROOM / 16.))
            .bottom(rems(bottom))
            .occlude()
            .child(announce)
            .child(button);
        Some(deferred(place).with_priority(2).into_any_element())
    }
}
