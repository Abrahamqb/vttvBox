use crate::{HomeCache, ImageCache, MetadataError, MetadataProvider};
use domain::{Title, TitleKind};
use std::num::NonZeroU16;
use std::sync::Arc;

/// Destacados que ofrece Inicio como máximo (HU-15).
pub const MAX_FEATURED: usize = 5;

/// Las dos listas que muestra la interfaz al abrirse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub movies: Vec<Title>,
    pub series: Vec<Title>,
}

/// Caso de uso de HU-01: obtener las listas de películas y de series.
#[derive(Clone)]
pub struct BrowseCatalog {
    pub(super) provider: Arc<dyn MetadataProvider>,
    pub(super) related: Option<Arc<crate::extras::Related>>,
    pub(super) portraits: Option<Arc<crate::extras::Portraits>>,
    images: Option<Arc<dyn ImageCache>>,
    pub(super) home: Option<Arc<dyn HomeCache>>,
}

impl BrowseCatalog {
    pub fn new(provider: Arc<dyn MetadataProvider>) -> Self {
        Self {
            provider,
            related: None,
            portraits: None,
            images: None,
            home: None,
        }
    }

    pub fn with_images(mut self, images: Arc<dyn ImageCache>) -> Self {
        self.images = Some(images);
        self
    }

    /// Carga ambas listas. Descarta los títulos sin póster, nombre o sinopsis, porque
    /// cada elemento debe mostrar las tres cosas (CA-01.2, AD-17).
    pub fn load(&self) -> Result<Catalog, MetadataError> {
        // A la vez: con una conexión lenta, una tras otra tardan el doble en abrir Inicio.
        let (movies, series) = std::thread::scope(|scope| {
            let movies = scope.spawn(|| self.list(TitleKind::Movie));
            let series = self.list(TitleKind::Series);
            (movies.join(), series)
        });
        Ok(Catalog {
            movies: movies
                .map_err(|_| MetadataError::Unavailable("la consulta se interrumpió".into()))??,
            series: series?,
        })
    }

    pub fn load_home(&self) -> Result<Home, MetadataError> {
        self.load().map(Home::new)
    }

    /// Si hay dónde guardar imágenes: sin eso no vale la pena mirar.
    pub fn keeps_images(&self) -> bool {
        self.images.is_some()
    }

    /// La imagen guardada en el dispositivo, sin usar la red (CA-49.6). Toca el disco.
    pub fn saved_poster(&self, poster: &str) -> Option<Vec<u8>> {
        self.images.as_ref()?.get(poster)
    }

    /// `posters` con las guardadas delante, para que no esperen a las que se descargan (CA-49.9).
    /// Puede tocar el disco.
    pub fn saved_first(&self, mut posters: Vec<String>) -> Vec<String> {
        if let Some(images) = &self.images {
            posters.sort_by_cached_key(|poster| !images.has(poster));
        }
        posters
    }

    pub fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
        let Some(images) = &self.images else {
            return self.provider.poster(poster);
        };
        if let Some(bytes) = images.get(poster) {
            return Ok(bytes);
        }
        let bytes = self.provider.poster(poster)?;
        images.put(poster, &bytes);
        Ok(bytes)
    }

    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
        let mut titles = self.provider.list(kind)?;
        titles.retain(has_card_metadata);
        Ok(titles)
    }
}

pub(super) fn has_card_metadata(title: &Title) -> bool {
    title.poster.is_some() && !title.name.trim().is_empty() && !title.synopsis.trim().is_empty()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    pub featured: Vec<Title>,
    pub popular: Catalog,
}

