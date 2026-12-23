//! Inicio continuo y portada (HU-51, HU-54).

use super::super::browse::fake::{DRAMA, Fake};
use super::*;
use crate::compose::Services;
use application::{BrowseCatalog, HomeCache, ImageCache, MetadataError, MetadataProvider};
use domain::{Episode, Profile};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, size};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

type Cx = VisualTestContext;

/// Dos películas populares con foto; `broken` hace fallar toda imagen.
#[derive(Default)]
struct Covers {
    broken: AtomicBool,
    /// Sin red: ni listas ni fichas.
    offline: AtomicBool,
    /// Populares propias en lugar de las dos con foto.
    popular: Vec<u64>,
}

fn title(id: u64) -> Title {
    Title {
        original_language: None,
        id,
        kind: TitleKind::Movie,
        name: format!("Destacada {id}"),
        year: Some(2026),
        synopsis: "Sinopsis".into(),
        poster: Some(format!("cartel-{id}")),
    }
}

impl Covers {
    fn online(&self) -> Result<(), MetadataError> {
        match self.offline.load(Ordering::SeqCst) {
            true => Err(MetadataError::Offline("sin red".into())),
            false => Ok(()),
        }
    }
}

/// Disco falso: el último Inicio y las imágenes.
#[derive(Default)]
struct Disk {
    home: Mutex<Option<SavedHome>>,
    images: Mutex<HashMap<String, Vec<u8>>>,
}

impl HomeCache for Disk {
    fn get(&self) -> Option<SavedHome> {
        self.home.lock().unwrap().clone()
    }
    fn put(&self, home: &SavedHome) {
        *self.home.lock().unwrap() = Some(home.clone());
    }
}

impl ImageCache for Disk {
    fn get(&self, url: &str) -> Option<Vec<u8>> {
        self.images.lock().unwrap().get(url).cloned()
    }
    fn put(&self, url: &str, bytes: &[u8]) {
        let mut images = self.images.lock().unwrap();
        images.insert(url.into(), bytes.into());
    }
    fn set_limit(&self, _: u64) {}
}

impl MetadataProvider for Covers {
    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
        self.online()?;
        Ok(match kind {
            TitleKind::Movie if !self.popular.is_empty() => {
                self.popular.iter().map(|&id| title(id)).collect()
            }
            TitleKind::Movie => vec![title(901), title(902)],
            TitleKind::Series => Vec::new(),
        })
    }

    fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
        if self.broken.load(Ordering::SeqCst) {
            return Err(MetadataError::Unavailable("sin foto".into()));
        }
        let photo = image::RgbImage::from_pixel(64, 36, image::Rgb([255, 255, 255]));
        let mut jpeg = std::io::Cursor::new(Vec::new());
        photo
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .map_err(|error| MetadataError::Unavailable(error.to_string()))?;
        Ok(jpeg.into_inner())
    }

    fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
        Ok(None)
    }

    fn details(&self, _: TitleKind, id: u64) -> Result<TitleDetails, MetadataError> {
        self.online()?;
        Ok(TitleDetails {
            title: title(id),
            backdrop: Some(format!("foto-{id}")),
            genres: Vec::new(),
            runtime_minutes: None,
            directors: Vec::new(),
            cast: Vec::new(),
            recommendations: Vec::new(),
            season_count: None,
            seasons: Vec::new(),
        })
    }

    fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
        Ok(Vec::new())
    }
}

/// Inicio con el catálogo `popular` y los géneros de `discover`, sin entregar aún las respuestas.
fn open<'a>(
    popular: Arc<dyn MetadataProvider>,
    discover: &Arc<Fake>,
    cx: &'a mut TestAppContext,
) -> (Entity<CatalogView>, &'a mut Cx) {
    open_holding(BrowseCatalog::new(popular), discover, None, cx)
}

