//! Rejilla y edición de las colecciones del perfil activo.

use super::{ActiveLibrary, CatalogView, Library, Tab, openable};
use crate::input::{self, Spot};
use crate::screens::movie::back_link;
use crate::theme;
use crate::widgets::button::{icon_button, icon_text_button};
use crate::widgets::icon;
use crate::widgets::{
    button::button,
    collection_name::{self, CollectionName},
};
use application::{Collection, CollectionId, SavedTitle};
use gpui::{
    AnyElement, Context, Div, FontWeight, ScrollHandle, accesskit::Role, div, prelude::*, rems,
};

pub(in crate::screens) const DIALOG: &str = "library-collection-dialog";

#[derive(Default)]
pub(super) struct Collections {
    opened: Option<CollectionId>,
    pub(super) data: Option<Result<Content, String>>,
    edit: Option<Edit>,
}

pub(super) enum Content {
    Index(Vec<(Collection, Option<String>)>),
    Detail(Collection, Vec<SavedTitle>),
}

enum Edit {
    Name(Option<CollectionId>, CollectionName),
    Delete(Collection, Option<String>),
}

impl Content {
    pub(super) fn load(opened: Option<CollectionId>, cx: &gpui::App) -> Result<Self, String> {
        let (profile, service) = ActiveLibrary::collections(cx)?;
        let load = || {
            let collections = service.list(profile)?;
            if let Some(id) = opened {
                let collection = collections
                    .into_iter()
                    .find(|collection| collection.id == id)
                    .ok_or(application::CollectionError::NotFound)?;
                return Ok(Self::Detail(collection, service.list_titles(profile, id)?));
            }
            collections
                .into_iter()
                .map(|collection| {
                    let cover = if collection.title_count == 0 {
                        None
                    } else {
                        service
                            .list_titles(profile, collection.id)?
                            .into_iter()
                            .next()
                            .and_then(|title| title.poster)
                    };
                    Ok((collection, cover))
                })
                .collect::<Result<_, application::CollectionError>>()
                .map(Self::Index)
        };
        load().map_err(crate::messages::collection)
    }

    fn posters(&self) -> Vec<String> {
        match self {
            Self::Index(cards) => cards
                .iter()
                .filter_map(|(_, cover)| cover.clone())
                .collect(),
            Self::Detail(_, entries) => entries
                .iter()
                .filter_map(|title| title.poster.clone())
                .collect(),
        }
    }
}

impl Library {
    pub(in crate::screens) fn leave_collections(&mut self, cx: &mut Context<CatalogView>) {
        if self.collections.opened.take().is_some() {
            input::forget_screen(cx);
        }
    }

    pub(in crate::screens) fn close_collection(&mut self, cx: &mut Context<CatalogView>) -> bool {
        if self.collections.opened.take().is_none() {
            return false;
        }
        self.scroll = ScrollHandle::new();
        self.reload();
        input::close_screen(cx);
        cx.notify();
        true
    }

    pub(super) fn render_collections(&mut self, cx: &mut Context<CatalogView>) -> Div {
        if self.collections.data.is_none() {
            let data = Content::load(self.collections.opened, cx);
            if let Ok(content) = &data {
                self.load_posters(content.posters(), cx);
            }
            self.collections.data = Some(data);
        }
        match self.collections.data.as_ref() {
            Some(Ok(Content::Index(cards))) => self.collection_index(cards, cx),
            Some(Ok(Content::Detail(collection, entries))) => {
                self.collection_detail(collection, entries, cx)
            }
            Some(Err(error)) => div().text_color(theme::error()).child(error.clone()),
            None => div(),
        }
    }

