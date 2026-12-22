//! Selector y gestión de perfiles locales (HU-23, AD-49, AD-51): primer perfil, «¿Quién está
//! viendo?» y «Editar perfiles». Sin lógica de negocio: las reglas del nombre y el borrado en
//! cascada viven en `application` y en el almacén.

use crate::input::{self, Spot, actions::GoBack};
use crate::theme;
use crate::widgets::button::{RING_ROOM, button};
use crate::widgets::collection_name::{actions, card, scrim};
use crate::widgets::icon::{self, glyph};
use crate::widgets::selectable::narrow_chip;
use crate::widgets::text_field::{Submit, TextField};
use application::ManageProfiles;
#[cfg(test)]
use application::ProfileError;
use domain::{Language, Profile};
use gpui::accesskit::Role;
use gpui::{
    ClickEvent, Context, Div, Entity, EventEmitter, FontWeight, ScrollHandle, Window, div,
    prelude::*, px,
};

/// Diálogo de crear o editar, y el de confirmar el borrado que se apila encima.
const DIALOG: &str = "profiles";
const CONFIRM: &str = "profiles-confirm";
const AVATAR: f32 = 144.;
/// Idioma del audio que se puede elegir en un perfil (CA-58.1).
const LANGUAGES: [(&str, Option<Language>, &str); 4] = [
    (
        "profiles/language/latino",
        Some(Language::SpanishLatam),
        "Latino",
    ),
    (
        "profiles/language/spain",
        Some(Language::SpanishSpain),
        "Castellano",
    ),
    (
        "profiles/language/english",
        Some(Language::English),
        "Inglés",
    ),
    ("profiles/language/none", None, "Sin preferencia"),
];

/// La persona eligió este perfil. Quien la escucha lo conserva en memoria (AD-49).
pub struct Chosen(pub Profile);
pub struct RetryStore;

impl EventEmitter<Chosen> for ProfilesView {}
impl EventEmitter<RetryStore> for ProfilesView {}

enum Form {
    Create,
    Edit(Profile),
}

pub struct ProfilesView {
    service: Result<ManageProfiles, String>,
    profiles: Vec<Profile>,
    /// «Editar perfiles»: tocar un perfil lo edita en lugar de elegirlo.
    managing: bool,
    form: Option<Form>,
    confirm: Option<Profile>,
    name: Entity<TextField>,
    /// El elegido en el formulario; se guarda con él.
    language: Option<Language>,
    /// Error del formulario (nombre vacío, largo o repetido, o fallo al guardar).
    error: Option<String>,
    /// Fallo de la pantalla en sí: leer la lista o elegir un perfil.
    notice: Option<String>,
    retrying: bool,
    scroll: ScrollHandle,
}

use crate::messages::profile as describe;

pub(crate) fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

