//! Foco y navegación con teclado (HU-11, AD-38). Las pantallas marcan sus elementos con
//! `clickable` (o `field` para un campo de texto); la raíz llama a `root` una sola vez.
//!
//! Cada fotograma los elementos registran su rectángulo al pintar, y las acciones
//! `Move*` eligen el vecino con `nav::next`. Mando y teclado comparten estas acciones.

pub mod actions;
pub mod gamepad;
pub mod nav;

use actions::{Activate, MoveDown, MoveLeft, MoveRight, MoveUp};
use gpui::{
    AbsoluteLength, AnyElement, App, Bounds, BoxShadow, ClickEvent, Context, DispatchPhase, Div,
    FocusHandle, Global, MouseDownEvent, MouseMoveEvent, Pixels, Point, Rgba, ScrollHandle,
    SharedString, Size, Stateful, StyleRefinement, Window, canvas, deferred, div, point,
    prelude::*, px,
};
pub(crate) use nav::Dir;
use nav::Rect;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

// Solo los usa el mando, que hoy es de Windows.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
/// Familia del mando: decide qué botones muestran las ayudas (AD-94).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// Mando de Xbox: A, B, X e Y.
    Xbox,
    /// Mando de PlayStation, con sus símbolos.
    PlayStation,
    /// Mando de Nintendo Switch: A a la derecha y B abajo.
    Nintendo,
    /// Cualquier otro.
    Generic,
}

type Listener = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Lo que hace falta para enfocar un elemento sin seguir prestando `Nav`.
struct Target {
    handle: FocusHandle,
    list: Option<(ScrollHandle, usize)>,
    page: Option<(ScrollHandle, Rect)>,
}

/// Parte visible que avanza la página cuando no hay a dónde mover el foco.
const STEP: f32 = 0.8;

/// Elemento enfocable registrado en el último fotograma.
struct Item {
    spot: Spot,
    handle: FocusHandle,
    rect: Rect,
    /// Página vertical que lo contiene (`page`), además de su lista.
    page: Option<ScrollHandle>,
    activate: Option<Listener>,
}

impl Item {
    fn target(&self) -> Target {
        let mut rect = self.rect;
        // En una lista vertical es la lista la que lo trae a la vista: la página apunta a ella.
        if let Some((list, _)) = &self.spot.list {
            let view = list.bounds();
            let top = f32::from(view.origin.y);
            let bottom = top + f32::from(view.size.height) - rect.h;
            rect.y = rect.y.clamp(top, bottom.max(top));
        }
        Target {
            handle: self.handle.clone(),
            list: self.spot.list.clone(),
            page: self.page.clone().map(|page| (page, rect)),
        }
    }

    fn centre(&self) -> Point<Pixels> {
        point(
            px(self.rect.x + self.rect.w / 2.),
            px(self.rect.y + self.rect.h / 2.),
        )
    }

    /// Elemento de una lista o de una página cuyo centro quedó fuera del área visible.
    fn hidden(&self) -> bool {
        let centre = self.centre();
        let list = self.spot.list.as_ref().map(|(list, _)| list);
        list.into_iter()
            .chain(&self.page)
            .any(|scroll| !scroll.bounds().contains(&centre))
    }
}

/// Enfoca el elemento y lo hace visible en su lista y en su página.
fn focus(target: Target, window: &mut Window, cx: &mut App) {
    window.focus(&target.handle, cx);
    if let Some((list, ix)) = target.list {
        list.scroll_to_item(ix);
    }
    if let Some((page, rect)) = target.page {
        let rem = f32::from(window.rem_size());
        // Una página que empieza arriba del todo pasa bajo la barra: también hay que librarla.
        let above = if page.bounds().origin.y < px(1.) {
            7.5
        } else {
            3.
        };
        reveal(&page, rect, (above * rem, 3. * rem));
    }
    // Puede llamarse mientras se pinta, cuando `refresh` no hace nada: sin otro fotograma no se
    // vería el desplazamiento ni el nombre del botón enfocado.
    window.defer(cx, |window, _| window.refresh());
}

/// Desplaza la página lo justo para que `rect` se vea con `air` de margen arriba (el título de su
/// sección) y abajo. Lo que ya se ve entero arriba del todo deja la página allí (CA-57.3).
fn reveal(page: &ScrollHandle, rect: Rect, (above, below): (f32, f32)) {
    let view = page.bounds();
    let height = f32::from(view.size.height);
    let scrolled = -f32::from(page.offset().y);
    let top = rect.y - f32::from(view.origin.y) + scrolled;
    let bottom = top + rect.h;
    let wanted = if bottom <= height {
        0.
    } else {
        // Si no cabe entero manda el borde de arriba.
        scrolled.clamp((bottom + below - height).min(top - above), top - above)
    };
    scroll_page(page, wanted);
}

