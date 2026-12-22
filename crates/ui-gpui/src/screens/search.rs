//! Búsqueda de títulos (HU-22, AD-66): campo de texto, teclado en pantalla, chips Todo, Películas y
//! Series, y los resultados con la tarjeta de póster. El texto, el filtro y los resultados viven
//! en `CatalogView`, así que sobreviven a abrir una ficha y volver.

use super::catalog::CatalogView;
use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::button;
use crate::widgets::button::icon_button;
use crate::widgets::icon;
use crate::widgets::osk::{Key, osk};
use crate::widgets::poster_card::{Card, poster_card};
use crate::widgets::selectable::marked;
use crate::widgets::skeleton;
use crate::widgets::text_field::TextField;
use application::{
    SearchError, SearchFilter, SearchProvider, SearchResponse, SearchResult, SearchTitles,
};
use domain::{Title, TitleKind};
use gpui::{
    AnyElement, ClickEvent, Context, Entity, FontWeight, ScrollHandle, SharedString, Window, div,
    point, prelude::*, px,
};
use std::sync::Arc;
use std::time::Duration;

/// Pausa tras la última tecla antes de pedir a TMDB: una escritura rápida es una sola consulta.
const DEBOUNCE: Duration = Duration::from_millis(300);

enum State {
    Idle,
    Loading,
    Failed(String),
    Done(Vec<Title>),
}

pub(super) struct Search {
    field: Entity<TextField>,
    engine: Result<SearchTitles, String>,
    filter: SearchFilter,
    /// Última consulta (recortada) lanzada o en espera: el texto que no la cambia no pide nada.
    query: String,
    /// Cambia con cada consulta o filtro nuevo: una pausa vencida de otra generación no pide nada.
    wait: u64,
    digits: bool,
    state: State,
    scroll: ScrollHandle,
}

impl Search {
    pub fn new(
        provider: Result<Arc<dyn SearchProvider>, String>,
        cx: &mut Context<CatalogView>,
    ) -> Self {
        let field = cx.new(|cx| {
            let mut field = TextField::new("search/field", "Buscar películas y series", cx);
            field.initial = true;
            field
        });
        cx.observe(&field, |view, _, cx| Self::typed(view, cx))
            .detach();
        let (engine, state) = match provider {
            Ok(provider) => (Ok(SearchTitles::new(provider)), State::Idle),
            Err(message) => (Err(message.clone()), State::Failed(message)),
        };
        Self {
            field,
            engine,
            filter: SearchFilter::All,
            query: String::new(),
            wait: 0,
            digits: false,
            state,
            scroll: ScrollHandle::new(),
        }
    }

