//! Barra de navegación (HU-72, AD-116): un icono por destino. Arriba, el actual lleva además su
//! nombre; a un lado de la ventana es vertical y solo de iconos (HU-73, AD-119). Los nombres que
//! no se ven salen al apuntarlos o enfocarlos.

use super::{Destination, avatar, side};
use crate::input::{self, Dir, Spot};
use crate::theme;
use crate::widgets::button::{RING_ROOM, focus_hint, tooltip};
use crate::widgets::help::section_help;
use crate::widgets::icon::{glyph, line_icon};
use application::NavPlace;
use domain::Profile;
use gpui::{
    ClickEvent, Context, Div, Stateful, Window, accesskit::Role, div, prelude::*, px, rems,
};

const GROUP: &str = "topbar-item";

/// El icono de cada destino.
fn icon(destination: Destination) -> &'static [u8] {
    match destination {
        Destination::Home => line_icon!(
            r#"<path d="M3 11.9896V14.5C3 17.7998 3 19.4497 4.02513 20.4749C5.05025 21.5 6.70017 21.5 10 21.5H14C17.2998 21.5 18.9497 21.5 19.9749 20.4749C21 19.4497 21 17.7998 21 14.5V11.9896C21 10.3083 21 9.46773 20.6441 8.74005C20.2882 8.01237 19.6247 7.49628 18.2976 6.46411L16.2976 4.90855C14.2331 3.30285 13.2009 2.5 12 2.5C10.7991 2.5 9.76689 3.30285 7.70242 4.90855L5.70241 6.46411C4.37533 7.49628 3.71179 8.01237 3.3559 8.74005C3 9.46773 3 10.3083 3 11.9896Z"/><path d="M15 21.5V16.5C15 15.0858 15 14.3787 14.5607 13.9393C14.1213 13.5 13.4142 13.5 12 13.5C10.5858 13.5 9.87868 13.5 9.43934 13.9393C9 14.3787 9 15.0858 9 16.5V21.5"/>"#
        ),
        Destination::Search => line_icon!(
            r#"<path d="M17 17L21 21"/><path d="M19 11C19 6.58172 15.4183 3 11 3C6.58172 3 3 6.58172 3 11C3 15.4183 6.58172 19 11 19C15.4183 19 19 15.4183 19 11Z"/>"#
        ),
        Destination::Movies => line_icon!(
            r#"<path d="M2.5 10.5C2.5 6.72876 2.5 4.84315 3.67157 3.67157C4.84315 2.5 6.72876 2.5 10.5 2.5H13.5C17.2712 2.5 19.1569 2.5 20.3284 3.67157C21.5 4.84315 21.5 6.72876 21.5 10.5V13.5C21.5 17.2712 21.5 19.1569 20.3284 20.3284C19.1569 21.5 17.2712 21.5 13.5 21.5H10.5C6.72876 21.5 4.84315 21.5 3.67157 20.3284C2.5 19.1569 2.5 17.2712 2.5 13.5V10.5Z"/><path d="M3 8H22"/><path d="M6 8L11.5 2.5"/><path d="M13 8L18.5 2.5"/><path d="M6.5 17.5H10.5"/><path d="M6.5 13.5L15.5 13.5"/>"#
        ),
        Destination::Series => line_icon!(
            r#"<path d="M2 14C2 10.2288 2 8.34315 3.17157 7.17157C4.34315 6 6.22876 6 10 6H14C17.7712 6 19.6569 6 20.8284 7.17157C22 8.34315 22 10.2288 22 14C22 17.7712 22 19.6569 20.8284 20.8284C19.6569 22 17.7712 22 14 22H10C6.22876 22 4.34315 22 3.17157 20.8284C2 19.6569 2 17.7712 2 14Z"/><path d="M9 3L12 6L16 2"/>"#
        ),
        Destination::Library => line_icon!(
            r#"<path d="M4.5 18.212V8.23515C4.5 5.53157 4.5 4.17979 5.32376 3.33989C6.14752 2.5 7.47335 2.5 10.125 2.5H13.875C16.5267 2.5 17.8525 2.5 18.6762 3.33989C19.5 4.17979 19.5 5.53158 19.5 8.23515V18.212C19.5 20.1274 19.5 21.0852 18.8987 21.4076C18.2975 21.7301 17.5234 21.1875 15.9753 20.1024L14.1245 18.805C13.0964 18.0843 12.5824 17.724 12 17.724C11.4176 17.724 10.9036 18.0843 9.87552 18.805L8.02469 20.1024C6.47657 21.1875 5.70252 21.7301 5.10126 21.4076C4.5 21.0852 4.5 20.1274 4.5 18.212Z"/>"#
        ),
        Destination::Settings => line_icon!(
            r#"<path d="M3.95631 10.5829L3.03254 9.07084C2.74505 8.60024 2.7389 8.00978 3.01652 7.5333L3.63533 6.47124C3.90953 6.00064 4.41721 5.71571 4.96162 5.7269L6.69131 5.76245C6.92616 5.76728 7.15379 5.68727 7.34333 5.54846C7.79531 5.21745 8.28334 4.93276 8.80042 4.70139C9.01191 4.60675 9.19222 4.45165 9.30469 4.24903L10.1203 2.77965C10.3847 2.30328 10.8865 2.00781 11.4312 2.00781H12.6937C13.2384 2.00781 13.7403 2.30329 14.0047 2.77966L14.8202 4.24902C14.9327 4.45165 15.113 4.60675 15.3245 4.70139C15.8416 4.93274 16.3296 5.2174 16.7815 5.54838C16.9711 5.68718 17.1987 5.76718 17.4336 5.76235L19.1634 5.72676C19.7078 5.71557 20.2155 6.00049 20.4897 6.47111L21.1085 7.53314C21.3862 8.00963 21.38 8.60009 21.0925 9.07068L20.1687 10.5828C20.0481 10.7803 20.002 11.0134 20.0235 11.2439C20.0707 11.7486 20.0707 12.267 20.0235 12.7717C20.002 13.0022 20.0481 13.2353 20.1687 13.4329L21.0924 14.9448C21.3799 15.4154 21.3861 16.0058 21.1084 16.4823L20.4896 17.5444C20.2154 18.015 19.7077 18.2999 19.1633 18.2887L17.4338 18.2531C17.1989 18.2483 16.9713 18.3283 16.7817 18.4671C16.3297 18.7982 15.8416 19.0829 15.3245 19.3142C15.113 19.4089 14.9327 19.564 14.8202 19.7666L14.0047 21.236C13.7403 21.7123 13.2384 22.0078 12.6937 22.0078H11.4312C10.8866 22.0078 10.3847 21.7123 10.1203 21.236L9.30468 19.7665C9.19222 19.5639 9.01191 19.4088 8.80042 19.3142C8.28329 19.0828 7.79519 18.798 7.34316 18.467C7.15362 18.3282 6.92597 18.2482 6.69111 18.253L4.96175 18.2886C4.41733 18.2998 3.90963 18.0148 3.63543 17.5442L3.01663 16.4822C2.739 16.0057 2.74515 15.4152 3.03264 14.9446L3.95631 13.4327C4.07699 13.2351 4.12309 13.002 4.10154 12.7715C4.05437 12.267 4.05438 11.7486 4.10154 11.244C4.12308 11.0135 4.07699 10.7805 3.95631 10.5829Z"/><circle cx="12.0625" cy="12.0078" r="3.5"/>"#
        ),
    }
}