/// Deja la página `wanted` píxeles por debajo de su inicio; `false` si ya estaba ahí.
fn scroll_page(page: &ScrollHandle, wanted: f32) -> bool {
    let wanted = wanted.clamp(0., f32::from(page.max_offset().y));
    let at = page.offset();
    if (wanted + f32::from(at.y)).abs() < 0.5 {
        return false;
    }
    page.set_offset(point(at.x, px(-wanted)));
    true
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
    /// Páginas abiertas mientras se pinta; ver `page`.
    pages: Vec<ScrollHandle>,
    handles: HashMap<SharedString, FocusHandle>,
    /// Pila de diálogos abiertos, cada uno con el elemento que lo abrió.
    dialogs: Vec<nav::Dialog<SharedString>>,
    /// Claves del fotograma anterior, para heredar el foco si su elemento desaparece.
    prev_keys: Vec<SharedString>,
    pending: Option<Pending>,
    /// Elemento con foco en el último fotograma: el origen de la próxima pantalla o diálogo.
    focus_key: Option<SharedString>,
    origins: Vec<Option<SharedString>>,
    /// Posición en `pool` donde esperar mientras no se pinta el foco de partida.
    meanwhile: usize,
    /// Veces que la persona movió el foco con las flechas o el mando.
    moves: u64,
    /// Lo último que se usó fue el teclado o el mando: el anillo de foco se ve (CA-50.8).
    keyboard: bool,
    /// Mando que fue lo último usado aparte del ratón; `None` si fue el teclado.
    pad: Option<Family>,
    /// Mando cuya acción se está despachando: sus acciones son las mismas que las del teclado.
    from_pad: Option<Family>,
    /// Última posición conocida del puntero, para no tomar un aviso repetido por movimiento.
    pointer: Option<Point<Pixels>>,
}

impl Default for Nav {
    /// Arranca pidiendo el foco de partida: sin esto, sin catálogo nada tendría foco y las
    /// flechas no llegarían a la raíz (CA-11.5).
    fn default() -> Self {
        Self {
            items: Vec::new(),
            pages: Vec::new(),
            handles: HashMap::new(),
            dialogs: Vec::new(),
            prev_keys: Vec::new(),
            pending: Some(Pending::Initial { landed: None }),
            focus_key: None,
            origins: Vec::new(),
            meanwhile: 0,
            moves: 0,
            keyboard: true,
            pad: None,
            from_pad: None,
            pointer: None,
        }
    }
}

impl Global for Nav {}

/// Clave del elemento que tiene el foco real de la ventana.
fn focused_key(
    handles: &HashMap<SharedString, FocusHandle>,
    window: &Window,
) -> Option<SharedString> {
    handles
        .iter()
        .find(|(_, h)| h.is_focused(window))
        .map(|(k, _)| k.clone())
}

impl Nav {
    /// Hay un diálogo abierto: lo de detrás no recibe clics (AD-44, diálogos modales).
    fn modal(&self) -> bool {
        !self.dialogs.is_empty()
    }

