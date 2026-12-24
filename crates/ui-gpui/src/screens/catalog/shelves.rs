//! Los catálogos de los addons en Películas y Series (HU-35): un botón junto al título abre la
//! lista, y el elegido se ve en la rejilla de la pantalla en lugar del catálogo propio.

use super::CatalogView;
use super::browse::names;
use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::dropdown;
use crate::widgets::selectable::selectable;
use crate::widgets::side_panel::{SidePanel, fading_list, over_window};
use application::{AddonCatalog, AddonError};
use domain::TitleKind;
use gpui::accesskit::{Role, Toggled};
use gpui::{AnyElement, ClickEvent, Context, FontWeight, Window, div, prelude::*};
use std::sync::Arc;

const DIALOG: &str = "catalogs";

impl CatalogView {
    /// Lee los catálogos de `kind` al entrar en su pantalla; los que ya se leyeron no vuelven a
    /// la red. Si el elegido era de un addon que ya no está, vuelve al catálogo propio.
    pub(super) fn ask_catalogs(&mut self, kind: TitleKind, cx: &mut Context<Self>) {
        let Ok(service) = self.discover.clone() else {
            return;
        };
        if std::mem::replace(&mut self.browse_mut(kind).catalogs_asked, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { service.addon_catalogs(kind) })
                .await;
            this.update(cx, |view, cx| view.catalogs_read(kind, found, cx))
                .ok();
        })
        .detach();
    }

    fn catalogs_read(
        &mut self,
        kind: TitleKind,
        found: Result<Vec<application::AddonCatalogs>, AddonError>,
        cx: &mut Context<Self>,
    ) {
        let found = match found {
            Ok(found) => found,
            Err(error) => {
                tracing::warn!(%error, "no se pudieron leer los addons con catálogos");
                return;
            }
        };
        let mut catalogs = Vec::new();
        for (addon, result) in found {
            match result {
                Ok(read) => catalogs.extend(read.into_iter().map(Arc::new)),
                Err(error) => tracing::warn!(addon, %error, "un addon no dio sus catálogos"),
            }
        }
        let browse = self.browse_mut(kind);
        browse.catalogs = catalogs;
        let gone =
            (browse.catalog.as_ref()).is_some_and(|chosen| !browse.catalogs.contains(chosen));
        if gone {
            self.pick(kind, None, None, cx);
        }
        cx.notify();
    }

    /// El botón que abre la lista; nada si ningún addon trae catálogos de `kind`.
    pub(super) fn catalog_button(
        &self,
        kind: TitleKind,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let browse = self.browse_ref(kind);
        if browse.catalogs.is_empty() {
            return None;
        }
        let (id, _) = names(kind);
        let label = (browse.catalog.as_ref()).map_or("Catálogos", |catalog| &catalog.name);
        let button = input::clickable(
            dropdown("catalogs", label.to_owned()),
            Spot::new(format!("catalog/{id}/catalogs")),
            cx,
            move |this, _: &ClickEvent, _, cx| {
                input::open_dialog(DIALOG, cx);
                this.browse_mut(kind).catalogs_open = true;
                cx.notify();
            },
        );
        Some(button.into_any_element())
    }

    pub(super) fn catalog_panel(
        &mut self,
        kind: TitleKind,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let browse = self.browse_ref(kind);
        if !browse.catalogs_open {
            return None;
        }
        let (scroll, chosen) = (browse.catalogs_scroll.clone(), browse.catalog.clone());
        let mut rows = vec![catalog_row(kind, 0, None, chosen.is_none(), &scroll, cx)];
        let mut addon = None;
        for catalog in browse.catalogs.clone() {
            if addon.as_ref() != Some(&catalog.manifest_url) {
                addon = Some(catalog.manifest_url.clone());
                rows.push(
                    div()
                        .flex_shrink_0()
                        .pt_3()
                        .font_weight(FontWeight::BOLD)
                        .child(catalog.addon.clone())
                        .into_any_element(),
                );
            }
            let on = chosen.as_ref() == Some(&catalog);
            let row = catalog_row(kind, rows.len(), Some(catalog), on, &scroll, cx);
            rows.push(row);
        }
        let list = div()
            .id("catalogs-list")
            .track_scroll(&scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1p5()
            .children(rows);
        let close = match kind {
            TitleKind::Movie => |view: &mut Self, cx: &mut Context<Self>| {
                view.close_catalogs(TitleKind::Movie, cx);
            },
            TitleKind::Series => |view: &mut Self, cx: &mut Context<Self>| {
                view.close_catalogs(TitleKind::Series, cx);
            },
        };
        let panel = SidePanel {
            dialog: DIALOG,
            subject: names(kind).1.into(),
            title: "Catálogos",
            close_key: "catalogs/close",
            note: None,
        }
        .render(
            vec![fading_list(&scroll, list, cx).into_any_element()],
            close,
            cx,
        );
        let panel = over_window(div().absolute().inset_0().child(panel), window);
        Some(panel.into_any_element())
    }

    fn close_catalogs(&mut self, kind: TitleKind, cx: &mut Context<Self>) {
        input::close_dialog(DIALOG, cx);
        self.browse_mut(kind).catalogs_open = false;
        cx.notify();
    }
}

