//! Selector y gestión de perfiles locales (HU-23, AD-49, AD-51): primer perfil, «¿Quién está
//! viendo?», «Editar perfiles» y la pregunta del idioma (HU-66). Sin lógica de negocio: las reglas del nombre y el borrado en
//! cascada viven en `application` y en el almacén.

use crate::input::{self, Spot, actions::GoBack};
use crate::screens::library::Languages;
use crate::theme;
use crate::widgets::avatar::ringed_avatar;
use crate::widgets::button::{RING_ROOM, button, confirm_button};
use crate::widgets::collection_name::{actions, card, scrim};
use crate::widgets::icon::{self, glyph};
use crate::widgets::selectable::narrow_chip;
use crate::widgets::text_field::{Submit, TextField};
use application::ManageProfiles;
#[cfg(test)]
use application::ProfileError;
use domain::{AudioPreference, Language, Preferences, Profile, ProfileId};
use gpui::accesskit::Role;
use gpui::{
    ClickEvent, Context, Div, Entity, EventEmitter, FontWeight, ScrollHandle, SharedString, Window,
    div, prelude::*, px, rems,
};

/// Diálogo de crear o editar, y el de confirmar el borrado que se apila encima.
const DIALOG: &str = "profiles";
const CONFIRM: &str = "profiles-confirm";
const AVATAR: f32 = 144.;
/// Entre el círculo y su anillo de foco.
const RING_GAP: f32 = 6.;
/// Audio y subtítulos que se pueden elegir en un perfil (CA-60.1). Los demás idiomas de audio
/// van tras «Más idiomas» (CA-66.8).
const AUDIO: [(&str, Option<AudioPreference>, &str); 6] = [
    (
        "profiles/audio/latino",
        Some(AudioPreference::Language(Language::SpanishLatam)),
        "Latino",
    ),
    (
        "profiles/audio/spain",
        Some(AudioPreference::Language(Language::SpanishSpain)),
        "España",
    ),
    (
        "profiles/audio/english",
        Some(AudioPreference::Language(Language::English)),
        "Inglés",
    ),
    (
        "profiles/audio/japanese",
        Some(AudioPreference::Language(Language::Japanese)),
        "Japonés",
    ),
    (
        "profiles/audio/original",
        Some(AudioPreference::Original),
        "Idioma original",
    ),
    ("profiles/audio/none", None, "Sin preferencia"),
];
const MORE: &str = "profiles/audio/more";
const SUBTITLES: [(&str, Option<Language>, &str); 4] = [
    ("profiles/subtitles/none", None, "Ninguno"),
    (
        "profiles/subtitles/latino",
        Some(Language::SpanishLatam),
        "Latino",
    ),
    (
        "profiles/subtitles/spain",
        Some(Language::SpanishSpain),
        "España",
    ),
    (
        "profiles/subtitles/english",
        Some(Language::English),
        "Inglés",
    ),
];

/// La persona eligió este perfil. Quien la escucha lo conserva en memoria (AD-49).
pub struct Chosen(pub Profile);
/// La persona vio audio y subtítulos de este perfil y los guardó: no se le pregunta (CA-66.7).
pub struct LanguagesChosen(pub ProfileId);
/// Pide volver a abrir los datos del dispositivo.
pub struct RetryStore;

impl EventEmitter<Chosen> for ProfilesView {}
impl EventEmitter<LanguagesChosen> for ProfilesView {}
impl EventEmitter<RetryStore> for ProfilesView {}

enum Form {
    Create,
    Edit(Profile),
}

/// Pantalla para elegir, crear, editar y eliminar perfiles.
pub struct ProfilesView {
    service: Result<ManageProfiles, String>,
    profiles: Vec<Profile>,
    /// «Editar perfiles»: tocar un perfil lo edita en lugar de elegirlo.
    managing: bool,
    form: Option<Form>,
    confirm: Option<Profile>,
    name: Entity<TextField>,
    /// Lo elegido en el formulario; se guarda con él.
    preferences: Preferences,
    /// Se pidió ver «Más idiomas».
    more: bool,
    /// El perfil al que se le pregunta su idioma antes de entrar.
    asking: Option<Profile>,
    /// Error del formulario (nombre vacío, largo o repetido, o fallo al guardar).
    error: Option<String>,
    /// Fallo de la pantalla en sí: leer la lista o elegir un perfil.
    notice: Option<String>,
    retrying: bool,
    scroll: ScrollHandle,
}

use crate::messages::profile as describe;