    fn active_dialog(&self) -> Option<&'static str> {
        nav::active_dialog(&self.dialogs, |n| {
            self.items.iter().any(|i| i.spot.dialog == Some(n))
        })
    }

    /// Elementos alcanzables: dentro de un diálogo pintado, solo los suyos (CA-11.4).
    fn pool(&self) -> Vec<usize> {
        let dialog = self.active_dialog();
        (0..self.items.len())
            .filter(|&i| self.items[i].spot.dialog == dialog)
            .collect()
    }

    /// Posición en `pool` del elemento con el foco.
    fn focused(&self, pool: &[usize], window: &Window) -> Option<usize> {
        pool.iter()
            .position(|&i| self.items[i].handle.is_focused(window))
    }

    /// Vecino de `pool[at]` en `dir`. Primero en su lista con desplazamiento: con tarjetas
    /// altas, uno de fuera (los géneros sobre la rejilla) queda geométricamente más cerca que
    /// la fila oculta y atraparía las flechas. En vertical, después en su página.
    fn neighbour(
        &self,
        pool: &[usize],
        at: usize,
        dir: Dir,
        window: Size<Pixels>,
    ) -> Option<usize> {
        let item = |p: usize| &self.items[pool[p]];
        if let Some((toward, key)) = &item(at).spot.toward
            && *toward == dir
            && let Some(to) = (0..pool.len()).find(|&p| item(p).spot.key == *key)
        {
            return Some(to);
        }
        let within = |scope: fn(&Item) -> Option<&ScrollHandle>| {
            let area = scope(item(at))?.bounds();
            // shortcut: dos áreas son la misma si miden igual; `ScrollHandle` no se compara
            // por identidad. Cambiar si GPUI la expone.
            let members: Vec<usize> = (0..pool.len())
                .filter(|&p| scope(item(p)).is_some_and(|other| other.bounds() == area))
                .collect();
            let rects: Vec<Rect> = members.iter().map(|&p| item(p).rect).collect();
            let from = members.iter().position(|&p| p == at)?;
            nav::next(&rects, from, dir).map(|to| members[to])
        };
        if let Some(to) = within(|item| item.spot.list.as_ref().map(|(list, _)| list)) {
            return Some(to);
        }
        if let (Dir::Up | Dir::Down, Some(page)) = (dir, &item(at).page) {
            let found = within(|item| item.page.as_ref());
            // De la página no se sale por abajo, y por arriba solo estando arriba del todo.
            if found.is_some() || dir == Dir::Down || page.offset().y < px(-0.5) {
                return found;
            }
        }
        // A los lados no se entra en otra entrada de un menú vertical.
        let sideways = matches!(dir, Dir::Left | Dir::Right);
        // A los lados no se salta a algo que no se ve, como una tarjeta oculta de otra fila o la
        // cabecera que ya subió con la página.
        let window = Bounds::new(Point::default(), window);
        let side = (0..pool.len()).find_map(|p| item(p).spot.side);
        let from_bar = item(at).spot.bar;
        // De la barra vertical solo se sale hacia el contenido.
        let leaving = from_bar
            && matches!(
                (side, dir),
                (Some(Dir::Left), Dir::Right) | (Some(Dir::Right), Dir::Left)
            );
        let reach: Vec<usize> = (0..pool.len())
            .filter(|&p| {
                let bar = item(p).spot.bar;
                let visible = item(p).spot.menu != Some(false)
                    && !item(p).hidden()
                    && window.contains(&item(p).centre());
                p == at
                    || ((!sideways || visible)
                        && match side {
                            Some(_) if leaving => !bar,
                            Some(_) => bar == from_bar,
                            None => !sideways || bar == from_bar,
                        })
            })
            .collect();
        let rects: Vec<Rect> = reach.iter().map(|&p| item(p).rect).collect();
        let from = reach.iter().position(|&p| p == at)?;
        let found = nav::next(&rects, from, dir).map(|to| reach[to]);
        let beside = found.filter(|&to| {
            let (a, b) = (item(at).rect, item(to).rect);
            a.y < b.y + b.h && b.y < a.y + a.h
        });
        // Desde el contenido, salir por la izquierda de su fila vuelve a la entrada en uso del
        // menú y no a lo que quede en diagonal (CA-53.5).
        let menu = (0..pool.len())
            .filter(|_| dir == Dir::Left && !from_bar && item(at).spot.menu.is_none())
            .find(|&p| item(p).spot.menu == Some(true));
        // Hacia la barra vertical se llega al destino en uso (CA-73.4). Desde una fila o una
        // rejilla, sin pasar por lo que quede en diagonal.
        let toward_bar = !from_bar && side == Some(dir);
        let found = found.filter(|_| !toward_bar || item(at).spot.list.is_none());
        let bar = (0..pool.len())
            .filter(|_| toward_bar)
            .find(|&p| item(p).spot.bar && item(p).spot.meanwhile);
        beside.or(menu).or(found).or(bar)
    }

    /// Posición en `pool` del foco de partida.
    fn preferred(&self, pool: &[usize]) -> Option<usize> {
        pool.iter().position(|&i| self.items[i].spot.initial)
    }

    /// Decide a qué elemento mover el foco tras pintar, si procede.
    fn resolve(&mut self, window: &Window) -> Option<Target> {
        // El origen de un diálogo recién abierto es el foco real; solo entonces se busca.
        nav::claim(&mut self.dialogs, || focused_key(&self.handles, window));
        if self.handles.len() > self.items.len() {
            let painted: HashSet<_> = self.items.iter().map(|i| &i.spot.key).collect();
            self.handles.retain(|key, _| painted.contains(key));
        }
        let pool = self.pool();
        let focused = self.focused(&pool, window);
        let preferred = self.preferred(&pool);
        self.meanwhile = pool
            .iter()
            .position(|&i| self.items[i].spot.meanwhile)
            .unwrap_or(0);
        let keys: Vec<SharedString> = pool
            .iter()
            .map(|&i| self.items[i].spot.key.clone())
            .collect();
        let target = self.resolve_target(keys, focused, preferred)?;
        Some(self.items[pool[target]].target())
    }

    fn resolve_target(
        &mut self,
        keys: Vec<SharedString>,
        focused: Option<usize>,
        preferred: Option<usize>,
    ) -> Option<usize> {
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
                            let at = self.meanwhile;
                            self.pending = Some(Pending::Initial {
                                landed: Some(keys[at].clone()),
                            });
                            Some(at)
                        }
                    }
                }
            }
            None => {
                let gone = self
                    .focus_key
                    .as_ref()
                    .filter(|k| focused.is_none() && !keys.contains(k));
                gone.and_then(|k| nav::successor(&self.prev_keys, k, &keys))
                    // Si se perdió el foco en un diálogo, recupéralo dentro de su ámbito.
                    .or_else(|| {
                        (self.modal() && focused.is_none() && !keys.is_empty())
                            .then(|| preferred.unwrap_or(0))
                    })
            }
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
    meanwhile: bool,
    /// Entrada de un menú vertical junto a su contenido; `true` si es la sección en uso.
    menu: Option<bool>,
    /// De la barra de navegación, fija sobre la página.
    bar: bool,
    /// El lado de la ventana en el que está esa barra, si es vertical.
    side: Option<Dir>,
    /// Adónde lleva una flecha cuando no vale el vecino por posición.
    toward: Option<(Dir, SharedString)>,
}

impl Spot {
    /// `key` es estable entre fotogramas y único en la pantalla.
    pub fn new(key: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            list: None,
            dialog: None,
            initial: false,
            meanwhile: false,
            menu: None,
            bar: false,
            side: None,
            toward: None,
        }
    }

    /// De la barra de navegación: desde el contenido se llega subiendo, no de lado. Si está en un
    /// `side` de la ventana, al revés: se llega saliendo por él.
    pub fn in_bar(mut self, side: Option<Dir>) -> Self {
        self.bar = true;
        self.side = side;
        self
    }

    /// Lo marca como opción de un menú; `current` es la elegida ahora.
    pub fn in_menu(mut self, current: bool) -> Self {
        self.menu = Some(current);
        self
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

    /// En `dir` se va a `key`, si se está pintando.
    pub fn toward(mut self, dir: Dir, key: impl Into<SharedString>) -> Self {
        self.toward = Some((dir, key.into()));
        self
    }

    /// Donde espera el foco mientras el de partida aún no se pinta; pasa a él si nadie lo movió.
    pub fn meanwhile(mut self) -> Self {
        self.meanwhile = true;
        self
    }
}

/// Grosor del anillo de foco (AD-125). GPUI lo recorta a píxeles enteros de la pantalla: 2 al
/// 100 % y 3 al 125 %. Con 1,5 quedaba en uno solo.
pub(crate) const RING: Pixels = px(2.5);
/// Con el mando se mira desde lejos (CA-121.7).
const PAD_RING: Pixels = px(4.);
/// Línea oscura por dentro del anillo del mando, para que se vea sobre algo claro.
const PAD_RING_EDGE: Pixels = px(2.);