impl ProfilesView {
    pub fn new(service: Result<ManageProfiles, String>, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| {
            let mut field = TextField::new("profiles/field", "Nombre", cx);
            field.initial = true;
            field
        });
        cx.subscribe(&name, |view, _, _: &Submit, cx| view.submit(cx))
            .detach();
        // Escribir borra el error del intento anterior.
        cx.observe(&name, |view, _, cx| {
            if view.error.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        let mut view = Self {
            service,
            profiles: Vec::new(),
            managing: false,
            form: None,
            confirm: None,
            name,
            language: None,
            error: None,
            notice: None,
            retrying: false,
            scroll: ScrollHandle::new(),
        };
        view.reload();
        view
    }

    /// Vuelve a «¿Quién está viendo?» con la lista al día (al cambiar de perfil).
    pub fn show(&mut self, cx: &mut Context<Self>) {
        self.managing = false;
        self.form = None;
        self.confirm = None;
        self.set_name("", cx);
        self.error = None;
        self.reload();
        cx.notify();
    }

    pub fn set_service(&mut self, service: Result<ManageProfiles, String>, cx: &mut Context<Self>) {
        self.service = service;
        self.retrying = false;
        input::reset(cx);
        self.show(cx);
    }

    // shortcut: el almacén es SQLite local y responde en microsegundos, así que se llama en el
    // hilo de la interfaz; pasar al executor de fondo (como `AddonsPanel`) si se vuelve lento.
    fn reload(&mut self) {
        self.notice = None;
        match &self.service {
            Ok(service) => match service.list() {
                Ok(profiles) => self.profiles = profiles,
                Err(error) => self.notice = Some(describe(&error)),
            },
            Err(message) => self.notice = Some(message.clone()),
        }
        // Sin perfiles solo cabe crear el primero (CA-23.1, CA-23.9).
        if self.notice.is_none() && self.profiles.is_empty() {
            self.language = None;
            self.form = Some(Form::Create);
        }
    }

    /// Sin perfiles el formulario va en la pantalla y no se puede cancelar.
    fn inline(&self) -> bool {
        self.profiles.is_empty()
    }

    fn spot(&self, key: &'static str) -> Spot {
        let spot = Spot::new(key);
        if self.inline() {
            spot
        } else {
            spot.in_dialog(DIALOG)
        }
    }

    fn open_form(&mut self, form: Form, cx: &mut Context<Self>) {
        let name = match &form {
            Form::Edit(profile) => profile.name.clone(),
            Form::Create => String::new(),
        };
        self.set_name(&name, cx);
        self.language = match &form {
            Form::Edit(profile) => profile.language,
            Form::Create => None,
        };
        self.error = None;
        self.form = Some(form);
        input::open_dialog(DIALOG, cx);
        cx.notify();
    }

    fn close_form(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        self.set_name("", cx);
        self.error = None;
        input::close_dialog(DIALOG, cx);
        cx.notify();
    }

    fn choose(&mut self, profile: &Profile, cx: &mut Context<Self>) {
        let Ok(service) = &self.service else { return };
        match service.choose(profile.id) {
            Ok(profile) => cx.emit(Chosen(profile)),
            Err(error) => {
                self.reload();
                // Sin perfiles queda el formulario del primero; el aviso lo taparía.
                if !self.inline() {
                    self.notice = Some(describe(&error));
                }
                cx.notify();
            }
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let Ok(service) = &self.service else { return };
        let name = self.name.read(cx).text().to_owned();
        let saved = match &self.form {
            Some(Form::Edit(profile)) => service.rename(profile.id, &name),
            _ => service.create(&name),
        };
        let first = self.inline();
        // El idioma se guarda aparte: si falla, el perfil ya existe y el formulario pasa a
        // editarlo, para que reintentar no lo duplique.
        let saved = match saved {
            Ok(profile) if profile.language != self.language => {
                match service.set_language(profile.id, self.language) {
                    Ok(profile) => Ok(profile),
                    Err(error) => {
                        let message = describe(&error);
                        self.form = Some(Form::Edit(profile));
                        self.reload();
                        if first {
                            input::open_dialog(DIALOG, cx);
                        }
                        self.error = Some(message);
                        cx.notify();
                        return;
                    }
                }
            }
            saved => saved,
        };
        match saved {
            Ok(profile) if first => {
                self.form = None;
                self.set_name("", cx);
                self.reload();
                cx.emit(Chosen(profile));
            }
            Ok(_) => {
                self.close_form(cx);
                self.reload();
            }
            Err(error) => self.error = Some(describe(&error)),
        }
        cx.notify();
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        let (Ok(service), Some(profile)) = (&self.service, self.confirm.take()) else {
            return;
        };
        match service.delete(profile.id) {
            Ok(()) => {
                self.form = None;
                self.set_name("", cx);
                self.reload();
                if self.inline() {
                    // Era el último: vuelve a pedir el primero, con el foco en su campo (CA-23.9).
                    self.managing = false;
                    input::reset(cx);
                } else {
                    input::close_dialog(CONFIRM, cx);
                    input::close_dialog(DIALOG, cx);
                }
            }
            Err(error) => {
                input::close_dialog(CONFIRM, cx);
                self.error = Some(describe(&error));
            }
        }
        cx.notify();
    }

    fn cancel_delete(&mut self, cx: &mut Context<Self>) {
        self.confirm = None;
        input::close_dialog(CONFIRM, cx);
        cx.notify();
    }

    /// Escape cierra el diálogo de arriba; sin diálogos, sale de «Editar perfiles».
    fn back(&mut self, cx: &mut Context<Self>) {
        match input::top_dialog(cx) {
            Some(CONFIRM) => self.cancel_delete(cx),
            Some(DIALOG) => self.close_form(cx),
            Some(_) => cx.propagate(),
            None if self.managing => {
                self.managing = false;
                cx.notify();
            }
            None => cx.propagate(),
        }
    }

    fn set_name(&mut self, name: &str, cx: &mut Context<Self>) {
        self.name.update(cx, |field, cx| field.set_text(name, cx));
    }

    fn avatar(profile: &Profile, size: f32, text: f32) -> Div {
        div()
            .w(px(size))
            .h(px(size))
            .flex_shrink_0()
            .rounded_full()
            .bg(theme::avatar(profile.id.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(text))
            .font_weight(FontWeight::BOLD)
            .child(initial(&profile.name))
    }

    fn tile(&self, index: usize, profile: &Profile, cx: &mut Context<Self>) -> Div {
        let target = profile.clone();
        let spot =
            Spot::new(format!("profiles/tile/{}", profile.id.0)).in_list(&self.scroll, index + 1);
        // El foco de partida es el primer perfil (CA-23.8).
        let spot = if index == 0 { spot.initial() } else { spot };
        // Un tono sólido por perfil: el resaltado del ratón es un borde, no el gris de `hover`.
        let circle = Self::avatar(profile, AVATAR, 64.)
            .id(("profile", index))
            .cursor_pointer()
            .hover(|el| el.border_4().border_color(theme::text_secondary()));
        let circle = input::clickable(circle, spot, cx, move |this, _: &ClickEvent, _, cx| {
            if this.managing {
                this.open_form(Form::Edit(target.clone()), cx);
            } else {
                this.choose(&target, cx);
            }
        });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .w(px(AVATAR + 24.))
            .child(circle)
            .child(div().text_xl().text_center().child(profile.name.clone()))
            // Alto fijo: el diseño no salta al entrar y salir de «Editar perfiles».
            .child(
                div()
                    .h(px(20.))
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .children(self.managing.then_some("Editar")),
            )
    }

    fn add_tile(&self, cx: &mut Context<Self>) -> Div {
        let circle = div()
            .id("profile-add")
            .w(px(AVATAR))
            .h(px(AVATAR))
            .rounded_full()
            .bg(theme::surface_color())
            .border_1()
            .border_color(theme::border())
            .flex()
            .items_center()
            .justify_center()
            .role(Role::Button)
            .aria_label("Agregar perfil")
            .child(glyph(icon::PLUS, theme::text()).size(px(32.)));
        let circle = input::clickable(
            theme::pointer(circle),
            Spot::new("profiles/add").in_list(&self.scroll, self.profiles.len() + 1),
            cx,
            |this, _: &ClickEvent, _, cx| this.open_form(Form::Create, cx),
        );
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .w(px(AVATAR + 24.))
            .child(circle)
            .child(div().text_xl().text_center().child("Agregar perfil"))
    }

    /// Panel con el campo del nombre: crear el primero, crear otro o renombrar.
    fn form_panel(&self, cx: &mut Context<Self>) -> Div {
        let (title, save) = match &self.form {
            Some(Form::Edit(_)) => ("Editar perfil", "Guardar"),
            _ if self.inline() => ("Crea tu perfil", "Crear y entrar"),
            _ => ("Nuevo perfil", "Crear"),
        };
        let (invalid, dialog) = (self.error.is_some(), (!self.inline()).then_some(DIALOG));
        self.name.update(cx, |field, _| {
            field.invalid = invalid;
            field.dialog = dialog;
        });
        let field = self.name.clone();
        let save = input::clickable(
            button("save", save, theme::selection_fill()),
            self.spot("profiles/save"),
            cx,
            |this, _: &ClickEvent, _, cx| this.submit(cx),
        );
        let cancel = (!self.inline()).then(|| {
            input::clickable(
                button("cancel", "Cancelar", theme::surface_2()),
                self.spot("profiles/cancel"),
                cx,
                |this, _: &ClickEvent, _, cx| this.close_form(cx),
            )
        });
        let delete = match &self.form {
            Some(Form::Edit(target)) => {
                let target = target.clone();
                Some(input::clickable(
                    button("delete", "Eliminar perfil", theme::surface_2())
                        .text_color(theme::error()),
                    self.spot("profiles/delete"),
                    cx,
                    move |this, _: &ClickEvent, _, cx| {
                        this.confirm = Some(target.clone());
                        input::open_dialog(CONFIRM, cx);
                        cx.notify();
                    },
                ))
            }
            _ => None,
        };
        // Eliminar, apartado a la izquierda; las otras acaban en el borde del campo (CA-57.10).
        let buttons = div().flex().flex_wrap().gap_2().children(delete).child(
            div()
                .flex()
                .gap_2()
                .when(!self.inline(), |end| end.ml_auto())
                .children(cancel)
                .child(save),
        );
        card()
            .child(div().text_xl().font_weight(FontWeight::BOLD).child(title))
            .children(self.inline().then(|| {
                div()
                    .text_color(theme::text_secondary())
                    .child("Solo necesitas un nombre. Se guarda en este equipo.")
            }))
            .child(field)
            .child(self.language_choice(cx))
            .children(
                self.error
                    .clone()
                    .map(|e| div().text_color(theme::error()).child(e)),
            )
            .child(buttons)
    }

    fn language_choice(&self, cx: &mut Context<Self>) -> Div {
        let chips = LANGUAGES.map(|(key, language, label)| {
            input::clickable(
                narrow_chip(key, label.into(), self.language == language),
                self.spot(key),
                cx,
                move |this, _: &ClickEvent, _, cx| {
                    this.language = language;
                    cx.notify();
                },
            )
        });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_sm().child("Idioma del audio"))
            .child(div().flex().flex_wrap().mx(px(-RING_ROOM)).children(chips))
            .child(
                div()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child("Las fuentes en este idioma salen primero."),
            )
    }

    fn confirm_panel(&self, profile: &Profile, cx: &mut Context<Self>) -> Div {
        card()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .child(format!("¿Eliminar el perfil «{}»?", profile.name)),
            )
            .child(div().text_color(theme::text_secondary()).child(
                "Se borran de este equipo su lista, progreso, historial y colecciones. \
                     No se puede deshacer.",
            ))
            .child(
                actions()
                    // La acción segura es el foco de partida.
                    .child(input::clickable(
                        button("confirm-cancel", "Cancelar", theme::selection_fill()),
                        Spot::new("profiles/confirm-cancel")
                            .in_dialog(CONFIRM)
                            .initial(),
                        cx,
                        |this, _: &ClickEvent, _, cx| this.cancel_delete(cx),
                    ))
                    .child(input::clickable(
                        button("confirm-delete", "Eliminar", theme::surface_2())
                            .text_color(theme::error()),
                        Spot::new("profiles/confirm-delete").in_dialog(CONFIRM),
                        cx,
                        |this, _: &ClickEvent, _, cx| this.delete(cx),
                    )),
            )
    }

    fn picker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let manage = input::clickable(
            button(
                "manage",
                if self.managing {
                    "Listo"
                } else {
                    "Editar perfiles"
                },
                theme::surface_color(),
            )
            .px_5()
            .py_2(),
            Spot::new("profiles/manage").in_list(&self.scroll, self.profiles.len() + 2),
            cx,
            |this, _: &ClickEvent, _, cx| {
                this.managing = !this.managing;
                cx.notify();
            },
        );
        div()
            .id("profiles-picker")
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .w_full()
            .min_h_0()
            .px_6()
            .flex()
            .flex_wrap()
            .items_start()
            .justify_center()
            .gap_10()
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_3xl()
                    .font_weight(FontWeight::BOLD)
                    .child(if self.managing {
                        "Editar perfiles"
                    } else {
                        "¿Quién está viendo?"
                    }),
            )
            .children(
                self.profiles
                    .iter()
                    .enumerate()
                    .map(|(i, profile)| self.tile(i, profile, cx)),
            )
            .child(self.add_tile(cx))
            .child(div().w_full().flex().justify_center().child(manage))
    }
}

