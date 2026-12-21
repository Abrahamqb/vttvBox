//! Foco y navegación con teclado (HU-11, AD-38). Las pantallas marcan sus elementos con
//! `clickable` (o `field` para un campo de texto); la raíz llama a `root` una sola vez.
//!
//! Cada fotograma los elementos registran su rectángulo al pintar, y las acciones
//! `Move*` eligen el vecino con `nav::next`. Mando y teclado comparten estas acciones.

pub mod actions;
pub mod nav;

use actions::{Activate, MoveDown, MoveLeft, MoveRight, MoveUp};
use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, Context, Div, FocusHandle, Global, ScrollHandle,
    SharedString, Stateful, StyleRefinement, Window, canvas, deferred, div, point, prelude::*, px,
};
use nav::{Dir, Rect};
use std::collections::HashMap;
use std::rc::Rc;

type Listener = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Elemento enfocable registrado en el último fotograma.
struct Item {
    key: SharedString,
    handle: FocusHandle,
    rect: Rect,
    activate: Option<Listener>,
    list: Option<(ScrollHandle, usize)>,
    dialog: Option<&'static str>,
    initial: bool,
}

/// Foco que la próxima pasada debe asignar.
enum Pending {
    /// Foco de partida de una pantalla o diálogo. `landed` es donde cayó mientras no hubo un
    /// elemento preferido; si la persona mueve el foco, se deja de insistir.
    Initial { landed: Option<SharedString> },
    /// Volver a un elemento concreto (el que abrió la pantalla o el diálogo).
    Return {
        key: SharedString,
        previous: Vec<SharedString>,
    },
}

struct Nav {
    items: Vec<Item>,
    handles: HashMap<SharedString, FocusHandle>,
    scrolls: HashMap<&'static str, ScrollHandle>,
    /// Pila de diálogos abiertos, cada uno con el elemento que lo abrió.
    dialogs: Vec<nav::Dialog<SharedString>>,
    /// Claves del fotograma anterior, para heredar el foco si su elemento desaparece.
    prev_keys: Vec<SharedString>,
    pending: Option<Pending>,
    /// Elemento con foco en el último fotograma: el origen de la próxima pantalla o diálogo.
    focus_key: Option<SharedString>,
    origins: Vec<Option<SharedString>>,
}

impl Default for Nav {
    /// Arranca pidiendo el foco de partida: sin esto, sin catálogo nada tendría foco y las
    /// flechas no llegarían a la raíz (CA-11.5).
    fn default() -> Self {
        Self {
            items: Vec::new(),
            handles: HashMap::new(),
            scrolls: HashMap::new(),
            dialogs: Vec::new(),
            prev_keys: Vec::new(),
            pending: Some(Pending::Initial { landed: None }),
            focus_key: None,
            origins: Vec::new(),
        }
    }
}

impl Global for Nav {}

impl Nav {
    /// Hay un diálogo abierto: lo de detrás no recibe clics (AD-44, diálogos modales).
    fn modal(&self) -> bool {
        !self.dialogs.is_empty()
    }