impl Home {
    /// Inicio reutiliza las dos listas de populares. Los destacados son las primeras
    /// películas con año conocido (hasta `MAX_FEATURED`), listas para abrir el diálogo de fuentes.
    pub(super) fn new(popular: Catalog) -> Self {
        let featured = popular
            .movies
            .iter()
            .filter(|title| title.year.is_some())
            .take(MAX_FEATURED)
            .cloned()
            .collect();
        Self { featured, popular }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Genre {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub title: Title,
    /// Primer género declarado por el proveedor, si lo hay.
    pub primary_genre_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPage {
    pub entries: Vec<CatalogEntry>,
    /// Puede haber otra página aunque esta quede vacía tras aplicar AD-17.
    pub next_page: Option<NonZeroU16>,
}

/// Puerto del catálogo por género, con el orden de popularidad del proveedor.
pub trait CatalogProvider: Send + Sync {
    fn genres(&self, kind: TitleKind) -> Result<Vec<Genre>, MetadataError>;

    /// La primera página es 1 y un género ausente equivale a «Todo».
    fn discover(
        &self,
        kind: TitleKind,
        genre_id: Option<u32>,
        page: NonZeroU16,
    ) -> Result<CatalogPage, MetadataError>;
}

#[derive(Clone)]
pub struct DiscoverCatalog {
    provider: Arc<dyn CatalogProvider>,
}

impl DiscoverCatalog {
    pub fn new(provider: Arc<dyn CatalogProvider>) -> Self {
        Self { provider }
    }

    pub fn genres(&self, kind: TitleKind) -> Result<Vec<Genre>, MetadataError> {
        self.provider.genres(kind)
    }

    /// Carga una sola página. Conserva el orden y la continuación del proveedor.
    pub fn page(
        &self,
        kind: TitleKind,
        genre_id: Option<u32>,
        page: NonZeroU16,
    ) -> Result<CatalogPage, MetadataError> {
        let mut page = self.provider.discover(kind, genre_id, page)?;
        page.entries.retain(|entry| has_card_metadata(&entry.title));
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{CastMember, Episode, Season, TitleDetails};

    struct FakeProvider {
        result: Result<Vec<Title>, MetadataError>,
        details: Result<TitleDetails, MetadataError>,
    }

    fn season(number: u16, episode_count: u16) -> Season {
        Season {
            number,
            name: format!("T{number}"),
            episode_count,
        }
    }

    fn episode(number: u16, name: &str) -> Episode {
        Episode {
            season: 1,
            number,
            name: name.into(),
            runtime_minutes: Some(42),
            thumbnail: Some("miniatura".into()),
            aired: true,
        }
    }

    impl MetadataProvider for FakeProvider {
        fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
            self.result
                .clone()
                .map(|ts| ts.into_iter().map(|t| Title { kind, ..t }).collect())
        }

        fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(poster.as_bytes().to_vec())
        }

        fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
            Ok(None)
        }

        fn details(&self, kind: TitleKind, id: u64) -> Result<TitleDetails, MetadataError> {
            assert_eq!((kind, id), (TitleKind::Series, 7));
            self.details.clone()
        }

        fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
            Ok(vec![episode(2, " Segundo "), episode(1, "  ")])
        }
    }

    fn title(name: &str, synopsis: &str, poster: Option<&str>) -> Title {
        Title {
            original_language: None,
            id: 1,
            kind: TitleKind::Movie,
            name: name.into(),
            year: Some(2024),
            synopsis: synopsis.into(),
            poster: poster.map(Into::into),
        }
    }

    fn service(result: Result<Vec<Title>, MetadataError>) -> BrowseCatalog {
        BrowseCatalog::new(Arc::new(FakeProvider {
            result,
            details: Err(MetadataError::Unauthorized),
        }))
    }

    #[test]
    fn load_returns_both_lists_with_their_kind() {
        let catalog = service(Ok(vec![title("A", "sinopsis", Some("p"))]))
            .load()
            .unwrap();
        assert_eq!(catalog.movies.len(), 1);
        assert_eq!(catalog.movies[0].kind, TitleKind::Movie);
        assert_eq!(catalog.series.len(), 1);
        assert_eq!(catalog.series[0].kind, TitleKind::Series);
    }