fn item<V: 'static>(
    destination: Destination,
    on: bool,
    cx: &mut Context<V>,
    select: impl Fn(&mut V, Destination, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let name = destination.label();
    let key = destination.spot_key();
    let side = side(theme::nav(cx));
    let named = on && side.is_none();
    // El nombre sale hacia el contenido.
    let beside = side.map(|side| match side {
        Dir::Left => Dir::Right,
        _ => Dir::Left,
    });
    let tint = if on { theme::on_ivory() } else { theme::text() };
    let face = div()
        .h(rems(2.5))
        .min_w(rems(2.5))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .text_color(tint)
        .child(glyph(icon(destination), tint))
        .map(|face| {
            if on {
                face.bg(theme::ivory())
                    .when(named, |face| face.px_4().child(name))
            } else {
                face.group_hover(GROUP, |style| style.bg(theme::hover()))
            }
        });
    // El aire de alrededor es el del anillo de foco, que sobre el marfil no se vería.
    let item = div()
        .id(destination.key())
        .role(Role::Button)
        .aria_label(name)
        .aria_selected(on)
        .p(px(RING_ROOM))
        .rounded_full()
        .group(GROUP)
        .child(face)
        .when(!on, |item| item.cursor_pointer())
        .when(!named, |item| {
            item.tooltip(tooltip(name.into()))
                .child(focus_hint(&key, name.into(), beside))
        });
    let spot = Spot::new(key).in_bar(side);
    input::clickable(
        item,
        // Mientras una pantalla carga, el foco espera en el destino elegido (CA-54.7).
        if on { spot.meanwhile() } else { spot },
        cx,
        move |this, _: &ClickEvent, window, cx| select(this, destination, window, cx),
    )
}

/// Los destinos y el avatar. `select` recibe el elegido, por clic, Enter o mando.
pub fn topbar<V: 'static>(
    active: Destination,
    profile: &Profile,
    cx: &mut Context<V>,
    select: impl Fn(&mut V, Destination, &mut Window, &mut Context<V>) + Clone + 'static,
    on_avatar: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let items = Destination::ALL.map(|to| item(to, to == active, cx, select.clone()));
    let vertical = theme::nav(cx) != NavPlace::Top;
    let [previous, next] = section_help(cx).map_or([None, None], |marks| marks.map(Some));
    div()
        .flex()
        .flex_none()
        .when(vertical, |bar| bar.flex_col())
        .items_center()
        .gap_4()
        .children(previous)
        .child(
            div()
                .debug_selector(|| "topbar".into())
                .flex()
                .when(vertical, |bar| bar.flex_col())
                .items_center()
                .rounded_full()
                .bg(theme::surface_color())
                .border_1()
                .border_color(theme::border())
                // Entre los iconos no se pulsa lo que pasa por debajo.
                .block_mouse_except_scroll()
                .children(items),
        )
        .children(next)
        .child(avatar(profile, cx, on_avatar))
}