    fn active_dialog(&self) -> Option<&'static str> {
        nav::active_dialog(&self.dialogs, |n| {
            self.items.iter().any(|i| i.dialog == Some(n))
        })
    }

    /// Elementos alcanzables: dentro de un diálogo pintado, solo los suyos (CA-11.4).
    fn pool(&self) -> Vec<usize> {
        let dialog = self.active_dialog();
        (0..self.items.len())
            .filter(|&i| self.items[i].dialog == dialog)
            .collect()
    }

    fn focused(&self, pool: &[usize], window: &Window) -> Option<usize> {
        pool.iter()
            .copied()
            .find(|&i| self.items[i].handle.is_focused(window))
    }

    fn preferred(&self, pool: &[usize]) -> Option<usize> {
        pool.iter().copied().find(|&i| self.items[i].initial)
    }

    /// Decide a qué elemento mover el foco tras pintar, si procede.
    fn resolve(&mut self, window: &Window) -> Option<(FocusHandle, Option<(ScrollHandle, usize)>)> {
        let live = self
            .handles
            .iter()
            .find(|(_, h)| h.is_focused(window))
            .map(|(k, _)| k.clone());
        nav::claim(&mut self.dialogs, live.as_ref());
        let pool = self.pool();
        let focused = pool
            .iter()
            .position(|&i| self.items[i].handle.is_focused(window));
        let preferred = pool.iter().position(|&i| self.items[i].initial);
        let keys: Vec<SharedString> = pool.iter().map(|&i| self.items[i].key.clone()).collect();
        let target = self.resolve_target(keys, focused, preferred)?;
        let item = &self.items[pool[target]];
        Some((item.handle.clone(), item.list.clone()))
    }

    fn resolve_target(
        &mut self,
        keys: Vec<SharedString>,
        focused: Option<usize>,
        preferred: Option<usize>,
    ) -> Option<usize> {
        let gone = self
            .focus_key
            .as_ref()
            .filter(|k| focused.is_none() && self.pending.is_none() && !keys.contains(k));
        let heir = gone.and_then(|k| nav::successor(&self.prev_keys, k, &keys));
        let target = match self.pending.take() {
            Some(Pending::Return { key, previous }) => {
                if keys.is_empty() {
                    self.pending = Some(Pending::Return { key, previous });
                    None
                } else {
                    keys.iter().position(|k| k == &key).or_else(|| {
                        if previous.is_empty() {
                            Some(preferred.unwrap_or(0))
                        } else {
                            nav::successor(&previous, &key, &keys)
                        }
                    })
                }
            }
            Some(Pending::Initial { landed }) => {
                let moved = matches!((&landed, focused),
                    (Some(l), Some(f)) if keys[f] != *l);
                if moved {
                    None
                } else {
                    match nav::start(preferred, keys.len(), landed.is_some()) {
                        nav::Start::Preferred(p) => Some(p),
                        nav::Start::Wait => {
                            self.pending = Some(Pending::Initial { landed });
                            None
                        }
                        nav::Start::First => {
                            self.pending = Some(Pending::Initial {
                                landed: Some(keys[0].clone()),
                            });
                            Some(0)
                        }
                    }
                }
            }
            None => heir.or_else(|| {
                // Si se perdió el foco en un diálogo, recupéralo dentro de su ámbito.
                (self.modal() && focused.is_none() && !keys.is_empty())
                    .then(|| preferred.unwrap_or(0))
            }),
        };
        self.focus_key = target.or(focused).map(|i| keys[i].clone());
        self.prev_keys = keys;
        target.filter(|&i| focused != Some(i))
    }
}

/// Rasgos de un elemento enfocable.
pub struct Spot {
    key: SharedString,
    list: Option<(ScrollHandle, usize)>,
    dialog: Option<&'static str>,
    initial: bool,
}

impl Spot {
    /// `key` es estable entre fotogramas y único en la pantalla.
    pub fn new(key: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            list: None,
            dialog: None,
            initial: false,
        }
    }

    /// Hijo número `ix` de una lista con desplazamiento: al enfocarlo se hace visible.
    pub fn in_list(mut self, list: &ScrollHandle, ix: usize) -> Self {
        self.list = Some((list.clone(), ix));
        self
    }

    /// Pertenece al diálogo `name` (el foco queda dentro mientras esté abierto).
    pub fn in_dialog(mut self, name: &'static str) -> Self {
        self.dialog = Some(name);
        self
    }

    /// Foco de partida de su pantalla o diálogo.
    pub fn initial(mut self) -> Self {
        self.initial = true;
        self
    }
}

/// Color del indicador de foco: el del texto principal, que no se usa en la selección (acento).
pub fn ring_color() -> gpui::Rgba {
    crate::theme::text()
}

/// Anillo sólido de 3 px por dentro del elemento: no mueve el diseño ni lo recorta el
/// contenedor con desplazamiento.
fn ring(mut style: StyleRefinement) -> StyleRefinement {
    style.box_shadow = Some(vec![BoxShadow {
        color: ring_color().into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(3.),
        inset: true,
    }]);
    style
}