/// Como `open`, con la ficha de `held` pedida y sin respuesta: su foto no llega.
fn open_holding<'a>(
    catalog: BrowseCatalog,
    discover: &Arc<Fake>,
    held: Option<u64>,
    cx: &'a mut TestAppContext,
) -> (Entity<CatalogView>, &'a mut Cx) {
    cx.update(|cx| cx.bind_keys(input::actions::bindings()));
    let discover = discover.clone();
    cx.add_window_view(move |_, cx| {
        let services = Services {
            catalog: Ok(catalog.clone()),
            discover: Ok(discover.discover()),
            store: Err("sin almacén".into()),
            search: Err("sin búsqueda".into()),
            player: Err("sin reproductor".into()),
            torrents: Err("sin motor".into()),
        };
        let profile = Profile {
            id: domain::ProfileId(1),
            name: "Ana".into(),
            preferences: Default::default(),
        };
        let mut view = CatalogView::new(services, profile, cx);
        if let Some(id) = held {
            view.art.insert((TitleKind::Movie, id), None);
        }
        view
    })
}

/// Entrega respuestas y los fotogramas que el programa pide al pintar.
fn settle(cx: &mut Cx) {
    for _ in 0..6 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
    }
    cx.run_until_parked();
}

fn painted(key: &str, cx: &mut Cx) -> bool {
    cx.update(|_, cx| input::is_painted_for_test(key, cx))
}

fn focused(key: &str, cx: &mut Cx) {
    cx.update(|window, cx| {
        assert!(input::is_focused(key, window, cx), "foco esperado: {key}");
    });
}

fn scroll_down(view: &Entity<CatalogView>, cx: &mut Cx) {
    let scroll = view.read_with(cx, |view, _| view.home_scroll.clone());
    scroll.set_offset(gpui::point(px(0.), -scroll.max_offset().y));
    cx.update(|window, _| window.refresh());
    settle(cx);
}

/// Géneros de las filas añadidas, con los títulos de cada una.
fn rows(view: &Entity<CatalogView>, cx: &mut Cx) -> Vec<(TitleKind, u32, usize)> {
    view.read_with(cx, |view, _| {
        (view.home_rows.iter())
            .filter_map(|(kind, row)| Some((*kind, row.genre?, row.entries.len())))
            .collect()
    })
}

#[gpui::test]
fn genre_rows_appear_on_the_way_down_alternating_until_they_run_out(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let (view, cx) = open(fake.clone(), &fake, cx);
    cx.simulate_resize(size(px(1200.), px(500.)));
    settle(cx);
    let first = rows(&view, cx).len();
    assert!(first < 6, "cada fila se pide al acercarse: {first}");

    for _ in 0..10 {
        scroll_down(&view, cx);
    }

    use TitleKind::{Movie, Series};
    let all = rows(&view, cx);
    let order: Vec<_> = all.iter().map(|&(kind, genre, _)| (kind, genre)).collect();
    assert_eq!(
        order,
        [
            (Movie, 28),
            (Series, 28),
            (Movie, DRAMA),
            (Series, DRAMA),
            (Movie, 99),
            (Series, 99)
        ]
    );
    // El género vacío no ocupa fila, y no se inventan más al agotarlos.
    view.read_with(cx, |view, _| {
        let shown = view.home_rows.iter().filter(|(_, row)| laid_out(row));
        assert_eq!(shown.count(), 4);
    });
}

#[gpui::test]
fn scrolling_past_the_end_never_leaves_the_page_empty(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let (view, cx) = open(fake.clone(), &fake, cx);
    cx.simulate_resize(size(px(1200.), px(500.)));
    settle(cx);
    for _ in 0..10 {
        scroll_down(&view, cx);
    }
    let scroll = view.read_with(cx, |view, _| view.home_scroll.clone());

    scroll.set_offset(gpui::point(px(0.), px(-100_000.)));
    view.update(cx, |_, cx| cx.notify());
    settle(cx);

    assert!(painted("home/series/18/0", cx), "la última fila se ve");
}

#[gpui::test]
fn a_row_loads_its_next_page_near_the_end_without_repeats(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let (view, cx) = open(fake.clone(), &fake, cx);
    settle(cx);
    assert_eq!(rows(&view, cx)[0].2, 20);
    let scroll = view.read_with(cx, |view, _| view.home_rows[2].1.scroll.clone());
    // Solo lo cercano a la vista se pinta.
    assert!(painted("home/movie/28/0", cx) && !painted("home/movie/28/19", cx));

    scroll.set_offset(gpui::point(-scroll.max_offset().x, px(0.)));
    cx.update(|window, _| window.refresh());
    settle(cx);

    view.read_with(cx, |view, _| {
        let row = &view.home_rows[2].1;
        let ids: Vec<u64> = row.entries.iter().map(|e| e.title.id).collect();
        assert_eq!(ids, (0..25).collect::<Vec<_>>());
        assert!(row.next.is_none());
    });
}