/// Centra un panel sobre toda la pantalla; `input::dialog` lo pinta encima y bloquea lo demás.
fn modal(panel: Div) -> Div {
    scrim().child(panel)
}

impl Render for ProfilesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Sin perfiles y con la lista rota no hay nada que elegir ni crear: solo el aviso.
        let body = if !self.inline() {
            Some(self.picker(cx).into_any_element())
        } else if self.notice.is_none() {
            Some(self.form_panel(cx).into_any_element())
        } else {
            None
        };
        let form = (self.form.is_some() && !self.inline())
            .then(|| input::dialog(DIALOG, modal(self.form_panel(cx)), cx));
        let confirm = self
            .confirm
            .clone()
            .map(|profile| input::dialog(CONFIRM, modal(self.confirm_panel(&profile, cx)), cx));
        let page = div()
            .size_full()
            .on_action(cx.listener(|this, _: &GoBack, _, cx| this.back(cx)))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_6()
            .pt_16()
            .pb_6()
            .bg(theme::bg())
            .text_color(theme::text())
            .child(
                div()
                    .absolute()
                    .top_6()
                    .left_8()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .child("vttvBox"),
            )
            .children(body)
            .children(self.notice.clone().map(|message| {
                let notice = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded_md()
                    .bg(theme::surface_2())
                    .border_1()
                    .border_color(theme::error())
                    .child(message);
                if self.retrying {
                    notice.child("Abriendo…")
                } else if self.service.is_err() {
                    notice.child(input::clickable(
                        button("retry-store", "Reintentar", theme::selection_fill()),
                        Spot::new("profiles/retry").initial(),
                        cx,
                        |this, _: &ClickEvent, _, cx| {
                            if !this.retrying {
                                this.retrying = true;
                                cx.emit(RetryStore);
                                cx.notify();
                            }
                        },
                    ))
                } else {
                    notice
                }
            }))
            .children(form)
            .children(confirm);
        input::root(page, cx)
    }
}