/// Anillo sólido por dentro del elemento y con su forma: no mueve el diseño ni lo
/// recorta el contenedor con desplazamiento. Usa el color del texto principal, distinto del acento de la
/// selección; `theme` ya prueba que `text()` supera 4,5:1 sobre las cuatro superficies.
fn ring(mut style: StyleRefinement, width: Pixels, color: Rgba) -> StyleRefinement {
    style.box_shadow = Some(vec![inner_line(width, color)]);
    style
}

fn inner_line(width: Pixels, color: Rgba) -> BoxShadow {
    BoxShadow {
        color: color.into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: width,
        inset: true,
    }
}

/// El anillo de lo elegido con el mando.
fn pad_ring(mut style: StyleRefinement, border: Pixels) -> StyleRefinement {
    style.box_shadow = Some(vec![
        inner_line(PAD_RING + PAD_RING_EDGE + border, crate::theme::video_bg()),
        inner_line(PAD_RING + border, crate::theme::text()),
    ]);
    style
}

/// El mismo, siempre puesto: para lo que se elige sin tomar el foco.
pub(crate) fn chosen_ring(mut el: Stateful<Div>, chosen: bool) -> Stateful<Div> {
    if chosen {
        let style = std::mem::take(el.style());
        *el.style() = pad_ring(style, px(0.));
    }
    el
}

/// Con qué se ve el anillo de foco; con el ratón no se ve.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ring {
    /// Tras usar el ratón.
    Hidden,
    /// Con el teclado.
    Thin,
    /// Con el mando.
    Thick,
}

/// El anillo que toca según lo último que se usó.
pub(crate) fn ring_now(cx: &mut App) -> Ring {
    match help_state(cx) {
        (_, false) => Ring::Hidden,
        (None, true) => Ring::Thin,
        (Some(_), true) => Ring::Thick,
    }
}

/// El anillo mientras tiene el foco, si toca verlo. El borde propio del elemento se pinta
/// encima, así que el anillo le suma su grosor para que asome entero por dentro.
pub(crate) fn focus_ring(mut el: Stateful<Div>, shown: Ring) -> Stateful<Div> {
    let border = match el.style().border_widths.left {
        Some(AbsoluteLength::Pixels(width)) => width,
        _ => px(0.),
    };
    match shown {
        Ring::Hidden => el,
        Ring::Thin => el.focus(move |style| ring(style, RING + border, crate::theme::text())),
        Ring::Thick => el.focus(move |style| pad_ring(style, border)),
    }
}

/// El mismo anillo, apagado, bajo el puntero: para lo que es una imagen y no puede cambiar de
/// fondo. Con teclado o mando no sale, o taparía el del foco.
pub(crate) fn hover_ring(el: Stateful<Div>, cx: &mut App) -> Stateful<Div> {
    let shown = !ring_visible(cx);
    el.when(shown, |el| {
        el.hover(|style| ring(style, RING, crate::theme::text_secondary()))
    })
}

/// Si el anillo y el nombre del elemento enfocado deben verse.
pub(crate) fn ring_visible(cx: &mut App) -> bool {
    cx.default_global::<Nav>().keyboard
}

/// El único punto que cambia la marca; repinta solo si cambia.
fn set_keyboard(keyboard: bool, window: &mut Window, cx: &mut App) {
    let nav = cx.default_global::<Nav>();
    // El ratón no borra qué se usó antes: las ayudas guardan su hueco (CA-55.1).
    let pad = if keyboard { nav.from_pad } else { nav.pad };
    if (nav.keyboard, nav.pad) != (keyboard, pad) {
        (nav.keyboard, nav.pad) = (keyboard, pad);
        window.refresh();
    }
}

// Solo los usa el mando, que hoy es de Windows.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
/// Se llama antes de despachar la acción de un mando: la anota y evita que la captura de la
/// acción la tome por una tecla. La marca dura hasta que termina el despacho, que es diferido.
pub(crate) fn pad_used(family: Family, window: &mut Window, cx: &mut App) {
    cx.default_global::<Nav>().from_pad = Some(family);
    set_keyboard(true, window, cx);
}

// Solo los usa el mando, que hoy es de Windows.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
/// Se llama después de `dispatch_action`, que encola el despacho antes que este cierre.
pub(crate) fn pad_done(cx: &mut App) {
    cx.defer(|cx| cx.default_global::<Nav>().from_pad = None);
}

/// Lo que deben mostrar las ayudas: el mando en uso (`None`, el teclado) y si se ven, que con
/// el ratón no.
pub(crate) fn help_state(cx: &mut App) -> (Option<Family>, bool) {
    let nav = cx.default_global::<Nav>();
    (nav.pad, nav.keyboard)
}

/// Anota el teclado y el mando. Las teclas con atajo llegan como acción y no como tecla, y el
/// mando solo envía acciones: por eso se escuchan las dos cosas.
fn watch_keys(el: Div) -> Div {
    use crate::player::controls::{
        ChooseTracks, Fullscreen, Mute, NextEpisode, PreviousEpisode, ToggleMonitor, TogglePause,
    };
    fn action<A: gpui::Action>(el: Div) -> Div {
        el.capture_action(|_: &A, window, cx| set_keyboard(true, window, cx))
    }
    let el = el.capture_key_down(|_, window, cx| set_keyboard(true, window, cx));
    let el = action::<MoveUp>(action::<MoveDown>(action::<MoveLeft>(action::<MoveRight>(
        el,
    ))));
    let el = action::<Activate>(action::<actions::GoBack>(el));
    let el = action::<TogglePause>(action::<ToggleMonitor>(el));
    let el = action::<PreviousEpisode>(action::<NextEpisode>(el));
    action::<ChooseTracks>(action::<Mute>(action::<Fullscreen>(el)))
}

