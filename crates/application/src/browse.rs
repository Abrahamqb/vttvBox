use crate::{MetadataError, MetadataProvider};
use domain::{Episode, Season, Title, TitleKind};
use std::num::NonZeroU16;
use std::sync::Arc;

/// Las dos listas que muestra la interfaz al abrirse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub movies: Vec<Title>,
    pub series: Vec<Title>,
}

/// Caso de uso de HU-01: obtener las listas de películas y de series.
#[derive(Clone)]
pub struct BrowseCatalog {
    provider: Arc<dyn MetadataProvider>,
}

impl BrowseCatalog {
    pub fn new(provider: Arc<dyn MetadataProvider>) -> Self {
        Self { provider }
    }

    /// Carga ambas listas. Descarta los títulos sin póster, nombre o sinopsis, porque
    /// cada elemento debe mostrar las tres cosas (CA-01.2, AD-17).
    pub fn load(&self) -> Result<Catalog, MetadataError> {
        Ok(Catalog {
            movies: self.list(TitleKind::Movie)?,
            series: self.list(TitleKind::Series)?,
        })
    }

    /// Inicio reutiliza las dos listas de populares. El destacado es la primera
    /// película con año conocido, lista para abrir el diálogo de fuentes.
    pub fn load_home(&self) -> Result<Home, MetadataError> {
        let popular = self.load()?;
        let featured = popular
            .movies
            .iter()
            .find(|title| title.year.is_some())
            .cloned();
        Ok(Home { featured, popular })
    }

    pub fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
        self.provider.poster(poster)
    }

    /// Temporadas de una serie para elegir (CA-06.1, AD-32): sin las que aún no tienen
    /// episodios y con los especiales (temporada 0) al final.
    pub fn seasons(&self, series: &Title) -> Result<Vec<Season>, MetadataError> {
        let mut seasons = self.provider.seasons(series.id)?;
        seasons.retain(|s| s.episode_count > 0);
        seasons.sort_by_key(|s| (s.number == 0, s.number));
        Ok(seasons)
    }

    /// Episodios de una temporada, por número. Un episodio sin nombre se llama
    /// "Episodio <n>" (AD-32).
    pub fn episodes(&self, series: &Title, season: u16) -> Result<Vec<Episode>, MetadataError> {
        let mut episodes = self.provider.episodes(series.id, season)?;
        for episode in &mut episodes {
            let name = episode.name.trim();
            episode.name = if name.is_empty() {
                format!("Episodio {}", episode.number)
            } else {
                name.to_owned()
            };
        }
        episodes.sort_by_key(|e| e.number);
        Ok(episodes)
    }

    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
        let mut titles = self.provider.list(kind)?;
        titles.retain(has_card_metadata);
        Ok(titles)
    }
}

fn has_card_metadata(title: &Title) -> bool {
    title.poster.is_some() && !title.name.trim().is_empty() && !title.synopsis.trim().is_empty()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    pub featured: Option<Title>,
    pub popular: Catalog,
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

    struct FakeProvider {
        result: Result<Vec<Title>, MetadataError>,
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

        fn seasons(&self, _: u64) -> Result<Vec<Season>, MetadataError> {
            Ok(vec![
                season(0, 3),
                season(2, 8),
                season(1, 10),
                season(3, 0),
            ])
        }

        fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
            Ok(vec![episode(2, " Segundo "), episode(1, "  ")])
        }
    }

    fn title(name: &str, synopsis: &str, poster: Option<&str>) -> Title {
        Title {
            id: 1,
            kind: TitleKind::Movie,
            name: name.into(),
            year: Some(2024),
            synopsis: synopsis.into(),
            poster: poster.map(Into::into),
        }
    }

    fn service(result: Result<Vec<Title>, MetadataError>) -> BrowseCatalog {
        BrowseCatalog::new(Arc::new(FakeProvider { result }))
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
    fn seasons_without_episodes_are_hidden_and_specials_go_last() {
        let series = Title {
            kind: TitleKind::Series,
            ..title("S", "s", Some("p"))
        };
        let numbers: Vec<_> = service(Ok(vec![]))
            .seasons(&series)
            .unwrap()
            .iter()
            .map(|s| s.number)
            .collect();
        assert_eq!(numbers, [1, 2, 0]);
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
    }

    #[test]
    fn poster_delegates_to_provider() {
        assert_eq!(service(Ok(vec![])).poster("abc").unwrap(), b"abc");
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
        let featured = home.featured.unwrap();
        assert_eq!(featured, home.popular.movies[1]);
        assert_eq!(featured.name, "Destacada");
        assert_eq!(featured.year, Some(2024));
        assert_eq!(home.popular.movies.len(), 3);
        assert_eq!(home.popular.series.len(), 3);
    }

    #[test]
    fn home_handles_empty_data_and_propagates_provider_failure() {
        let home = service(Ok(vec![])).load_home().unwrap();
        assert_eq!(home.featured, None);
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