    /// El campo cambió (teclado, pegado o teclado en pantalla): vaciarlo busca ya, escribir espera.
    fn typed(view: &mut CatalogView, cx: &mut Context<CatalogView>) {
        let search = &mut view.search;
        let query = search.field.read(cx).text().trim().to_owned();
        if query == search.query {
            return;
        }
        search.query = query;
        search.wait += 1;
        // Desde que se edita, ni la petición en vuelo ni los resultados a la vista valen.
        if let Ok(engine) = &mut search.engine {
            engine.start("", search.filter);
            search.state = State::Loading;
            cx.notify();
        }
        if search.query.is_empty() {
            return search.run(cx);
        }
        let wait = search.wait;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            this.update(cx, |view, cx| {
                if view.search.wait == wait {
                    view.search.run(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Lanza la consulta actual en segundo plano. Con el texto vacío no hay petición, pero
    /// `start` igualmente invalida la anterior (AD-59).
    fn run(&mut self, cx: &mut Context<CatalogView>) {
        let Ok(engine) = &mut self.engine else { return };
        let request = engine.start(&self.query, self.filter);
        cx.notify();
        if self.query.is_empty() {
            self.state = State::Idle;
            return;
        }
        self.state = State::Loading;
        cx.spawn(async move |this, cx| {
            let response = cx
                .background_executor()
                .spawn(async move { request.run() })
                .await;
            this.update(cx, |view, cx| view.search.finish(response, cx))
                .ok();
        })
        .detach();
    }

    fn finish(&mut self, response: SearchResponse, cx: &mut Context<CatalogView>) {
        let Ok(engine) = &self.engine else { return };
        // Una respuesta de una consulta ya reemplazada no pisa a la vigente.
        let Some(result) = engine.accept(response) else {
            return;
        };
        self.state = match result {
            Ok(SearchResult::Matches(titles)) => State::Done(titles),
            Ok(SearchResult::EmptyQuery) => State::Idle,
            Err(SearchError::Offline) => State::Failed(crate::messages::OFFLINE.into()),
            Err(SearchError::Provider(error)) => {
                tracing::warn!(%error, "no se pudo buscar");
                State::Failed(
                    crate::messages::metadata(
                        &error,
                        "No se pudo completar la búsqueda. Inténtalo de nuevo en unos minutos.",
                    )
                    .into(),
                )
            }
        };
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn pick(view: &mut CatalogView, filter: SearchFilter, cx: &mut Context<CatalogView>) {
        if view.search.filter != filter {
            view.search.filter = filter;
            view.search.wait += 1;
            view.search.run(cx);
        }
    }

    fn press(view: &mut CatalogView, key: Key, cx: &mut Context<CatalogView>) {
        let field = view.search.field.clone();
        match key {
            Key::Char(c) => field.update(cx, |f, cx| f.insert(&c.to_lowercase().to_string(), cx)),
            Key::Space => field.update(cx, |f, cx| f.insert(" ", cx)),
            Key::Backspace => field.update(cx, TextField::backspace),
            Key::Layout => {
                view.search.digits = !view.search.digits;
                cx.notify();
            }
        }
    }
}

impl CatalogView {
    pub(super) fn search_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut wanted = Vec::new();
        let search = &self.search;
        let chips = [
            (SearchFilter::All, "all", "Todo"),
            (SearchFilter::Movies, "movies", "Películas"),
            (SearchFilter::Series, "series", "Series"),
        ]
        .map(|(filter, key, label)| {
            let on = search.filter == filter;
            input::clickable(
                marked(
                    SharedString::from(format!("search-chip-{key}")),
                    label.into(),
                    on,
                    false,
                ),
                Spot::new(format!("search/chip/{key}")),
                cx,
                move |this, _: &ClickEvent, _, cx| Search::pick(this, filter, cx),
            )
        });
        let clear = input::clickable(
            icon_button(
                "search-clear",
                icon::CLOSE,
                "Borrar búsqueda",
                Some("search/clear"),
                theme::text(),
            ),
            Spot::new("search/clear"),
            cx,
            |this, _: &ClickEvent, window, cx| {
                let field = this.search.field.clone();
                field.update(cx, |field, cx| {
                    field.set_text("", cx);
                    field.focus(window, cx);
                });
            },
        );
        let note = |text: String| div().text_color(theme::text_secondary()).child(text);
        let body = match &search.state {
            State::Idle => {
                note("Escribe el nombre de una película o serie.".into()).into_any_element()
            }
            State::Loading => skeleton::zone("search-loading")
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .flex()
                .flex_wrap()
                .content_start()
                .gap_4()
                .children((0..12).map(|_| skeleton::poster()))
                .into_any_element(),
            State::Done(titles) if titles.is_empty() => {
                note(format!("Sin resultados para «{}».", search.query)).into_any_element()
            }
            State::Failed(message) => div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .p_4()
                        .rounded_md()
                        .bg(theme::surface_2())
                        .border_1()
                        .border_color(theme::error())
                        .child(message.clone()),
                )
                .child(input::clickable(
                    button("search-retry", "Reintentar", theme::surface_2()),
                    Spot::new("search/retry"),
                    cx,
                    |this, _: &ClickEvent, _, cx| this.search.run(cx),
                ))
                .into_any_element(),
            State::Done(titles) => {
                let cards = titles.iter().enumerate().map(|(i, title)| {
                    let key = format!("search/result/{i}");
                    let focused = input::is_focused(&key, window, cx);
                    let image = self.picture_of(title.poster.as_ref());
                    wanted.extend(title.poster.clone());
                    let kind = match title.kind {
                        TitleKind::Movie => "Película",
                        TitleKind::Series => "Serie",
                    };
                    let opened = title.clone();
                    poster_card(
                        ("search-result", i),
                        Card {
                            title,
                            genre: Some(kind),
                            image,
                            focused,
                        },
                        Spot::new(key).in_list(&search.scroll, i),
                        cx,
                        move |this, _: &ClickEvent, window, cx| {
                            this.open(opened.clone(), window, cx)
                        },
                    )
                });
                div()
                    .id("search-results")
                    .track_scroll(&search.scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_wrap()
                    .content_start()
                    .gap_4()
                    .children(cards)
                    .into_any_element()
            }
        };
        let keys = osk(search.digits, cx, |this, key, _, cx| {
            Search::press(this, key, cx)
        });
        let screen = div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child("Buscar"),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap_4()
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().flex_1().min_w_0().child(search.field.clone()))
                                    .child(clear),
                            )
                            .child(keys),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(div().flex().gap_2().children(chips))
                            .child(body),
                    ),
            )
            .into_any_element();
        self.in_view = wanted.iter().cloned().collect();
        self.fetch_posters(wanted, cx);
        screen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::Services;
    use domain::Profile;
    use gpui::{Modifiers, TestAppContext, VisualTestContext};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    type Cx = VisualTestContext;

    /// Proveedor de prueba: apunta cada consulta y responde según el texto.
    #[derive(Default)]
    struct Fake {
        calls: Mutex<Vec<(String, SearchFilter)>>,
        offline: AtomicBool,
    }

    impl Fake {
        fn calls(&self) -> Vec<(String, SearchFilter)> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl SearchProvider for Fake {
        fn search(&self, query: &str, filter: SearchFilter) -> Result<Vec<Title>, SearchError> {
            self.calls.lock().unwrap().push((query.into(), filter));
            if self.offline.load(Ordering::SeqCst) {
                return Err(SearchError::Offline);
            }
            let kind = match filter {
                SearchFilter::Series => TitleKind::Series,
                _ => TitleKind::Movie,
            };
            Ok(if query == "nada" {
                vec![]
            } else {
                (1..=2).map(|id| title(id, kind, query)).collect()
            })
        }
    }

    fn title(id: u64, kind: TitleKind, query: &str) -> Title {
        Title {
            id,
            kind,
            name: format!("{query} {id}"),
            year: Some(2026),
            synopsis: "Sinopsis".into(),
            poster: None,
        }
    }

    fn open<'a>(fake: &Arc<Fake>, cx: &'a mut TestAppContext) -> (Entity<CatalogView>, &'a mut Cx) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let fake = fake.clone();
        let (catalog, cx) = cx.add_window_view(move |_, cx| {
            let services = Services {
                catalog: Err("sin catálogo".into()),
                discover: Err("sin catálogo".into()),
                search: Ok(fake),
                store: Err("sin almacén".into()),
                player: Err("sin reproductor".into()),
                torrents: Err("sin motor".into()),
            };
            let profile = Profile {
                id: domain::ProfileId(1),
                name: "Ana".into(),
            };
            CatalogView::new(services, profile, cx)
        });
        click("shell/search", cx);
        (catalog, cx)
    }

    fn click(key: &str, cx: &mut Cx) {
        let at = cx.update(|_, cx| input::center_for_test(key, cx));
        cx.simulate_click(at, Modifiers::default());
    }

    fn painted(key: &str, cx: &mut Cx) -> bool {
        cx.update(|_, cx| input::is_painted_for_test(key, cx))
    }

    fn focused(key: &str, cx: &mut Cx) {
        cx.update(|window, cx| {
            assert!(input::is_focused(key, window, cx), "foco esperado: {key}");
        });
    }

    fn text(catalog: &Entity<CatalogView>, cx: &mut Cx) -> String {
        catalog.read_with(cx, |view, cx| view.search.field.read(cx).text().to_owned())
    }

    fn wait(cx: &mut Cx, ms: u64) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn search_opens_with_the_field_focused_and_a_prompt(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::default());
        let (_, cx) = open(&fake, cx);
        focused("search/field", cx);
        assert!(painted("shell/home", cx) && painted("osk/A", cx) && painted("osk/Ñ", cx));
        assert!(fake.calls().is_empty());
    }

    #[gpui::test]
    fn fast_typing_is_one_request_after_the_pause(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::default());
        let (_, cx) = open(&fake, cx);
        cx.simulate_input("m");
        wait(cx, 100);
        cx.simulate_input("a");
        wait(cx, 100);
        cx.simulate_input("r");
        wait(cx, 299);
        assert!(fake.calls().is_empty(), "antes de la pausa no hay petición");
        wait(cx, 1);
        assert_eq!(fake.calls(), [("mar".into(), SearchFilter::All)]);
        assert!(painted("search/result/1", cx));
    }