    #[test]
    fn load_drops_titles_without_poster_or_synopsis() {
        let catalog = service(Ok(vec![
            title("completo", "sinopsis", Some("p")),
            title("sin póster", "sinopsis", None),
            title("sin sinopsis", "  ", Some("p")),
        ]))
        .load()
        .unwrap();
        let names: Vec<_> = catalog.movies.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["completo"]);
    }

    #[test]
    fn load_propagates_provider_error() {
        let err = service(Err(MetadataError::Unauthorized))
            .load()
            .unwrap_err();
        assert_eq!(err, MetadataError::Unauthorized);
    }

    #[test]
    fn episodes_are_sorted_and_unnamed_ones_get_a_name() {
        let series = title("S", "s", Some("p"));
        let episodes = service(Ok(vec![])).episodes(&series, 1).unwrap();
        let names: Vec<_> = episodes
            .iter()
            .map(|e| (e.number, e.name.as_str()))
            .collect();
        assert_eq!(names, [(1, "Episodio 1"), (2, "Segundo")]);
        assert_eq!(episodes[0].runtime_minutes, Some(42));
        assert_eq!(episodes[0].thumbnail.as_deref(), Some("miniatura"));
    }

    #[test]
    fn details_keep_metadata_and_prepare_seasons_and_recommendations() {
        let series = Title {
            id: 7,
            kind: TitleKind::Series,
            ..title("Serie", "Sinopsis", Some("p"))
        };
        let recommendation = title("Recomendada", "Sinopsis", Some("p"));
        let details = TitleDetails {
            title: series,
            backdrop: Some("fondo".into()),
            genres: vec!["Drama".into()],
            runtime_minutes: Some(42),
            directors: vec![],
            cast: vec![CastMember {
                name: "Intérprete".into(),
                character: None,
                portrait: None,
            }],
            recommendations: vec![
                title("Sin póster", "Sinopsis", None),
                recommendation.clone(),
            ],
            season_count: Some(3),
            seasons: vec![season(0, 3), season(2, 0), season(1, 8)],
        };
        let service = BrowseCatalog::new(Arc::new(FakeProvider {
            result: Ok(vec![]),
            details: Ok(details.clone()),
        }));
        assert_eq!(
            service.details(TitleKind::Series, 7).unwrap(),
            TitleDetails {
                recommendations: vec![recommendation],
                seasons: vec![season(1, 8), season(0, 3)],
                ..details
            }
        );
    }

    #[test]
    fn details_propagate_provider_failure() {
        assert_eq!(
            service(Ok(vec![])).details(TitleKind::Series, 7),
            Err(MetadataError::Unauthorized)
        );
    }

    #[test]
    fn poster_delegates_to_provider() {
        assert_eq!(service(Ok(vec![])).poster("abc").unwrap(), b"abc");
    }

    #[test]
    fn a_saved_poster_is_not_downloaded_again() {
        #[derive(Default)]
        struct Saved(std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>);
        impl ImageCache for Saved {
            fn get(&self, url: &str) -> Option<Vec<u8>> {
                self.0.lock().unwrap().get(url).cloned()
            }
            fn has(&self, url: &str) -> bool {
                self.0.lock().unwrap().contains_key(url)
            }
            fn put(&self, url: &str, bytes: &[u8]) {
                self.0.lock().unwrap().insert(url.into(), bytes.into());
            }
            fn set_limit(&self, _: u64) {}
        }
        let saved = Arc::new(Saved::default());
        saved.put("visto", b"del disco");
        let catalog = service(Ok(vec![])).with_images(saved.clone());
        assert_eq!(catalog.poster("visto").unwrap(), b"del disco");
        assert_eq!(catalog.saved_poster("visto").unwrap(), b"del disco");
        assert_eq!(catalog.saved_poster("nuevo"), None);
        let mixed = ["nuevo", "otro", "visto"].map(String::from).to_vec();
        assert_eq!(catalog.saved_first(mixed), ["visto", "nuevo", "otro"]);
        assert_eq!(catalog.poster("nuevo").unwrap(), b"nuevo");
        assert_eq!(saved.get("nuevo").unwrap(), b"nuevo");
    }

    #[test]
    fn home_features_first_playable_movie_with_year_and_keeps_popular_rows() {
        let without_year = Title {
            year: None,
            ..title("Sin año", "s", Some("p"))
        };
        let home = service(Ok(vec![
            title("Sin póster", "s", None),
            without_year,
            title("Destacada", "s", Some("p")),
            title("Siguiente", "s", Some("p")),
        ]))
        .load_home()
        .unwrap();
        let featured = home.featured[0].clone();
        assert_eq!(featured, home.popular.movies[1]);
        assert_eq!(home.featured.len(), 2);
        assert_eq!(featured.name, "Destacada");
        assert_eq!(featured.year, Some(2024));
        assert_eq!(home.popular.movies.len(), 3);
        assert_eq!(home.popular.series.len(), 3);
    }

    #[test]
    fn home_handles_empty_data_and_propagates_provider_failure() {
        let home = service(Ok(vec![])).load_home().unwrap();
        assert!(home.featured.is_empty());
        assert!(home.popular.movies.is_empty());
        assert!(home.popular.series.is_empty());
        let error = MetadataError::Unavailable("sin conexión".into());
        assert_eq!(service(Err(error.clone())).load_home(), Err(error));
    }

    struct FakeCatalog {
        result: Result<CatalogPage, MetadataError>,
    }

    impl CatalogProvider for FakeCatalog {
        fn genres(&self, kind: TitleKind) -> Result<Vec<Genre>, MetadataError> {
            assert_eq!(kind, TitleKind::Series);
            Ok(vec![Genre {
                id: 18,
                name: "Drama".into(),
            }])
        }

        fn discover(
            &self,
            kind: TitleKind,
            genre_id: Option<u32>,
            page: NonZeroU16,
        ) -> Result<CatalogPage, MetadataError> {
            assert_eq!(kind, TitleKind::Series);
            assert_eq!(genre_id, Some(18));
            assert_eq!(page.get(), 2);
            self.result.clone()
        }
    }

    fn entry(title: Title) -> CatalogEntry {
        CatalogEntry {
            title: Title {
                kind: TitleKind::Series,
                ..title
            },
            primary_genre_id: Some(18),
        }
    }

    #[test]
    fn catalog_keeps_provider_order_and_advances_even_if_nothing_can_be_shown() {
        let first = entry(title("Primero", "s", Some("p")));
        let last = entry(title("Último", "s", Some("p")));
        let incomplete = entry(title("Sin sinopsis", "", Some("p")));
        let next_page = NonZeroU16::new(3);

        for (entries, expected) in [
            (
                vec![first.clone(), incomplete.clone(), last.clone()],
                vec![first, last],
            ),
            (vec![incomplete], vec![]),
        ] {
            let service = DiscoverCatalog::new(Arc::new(FakeCatalog {
                result: Ok(CatalogPage { entries, next_page }),
            }));
            assert_eq!(service.genres(TitleKind::Series).unwrap()[0].name, "Drama");
            let page = service
                .page(TitleKind::Series, Some(18), NonZeroU16::new(2).unwrap())
                .unwrap();
            assert_eq!(page.entries, expected);
            assert_eq!(page.next_page, next_page);
        }
    }

    #[test]
    fn catalog_propagates_provider_failure() {
        let error = MetadataError::Unauthorized;
        let service = DiscoverCatalog::new(Arc::new(FakeCatalog {
            result: Err(error.clone()),
        }));
        assert_eq!(
            service.page(TitleKind::Series, Some(18), NonZeroU16::new(2).unwrap()),
            Err(error)
        );
    }
}