#[gpui::test]
fn the_popular_row_continues_its_list_without_repeating_it(cx: &mut TestAppContext) {
    let fake = Fake::new(30);
    // Las populares ya cargadas coinciden con parte de la primera página del proveedor.
    let covers = Arc::new(Covers {
        popular: vec![2, 0, 900],
        ..Covers::default()
    });
    let (view, cx) = open(covers, &fake, cx);
    settle(cx);

    let ids = view.read_with(cx, |view, _| {
        let entries = &view.home_rows[0].1.entries;
        entries.iter().map(|e| e.title.id).collect::<Vec<_>>()
    });
    assert_eq!(&ids[..5], [2, 0, 900, 1, 3]);
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len());
}

#[gpui::test]
fn play_from_the_cover_with_the_sheet_still_loading_returns_to_it(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let (view, cx) = open(Arc::new(Covers::default()), &fake, cx);
    settle(cx);
    focused("home/play", cx);

    // Se pinta sin entregar la ficha: la de la película sigue en bloques bajo el diálogo.
    cx.update(|window, cx| view.update(cx, |view, cx| view.play(title(901), window, cx)));
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert!(cx.debug_bounds("skeleton").is_some() && !painted("movie/play", cx));
    assert_eq!(cx.update(|_, cx| input::top_dialog(cx)), Some("sources"));

    cx.simulate_keystrokes("escape");
    settle(cx);

    assert!(view.read_with(cx, |view, _| view.opened.is_none()));
    focused("home/play", cx);
}

#[gpui::test]
fn a_failed_row_offers_retry_and_keeps_the_others(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    fake.offline.store(true, Ordering::SeqCst);
    let (view, cx) = open(Arc::new(Covers::default()), &fake, cx);
    settle(cx);
    assert!(
        painted("home/movie/28/retry", cx),
        "la fila ofrece reintentar"
    );
    assert!(painted("catalog/movie/0", cx), "lo visible se conserva");

    fake.offline.store(false, Ordering::SeqCst);
    scroll_down(&view, cx);
    cx.update(|window, cx| input::focus_for_test("home/movie/28/retry", window, cx));
    cx.simulate_keystrokes("enter");
    settle(cx);

    assert_eq!(rows(&view, cx)[0].2, 20);
}

#[gpui::test]
fn the_cover_waits_for_its_photo_and_gives_up_after_four_seconds(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let (_, cx) = open_holding(
        BrowseCatalog::new(Arc::new(Covers::default())),
        &fake,
        Some(901),
        cx,
    );
    settle(cx);
    assert!(!painted("home/play", cx) && cx.debug_bounds("home-hero").is_none());
    let blocks = cx.debug_bounds("home-hero-loading").expect("bloques");
    // El foco espera en la navegación mientras tanto.
    focused("shell/home", cx);

    cx.executor().advance_clock(Duration::from_millis(3999));
    settle(cx);
    assert!(cx.debug_bounds("home-hero").is_none());
    cx.executor().advance_clock(Duration::from_millis(1));
    settle(cx);

    let hero = cx.debug_bounds("home-hero").expect("portada sin foto");
    assert_eq!(hero.size, blocks.size, "nada cambia de sitio");
    focused("home/play", cx);
}

#[gpui::test]
fn the_cover_comes_complete_with_its_photo_or_as_soon_as_it_fails(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let covers = Arc::new(Covers::default());
    let (view, cx) = open(covers.clone(), &fake, cx);
    settle(cx);
    assert!(cx.debug_bounds("home-hero").is_some() && painted("home/play", cx));
    assert!(view.read_with(cx, |view, _| view.posters.contains_key("foto-901")));

    // Otro destacado sin foto todavía: se conserva lo que se ve.
    view.update(cx, |view, cx| {
        view.posters.remove("foto-902");
        view.art.insert((TitleKind::Movie, 902), None);
        cx.notify();
    });
    let at = cx.update(|_, cx| input::center_for_test("home/dot/1", cx));
    cx.simulate_click(at, Modifiers::default());
    settle(cx);
    assert_eq!(view.read_with(cx, |view, _| view.hero_at), Some(0));
    view.update(cx, |view, cx| {
        view.give_up_photo((TitleKind::Movie, 902), cx)
    });
    settle(cx);
    assert_eq!(view.read_with(cx, |view, _| view.hero_at), Some(1));
}