    #[gpui::test]
    fn accents_and_paste_reach_the_provider_trimmed(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::default());
        let (_, cx) = open(&fake, cx);
        cx.simulate_input("acción");
        wait(cx, 300);
        cx.update(|_, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string("  órbita\n".into()))
        });
        cx.simulate_keystrokes("ctrl-a ctrl-v");
        wait(cx, 300);
        assert_eq!(
            fake.calls(),
            [
                ("acción".into(), SearchFilter::All),
                ("órbita".into(), SearchFilter::All)
            ]
        );
    }

    #[gpui::test]
    fn a_late_response_does_not_replace_the_current_one(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::default());
        let (catalog, cx) = open(&fake, cx);
        catalog.update(cx, |view, cx| {
            let search = &mut view.search;
            let Ok(engine) = &mut search.engine else {
                panic!("sin motor")
            };
            let slow = engine.start("a", SearchFilter::All).run();
            let fast = engine.start("ab", SearchFilter::All).run();
            search.finish(fast, cx);
            search.finish(slow, cx);
            let State::Done(titles) = &search.state else {
                panic!("sin resultados")
            };
            assert_eq!(titles[0].name, "ab 1");
        });
    }

    #[gpui::test]
    fn editing_drops_the_request_in_flight_and_hides_the_old_results(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::default());
        let (catalog, cx) = open(&fake, cx);
        cx.simulate_input("mar");
        wait(cx, 300);
        let in_flight = catalog.update(cx, |view, _| {
            let Ok(engine) = &mut view.search.engine else {
                panic!("sin motor")
            };
            engine.start("mar", SearchFilter::All).run()
        });
        cx.simulate_input("te");
        assert!(
            !painted("search/result/0", cx),
            "resultados de «mar» a la vista"
        );
        catalog.update(cx, |view, cx| {
            view.search.finish(in_flight, cx);
            assert!(matches!(view.search.state, State::Loading));
        });
        wait(cx, 300);
        assert!(painted("search/result/0", cx));
        assert_eq!(fake.calls().last().unwrap().0, "marte");
    }

    #[gpui::test]
    fn chips_filter_and_without_matches_the_text_is_named(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::default());
        let (catalog, cx) = open(&fake, cx);
        assert!(!painted("search/chip/people", cx));
        cx.simulate_input("mar");
        wait(cx, 300);
        click("search/chip/series", cx);
        cx.run_until_parked();
        click("search/chip/movies", cx);
        cx.run_until_parked();
        assert_eq!(
            fake.calls(),
            [
                ("mar".into(), SearchFilter::All),
                ("mar".into(), SearchFilter::Series),
                ("mar".into(), SearchFilter::Movies),
            ]
        );

        cx.simulate_input("x");
        wait(cx, 300);
        click("search/clear", cx);
        cx.simulate_input("nada");
        wait(cx, 300);
        assert!(!painted("search/result/0", cx));
        assert!(catalog.read_with(cx, |view, _| {
            matches!(&view.search.state, State::Done(titles) if titles.is_empty())
                && view.search.query == "nada"
        }));
    }

    #[gpui::test]
    fn offline_shows_an_error_with_retry_and_the_bar_keeps_working(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::default());
        fake.offline.store(true, Ordering::SeqCst);
        let (catalog, cx) = open(&fake, cx);
        cx.simulate_input("mar");
        wait(cx, 300);
        assert!(painted("search/retry", cx) && painted("shell/home", cx));
        assert!(catalog.read_with(
            cx,
            |v, _| matches!(&v.search.state, State::Failed(m) if m == crate::messages::OFFLINE)
        ));

        fake.offline.store(false, Ordering::SeqCst);
        click("search/retry", cx);
        cx.run_until_parked();
        assert!(painted("search/result/0", cx));
    }

    #[gpui::test]
    fn the_on_screen_keyboard_types_deletes_and_clears_with_mouse_arrows_and_pad(
        cx: &mut TestAppContext,
    ) {
        let fake = Arc::new(Fake::default());
        let (catalog, cx) = open(&fake, cx);
        click("osk/M", cx);
        click("osk/A", cx);
        click("osk/Ñ", cx);
        assert_eq!(text(&catalog, cx), "mañ");
        click("osk/space", cx);
        click("osk/backspace", cx);
        click("osk/backspace", cx);
        assert_eq!(text(&catalog, cx), "ma");

        // Los números cambian la disposición y vuelven.
        click("osk/layout", cx);
        assert!(painted("osk/7", cx) && !painted("osk/A", cx));
        click("osk/7", cx);
        click("osk/layout", cx);
        assert!(painted("osk/A", cx));
        assert_eq!(text(&catalog, cx), "ma7");

        // Con flechas y Enter: de la tecla B a la C y a la tecla activada.
        cx.update(|window, cx| input::focus_for_test("osk/B", window, cx));
        cx.simulate_keystrokes("right");
        focused("osk/C", cx);
        cx.simulate_keystrokes("enter");
        assert_eq!(text(&catalog, cx), "ma7c");

        click("search/clear", cx);
        assert_eq!(text(&catalog, cx), "");
        focused("search/field", cx);
    }

    #[cfg(target_os = "windows")]
    #[gpui::test]
    fn the_gamepad_alone_walks_field_filters_keyboard_and_result(cx: &mut TestAppContext) {
        use crate::input::gamepad::Command::{self, Activate, Back, Down, Left, Right};
        use crate::input::gamepad::connect_for_test;
        let fake = Arc::new(Fake::default());
        let (catalog, cx) = open(&fake, cx);
        let mut send = connect_for_test(cx);
        let mut walk = |steps: &[(Command, &str)], cx: &mut Cx| {
            for &(command, key) in steps {
                send(command, cx);
                focused(key, cx);
            }
        };
        focused("search/field", cx);
        walk(
            &[
                (Right, "search/clear"),
                (Right, "search/chip/all"),
                (Right, "search/chip/movies"),
                (Activate, "search/chip/movies"),
                (Left, "search/chip/all"),
                (Left, "search/clear"),
                (Down, "osk/I"),
                (Activate, "osk/I"),
            ],
            cx,
        );
        assert_eq!(text(&catalog, cx), "i");
        wait(cx, 300);
        walk(
            &[(Right, "search/result/0"), (Right, "search/result/1")],
            cx,
        );
        send(Activate, cx);
        assert!(!painted("search/result/0", cx));
        send(Back, cx);
        focused("search/result/1", cx);
        assert_eq!(fake.calls(), [("i".into(), SearchFilter::Movies)]);
    }

    #[gpui::test]
    fn text_and_results_survive_opening_a_title_and_coming_back(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::default());
        let (catalog, cx) = open(&fake, cx);
        cx.simulate_input("mar");
        wait(cx, 300);
        click("search/result/1", cx);
        assert!(!painted("search/result/0", cx));
        assert!(!painted("search/field", cx));

        cx.simulate_keystrokes("escape");
        assert_eq!(text(&catalog, cx), "mar");
        assert!(painted("search/result/1", cx));
        focused("search/result/1", cx);
        // Volver no repite la búsqueda.
        wait(cx, 300);
        assert_eq!(fake.calls().len(), 1);

        // Cambiar de destino y regresar también la conserva.
        click("shell/home", cx);
        click("shell/search", cx);
        assert!(painted("search/result/0", cx));
    }
}