fn register(
    el: Stateful<Div>,
    spot: Spot,
    handle: FocusHandle,
    activate: Option<Listener>,
) -> Stateful<Div> {
    let Spot {
        key,
        list,
        dialog,
        initial,
    } = spot;
    let tracked = handle.clone();
    let probe = canvas(
        move |bounds, _, cx| {
            cx.default_global::<Nav>().items.push(Item {
                key,
                handle: tracked,
                rect: Rect {
                    x: f32::from(bounds.origin.x),
                    y: f32::from(bounds.origin.y),
                    w: f32::from(bounds.size.width),
                    h: f32::from(bounds.size.height),
                },
                activate,
                list,
                dialog,
                initial,
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    // shortcut: `.focus` y no `.focus_visible`, que solo pinta tras una tecla física del
    // teclado; el foco movido por acciones sintéticas (mando, `dispatch_action`) no la cambia
    // y el anillo desaparecería. Revisar si GPUI deja marcar la modalidad por programa.
    el.track_focus(&handle).focus(ring).child(probe)
}

fn handle_for<V: 'static>(key: &SharedString, cx: &mut Context<V>) -> FocusHandle {
    if let Some(handle) = cx.default_global::<Nav>().handles.get(key) {
        return handle.clone();
    }
    let handle = cx.focus_handle();
    cx.default_global::<Nav>()
        .handles
        .insert(key.clone(), handle.clone());
    handle
}

const BACKDROP: usize = 1;
const DIALOG_LAYER: usize = 2;
const SETTLE_FOCUS: usize = usize::MAX;

/// Envuelve el contenido de un diálogo: se pinta sobre la capa que bloquea el resto y absorbe
/// los clics que caen en él.
pub fn dialog(name: &'static str, el: Div, cx: &mut App) -> AnyElement {
    let depth = cx
        .default_global::<Nav>()
        .dialogs
        .iter()
        .position(|d| d.name == name);
    deferred(el.occlude())
        .with_priority(DIALOG_LAYER + depth.unwrap_or(0))
        .into_any_element()
}

/// Elemento activable con teclado y mando además del ratón: `on_click` más foco, indicador
/// y registro para las flechas. Enter y el botón principal llaman al mismo `f`.
pub fn clickable<V: 'static>(
    el: Stateful<Div>,
    spot: Spot,
    cx: &mut Context<V>,
    f: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let handle = handle_for(&spot.key, cx);
    let listener: Listener = Rc::new(cx.listener(f));
    let on_click = listener.clone();
    let dialog = spot.dialog;
    register(
        el.on_click(move |event, window, cx| {
            if cx.default_global::<Nav>().active_dialog() == dialog {
                on_click(event, window, cx);
            }
        }),
        spot,
        handle,
        Some(listener),
    )
}

/// Campo de texto con su propio `FocusHandle`: se alcanza con las flechas, pero Enter y
/// las flechas horizontales siguen siendo suyos.
pub fn field(el: Stateful<Div>, spot: Spot, handle: &FocusHandle, cx: &mut App) -> Stateful<Div> {
    cx.default_global::<Nav>()
        .handles
        .insert(spot.key.clone(), handle.clone());
    register(
        el.key_context(actions::TEXT_FIELD),
        spot,
        handle.clone(),
        None,
    )
}

/// Hilo de desplazamiento de la lista `name`, para pasarlo a `track_scroll` y a `Spot::in_list`.
pub fn scroll(name: &'static str, cx: &mut App) -> ScrollHandle {
    cx.default_global::<Nav>()
        .scrolls
        .entry(name)
        .or_default()
        .clone()
}

/// Raíz de la ventana: contexto de teclas, acciones de movimiento y activación, y la pasada
/// que asigna el foco tras pintar. Se llama una vez, en la vista raíz.
pub fn root(el: Div, cx: &mut App) -> Div {
    let nav = cx.default_global::<Nav>();
    nav.items.clear();
    // Capa transparente que absorbe los clics; los diálogos se pintan encima (`dialog`).
    let backdrop = nav
        .modal()
        .then(|| deferred(div().absolute().size_full().occlude()).with_priority(BACKDROP));
    let settle = canvas(
        |_, window, cx| {
            let target = cx.default_global::<Nav>().resolve(window);
            if let Some((handle, list)) = target {
                window.focus(&handle, cx);
                if let Some((scroll, ix)) = list {
                    scroll.scroll_to_item(ix);
                }
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0();
    el.key_context(actions::CONTEXT)
        .on_action(|_: &MoveUp, w, cx| move_focus(Dir::Up, w, cx))
        .on_action(|_: &MoveDown, w, cx| move_focus(Dir::Down, w, cx))
        .on_action(|_: &MoveLeft, w, cx| move_focus(Dir::Left, w, cx))
        .on_action(|_: &MoveRight, w, cx| move_focus(Dir::Right, w, cx))
        // El callback de la fila puede actualizar la propia entidad raíz.
        .on_action(|_: &Activate, window, cx| {
            let listener = {
                let nav = cx.default_global::<Nav>();
                let pool = nav.pool();
                nav.focused(&pool, window)
                    .and_then(|i| nav.items[i].activate.clone())
            };
            match listener {
                Some(listener) => listener(&ClickEvent::default(), window, cx),
                None => cx.propagate(),
            }
        })
        // Los botones de los diálogos se registran en la pasada diferida de GPUI.
        .child(deferred(settle).with_priority(SETTLE_FOCUS))
        .children(backdrop)
}

fn move_focus(dir: Dir, window: &mut Window, cx: &mut App) {
    let target = {
        let nav = cx.default_global::<Nav>();
        let pool = nav.pool();
        if pool.is_empty() {
            return;
        }
        nav.pending = None;
        let to = match nav.focused(&pool, window) {
            Some(from) => {
                let rects: Vec<Rect> = pool.iter().map(|&i| nav.items[i].rect).collect();
                let at = pool.iter().position(|&i| i == from).unwrap_or(0);
                nav::next(&rects, at, dir).map(|n| pool[n])
            }
            // Sin foco en la pantalla: la flecha lo devuelve al elemento de partida.
            None => nav.preferred(&pool).or_else(|| pool.first().copied()),
        };
        to.map(|i| (nav.items[i].handle.clone(), nav.items[i].list.clone()))
    };
    if let Some((handle, list)) = target {
        window.focus(&handle, cx);
        if let Some((scroll, ix)) = list {
            scroll.scroll_to_item(ix);
        }
    }
}

/// Se abre una pantalla: recuerda el elemento que la abrió y le da su foco de partida.
pub fn open_screen(cx: &mut App) {
    let nav = cx.default_global::<Nav>();
    nav.origins.push(nav.focus_key.clone());
    nav.pending = Some(Pending::Initial { landed: None });
}

/// Se cierra la pantalla: el foco vuelve al elemento que la abrió (CA-11.4).
pub fn close_screen(cx: &mut App) {
    let nav = cx.default_global::<Nav>();
    nav.pending = Some(match nav.origins.pop().flatten() {
        Some(key) => Pending::Return {
            key,
            previous: Vec::new(),
        },
        None => Pending::Initial { landed: None },
    });
}

/// Se abre un diálogo: el foco entra en él y no sale hasta cerrarlo. Cada diálogo guarda su
/// propio origen, sin mezclarse con el de las pantallas.
pub fn open_dialog(name: &'static str, cx: &mut App) {
    let nav = cx.default_global::<Nav>();
    if nav.dialogs.iter().any(|d| d.name == name) {
        return;
    }
    let previous = nav
        .pool()
        .into_iter()
        .map(|i| nav.items[i].key.clone())
        .collect();
    nav.dialogs.push(nav::Dialog::new(name, previous));
    nav.pending = Some(Pending::Initial { landed: None });
}

/// Cierra el diálogo `name`; el foco vuelve a su origen solo si era el de arriba.
pub fn close_dialog(name: &'static str, cx: &mut App) {
    let nav = cx.default_global::<Nav>();
    let Some(at) = nav.dialogs.iter().rposition(|d| d.name == name) else {
        return;
    };
    let was_top = nav.active_dialog() == Some(name);
    let dialog = nav.dialogs.remove(at);
    if was_top {
        nav.pending = Some(match dialog.origin {
            Some(key) => Pending::Return {
                key,
                previous: dialog.previous,
            },
            None => Pending::Initial { landed: None },
        });
    }
}

/// Diálogo que recibe la navegación, si se está abriendo o está pintado.
pub fn top_dialog(cx: &mut App) -> Option<&'static str> {
    cx.default_global::<Nav>().active_dialog()
}

#[cfg(test)]
pub(crate) fn focus_for_test(key: &str, window: &mut Window, cx: &mut App) {
    let handle = cx.default_global::<Nav>().handles[key].clone();
    handle.focus(window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext};

    #[derive(Default)]
    struct ClickCounter(usize);

    impl Render for ClickCounter {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            // Sin la capa de root(), para que el clic llegue a la guarda de clickable.
            clickable(
                div().id("row").size_full(),
                Spot::new("row"),
                cx,
                |view, _, _, _| view.0 += 1,
            )
        }
    }

    #[gpui::test]
    fn clickable_ignores_a_background_click_while_a_dialog_is_open(cx: &mut TestAppContext) {
        let (counter, cx) = cx.add_window_view(|_, _| ClickCounter::default());
        let position = point(px(20.), px(20.));
        cx.simulate_click(position, Modifiers::default());
        assert_eq!(counter.read_with(cx, |view, _| view.0), 1);

        cx.update(|_, cx| open_dialog("addons", cx));
        cx.simulate_click(position, Modifiers::default());

        assert_eq!(counter.read_with(cx, |view, _| view.0), 1);
        cx.update(|_, cx| assert!(cx.default_global::<Nav>().pool().is_empty()));
    }

    fn luminance(c: gpui::Rgba) -> f32 {
        let f = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    }

    fn contrast(a: gpui::Rgba, b: gpui::Rgba) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn the_focus_ring_reaches_3_to_1_on_every_surface() {
        use crate::theme;
        let surfaces = [
            theme::bg(),
            theme::surface_color(),
            theme::surface_2(),
            theme::selection_fill(),
        ];
        for surface in surfaces {
            assert!(contrast(ring_color(), surface) >= 3.);
        }
    }

    #[test]
    fn nav_starts_asking_for_the_initial_focus_and_is_modal_only_with_a_dialog() {
        let mut nav = Nav::default();
        assert!(matches!(
            nav.pending,
            Some(Pending::Initial { landed: None })
        ));
        assert!(!nav.modal());
        nav.dialogs.push(nav::Dialog::new("addons", Vec::new()));
        assert!(nav.modal());
    }

    #[test]
    fn a_dialog_takes_initial_focus_when_its_opener_disappears() {
        let mut nav = Nav {
            focus_key: Some("add".into()),
            prev_keys: vec!["first-movie".into(), "field".into(), "add".into()],
            dialogs: vec![nav::Dialog::new("addons", Vec::new())],
            pending: Some(Pending::Initial { landed: None }),
            ..Nav::default()
        };
        let dialog = vec!["accept".into(), "decline".into()];

        assert_eq!(nav.resolve_target(dialog, None, Some(1)), Some(1));
        assert_eq!(nav.focus_key.as_deref(), Some("decline"));
    }

    #[test]
    fn a_dialog_focuses_the_surviving_neighbour_when_its_focused_button_disappears() {
        let mut nav = Nav {
            focus_key: Some("decline".into()),
            prev_keys: vec!["accept".into(), "decline".into(), "cancel".into()],
            dialogs: vec![nav::Dialog::new("addons", Vec::new())],
            pending: None,
            ..Nav::default()
        };
        // El heredero gana aunque otro botón sea el inicial.
        assert_eq!(
            nav.resolve_target(vec!["accept".into(), "cancel".into()], None, Some(0)),
            Some(1)
        );
        assert_eq!(nav.focus_key.as_deref(), Some("cancel"));
    }

    #[test]
    fn closing_a_dialog_restores_its_origin_or_the_surviving_neighbour() {
        let mut nav = Nav::default();
        let previous = vec![
            "activate".into(),
            "field".into(),
            "add".into(),
            "remove".into(),
        ];
        nav.pending = Some(Pending::Return {
            key: "add".into(),
            previous: previous.clone(),
        });
        assert_eq!(nav.resolve_target(previous.clone(), None, Some(0)), Some(2));

        nav.pending = Some(Pending::Return {
            key: "add".into(),
            previous,
        });
        let remaining = vec!["activate".into(), "field".into(), "remove".into()];
        assert_eq!(nav.resolve_target(remaining, None, Some(0)), Some(2));
        assert_eq!(nav.focus_key.as_deref(), Some("remove"));
    }

    #[test]
    fn the_ring_is_not_the_selection_color() {
        assert_ne!(ring_color(), crate::theme::accent());
    }
}
