//! Sección Almacenamiento (HU-98 a HU-100): dónde se guarda todo y cómo cambiarlo.

use super::{group, label, note, rows, switch};
use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::{RING_ROOM, button};
use crate::widgets::selectable::chip;
use application::{IMAGE_CHOICES_MB, ImageSpace, ManageStorage, StorageError};
use gpui::{ClickEvent, Context, Div, PathPromptOptions, Task, Window, div, prelude::*, px};
use std::path::{Path, PathBuf};

/// Panel con las carpetas de la aplicación.
pub struct StoragePanel {
    service: Option<ManageStorage>,
    /// Hay un cambio en curso o un selector de carpetas abierto.
    busy: bool,
    /// Por qué no se pudo hacer el último cambio y el control que lo pidió.
    error: Option<(&'static str, &'static str)>,
    /// Imágenes guardadas; `None` si no hay dónde guardarlas.
    images: Option<ImageSpace>,
    /// Espacio para imágenes elegido, en MB.
    image_mb: Option<u32>,
    resizing: Option<Task<()>>,
}

impl StoragePanel {
    /// Crea el panel; sin `service` no hay carpetas que enseñar.
    pub fn new(service: Option<ManageStorage>) -> Self {
        Self {
            service,
            busy: false,
            error: None,
            images: None,
            image_mb: None,
            resizing: None,
        }
    }

    /// Ofrece elegir cuánto ocupan las imágenes guardadas (HU-103).
    pub fn with_images(mut self, images: Option<ImageSpace>) -> Self {
        self.image_mb = images.as_ref().map(ImageSpace::mb);
        self.images = images;
        self
    }