#[gpui::test]
fn a_photo_that_fails_does_not_hold_the_cover(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let covers = Arc::new(Covers::default());
    covers.broken.store(true, Ordering::SeqCst);
    let (_, cx) = open(covers, &fake, cx);
    settle(cx);
    assert!(cx.debug_bounds("home-hero").is_some() && painted("home/play", cx));
}

#[gpui::test]
fn content_that_arrives_does_not_take_the_focus_the_person_moved(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let (_, cx) = open_holding(
        BrowseCatalog::new(Arc::new(Covers::default())),
        &fake,
        Some(901),
        cx,
    );
    settle(cx);
    cx.simulate_keystrokes("down");
    let moved = cx.update(|window, cx| input::focused(window, cx));
    assert_ne!(moved.as_deref(), Some("shell/home"));

    cx.executor().advance_clock(HERO_WAIT);
    settle(cx);

    assert!(painted("home/play", cx));
    assert_eq!(cx.update(|window, cx| input::focused(window, cx)), moved);
}

#[gpui::test]
fn the_image_limit_never_releases_what_is_in_view(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let (view, cx) = open(fake.clone(), &fake, cx);
    settle(cx);
    view.update(cx, |view, cx| {
        view.in_view = std::iter::once("visible".to_owned()).collect();
        view.fetch_posters(vec!["visible".into()], cx);
    });
    cx.run_until_parked();
    view.update(cx, |view, cx| {
        for n in 0..200 {
            view.fetch_posters(vec![format!("p{n}")], cx);
        }
    });
    settle(cx);
    view.read_with(cx, |view, _| {
        assert!(view.requested.len() <= 140, "{}", view.requested.len());
        assert!(view.requested.contains("visible"));
    });
}

/// CA-49.7: la segunda apertura no necesita la red, y lo que llega de ella reemplaza lo guardado.
#[gpui::test]
fn the_last_home_is_shown_without_the_network_and_then_renewed(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let disk = Arc::new(Disk::default());
    let catalog = |covers: Covers| {
        BrowseCatalog::new(Arc::new(covers))
            .with_images(disk.clone())
            .with_home(disk.clone())
    };
    let saved = || {
        let home = HomeCache::get(&*disk).expect("Inicio guardado");
        let art: Vec<_> = home.art.iter().map(|d| d.title.id).collect();
        let movies: Vec<_> = home.popular.movies.iter().map(|t| t.id).collect();
        (movies, art)
    };
    {
        let (_, cx) = open_holding(catalog(Covers::default()), &fake, None, cx);
        settle(cx);
    }
    assert_eq!(saved(), (vec![901, 902], vec![901, 902]));

    let offline = Covers {
        offline: true.into(),
        broken: true.into(),
        ..Covers::default()
    };
    {
        let (view, cx) = open_holding(catalog(offline), &fake, None, cx);
        settle(cx);
        assert!(painted("home/play", cx) && !painted("home/retry", cx));
        view.read_with(cx, |view, _| {
            assert!(view.posters.contains_key("foto-901") && view.tints.contains_key("foto-901"));
            assert!(view.posters.contains_key("cartel-902"));
        });
    }
    assert_eq!(saved().1, [901, 902], "sin red no se reescribe");

    let renewed = Covers {
        popular: vec![903, 901],
        ..Covers::default()
    };
    let (view, cx) = open_holding(catalog(renewed), &fake, None, cx);
    settle(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.home_rows[0].1.entries[0].title.id, 903);
        // El destacado que se veía no cambia debajo de la persona.
        assert_eq!((view.featured_at, view.hero_at), (1, Some(1)));
    });
    assert_eq!(saved(), (vec![903, 901], vec![903, 901]));
}

#[gpui::test]
fn a_rejected_key_is_reported_even_with_a_saved_home(cx: &mut TestAppContext) {
    let fake = Fake::new(10);
    let (view, cx) = open(Arc::new(Covers::default()), &fake, cx);
    settle(cx);
    view.update(cx, |view, cx| {
        view.loaded(Err(MetadataError::Unauthorized), cx)
    });
    settle(cx);
    assert!(painted("home/retry", cx));
}