/// La fila `ix` de la lista; `None` es el catálogo propio de la aplicación.
fn catalog_row(
    kind: TitleKind,
    ix: usize,
    catalog: Option<Arc<AddonCatalog>>,
    chosen: bool,
    scroll: &gpui::ScrollHandle,
    cx: &mut Context<CatalogView>,
) -> AnyElement {
    let name = (catalog.as_ref()).map_or("Todo", |catalog| &catalog.name);
    let spoken = match &catalog {
        Some(catalog) => format!("{name}, de {}", catalog.addon),
        None => name.to_owned(),
    };
    let spot = Spot::new(format!("catalogs/{ix}"))
        .in_dialog(DIALOG)
        .in_list(scroll, ix);
    input::clickable(
        selectable(("catalog", ix), name.to_owned(), chosen)
            .role(Role::Button)
            .aria_label(spoken)
            .aria_toggled(if chosen {
                Toggled::True
            } else {
                Toggled::False
            })
            .flex_shrink_0()
            .px_3()
            .py_2()
            .when(!chosen, |row| row.bg(theme::surface_2())),
        if chosen { spot.initial() } else { spot },
        cx,
        move |view, _: &ClickEvent, _, cx| {
            view.pick(kind, None, catalog.clone(), cx);
            view.close_catalogs(kind, cx);
        },
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::super::browse::fake::Fake;
    use super::super::browse::tests::{click, focused, movies, open, painted};
    use super::*;
    use application::{AddonCatalogSource, AddonPage, AddonStore, AddonTitle, StreamError};
    use domain::Addon;
    use gpui::TestAppContext;
    use std::time::Duration;

    struct Shelf;

    impl AddonCatalogSource for Shelf {
        fn catalogs(&self, addon: &Addon, _: Duration) -> Result<Vec<AddonCatalog>, StreamError> {
            Ok(["Estrenos", "Vacío"]
                .map(|name| AddonCatalog {
                    addon: addon.name.clone(),
                    manifest_url: addon.manifest_url.clone(),
                    id: name.into(),
                    kind: TitleKind::Movie,
                    name: name.into(),
                    page_size: None,
                })
                .to_vec())
        }

        fn titles(
            &self,
            catalog: &AddonCatalog,
            _: usize,
            _: Duration,
        ) -> Result<AddonPage, StreamError> {
            let title = AddonTitle {
                imdb_id: "tt1".into(),
                tmdb_id: Some(7),
                name: "Del addon".into(),
                year: None,
                synopsis: String::new(),
            };
            Ok(match catalog.id.as_str() {
                "Estrenos" => AddonPage {
                    titles: vec![title],
                    received: 1,
                },
                _ => AddonPage::default(),
            })
        }
    }

    /// CA-35.1, 35.3 y 35.4: el botón sale solo si hay catálogos, el elegido ocupa la rejilla y
    /// quitar el addon devuelve al catálogo propio.
    #[gpui::test]
    fn an_addon_catalog_takes_the_grid_until_another_is_chosen(cx: &mut TestAppContext) {
        let fake = Fake::new(20);
        let store =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let (catalog, cx) = open(&fake, cx);
        assert!(!painted("catalog/movie/catalogs", cx), "sin addons");

        let addon = Addon {
            manifest_url: "http://127.0.0.1:1/manifest.json".into(),
            name: "Mi addon".into(),
            version: None,
            resources: vec!["catalog".into()],
            types: vec![],
        };
        store.save(&addon).unwrap();
        catalog.update(cx, |view, _| {
            view.discover = Ok(fake.discover().with_addons(store.clone(), Arc::new(Shelf)));
        });
        let revisit = |cx: &mut _| {
            click("shell/series", cx);
            click("shell/movies", cx);
            cx.run_until_parked();
        };
        revisit(cx);
        let first = |cx: &mut _| {
            movies(&catalog, cx, |b| {
                b.entries.first().map(|entry| entry.title.name.clone())
            })
        };
        assert_eq!(first(cx).as_deref(), Some("T0"));

        click("catalog/movie/catalogs", cx);
        cx.run_until_parked();
        focused("catalogs/0", cx);
        // El nombre del addon ocupa el hueco 1 y no se puede elegir.
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        assert_eq!(first(cx).as_deref(), Some("Del addon"));
        focused("catalog/movie/catalogs", cx);

        // Uno sin títulos lo dice y ofrece la salida.
        click("catalog/movie/catalogs", cx);
        cx.run_until_parked();
        focused("catalogs/2", cx);
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        click("catalog/movie/clear", cx);
        cx.run_until_parked();
        assert_eq!(first(cx).as_deref(), Some("T0"));

        click("catalog/movie/catalogs", cx);
        cx.run_until_parked();
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        store.remove(&addon.manifest_url).unwrap();
        revisit(cx);
        assert_eq!(first(cx).as_deref(), Some("T0"));
        assert!(!painted("catalog/movie/catalogs", cx));
    }
}
