//! Orden y filtro de las fuentes, iguales en todos los títulos y sesiones (HU-58, AD-99), y el
//! selector de idioma preferente que comparten el primer inicio y Configuración.

use crate::input::{self, Spot};
use crate::widgets::selectable::chip;
use application::{ManageSettings, SourcePrefs};
use domain::Language;
use gpui::{App, Context, Div, Global, div, prelude::*};

/// Lo elegido en esta sesión y dónde se guarda.
#[derive(Default)]
struct Sources {
    settings: Option<ManageSettings>,
    prefs: SourcePrefs,
}

impl Global for Sources {}

/// Lee lo guardado. `true` si nunca se eligió idioma: toca preguntarlo.
pub(crate) fn install(settings: Option<ManageSettings>, cx: &mut App) -> bool {
    let saved = settings.as_ref().map(ManageSettings::source_prefs);
    let (prefs, ask) = match saved {
        Some(Ok(Some(prefs))) => (prefs, false),
        Some(Ok(None)) => (SourcePrefs::default(), true),
        Some(Err(error)) => {
            tracing::warn!(%error, "no se pudo leer el orden de las fuentes");
            (SourcePrefs::default(), false)
        }
        None => (SourcePrefs::default(), false),
    };
    cx.set_global(Sources { settings, prefs });
    ask
}

pub(crate) fn prefs(cx: &App) -> SourcePrefs {
    cx.try_global::<Sources>()
        .map(|sources| sources.prefs.clone())
        .unwrap_or_default()
}

/// Cambia algo al instante y lo guarda; si no se puede guardar, rige esta sesión.
pub(crate) fn change(edit: impl FnOnce(&mut SourcePrefs), cx: &mut App) {
    let sources = cx.default_global::<Sources>();
    edit(&mut sources.prefs);
    if let Some(settings) = &sources.settings
        && let Err(error) = settings.set_source_prefs(&sources.prefs)
    {
        tracing::warn!(%error, "no se pudo guardar el orden de las fuentes");
    }
}

/// Una opción por idioma y «Sin preferencia». `selected` es `None` si aún no se eligió nada.
pub(crate) fn preferred<V: 'static>(
    selected: Option<Option<Language>>,
    cx: &mut Context<V>,
    chosen: impl Fn(&mut V, &mut Context<V>) + Clone + 'static,
) -> Div {
    let options = Language::ALL.map(Some).into_iter().chain([None]);
    div()
        .flex()
        .flex_wrap()
        .gap_1()
        .children(options.enumerate().map(|(i, option)| {
            let code = option.map_or("any", Language::code);
            let label = option.map_or("Sin preferencia", Language::name);
            let spot = Spot::new(format!("language/{code}"));
            // Solo en el primer inicio, cuando nada está elegido, el foco empieza aquí.
            let spot = if i == 0 && selected.is_none() {
                spot.initial()
            } else {
                spot
            };
            let chosen = chosen.clone();
            input::clickable(
                chip(
                    format!("language-{code}"),
                    label.into(),
                    selected == Some(option),
                ),
                spot,
                cx,
                move |view, _, _, cx| {
                    change(|prefs| prefs.preferred = option, cx);
                    chosen(view, cx);
                    cx.notify();
                },
            )
        }))
}