#[cfg(test)]
pub(crate) use tests::service;

#[cfg(test)]
mod tests {
    use super::*;
    use application::ProfileStore;
    use domain::ProfileId;
    use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, point};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    /// Almacén en memoria con la unicidad sin distinguir mayúsculas del real.
    /// El segundo campo hace que falle guardar el idioma.
    #[derive(Default)]
    struct Memory(Mutex<(i64, Vec<Profile>)>, AtomicBool);

    impl ProfileStore for Memory {
        fn list(&self) -> Result<Vec<Profile>, ProfileError> {
            Ok(self.0.lock().unwrap().1.clone())
        }
        fn insert(&self, name: &str) -> Result<Profile, ProfileError> {
            let mut state = self.0.lock().unwrap();
            if state
                .1
                .iter()
                .any(|p| p.name.to_lowercase() == name.to_lowercase())
            {
                return Err(ProfileError::DuplicateName);
            }
            state.0 += 1;
            let profile = Profile {
                id: ProfileId(state.0),
                name: name.into(),
                language: None,
            };
            state.1.push(profile.clone());
            Ok(profile)
        }
        fn rename(&self, id: ProfileId, name: &str) -> Result<Profile, ProfileError> {
            let mut state = self.0.lock().unwrap();
            let at = (state.1.iter().position(|p| p.id == id)).ok_or(ProfileError::NotFound)?;
            state.1[at].name = name.into();
            Ok(state.1[at].clone())
        }
        fn set_language(
            &self,
            id: ProfileId,
            language: Option<domain::Language>,
        ) -> Result<Profile, ProfileError> {
            if self.1.load(Ordering::SeqCst) {
                return Err(ProfileError::NotFound);
            }
            let mut state = self.0.lock().unwrap();
            let at = (state.1.iter().position(|p| p.id == id)).ok_or(ProfileError::NotFound)?;
            state.1[at].language = language;
            Ok(state.1[at].clone())
        }
        fn delete(&self, id: ProfileId) -> Result<(), ProfileError> {
            self.0.lock().unwrap().1.retain(|p| p.id != id);
            Ok(())
        }
    }

    /// Servicio con perfiles ya creados.
    pub(crate) fn service(names: &[&str]) -> ManageProfiles {
        let service = ManageProfiles::new(Arc::new(Memory::default()));
        for name in names {
            service.create(name).unwrap();
        }
        service
    }

    fn names(view: &gpui::Entity<ProfilesView>, cx: &mut gpui::VisualTestContext) -> Vec<String> {
        view.read_with(cx, |view, _| {
            (view.profiles.iter()).map(|p| p.name.clone()).collect()
        })
    }

    fn focused(key: &str, cx: &mut gpui::VisualTestContext) -> bool {
        cx.update(|window, cx| input::is_focused(key, window, cx))
    }

    fn click(key: &str, cx: &mut gpui::VisualTestContext) {
        let at = cx.update(|_, cx| input::center_for_test(key, cx));
        cx.simulate_click(at, Modifiers::default());
    }

    fn open<'a>(
        names: &[&str],
        cx: &'a mut TestAppContext,
    ) -> (gpui::Entity<ProfilesView>, &'a mut gpui::VisualTestContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let service = service(names);
        cx.add_window_view(|_, cx| ProfilesView::new(Ok(service), cx))
    }

    #[gpui::test]
    fn a_clean_install_asks_for_the_first_profile_with_the_field_focused(cx: &mut TestAppContext) {
        let (view, cx) = open(&[], cx);
        cx.run_until_parked();

        assert!(view.read_with(cx, |view, _| view.inline()));
        assert!(focused("profiles/field", cx));
        // Solo un nombre: no hay más campos que pedir (CA-23.3).
        cx.update(|_, cx| assert!(input::top_dialog(cx).is_none()));
    }

    #[gpui::test]
    fn the_first_profile_is_focused_and_enter_chooses_it(cx: &mut TestAppContext) {
        let (view, cx) = open(&["Ana", "Luis"], cx);
        cx.run_until_parked();
        let chosen = Arc::new(Mutex::new(None));
        let sink = chosen.clone();
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, event: &Chosen, _| {
                *sink.lock().unwrap() = Some(event.0.name.clone());
            })
            .detach();
        });
        assert!(focused("profiles/tile/1", cx));

        cx.simulate_keystrokes("right enter");

        assert_eq!(chosen.lock().unwrap().as_deref(), Some("Luis"));
    }

    #[gpui::test]
    fn a_long_picker_scrolls_to_edit_profiles(cx: &mut TestAppContext) {
        let names: Vec<_> = (1..=40).map(|i| format!("Perfil {i}")).collect();
        let (view, cx) = open(&names.iter().map(String::as_str).collect::<Vec<_>>(), cx);
        cx.run_until_parked();
        let scroll = view.read_with(cx, |view, _| view.scroll.clone());
        let manage_center = |cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| input::center_for_test("profiles/manage", cx))
        };
        assert!(!scroll.bounds().contains(&manage_center(cx)));

        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.simulate_event(ScrollEvent {
            position: scroll.bounds().center(),
            delta: ScrollDelta::Pixels(point(px(0.), -scroll.max_offset().y)),
            ..ScrollEvent::default()
        });

        let center = manage_center(cx);
        assert!(
            scroll.bounds().contains(&center),
            "centro {center:?}, área {:?}, desplazamiento {:?}/{:?}",
            scroll.bounds(),
            scroll.offset(),
            scroll.max_offset(),
        );
        click("profiles/manage", cx);
        assert!(view.read_with(cx, |view, _| view.managing));
    }

    #[gpui::test]
    fn errors_for_an_empty_long_or_repeated_name_are_shown(cx: &mut TestAppContext) {
        let (view, cx) = open(&["Ana"], cx);
        cx.run_until_parked();
        click("profiles/add", cx);
        let error = |cx: &mut gpui::VisualTestContext| view.read_with(cx, |v, _| v.error.clone());

        cx.simulate_keystrokes("enter");
        assert_eq!(
            error(cx).as_deref(),
            Some("El nombre del perfil está vacío.")
        );

        cx.simulate_keystrokes("a n a");
        assert_eq!(error(cx), None);
        cx.simulate_keystrokes("enter");
        assert_eq!(
            error(cx).as_deref(),
            Some("Ya existe un perfil con ese nombre.")
        );

        for _ in 0..22 {
            cx.simulate_keystrokes("x");
        }
        cx.simulate_keystrokes("enter");
        assert_eq!(
            error(cx).as_deref(),
            Some("El nombre del perfil admite hasta 24 caracteres.")
        );
        assert_eq!(names(&view, cx), ["Ana"]);
    }

    #[gpui::test]
    fn adding_a_profile_lists_it_and_escape_closes_the_form(cx: &mut TestAppContext) {
        let (view, cx) = open(&["Ana"], cx);
        cx.run_until_parked();
        click("profiles/add", cx);
        assert!(focused("profiles/field", cx));

        cx.simulate_keystrokes("escape");
        assert!(view.read_with(cx, |v, _| v.form.is_none()));
        assert!(focused("profiles/add", cx));

        click("profiles/add", cx);
        cx.simulate_keystrokes("l u i s enter");
        cx.run_until_parked();

        assert_eq!(names(&view, cx), ["Ana", "luis"]);
        assert!(view.read_with(cx, |v, _| v.form.is_none()));
    }

    #[gpui::test]
    fn renaming_keeps_the_profile_and_deleting_asks_for_confirmation(cx: &mut TestAppContext) {
        let (view, cx) = open(&["Ana", "Luis"], cx);
        cx.run_until_parked();
        click("profiles/manage", cx);
        click("profiles/tile/1", cx);
        assert!(focused("profiles/field", cx));

        cx.simulate_keystrokes("backspace backspace backspace z o e down down down right");
        assert!(focused("profiles/save", cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(names(&view, cx), ["zoe", "Luis"]);

        click("profiles/tile/1", cx);
        click("profiles/delete", cx);
        // El borrado espera la confirmación, con «Cancelar» como foco de partida.
        assert_eq!(names(&view, cx), ["zoe", "Luis"]);
        assert!(focused("profiles/confirm-cancel", cx));
        cx.simulate_keystrokes("escape");
        assert_eq!(names(&view, cx), ["zoe", "Luis"]);
        assert!(focused("profiles/delete", cx));

        click("profiles/delete", cx);
        click("profiles/confirm-delete", cx);
        cx.run_until_parked();

        assert_eq!(names(&view, cx), ["Luis"]);
        assert!(view.read_with(cx, |v, _| v.form.is_none() && v.confirm.is_none()));
        cx.update(|_, cx| assert!(input::top_dialog(cx).is_none()));
    }

    #[gpui::test]
    fn deleting_the_last_profile_asks_for_a_new_first_one(cx: &mut TestAppContext) {
        let (view, cx) = open(&["Ana"], cx);
        cx.run_until_parked();
        click("profiles/manage", cx);
        click("profiles/tile/1", cx);
        click("profiles/delete", cx);
        click("profiles/confirm-delete", cx);
        cx.run_until_parked();

        assert!(names(&view, cx).is_empty());
        assert!(view.read_with(cx, |v, _| v.inline() && !v.managing));
        assert!(focused("profiles/field", cx));
    }

    fn languages(store: &Memory) -> Vec<(String, Option<Language>)> {
        let profiles = store.list().unwrap();
        profiles.into_iter().map(|p| (p.name, p.language)).collect()
    }

    fn open_store(
        store: Arc<Memory>,
        cx: &mut TestAppContext,
    ) -> (gpui::Entity<ProfilesView>, &mut gpui::VisualTestContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let service = ManageProfiles::new(store);
        cx.add_window_view(|_, cx| ProfilesView::new(Ok(service), cx))
    }

    #[gpui::test]
    fn the_audio_language_is_chosen_when_creating_and_editing(cx: &mut TestAppContext) {
        let store = Arc::new(Memory::default());
        store.insert("Ana").unwrap();
        let (view, cx) = open_store(store.clone(), cx);
        cx.run_until_parked();

        // Uno nuevo empieza sin preferencia y con el foco en el nombre.
        click("profiles/add", cx);
        assert!(focused("profiles/field", cx));
        assert_eq!(view.read_with(cx, |v, _| v.language), None);
        // Las flechas bajan del nombre a las fichas.
        cx.simulate_keystrokes("l u i s down left left");
        assert!(focused("profiles/language/latino", cx));
        cx.simulate_keystrokes("enter");
        click("profiles/save", cx);
        assert_eq!(
            languages(&store),
            [
                ("Ana".into(), None),
                ("luis".into(), Some(Language::SpanishLatam))
            ]
        );

        // Al editar se ve el guardado, y se puede quitar.
        click("profiles/manage", cx);
        click("profiles/tile/2", cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.language),
            Some(Language::SpanishLatam)
        );
        click("profiles/language/none", cx);
        click("profiles/save", cx);
        assert_eq!(languages(&store)[1], ("luis".into(), None));
    }

    /// Las cuatro fichas caben en una línea en los dos modos.
    #[gpui::test]
    fn the_language_chips_fit_in_one_line(cx: &mut TestAppContext) {
        let (_, cx) = open_store(Arc::new(Memory::default()), cx);
        for rem in [16., 20.] {
            cx.update(|window, _| window.set_rem_size(gpui::px(rem)));
            cx.run_until_parked();
            let tops: Vec<_> = LANGUAGES
                .map(|(key, ..)| cx.update(|_, cx| input::center_for_test(key, cx).y))
                .to_vec();
            assert!(tops.iter().all(|&top| top == tops[0]), "{rem}: {tops:?}");
        }
    }

    #[gpui::test]
    fn a_language_that_fails_to_save_does_not_duplicate_the_new_profile(cx: &mut TestAppContext) {
        for names in [&["Ana"][..], &[]] {
            let store = Arc::new(Memory::default());
            for name in names {
                store.insert(name).unwrap();
            }
            store.1.store(true, Ordering::SeqCst);
            let (view, cx) = open_store(store.clone(), cx);
            cx.run_until_parked();
            if !names.is_empty() {
                click("profiles/add", cx);
            }
            cx.simulate_keystrokes("l u i s");
            click("profiles/language/english", cx);
            click("profiles/save", cx);

            assert_eq!(languages(&store).len(), names.len() + 1);
            assert!(view.read_with(cx, |v, _| matches!(v.form, Some(Form::Edit(_)))));
            assert!(view.read_with(cx, |v, _| v.error.is_some()));

            store.1.store(false, Ordering::SeqCst);
            click("profiles/save", cx);
            assert_eq!(languages(&store).len(), names.len() + 1);
            assert_eq!(
                languages(&store).last(),
                Some(&("luis".into(), Some(Language::English)))
            );
            assert!(view.read_with(cx, |v, _| v.form.is_none()));
        }
    }

    #[test]
    fn the_initial_is_the_uppercase_first_letter() {
        assert_eq!(initial("ángela"), "Á");
        assert_eq!(initial(""), "");
    }
}