/// Inicial del nombre en mayúscula, para el avatar.
pub(crate) fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

impl ProfilesView {
    /// Crea la pantalla. Con un error en `service` muestra su texto y ofrece reintentar.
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
            preferences: Preferences::default(),
            more: false,
            asking: None,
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
        self.asking = None;
        self.set_name("", cx);
        self.error = None;
        self.reload();
        cx.notify();
    }

    /// La primera vez que entra un perfil que no eligió idioma (CA-66.7).
    pub fn ask(&mut self, profile: Profile, cx: &mut Context<Self>) {
        self.preferences = profile.preferences;
        self.more = false;
        self.error = None;
        self.asking = Some(profile);
        input::reset(cx);
        cx.notify();
    }

    /// Guarda también «Sin preferencia» y «Ninguno», y entra.
    fn answer(&mut self, cx: &mut Context<Self>) {
        let (Ok(service), Some(profile)) = (&self.service, &self.asking) else {
            return;
        };
        match service.set_preferences(profile.id, self.preferences) {
            Ok(profile) => {
                self.asking = None;
                self.reload();
                cx.emit(LanguagesChosen(profile.id));
                cx.emit(Chosen(profile));
            }
            Err(error) => self.error = Some(describe(&error)),
        }
        cx.notify();
    }

    /// Cambia el servicio tras reintentar y vuelve a leer los perfiles.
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
            self.preferences = Preferences::default();
            self.form = Some(Form::Create);
        }
    }

    /// Sin perfiles el formulario va en la pantalla y no se puede cancelar.
    fn inline(&self) -> bool {
        self.profiles.is_empty()
    }

    fn spot(&self, key: impl Into<SharedString>) -> Spot {
        let spot = Spot::new(key);
        if self.inline() || self.asking.is_some() {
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
        self.preferences = match &form {
            Form::Edit(profile) => profile.preferences,
            Form::Create => Preferences::default(),
        };
        self.error = None;
        self.more = false;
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
        // Los idiomas se guardan aparte: si falla, el perfil ya existe y el formulario pasa a
        // editarlo, para que reintentar no lo duplique.
        let saved = match saved {
            Ok(profile) if profile.preferences != self.preferences => {
                match service.set_preferences(profile.id, self.preferences) {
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
        // El formulario ya preguntó (CA-66.7).
        if let Ok(profile) = &saved
            && Languages::on(cx)
        {
            cx.emit(LanguagesChosen(profile.id));
        }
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

    /// Escape cierra el diálogo de arriba; sin diálogos, sale de la pregunta del idioma (sin
    /// guardar) o de «Editar perfiles».
    fn back(&mut self, cx: &mut Context<Self>) {
        if let Some(profile) = self.asking.take() {
            input::reset(cx);
            input::refocus(format!("profiles/tile/{}", profile.id.0), cx);
            cx.notify();
            return;
        }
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

    fn tile(&self, index: usize, profile: &Profile, lit: Lit, cx: &mut Context<Self>) -> Div {
        let target = profile.clone();
        let key = SharedString::from(format!("profiles/tile/{}", profile.id.0));
        let spot = Spot::new(key.clone()).in_list(&self.scroll, index + 1);
        // El foco de partida es el primer perfil (CA-23.8).
        let spot = if index == 0 { spot.initial() } else { spot };
        let circle = ringed_avatar(profile.id.0, px(AVATAR), px(RING_GAP));
        let circle = input::clickable(
            circle_button(circle, key.clone(), profile.name.clone().into(), cx),
            spot,
            cx,
            move |this, _: &ClickEvent, _, cx| {
                if this.managing {
                    this.open_form(Form::Edit(target.clone()), cx);
                } else {
                    this.choose(&target, cx);
                }
            },
        );
        column(circle, profile.name.clone().into(), lit.of(&key))
            // Alto fijo: el diseño no salta al entrar y salir de «Editar perfiles».
            .child(
                div()
                    .h(px(20.))
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .children(self.managing.then_some("Editar")),
            )
    }

    fn add_tile(&self, lit: Lit, cx: &mut Context<Self>) -> Div {
        let key = SharedString::from("profiles/add");
        let face = div()
            .size(px(AVATAR))
            .rounded_full()
            .bg(theme::surface_color())
            .border_1()
            .border_color(theme::border())
            .flex()
            .items_center()
            .justify_center()
            .child(glyph(icon::PLUS, theme::text()).size(px(32.)));
        let circle = div()
            .flex_none()
            .rounded_full()
            .p(px(RING_GAP))
            .m(px(-RING_GAP))
            .child(face);
        let circle = input::clickable(
            circle_button(circle, key.clone(), "Agregar perfil".into(), cx),
            Spot::new(key.clone()).in_list(&self.scroll, self.profiles.len() + 1),
            cx,
            |this, _: &ClickEvent, _, cx| this.open_form(Form::Create, cx),
        );
        column(circle, "Agregar perfil".into(), lit.of(&key))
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
            confirm_button("save", save).debug_selector(|| "profiles-save".into()),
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
            .debug_selector(|| "profiles-card".into())
            // En la pantalla del primer perfil hay menos alto que en el diálogo.
            .when(self.inline(), |card| card.gap_2())
            .child(div().text_xl().font_weight(FontWeight::BOLD).child(title))
            .children(self.inline().then(|| {
                div()
                    .text_color(theme::text_secondary())
                    .child("Solo necesitas un nombre. Se guarda en este equipo.")
            }))
            .child(field)
            .when(Languages::on(cx), |card| {
                card.children(self.language_choices(cx))
            })
            .children(
                self.error
                    .clone()
                    .map(|e| div().text_color(theme::error()).child(e)),
            )
            .child(buttons)
    }

    /// Audio y subtítulos, iguales en el formulario y en la pregunta.
    fn language_choices(&self, cx: &mut Context<Self>) -> [Div; 2] {
        let fixed = AUDIO
            .iter()
            .map(|&(key, value, label)| (SharedString::from(key), value, label));
        // «Español» llega de la versión publicada: solo se ofrece a quien ya lo tiene.
        let others = Language::MORE_AUDIO_CHOICES
            .into_iter()
            .chain([Language::Spanish])
            .map(|language| (language, Some(AudioPreference::Language(language))))
            .filter(|&(language, value)| {
                self.preferences.audio == value || self.more && language != Language::Spanish
            })
            .map(|(language, value)| {
                let key = format!("profiles/audio/{}", language.code());
                (key.into(), value, language.name().unwrap_or_default())
            });
        let mut audio: Vec<_> = fixed
            .chain(others)
            .map(|(key, value, label)| {
                let chosen = self.preferences.audio == value;
                self.option(key, label, chosen, cx, move |view| {
                    view.preferences.audio = value;
                })
            })
            .collect();
        if !self.more {
            audio.push(self.option(MORE.into(), "Más idiomas", false, cx, |view| {
                view.more = true;
            }));
        }
        let subtitles = SUBTITLES.iter().map(|&(key, value, label)| {
            let chosen = self.preferences.subtitles == value;
            self.option(key.into(), label, chosen, cx, move |view| {
                view.preferences.subtitles = value;
            })
        });
        [
            group("Audio", audio),
            group("Subtítulos", subtitles.collect()),
        ]
    }

    /// Una ficha de `language_choices`.
    fn option(
        &self,
        key: SharedString,
        label: &'static str,
        chosen: bool,
        cx: &mut Context<Self>,
        choose: impl Fn(&mut Self) + 'static,
    ) -> gpui::Stateful<Div> {
        let selector = key.to_string();
        let chip =
            narrow_chip(key.clone(), label.into(), chosen).debug_selector(move || selector.clone());
        let mut spot = self.spot(key.clone());
        // La pregunta empieza en la primera opción de audio.
        if self.asking.is_some() && key == AUDIO[0].0 {
            spot = spot.initial();
        }
        input::clickable(chip, spot, cx, move |this, _: &ClickEvent, _, cx| {
            choose(this);
            // La ficha «Más idiomas» desaparece: el foco pasa al primero de ellos.
            if key == MORE {
                input::refocus("profiles/audio/fr", cx);
            }
            cx.notify();
        })
    }

    /// Antes de entrar por primera vez: una sola pantalla y un solo botón.
    fn question(&self, profile: &Profile, cx: &mut Context<Self>) -> Div {
        let proceed = input::clickable(
            confirm_button("continue", "Continuar").debug_selector(|| "profiles-continue".into()),
            self.spot("profiles/continue"),
            cx,
            |this, _: &ClickEvent, _, cx| this.answer(cx),
        );
        div()
            .debug_selector(|| "profiles-question".into())
            .w_full()
            .max_w(rems(34.))
            .px_6()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_color(theme::text_secondary())
                    .child(profile.name.clone()),
            )
            .child(
                div()
                    .text_3xl()
                    .font_weight(FontWeight::BOLD)
                    .child("¿En qué idioma quieres ver?"),
            )
            .children(self.language_choices(cx))
            .children(
                self.error
                    .clone()
                    .map(|e| div().text_color(theme::error()).child(e)),
            )
            .child(div().flex().justify_end().child(proceed))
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
                        button("confirm-cancel", "Cancelar", theme::surface_2()),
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

    fn picker(&self, lit: &Lit, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .map(|(i, profile)| self.tile(i, profile, lit.clone(), cx)),
            )
            .child(self.add_tile(lit.clone(), cx))
            .child(div().w_full().flex().justify_center().child(manage))
    }
}

/// El elemento enfocado, mientras el anillo esté a la vista.
#[derive(Clone)]
struct Lit(Option<SharedString>);

impl Lit {
    /// `None` si no hay nada que destacar; si no, si es `key`.
    fn of(&self, key: &SharedString) -> Option<bool> {
        self.0.as_ref().map(|lit| lit == key)
    }
}

/// Lo que se pulsa de un perfil.
fn circle_button(
    circle: Div,
    key: SharedString,
    name: SharedString,
    cx: &mut Context<ProfilesView>,
) -> gpui::Stateful<Div> {
    let circle = circle
        .id(key)
        .role(Role::Button)
        .aria_label(name)
        .cursor_pointer();
    input::hover_ring(circle, cx)
}

/// Un perfil con su nombre, que se destaca o se apaga según dónde esté el foco.
fn column(circle: gpui::Stateful<Div>, name: SharedString, lit: Option<bool>) -> Div {
    let name = div().w_full().text_xl().text_center().child(name);
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .w(px(AVATAR + 24.))
        .child(circle)
        .child(match lit {
            Some(true) => name.font_weight(FontWeight::BOLD),
            Some(false) => name.text_color(theme::text_secondary()),
            None => name,
        })
}

/// Un grupo de fichas con su título.
fn group(heading: &'static str, chips: Vec<gpui::Stateful<Div>>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().child(heading))
        .child(div().flex().flex_wrap().mx(px(-RING_ROOM)).children(chips))
}

/// Centra un panel sobre toda la pantalla; `input::dialog` lo pinta encima y bloquea lo demás.
fn modal(panel: Div) -> Div {
    scrim().child(panel)
}

impl Render for ProfilesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = input::focused(window, cx)
            .filter(|key| key == "profiles/add" || key.starts_with("profiles/tile/"));
        let lit = Lit(focused.filter(|_| input::ring_visible(cx)));
        // Sin perfiles y con la lista rota no hay nada que elegir ni crear: solo el aviso.
        let body = if let Some(profile) = self.asking.clone() {
            Some(self.question(&profile, cx).into_any_element())
        } else if !self.inline() {
            Some(self.picker(&lit, cx).into_any_element())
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
            // El primer perfil usa todo el alto: su formulario es lo único que hay.
            .when(!self.inline(), |page| page.pt_16().pb_6())
            .bg(theme::bg())
            .text_color(theme::text())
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
                        button("retry-store", "Reintentar", theme::surface_2()),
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
                preferences: Preferences::default(),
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
        fn set_preferences(
            &self,
            id: ProfileId,
            preferences: Preferences,
        ) -> Result<Profile, ProfileError> {
            if self.1.load(Ordering::SeqCst) {
                return Err(ProfileError::NotFound);
            }
            let mut state = self.0.lock().unwrap();
            let at = (state.1.iter().position(|p| p.id == id)).ok_or(ProfileError::NotFound)?;
            state.1[at].preferences = preferences;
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

    /// CA-77.1: el anillo se pinta por dentro del elemento, así que la imagen no puede llegar al
    /// borde o lo tapa entero.
    #[gpui::test]
    fn the_avatar_leaves_room_for_its_focus_ring(cx: &mut TestAppContext) {
        let (_, cx) = open(&["Ana"], cx);
        cx.run_until_parked();
        let ring = cx.debug_bounds("avatar-ring").unwrap();
        let face = cx.debug_bounds("avatar-face").unwrap();
        assert_eq!(face.size.width, px(AVATAR));
        assert!(
            face.left() - ring.left() >= px(RING_GAP),
            "{ring:?} {face:?}"
        );
        assert!(ring.right() - face.right() >= px(RING_GAP));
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

        cx.simulate_keystrokes(
            "backspace backspace backspace z o e down down down down right right",
        );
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

    fn languages(store: &Memory) -> Vec<(String, Preferences)> {
        let profiles = store.list().unwrap();
        profiles
            .into_iter()
            .map(|p| (p.name, p.preferences))
            .collect()
    }

    fn preferences(audio: Option<Language>, subtitles: Option<Language>) -> Preferences {
        Preferences {
            audio: audio.map(AudioPreference::Language),
            subtitles,
        }
    }

    fn open_store(
        store: Arc<Memory>,
        cx: &mut TestAppContext,
    ) -> (gpui::Entity<ProfilesView>, &mut gpui::VisualTestContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let service = ManageProfiles::new(store);
        cx.add_window_view(|_, cx| ProfilesView::new(Ok(service), cx))
    }

    /// CA-61.2: apagado, el formulario solo pide el nombre y guardar conserva lo elegido.
    #[gpui::test]
    fn with_languages_off_the_form_hides_them_and_keeps_the_choice(cx: &mut TestAppContext) {
        let store = Arc::new(Memory::default());
        let id = store.insert("Ana").unwrap().id;
        let chosen = preferences(Some(Language::SpanishLatam), None);
        store.set_preferences(id, chosen).unwrap();
        cx.update(|cx| cx.set_global(Languages(false)));
        let (_, cx) = open_store(store.clone(), cx);
        cx.run_until_parked();
        click("profiles/manage", cx);
        click("profiles/tile/1", cx);
        assert!(!cx.update(|_, cx| input::is_painted_for_test(AUDIO[0].0, cx)));
        cx.simulate_keystrokes("x");
        click("profiles/save", cx);
        let saved = store.list().unwrap().remove(0);
        assert_eq!((saved.name.as_str(), saved.preferences), ("Anax", chosen));
    }

    #[gpui::test]
    fn audio_and_subtitles_are_chosen_when_creating_and_editing(cx: &mut TestAppContext) {
        let store = Arc::new(Memory::default());
        store.insert("Ana").unwrap();
        let (view, cx) = open_store(store.clone(), cx);
        cx.run_until_parked();
        let chosen = |cx: &mut gpui::VisualTestContext| view.read_with(cx, |v, _| v.preferences);

        // Uno nuevo empieza sin preferencia y con el foco en el nombre.
        click("profiles/add", cx);
        assert!(focused("profiles/field", cx));
        assert_eq!(chosen(cx), Preferences::default());
        // Las flechas bajan del nombre a las fichas.
        cx.simulate_keystrokes("l u i s down");
        assert!(AUDIO.iter().any(|&(key, ..)| focused(key, cx)));
        click("profiles/audio/latino", cx);
        click("profiles/save", cx);
        let latino = preferences(Some(Language::SpanishLatam), None);
        assert_eq!(
            languages(&store),
            [
                ("Ana".into(), Preferences::default()),
                ("luis".into(), latino)
            ]
        );

        // Al editar se ve lo guardado; audio y subtítulos se guardan juntos.
        click("profiles/manage", cx);
        click("profiles/tile/2", cx);
        assert_eq!(chosen(cx), latino);
        click("profiles/audio/original", cx);
        click("profiles/subtitles/spain", cx);
        click("profiles/save", cx);
        assert_eq!(
            languages(&store)[1].1,
            Preferences {
                audio: Some(AudioPreference::Original),
                subtitles: Some(Language::SpanishSpain),
            }
        );

        click("profiles/tile/2", cx);
        click("profiles/audio/none", cx);
        click("profiles/subtitles/none", cx);
        click("profiles/save", cx);
        assert_eq!(languages(&store)[1].1, Preferences::default());
    }

    /// CA-60.1: a 960×600, en Escritorio y en Televisión, el diálogo más alto cabe entero.
    #[gpui::test]
    fn the_profile_dialog_fits_a_960_by_600_window(cx: &mut TestAppContext) {
        let store = Arc::new(Memory::default());
        store.insert("Ana").unwrap();
        let (view, cx) = open_store(store.clone(), cx);
        cx.simulate_resize(gpui::size(px(960.), px(600.)));
        click("profiles/manage", cx);
        click("profiles/tile/1", cx);
        // Con «Eliminar perfil» y una línea de error, que es lo más alto.
        view.update(cx, |view, cx| {
            view.error = Some("Ya existe un perfil con ese nombre.".into());
            cx.notify();
        });
        for rem in [16., 20.] {
            cx.update(|window, _| {
                window.set_rem_size(px(rem));
                window.refresh();
            });
            cx.run_until_parked();
            let card = cx.debug_bounds("profiles-card").unwrap();
            let save = cx.debug_bounds("profiles-save").unwrap();
            assert!(
                card.origin.y >= px(0.) && card.bottom() <= px(600.),
                "{rem}: {card:?}"
            );
            assert!(save.bottom() <= px(600.), "{rem}: {save:?}");
        }
    }

    /// CA-66.8: «Más idiomas» los muestra ahí mismo, se guardan y el ya elegido no se pierde.
    #[gpui::test]
    fn more_languages_show_in_place_and_the_chosen_one_is_kept(cx: &mut TestAppContext) {
        let store = Arc::new(Memory::default());
        store.insert("Ana").unwrap();
        let (_, cx) = open_store(store.clone(), cx);
        cx.run_until_parked();
        let painted = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| input::is_painted_for_test(key, cx))
        };
        click("profiles/manage", cx);
        click("profiles/tile/1", cx);
        assert!(!painted("profiles/audio/fr", cx));
        click(MORE, cx);
        assert!(focused("profiles/audio/fr", cx));
        assert!(!painted(MORE, cx) && painted("profiles/audio/hi", cx));
        assert!(!painted("profiles/audio/es", cx));
        click("profiles/audio/ko", cx);
        click("profiles/save", cx);
        let korean = Language::Other(*b"kor");
        assert_eq!(languages(&store)[0].1, preferences(Some(korean), None));
        click("profiles/tile/1", cx);
        assert!(painted("profiles/audio/ko", cx) && painted(MORE, cx));
        assert!(!painted("profiles/audio/fr", cx));
    }

    /// Con todos los idiomas a la vista sigue cabiendo a 960 × 600 en los dos modos, igual que
    /// la pregunta.
    #[gpui::test]
    fn every_language_fits_a_960_by_600_window(cx: &mut TestAppContext) {
        let store = Arc::new(Memory::default());
        let profile = store.insert("Ana").unwrap();
        let (view, cx) = open_store(store.clone(), cx);
        cx.simulate_resize(gpui::size(px(960.), px(600.)));
        click("profiles/manage", cx);
        click("profiles/tile/1", cx);
        click(MORE, cx);
        let fits = |selectors: [&'static str; 2], cx: &mut gpui::VisualTestContext| {
            for rem in [16., 20.] {
                cx.update(|window, _| {
                    window.set_rem_size(px(rem));
                    window.refresh();
                });
                cx.run_until_parked();
                for selector in selectors {
                    let bounds = cx.debug_bounds(selector).unwrap();
                    assert!(
                        bounds.origin.y >= px(0.) && bounds.bottom() <= px(600.),
                        "{rem} {selector}: {bounds:?}"
                    );
                }
            }
        };
        fits(["profiles-card", "profiles-save"], cx);
        view.update(cx, |view, cx| {
            view.form = None;
            view.ask(profile, cx);
            view.more = true;
        });
        cx.run_until_parked();
        fits(["profiles-question", "profiles-continue"], cx);
    }

    /// El primer perfil va en la pantalla, sin diálogo: también debe caber.
    #[gpui::test]
    fn the_first_profile_form_fits_a_960_by_600_window(cx: &mut TestAppContext) {
        let (view, cx) = open_store(Arc::new(Memory::default()), cx);
        cx.simulate_resize(gpui::size(px(960.), px(600.)));
        view.update(cx, |view, cx| {
            view.error = Some("El nombre del perfil está vacío.".into());
            cx.notify();
        });
        for rem in [16., 20.] {
            cx.update(|window, _| {
                window.set_rem_size(px(rem));
                window.refresh();
            });
            cx.run_until_parked();
            let card = cx.debug_bounds("profiles-card").unwrap();
            let save = cx.debug_bounds("profiles-save").unwrap();
            assert!(save.bottom() <= px(600.), "{rem}: {save:?}");
            assert!(
                card.origin.y >= px(0.) && card.bottom() <= px(600.),
                "{rem}: {card:?}"
            );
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
            click("profiles/audio/english", cx);
            click("profiles/save", cx);

            assert_eq!(languages(&store).len(), names.len() + 1);
            assert!(view.read_with(cx, |v, _| matches!(v.form, Some(Form::Edit(_)))));
            assert!(view.read_with(cx, |v, _| v.error.is_some()));

            store.1.store(false, Ordering::SeqCst);
            click("profiles/save", cx);
            assert_eq!(languages(&store).len(), names.len() + 1);
            assert_eq!(
                languages(&store).last(),
                Some(&("luis".into(), preferences(Some(Language::English), None)))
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