    fn choose_space(&mut self, mb: u32, cx: &mut Context<Self>) {
        let (Some(images), None) = (self.images.clone(), &self.resizing) else {
            return;
        };
        self.resizing = Some(cx.spawn(async move |this, cx| {
            // Bajar el tope borra archivos: fuera del hilo de la interfaz.
            let result = cx
                .background_executor()
                .spawn(async move { images.set_mb(mb) })
                .await;
            this.update(cx, |this, cx| {
                this.resizing = None;
                match result {
                    Ok(()) => {
                        this.image_mb = Some(mb);
                        this.error = None;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "no se pudo guardar el espacio para imágenes");
                        this.error = Some((
                            "storage/images",
                            "No se pudo guardar tu elección en este dispositivo.",
                        ));
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn image_space(&self, chosen: u32, cx: &mut Context<Self>) -> Div {
        let choices = IMAGE_CHOICES_MB.map(|mb| {
            let text = match mb {
                1024.. => format!("{} GB", mb / 1024),
                _ => format!("{mb} MB"),
            };
            input::clickable(
                chip(format!("settings-images-{mb}"), text, mb == chosen),
                Spot::new(format!("settings/images/{mb}")),
                cx,
                move |this, _, _, cx| this.choose_space(mb, cx),
            )
        });
        div()
            .self_stretch()
            .flex()
            .flex_col()
            .child(label(
                "Caché de imágenes en disco",
                "Evita volver a descargarlas. Al llegar al límite se eliminan por LRU: primero las \
                 que llevan más tiempo sin usarse.",
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .ml(px(-RING_ROOM))
                    .children(choices),
            )
            .children(failure(self.error, "storage/images"))
    }

    /// Hace un cambio fuera del hilo de la interfaz: toca el disco y puede borrar imágenes.
    fn change(
        &mut self,
        key: &'static str,
        cx: &mut Context<Self>,
        change: impl FnOnce(&ManageStorage) -> Result<(), StorageError> + Send + 'static,
        message: fn(&StorageError) -> &'static str,
    ) {
        let Some(service) = self.service.clone() else {
            return;
        };
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { change(&service) })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                this.error = done.err().map(|error| {
                    tracing::warn!(kind = ?std::mem::discriminant(&error), "no se cambió la carpeta");
                    (key, message(&error))
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pick(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Elegir".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = picked.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match picked {
                    Ok(Ok(Some(mut paths))) => {
                        if let Some(dir) = paths.pop() {
                            this.change(
                                "storage/choose",
                                cx,
                                move |service| service.set_downloads(Some(&dir)),
                                crate::messages::downloads_folder,
                            );
                        }
                    }
                    Ok(Err(_)) => this.error = Some(("storage/choose", crate::messages::FOLDER)),
                    // Se canceló.
                    _ => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn action(
        key: &'static str,
        text: &'static str,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        input::clickable(
            button(key, text, theme::surface_2()),
            Spot::new(key),
            cx,
            move |this, _: &ClickEvent, _, cx| act(this, cx),
        )
    }

    fn open(key: &'static str, dir: PathBuf, cx: &mut Context<Self>) -> impl IntoElement {
        Self::action(key, "Abrir carpeta", cx, move |_, cx| {
            cx.open_with_system(&dir)
        })
    }
}

/// La ruta como texto que se puede partir en varias líneas entre carpetas.
fn shown(path: &Path) -> String {
    let mut text = path.display().to_string();
    for separator in ['/', '\\'] {
        text = text.replace(separator, &format!("{separator}\u{200b}"));
    }
    text
}

/// El fallo, junto al control que lo causó: al final de la sección no se vería sin bajar.
fn failure(error: Option<(&'static str, &'static str)>, key: &str) -> Option<Div> {
    error
        .filter(|(at, _)| *at == key)
        .map(|(_, text)| div().text_color(theme::error()).child(text))
}

fn actions() -> Div {
    div().flex().flex_wrap().gap_2()
}

impl Render for StoragePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(places) = self.service.as_ref().map(ManageStorage::places) else {
            return div().child(note("No se pudieron abrir tus datos."));
        };
        let portable = if let Some(stalled) = places.stalled {
            crate::messages::stalled(stalled)
        } else if places.portable_next == places.portable {
            "Guarda todo en una carpeta junto a la app. La clave de TMDB se queda en este equipo."
        } else if places.portable_next {
            "Al volver a abrir vttvBox, tus datos se copian junto a la app."
        } else {
            "Al volver a abrir vttvBox, tus datos se copian a la carpeta de este equipo."
        };
        let data = group("Tus datos")
            .child(rows().child(label(
                "Perfiles, biblioteca, progreso y addons",
                shown(&places.data),
            )))
            .child(actions().child(Self::open("storage/open-data", places.data.clone(), cx)))
            .child(switch(
                "storage/portable",
                "Modo portable",
                label("Modo portable", portable),
                places.portable_next,
                cx,
                |this: &mut Self, on, cx| {
                    if !this.busy {
                        this.change(
                            "storage/portable",
                            cx,
                            move |service| service.set_portable(on),
                            crate::messages::portable,
                        );
                    }
                },
            ))
            .children(failure(self.error, "storage/portable"))
            .children(places.left.map(|dir| {
                div()
                    .self_stretch()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .child(rows().child(label(
                        "Datos de vttvBox en este equipo",
                        format!("{}. En modo portable no se usan.", shown(&dir)),
                    )))
                    .child(Self::open("storage/open-left", dir, cx))
            }));
        let detail = match (&places.downloads_chosen, places.downloads_changed) {
            (Some(dir), true) => format!("Al volver a abrir vttvBox: {}", shown(dir)),
            (None, true) => "Al volver a abrir vttvBox: la carpeta predeterminada".into(),
            (Some(dir), false) if places.downloads_missing => format!(
                "{}. Se usa mientras no esté disponible {}.",
                shown(&places.downloads),
                shown(dir)
            ),
            _ => shown(&places.downloads),
        };
        let downloads = group("Archivos temporales")
            .child(rows().child(label("Imágenes y vídeo temporal", detail)))
            .children(failure(self.error, "storage/choose"))
            .child(
                actions()
                    .child(Self::action(
                        "storage/choose",
                        "Elegir carpeta",
                        cx,
                        Self::pick,
                    ))
                    .when(places.downloads_chosen.is_some(), |row| {
                        row.child(Self::action(
                            "storage/default",
                            "Usar la predeterminada",
                            cx,
                            |this, cx| {
                                if !this.busy {
                                    this.change(
                                        "storage/choose",
                                        cx,
                                        |service| service.set_downloads(None),
                                        crate::messages::downloads_folder,
                                    );
                                }
                            },
                        ))
                    })
                    .child(Self::open("storage/open-downloads", places.downloads, cx)),
            )
            .children(self.image_mb.map(|mb| self.image_space(mb, cx)));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_6()
            .child(data)
            .child(downloads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{ImageCache, ManageSettings, Places, StoragePlaces};
    use gpui::TestAppContext;
    use std::sync::{Arc, Mutex};

    /// Carpetas inventadas. No se puede escribir en `solo-lectura`.
    struct Fake(Mutex<Places>);

    impl StoragePlaces for Fake {
        fn places(&self) -> Places {
            self.0.lock().unwrap().clone()
        }
        fn set_portable(&self, on: bool) -> Result<(), StorageError> {
            self.0.lock().unwrap().portable_next = on;
            Ok(())
        }
        fn set_downloads(&self, dir: Option<&Path>) -> Result<(), StorageError> {
            if dir == Some(Path::new("solo-lectura")) {
                return Err(StorageError::NotWritable);
            }
            let mut places = self.0.lock().unwrap();
            places.downloads_chosen = dir.map(Path::to_path_buf);
            places.downloads_changed = dir.is_some();
            Ok(())
        }
    }

    struct NoImages;

    impl ImageCache for NoImages {
        fn get(&self, _: &str) -> Option<Vec<u8>> {
            None
        }
        fn put(&self, _: &str, _: &[u8]) {}
        fn set_limit(&self, _: u64) {}
    }

    struct Host(gpui::Entity<StoragePanel>);

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            input::root(div().size_full().child(self.0.clone()), cx)
        }
    }

    #[gpui::test]
    fn the_keyboard_switches_portable_mode_and_the_downloads_folder(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let fake = Arc::new(Fake(Mutex::new(Places {
            data: "datos".into(),
            downloads: "datos".into(),
            ..Places::default()
        })));
        let store = infra_store::SqliteStore::open(Path::new(":memory:")).unwrap();
        let settings = ManageSettings::new(Arc::new(store));
        let images = ImageSpace::new(Arc::new(NoImages), settings);
        let service = ManageStorage::new(fake.clone(), images);
        let (host, cx) =
            cx.add_window_view(|_, cx| Host(cx.new(|_| StoragePanel::new(Some(service)))));
        let press = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| input::focus_for_test(key, window, cx));
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
        };
        press("storage/portable", cx);
        assert!(fake.places().portable_next);
        press("storage/portable", cx);
        assert!(!fake.places().portable_next);

        let painted = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| input::is_painted_for_test(key, cx))
        };
        assert!(!painted("storage/default", cx));
        press("storage/choose", cx);
        cx.simulate_path_prompt_response(|_| Some(vec!["solo-lectura".into()]));
        cx.run_until_parked();
        let error = |cx: &gpui::VisualTestContext| host.read_with(cx, |h, cx| h.0.read(cx).error);
        assert!(error(cx).is_some());
        assert_eq!(fake.places().downloads_chosen, None);

        press("storage/choose", cx);
        cx.simulate_path_prompt_response(|_| Some(vec!["disco".into()]));
        cx.run_until_parked();
        assert_eq!(error(cx), None);
        assert_eq!(fake.places().downloads_chosen, Some("disco".into()));
        press("storage/default", cx);
        assert_eq!(fake.places().downloads_chosen, None);
    }

    #[gpui::test]
    fn the_image_space_is_chosen_with_the_keyboard_and_remembered(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let store = infra_store::SqliteStore::open(Path::new(":memory:")).unwrap();
        let settings = ManageSettings::new(Arc::new(store));
        let images = ImageSpace::new(Arc::new(NoImages), settings.clone());
        let fake = Arc::new(Fake(Mutex::new(Places::default())));
        let service = ManageStorage::new(fake, images.clone());
        let saved = images.clone();
        let (host, cx) = cx.add_window_view(|_, cx| {
            Host(cx.new(|_| StoragePanel::new(Some(service)).with_images(Some(images))))
        });
        let chosen =
            |cx: &gpui::VisualTestContext| host.read_with(cx, |h, cx| h.0.read(cx).image_mb);
        assert_eq!(chosen(cx), Some(512));
        cx.update(|window, cx| input::focus_for_test("settings/images/1024", window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(chosen(cx), Some(1024));
        assert_eq!(settings.image_mb(), Ok(Some(1024)));
        cx.update(|window, cx| assert!(input::is_focused("settings/images/1024", window, cx)));
        // Al reabrir se lee lo elegido.
        let reopened = StoragePanel::new(None).with_images(Some(saved));
        assert_eq!(reopened.image_mb, Some(1024));
    }
}