    fn collection_index(
        &self,
        cards: &[(Collection, Option<String>)],
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let create = input::clickable(
            button("collections-new", "Nueva colección", theme::surface_2()).role(Role::Button),
            Spot::new("collections/new").initial(),
            cx,
            |view, _, _, cx| view.library.edit_collection_name(None, cx),
        );
        let cards_empty = cards.is_empty();
        let cards = cards
            .iter()
            .enumerate()
            .map(|(index, (collection, poster))| {
                self.collection_card(index, collection, poster.as_deref(), &self.scroll, cx)
            });
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Mis colecciones"),
                    )
                    .child(create),
            )
            .when(cards_empty, |index| {
                index.child(
                    div()
                        .debug_selector(|| "collections-empty".into())
                        .text_color(theme::text_secondary())
                        .child("Aún no tienes colecciones. Crea una con «Nueva colección»."),
                )
            })
            .child(self.collection_grid().children(cards))
    }

    /// Una colección con su portada, su nombre y cuántos títulos tiene; abre su contenido.
    pub(super) fn collection_card(
        &self,
        index: usize,
        collection: &Collection,
        poster: Option<&str>,
        scroll: &ScrollHandle,
        cx: &mut Context<CatalogView>,
    ) -> gpui::Stateful<Div> {
        let id = collection.id;
        let count = match collection.title_count {
            1 => "1 título".to_owned(),
            count => format!("{count} títulos"),
        };
        input::clickable(
            theme::pointer(div().id(("collection", index)))
                .role(Role::Button)
                .aria_label(format!("{}, {count}", collection.name))
                .w(rems(10.))
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .rounded_lg()
                .bg(theme::surface_color())
                .child(self.cover(poster).h(rems(10.)))
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(collection.name.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme::text_secondary())
                        .child(count),
                ),
            Spot::new(format!("collections/{}", id.0)).in_list(scroll, index),
            cx,
            move |view, _, window, cx| {
                input::open_screen(window, cx);
                view.library.tab = Tab::Collections;
                view.library.collections.opened = Some(id);
                view.library.scroll = ScrollHandle::new();
                view.library.reload();
                cx.notify();
            },
        )
    }

    fn collection_detail(
        &self,
        collection: &Collection,
        entries: &[SavedTitle],
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let back = input::clickable(
            back_link().role(Role::Button).aria_label("Volver"),
            Spot::new("collections/back").initial(),
            cx,
            |view, _, _, cx| {
                view.library.close_collection(cx);
            },
        );
        let rename = collection.clone();
        let rename = input::clickable(
            icon_text_button(
                "collections-rename",
                icon::PENCIL,
                "Renombrar",
                theme::surface_2(),
                theme::text(),
            )
            .role(Role::Button),
            Spot::new("collections/rename"),
            cx,
            move |view, _, _, cx| view.library.edit_collection_name(Some(&rename), cx),
        );
        let delete = collection.clone();
        let delete = input::clickable(
            icon_text_button(
                "collections-delete",
                icon::TRASH,
                "Eliminar",
                theme::surface_2(),
                theme::error(),
            )
            .role(Role::Button),
            Spot::new("collections/delete"),
            cx,
            move |view, _, _, cx| {
                view.library.collections.edit = Some(Edit::Delete(delete.clone(), None));
                input::restore_dialog(DIALOG, "collections/delete", cx);
                cx.notify();
            },
        );
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    // Su relleno se descuenta para que la flecha empiece en el borde de la columna.
                    .child(back.flex_none().ml(rems(-0.5)))
                    .child(
                        div()
                            .debug_selector(|| "collection-name".into())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(collection.name.clone()),
                    )
                    .child(rename.flex_none())
                    .child(delete.flex_none().ml_6()),
            )
            .children(
                self.remove_error
                    .as_ref()
                    .map(|error| div().text_color(theme::error()).child(error.clone())),
            )
            .when(entries.is_empty(), |detail| {
                detail.child(
                    div()
                        .debug_selector(|| "collection-empty".into())
                        .text_color(theme::text_secondary())
                        .child("Esta colección está vacía. Agrega títulos con el botón +."),
                )
            })
            .child(
                self.collection_grid().children(
                    entries.iter().enumerate().map(|(index, title)| {
                        self.collection_title(collection.id, title, index, cx)
                    }),
                ),
            )
    }

    fn collection_grid(&self) -> gpui::Stateful<Div> {
        div()
            .id("collection-grid")
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_3()
    }

    fn collection_title(
        &self,
        id: CollectionId,
        title: &SavedTitle,
        index: usize,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let chosen = openable(title);
        let (kind, title_id) = (title.kind, title.id);
        let key = format!("collections/{}/{kind:?}/{title_id}", id.0);
        let card = input::clickable(
            theme::pointer(div().id(("collection-title", index)))
                .role(Role::Button)
                .aria_label(title.name.clone())
                .flex()
                .flex_col()
                .gap_2()
                .rounded_md()
                .child(self.cover(title.poster.as_deref()).h(rems(13.)))
                .child(div().truncate().child(title.name.clone())),
            Spot::new(key.clone()).in_list(&self.scroll, index),
            cx,
            move |view, _, window, cx| view.open(chosen.clone(), window, cx),
        );
        let remove = input::clickable(
            icon_button(
                ("collection-remove", index),
                icon::TRASH,
                format!("Quitar {} de la colección", title.name),
                Some(&format!("{key}/remove")),
                theme::text(),
            ),
            Spot::new(format!("{key}/remove")).in_list(&self.scroll, index),
            cx,
            move |view, _, _, cx| {
                let result = ActiveLibrary::collections(cx).and_then(|(profile, service)| {
                    service
                        .remove_title(profile, id, kind, title_id)
                        .map_err(crate::messages::collection)
                });
                match result {
                    Ok(()) => view.library.reload(),
                    Err(error) => view.library.remove_error = Some(error),
                }
                cx.notify();
            },
        );
        div()
            .w(rems(10.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_lg()
            .bg(theme::surface_color())
            .child(card)
            .child(remove)
    }

    fn edit_collection_name(
        &mut self,
        collection: Option<&Collection>,
        cx: &mut Context<CatalogView>,
    ) {
        let (id, name, origin) = collection.map_or((None, "", "collections/new"), |collection| {
            (
                Some(collection.id),
                collection.name.as_str(),
                "collections/rename",
            )
        });
        self.collections.edit = Some(Edit::Name(
            id,
            CollectionName::new(DIALOG, name, Self::submit_collection, cx),
        ));
        input::restore_dialog(DIALOG, origin, cx);
        cx.notify();
    }

    fn submit_collection(view: &mut CatalogView, cx: &mut Context<CatalogView>) {
        let Some(edit) = &mut view.library.collections.edit else {
            return;
        };
        let result = ActiveLibrary::collections(cx).and_then(|(profile, service)| {
            match edit {
                Edit::Name(Some(id), form) => service.rename(profile, *id, form.name(cx)),
                Edit::Name(None, form) => service.create(profile, form.name(cx)).map(|_| ()),
                Edit::Delete(collection, _) => service.delete(profile, collection.id),
            }
            .map_err(crate::messages::collection)
        });
        match result {
            Ok(()) => {
                let deleted = matches!(edit, Edit::Delete(..));
                view.library.dismiss_collection_dialog(cx);
                view.library.reload();
                if deleted {
                    view.library.close_collection(cx);
                }
            }
            Err(error) => match edit {
                Edit::Name(_, form) => form.error = Some(error),
                Edit::Delete(_, message) => *message = Some(error),
            },
        }
        cx.notify();
    }

    pub(in crate::screens) fn dismiss_collection_dialog(&mut self, cx: &mut Context<CatalogView>) {
        self.collections.edit = None;
        input::close_dialog(DIALOG, cx);
        cx.notify();
    }

    pub(super) fn collection_dialog(&self, cx: &mut Context<CatalogView>) -> Option<AnyElement> {
        let cancel = |view: &mut CatalogView, cx: &mut Context<CatalogView>| {
            view.library.dismiss_collection_dialog(cx)
        };
        Some(match self.collections.edit.as_ref()? {
            Edit::Name(id, form) => form.render(
                DIALOG,
                if id.is_some() {
                    "Renombrar colección"
                } else {
                    "Nueva colección"
                },
                Self::submit_collection,
                cancel,
                cx,
            ),
            Edit::Delete(collection, error) => collection_name::modal(
                DIALOG,
                format!("¿Eliminar la colección «{}»?", collection.name),
                div()
                    .text_color(theme::text_secondary())
                    .child("Se borra la colección, no sus títulos de Favoritos ni Pendientes. No se puede deshacer.")
                    .into_any_element(),
                "Eliminar colección",
                true,
                error.as_deref(),
                Self::submit_collection,
                cancel,
                cx,
            ),
        })
    }
}