/// Anota el ratón. Escucha en la ventana: un diálogo que tapa la raíz no lo oculta.
fn watch_pointer() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, (), window, _| {
            window.on_mouse_event(|event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let last = cx.default_global::<Nav>().pointer.replace(event.position);
                if last.is_some_and(|last| last != event.position) {
                    set_keyboard(false, window, cx);
                }
            });
            window.on_mouse_event(|_: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    set_keyboard(false, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

fn register(
    el: Stateful<Div>,
    spot: Spot,
    handle: FocusHandle,
    activate: Option<Listener>,
    ring_shown: Ring,
) -> Stateful<Div> {
    let tracked = handle.clone();
    let probe = canvas(
        move |bounds, _, cx| {
            let nav = cx.default_global::<Nav>();
            let page = nav.pages.last().cloned();
            nav.items.push(Item {
                page,
                spot,
                handle: tracked,
                rect: Rect {
                    x: f32::from(bounds.origin.x),
                    y: f32::from(bounds.origin.y),
                    w: f32::from(bounds.size.width),
                    h: f32::from(bounds.size.height),
                },
                activate,
            });
        },
        |_, _, _, _| {},
    )
    // Con los bordes fijos: sin ellos la sonda cae donde la dejaría el flujo (tras el texto de
    // un botón) y su rectángulo no coincide con lo que se ve ni con lo que recibe el clic.
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    // shortcut: `.focus` con marca propia y no `.focus_visible`, que solo pinta tras una tecla
    // física del teclado; las acciones sintéticas (mando, `dispatch_action`) no cambian la
    // modalidad de GPUI. Revisar si GPUI deja marcarla por programa.
    focus_ring(el.track_focus(&handle), ring_shown).child(probe)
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
    let ring_shown = ring_now(cx);
    register(
        el.on_click(move |event, window, cx| {
            if cx.default_global::<Nav>().active_dialog() == dialog {
                on_click(event, window, cx);
            }
        }),
        spot,
        handle,
        Some(listener),
        ring_shown,
    )
}

/// Campo de texto con su propio `FocusHandle`: se alcanza con las flechas, pero Enter y
/// las flechas horizontales siguen siendo suyos.
pub fn field(el: Stateful<Div>, spot: Spot, handle: &FocusHandle, cx: &mut App) -> Stateful<Div> {
    cx.default_global::<Nav>()
        .handles
        .insert(spot.key.clone(), handle.clone());
    let ring_shown = ring_now(cx);
    register(
        el.key_context(actions::TEXT_FIELD),
        spot,
        handle.clone(),
        None,
        ring_shown,
    )
}

/// Página con desplazamiento vertical (`el` ya lleva `overflow_y_scroll`): el foco la mueve
/// hasta mostrar cualquier elemento que `fill` pinte dentro, suelto o en una fila.
pub fn page(
    el: Stateful<Div>,
    scroll: &ScrollHandle,
    fill: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
) -> Stateful<Div> {
    let handle = scroll.clone();
    let enter = canvas(
        move |_, _, cx| cx.default_global::<Nav>().pages.push(handle),
        |_, _, _, _| {},
    );
    let leave = canvas(
        |_, _, cx| {
            cx.default_global::<Nav>().pages.pop();
        },
        |_, _, _, _| {},
    );
    fill(el.track_scroll(scroll).child(enter.absolute().size_0())).child(leave.absolute().size_0())
}

/// Raíz de la ventana: contexto de teclas, acciones de movimiento y activación, y la pasada
/// que asigna el foco tras pintar. Se llama una vez, en la vista raíz.
pub fn root(el: Div, cx: &mut App) -> Div {
    let nav = cx.default_global::<Nav>();
    nav.items.clear();
    nav.pages.clear();
    // Capa transparente que absorbe los clics; los diálogos se pintan encima (`dialog`).
    let backdrop = nav
        .modal()
        .then(|| deferred(div().absolute().size_full().occlude()).with_priority(BACKDROP));
    let settle = canvas(
        |_, window, cx| {
            if let Some(target) = cx.default_global::<Nav>().resolve(window) {
                focus(target, window, cx);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0();
    watch_keys(el)
        .key_context(actions::CONTEXT)
        .child(watch_pointer())
        .on_action(|_: &MoveUp, w, cx| move_focus(Dir::Up, w, cx))
        .on_action(|_: &MoveDown, w, cx| move_focus(Dir::Down, w, cx))
        .on_action(|_: &MoveLeft, w, cx| move_focus(Dir::Left, w, cx))
        .on_action(|_: &MoveRight, w, cx| move_focus(Dir::Right, w, cx))
        .on_action(|_: &actions::ToggleFullscreen, window, _| window.toggle_fullscreen())
        // El callback de la fila puede actualizar la propia entidad raíz.
        .on_action(|_: &Activate, window, cx| {
            let (reveal, listener) = {
                let nav = cx.default_global::<Nav>();
                let pool = nav.pool();
                let item = nav.focused(&pool, window).map(|at| &nav.items[pool[at]]);
                (
                    item.filter(|i| i.hidden()).map(Item::target),
                    item.and_then(|i| i.activate.clone()),
                )
            };
            match (reveal, listener) {
                // La rueda ocultó la fila enfocada: primero se revela, sin activarla.
                (Some(target), _) => {
                    focus(target, window, cx);
                    // Re-enfocar el mismo elemento no pide fotograma y el desplazamiento
                    // pendiente de `scroll_to_item` se aplica al pintar.
                    window.refresh();
                }
                (None, Some(listener)) => listener(&ClickEvent::default(), window, cx),
                (None, None) => cx.propagate(),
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
        nav.moves += 1;
        let to = match nav.focused(&pool, window) {
            Some(at) => {
                let to = nav.neighbour(&pool, at, dir, window.viewport_size());
                // Sin vecino, la página avanza sola: así se llega a lo que no toma el foco.
                let page = nav.items[pool[at]].page.as_ref();
                if let (None, Some(page), Dir::Up | Dir::Down) = (to, page, dir) {
                    let step = f32::from(page.bounds().size.height) * STEP;
                    let step = if dir == Dir::Up { -step } else { step };
                    if scroll_page(page, step - f32::from(page.offset().y)) {
                        window.refresh();
                    }
                }
                to
            }
            // Sin foco en la pantalla: la flecha lo devuelve al elemento de partida.
            None => nav.preferred(&pool).or(Some(0)),
        };
        to.map(|at| nav.items[pool[at]].target())
    };
    if let Some(target) = target {
        focus(target, window, cx);
    }
}

/// Se abre una pantalla: recuerda el elemento con el foco real, que puede haber cambiado desde
/// el último fotograma (un clic enfoca sin repintar), y le da su foco de partida.
pub fn open_screen(window: &Window, cx: &mut App) {
    let nav = cx.default_global::<Nav>();
    nav.origins.push(focused_key(&nav.handles, window));
    nav.pending = Some(Pending::Initial { landed: None });
}

/// Pide el foco de partida de la pantalla que se acaba de mostrar, sin tocar los orígenes.
pub fn focus_initial(cx: &mut App) {
    cx.default_global::<Nav>().pending = Some(Pending::Initial { landed: None });
}

/// Lleva el foco a `key` tras el próximo fotograma.
pub fn refocus(key: impl Into<SharedString>, cx: &mut App) {
    cx.default_global::<Nav>().pending = Some(Pending::Return {
        key: key.into(),
        previous: Vec::new(),
    });
}

/// Cuántas veces se ha movido el foco a mano: si cambió, la persona ya tocó la pantalla.
pub fn moves(cx: &mut App) -> u64 {
    cx.default_global::<Nav>().moves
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

/// Se descarta la pantalla sin volver a su origen: el foco se queda donde la persona lo puso.
pub fn forget_screen(cx: &mut App) {
    cx.default_global::<Nav>().origins.pop();
}

// Solo los usa el mando, que hoy es de Windows.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
/// Cuántas pantallas abiertas guardan a dónde volver.
#[cfg(test)]
pub(crate) fn origins_for_test(cx: &mut App) -> usize {
    cx.default_global::<Nav>().origins.len()
}

/// Cambio de pantalla raíz (perfiles a catálogo y al revés): olvida diálogos y orígenes, y pide
/// el foco de partida de la pantalla nueva.
pub fn reset(cx: &mut App) {
    // El ratón o el teclado no dejan de ser lo último que se usó por cambiar de pantalla.
    let nav = cx.default_global::<Nav>();
    let (keyboard, pad, pointer) = (nav.keyboard, nav.pad, nav.pointer);
    cx.set_global(Nav {
        keyboard,
        pad,
        pointer,
        ..Nav::default()
    });
}

/// Se abre un diálogo: el foco entra en él y no sale hasta cerrarlo. Cada diálogo guarda su
/// propio origen, sin mezclarse con el de las pantallas.
pub fn open_dialog(name: &'static str, cx: &mut App) {
    push_dialog(name, None, cx);
}

/// Restaura un diálogo cuyo botón de origen se volverá a pintar en el próximo fotograma.
pub fn restore_dialog(name: &'static str, trigger: &'static str, cx: &mut App) {
    push_dialog(name, Some(trigger.into()), cx);
}

fn push_dialog(name: &'static str, origin: Option<SharedString>, cx: &mut App) {
    let nav = cx.default_global::<Nav>();
    if nav.dialogs.iter().any(|d| d.name == name) {
        return;
    }
    let previous = nav
        .pool()
        .into_iter()
        .map(|i| nav.items[i].spot.key.clone())
        .collect();
    let mut dialog = nav::Dialog::new(name, previous);
    if let Some(origin) = origin {
        dialog.set_origin(Some(origin));
    }
    nav.dialogs.push(dialog);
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

/// Si un diálogo tapa el control `owner` (la clave de su `Spot`); sin ella, o si ya no se
/// pinta, lo que haya en `at`: tapado si ningún control del diálogo está ahí.
pub fn behind_dialog(owner: Option<&SharedString>, at: gpui::Point<Pixels>, cx: &mut App) -> bool {
    let nav = cx.default_global::<Nav>();
    let Some(dialog) = nav.active_dialog() else {
        return false;
    };
    if let Some(item) = owner.and_then(|key| nav.items.iter().find(|i| &i.spot.key == key)) {
        return item.spot.dialog != Some(dialog);
    }
    let (x, y) = (f32::from(at.x), f32::from(at.y));
    !nav.items.iter().any(|item| {
        let r = item.rect;
        item.spot.dialog == Some(dialog)
            && (r.x..r.x + r.w).contains(&x)
            && (r.y..r.y + r.h).contains(&y)
    })
}

/// Diálogo que recibe la navegación, si se está abriendo o está pintado.
pub fn top_dialog(cx: &mut App) -> Option<&'static str> {
    cx.default_global::<Nav>().active_dialog()
}

/// El último diálogo abierto. A diferencia de `top_dialog`, sirve también mientras se pinta,
/// antes de que sus elementos se registren.
pub fn last_dialog(cx: &mut App) -> Option<&'static str> {
    cx.default_global::<Nav>().dialogs.last().map(|d| d.name)
}

/// Clave del elemento con el foco: las filas que solo pintan lo cercano conservan la suya.
pub fn focused(window: &Window, cx: &mut App) -> Option<SharedString> {
    focused_key(&cx.default_global::<Nav>().handles, window)
}

/// Si el elemento con esa clave tiene el foco real: lo usan las tarjetas, que muestran su
/// sinopsis al enfocarlas.
pub fn is_focused(key: &str, window: &Window, cx: &mut App) -> bool {
    cx.default_global::<Nav>()
        .handles
        .get(key)
        .is_some_and(|handle| handle.is_focused(window))
}

/// Árbol de accesibilidad del último fotograma: rol, nombre y estado de cada nodo, y el que
/// tiene el foco. Antes hay que llamar a `simulate_accessibility_activation`.
#[cfg(test)]
pub(crate) fn accessible_for_test(window: &Window) -> (Vec<String>, Option<String>) {
    let json = window.debug_a11y_tree_json().unwrap_or_default();
    let tree: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let describe = |node: &serde_json::Value| {
        let aria = &node["aria"];
        let text = |key: &str| aria[key].as_str().unwrap_or_default().to_owned();
        let state = match (&aria["selected"], &aria["toggled"]) {
            (serde_json::Value::Bool(true), _) => " (elegido)",
            _ => "",
        };
        format!("{} {}{state}", text("role"), text("label"))
    };
    let nodes = &tree["nodes"];
    let focused = (tree["gpui_focus"].as_str()).map(|id| describe(&nodes[id]));
    let all = nodes.as_object().into_iter().flatten();
    (all.map(|(_, node)| describe(node)).collect(), focused)
}

#[cfg(test)]
pub(crate) fn focus_for_test(key: &str, window: &mut Window, cx: &mut App) {
    let handle = cx.default_global::<Nav>().handles[key].clone();
    handle.focus(window, cx);
}

/// Centro del elemento pintado con esa clave, para hacerle clic en las pruebas.
#[cfg(test)]
pub(crate) fn center_for_test(key: &str, cx: &mut App) -> gpui::Point<gpui::Pixels> {
    let nav = cx.default_global::<Nav>();
    let item = nav.items.iter().find(|i| i.spot.key == key);
    let rect = item
        .map(|i| i.rect)
        .unwrap_or_else(|| panic!("{key} no está pintado"));
    point(px(rect.x + rect.w / 2.), px(rect.y + rect.h / 2.))
}

#[cfg(test)]
pub(crate) fn is_painted_for_test(key: &str, cx: &mut App) -> bool {
    cx.default_global::<Nav>()
        .items
        .iter()
        .any(|i| i.spot.key == key)
}

#[cfg(test)]
pub(crate) fn has_dialog_for_test(name: &str, cx: &mut App) -> bool {
    cx.default_global::<Nav>()
        .dialogs
        .iter()
        .any(|dialog| dialog.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext};

    /// Una cabecera que subió fuera de la ventana, como al desplazar una ficha, y debajo una
    /// tarjeta sola.
    struct Scrolled;

    impl gpui::Render for Scrolled {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
            let mut card = |key: &'static str, x: f32, y: f32| {
                clickable(
                    div()
                        .id(key)
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .size(px(40.)),
                    Spot::new(key),
                    cx,
                    |_, _, _, _| {},
                )
            };
            let (header, only) = (card("header", 300., -200.), card("only", 0., 100.));
            root(div().size_full().relative().child(header).child(only), cx)
        }
    }

    #[gpui::test]
    fn moving_sideways_never_reaches_what_left_the_window(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(actions::bindings()));
        let (_, cx) = cx.add_window_view(|_, _| Scrolled);
        cx.update(|window, cx| focus_for_test("only", window, cx));

        cx.simulate_keystrokes("right");

        cx.update(|window, cx| assert!(is_focused("only", window, cx)));
    }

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

    /// CA-50.8: el ratón oculta el anillo sin mover el foco; el teclado y el mando lo traen.
    #[gpui::test]
    fn the_ring_follows_what_was_used_last(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(actions::bindings()));
        let (_, cx) = cx.add_window_view(|_, _| Two);
        let shown = |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| ring_visible(cx));
        let focused = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| assert!(is_focused(key, window, cx), "{key} sin foco"));
        };
        let move_to = |x: f32, cx: &mut gpui::VisualTestContext| {
            cx.simulate_mouse_move(point(px(x), px(300.)), None, Modifiers::default());
        };
        assert!(shown(cx), "al arrancar se ve");
        cx.simulate_keystrokes("right");
        focused("second", cx);
        assert!(shown(cx));

        move_to(10., cx);
        move_to(10., cx);
        assert!(shown(cx), "un aviso repetido no es movimiento");
        move_to(20., cx);
        assert!(!shown(cx));
        focused("second", cx);

        // Como llega el mando: una acción sin tecla.
        cx.dispatch_action(MoveLeft);
        assert!(shown(cx));
        focused("first", cx);

        cx.simulate_click(point(px(300.), px(300.)), Modifiers::default());
        assert!(!shown(cx));
    }

    struct Two;

    impl Render for Two {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let item = |key: &'static str, spot: Spot, cx: &mut Context<Self>| {
                clickable(div().id(key).size(px(50.)), spot, cx, |_, _, _, _| {})
            };
            let first = item("first", Spot::new("first").initial(), cx);
            let second = item("second", Spot::new("second"), cx);
            root(div().size_full().flex().child(first).child(second), cx)
        }
    }

    /// Una lista que cambia de elementos entre fotogramas.
    struct Swap(&'static str);

    impl Render for Swap {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let item = clickable(
                div().id("item").size_full(),
                Spot::new(self.0),
                cx,
                |_, _, _, _| {},
            );
            root(div().size_full().child(item), cx)
        }
    }

    #[gpui::test]
    fn handles_of_elements_no_longer_painted_are_dropped(cx: &mut TestAppContext) {
        let (swap, cx) = cx.add_window_view(|_, _| Swap("first"));
        let has = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| cx.default_global::<Nav>().handles.contains_key(key))
        };
        assert!(has("first", cx));

        swap.update(cx, |swap, cx| {
            swap.0 = "second";
            cx.notify();
        });
        cx.run_until_parked();

        assert!(has("second", cx));
        assert!(!has("first", cx));
    }

    /// Barra fuera de la página y, dentro, un botón, un bloque sin foco, dos filas y un pie.
    struct Page {
        page: ScrollHandle,
        rows: [ScrollHandle; 2],
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let button = |key: String, spot: Spot, cx: &mut Context<Self>| {
                let el = div()
                    .id(SharedString::from(key))
                    .w(px(200.))
                    .h(px(100.))
                    .flex_shrink_0();
                clickable(el, spot, cx, |_, _, _, _| {})
            };
            let block = || div().h(px(500.)).flex_shrink_0();
            let rows: Vec<_> = (0..2)
                .map(|row| {
                    let cards: Vec<_> = (0..6)
                        .map(|i| {
                            let key = format!("row{row}/{i}");
                            let spot = Spot::new(key.clone()).in_list(&self.rows[row], i);
                            button(key, spot, cx)
                        })
                        .collect();
                    div()
                        .id(("row", row))
                        .flex()
                        .flex_shrink_0()
                        .w(px(500.))
                        .overflow_x_scroll()
                        .track_scroll(&self.rows[row])
                        .children(cards)
                })
                .collect();
            let bar = button("bar".into(), Spot::new("bar"), cx);
            let top = button("top".into(), Spot::new("top").initial(), cx);
            // Más a la derecha que el borde de las filas.
            let far = button("far".into(), Spot::new("far"), cx);
            let top = div()
                .flex()
                .flex_shrink_0()
                .child(top)
                .child(div().w(px(700.)))
                .child(far);
            let list = div()
                .id("page")
                .h(px(300.))
                .flex()
                .flex_col()
                .items_start()
                .overflow_y_scroll();
            let list = page(list, &self.page, |el| {
                el.child(block())
                    .child(top)
                    .child(block())
                    .children(rows)
                    .child(block())
            });
            root(div().size_full().child(bar).child(list), cx)
        }
    }

    #[gpui::test]
    fn arrows_scroll_the_page_down_to_its_end_and_back_to_the_top(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(actions::bindings()));
        let (view, cx) = cx.add_window_view(|_, _| Page {
            page: ScrollHandle::new(),
            rows: [ScrollHandle::new(), ScrollHandle::new()],
        });
        cx.run_until_parked();
        let (scroll, rows) = view.read_with(cx, |v, _| (v.page.clone(), v.rows.clone()));
        let press = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
        };
        let visible = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| {
                assert!(is_focused(key, window, cx), "{key} sin foco");
                let nav = cx.default_global::<Nav>();
                let item = nav.items.iter().find(|i| i.spot.key == key).unwrap();
                assert!(!item.hidden(), "{key} fuera de la vista");
            });
        };

        // El foco de partida, bajo el primer bloque, ya desplaza la página.
        visible("top", cx);
        // A la derecha de «far» solo hay tarjetas ocultas: el foco no salta a ellas.
        press("right", cx);
        visible("far", cx);
        press("right", cx);
        visible("far", cx);
        press("left", cx);
        visible("top", cx);
        press("down", cx);
        visible("row0/0", cx);
        for _ in 0..3 {
            press("right", cx);
        }
        visible("row0/3", cx);
        assert!(
            rows[0].offset().x < px(0.),
            "la fila horizontal se desplaza"
        );
        press("down", cx);
        cx.update(|window, cx| {
            let nav = cx.default_global::<Nav>();
            let at = focused_key(&nav.handles, window).unwrap();
            assert!(at.starts_with("row1/"), "{at}");
        });
        // Sin más elementos, las flechas siguen bajando hasta el final, sin salir a la barra.
        for _ in 0..3 {
            press("down", cx);
        }
        assert_eq!(scroll.offset().y, -scroll.max_offset().y);

        for _ in 0..2 {
            press("up", cx);
        }
        visible("top", cx);
        for _ in 0..3 {
            press("up", cx);
        }
        assert_eq!(scroll.offset().y, px(0.));
        visible_bar(cx);
    }

    struct Sheet(ScrollHandle);

    impl Render for Sheet {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let play = div().id("play").h(px(40.)).w(px(100.)).flex_shrink_0();
            let play = clickable(play, Spot::new("play").initial(), cx, |_, _, _, _| {});
            let list = div()
                .id("sheet")
                .h(px(300.))
                .flex()
                .flex_col()
                .overflow_y_scroll();
            let list = page(list, &self.0, |el| {
                // El botón se ve entero, pero a menos de tres rem del borde de abajo.
                el.child(div().h(px(250.)).flex_shrink_0())
                    .child(play)
                    .child(div().h(px(500.)).flex_shrink_0())
            });
            root(div().size_full().child(list), cx)
        }
    }

    #[gpui::test]
    fn a_page_stays_at_the_top_when_its_first_focus_is_already_whole(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Sheet(ScrollHandle::new()));
        cx.run_until_parked();
        cx.update(|window, cx| assert!(is_focused("play", window, cx)));
        view.read_with(cx, |v, _| assert_eq!(v.0.offset().y, px(0.)));
    }

    fn visible_bar(cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| assert!(is_focused("bar", window, cx)));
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
}
