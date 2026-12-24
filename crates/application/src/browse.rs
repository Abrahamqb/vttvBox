//! Catálogo: las listas de Inicio, la exploración por género y los catálogos de los addons.

use crate::streams::{declares, type_name};
use crate::{
    AddonError, AddonStore, Connection, HomeCache, ImageCache, MetadataError, MetadataProvider,
    StreamError,
};
use domain::{Addon, Title, TitleKind};
use std::collections::HashMap;
use std::num::NonZeroU16;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Destacados que ofrece Inicio como máximo (HU-15).
pub const MAX_FEATURED: usize = 5;

/// Las dos listas que muestra la interfaz al abrirse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    /// Películas populares.
    pub movies: Vec<Title>,
    /// Series populares.
    pub series: Vec<Title>,
}

/// Caso de uso de HU-01: obtener las listas de películas y de series.
#[derive(Clone)]
pub struct BrowseCatalog {
    /// De dónde salen los metadatos.
    pub(super) provider: Arc<dyn MetadataProvider>,
    /// Relacionados que calcula la aplicación, cuando el proveedor no los trae.
    pub(super) related: Option<Arc<crate::extras::Related>>,
    /// Fotos del reparto de otra fuente, cuando el proveedor no las trae.
    pub(super) portraits: Option<Arc<crate::extras::Portraits>>,
    images: Option<Arc<dyn ImageCache>>,
    /// Dónde se guarda el último Inicio.
    pub(super) home: Option<Arc<dyn HomeCache>>,
}

impl BrowseCatalog {
    /// Crea el caso de uso con los metadatos de `provider`, sin guardar nada en el dispositivo.
    pub fn new(provider: Arc<dyn MetadataProvider>) -> Self {
        Self {
            provider,
            related: None,
            portraits: None,
            images: None,
            home: None,
        }
    }

    /// Guarda en `images` las imágenes que se descarguen y las reutiliza.
    pub fn with_images(mut self, images: Arc<dyn ImageCache>) -> Self {
        self.images = Some(images);
        self
    }

    /// Carga ambas listas. Descarta los títulos sin póster, nombre o sinopsis, porque
    /// cada elemento debe mostrar las tres cosas (CA-01.2, AD-17).
    ///
    /// # Errors
    ///
    /// El [`MetadataError`] del proveedor si no se puede consultar.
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

    /// Carga las listas de Inicio y elige los destacados.
    ///
    /// # Errors
    ///
    /// El [`MetadataError`] del proveedor si no se puede consultar.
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

    /// Bytes de la imagen `poster`: la guardada si la hay y, si no, la descarga y la guarda. Puede
    /// tocar el disco y la red.
    ///
    /// # Errors
    ///
    /// El [`MetadataError`] del proveedor si no se puede consultar.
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

/// Si `title` tiene póster, nombre y sinopsis, lo que hace falta para mostrar su tarjeta (AD-17).
pub(super) fn has_card_metadata(title: &Title) -> bool {
    title.poster.is_some() && !title.name.trim().is_empty() && !title.synopsis.trim().is_empty()
}

/// Contenido de Inicio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    /// Títulos que se destacan arriba, como máximo `MAX_FEATURED`.
    pub featured: Vec<Title>,
    /// Listas de populares.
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

/// Género del catálogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Genre {
    /// Identificador que usa el proveedor.
    pub id: u32,
    /// Nombre que se muestra.
    pub name: String,
}

/// Título de una página del catálogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    /// Datos de su tarjeta.
    pub title: Title,
    /// Primer género declarado por el proveedor, si lo hay.
    pub primary_genre_id: Option<u32>,
}

/// Página de resultados del catálogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPage {
    /// Títulos de la página, en el orden del proveedor.
    pub entries: Vec<CatalogEntry>,
    /// Puede haber otra página aunque esta quede vacía tras aplicar AD-17.
    pub next_page: Option<NonZeroU16>,
}

/// Puerto del catálogo por género, con el orden de popularidad del proveedor.
pub trait CatalogProvider: Send + Sync {
    /// Géneros por los que se puede filtrar `kind`.
    ///
    /// # Errors
    ///
    /// El [`MetadataError`] del proveedor si no se puede consultar.
    fn genres(&self, kind: TitleKind) -> Result<Vec<Genre>, MetadataError>;

    /// La primera página es 1 y un género ausente equivale a «Todo».
    ///
    /// # Errors
    ///
    /// El [`MetadataError`] del proveedor si no se puede consultar.
    fn discover(
        &self,
        kind: TitleKind,
        genre_id: Option<u32>,
        page: NonZeroU16,
    ) -> Result<CatalogPage, MetadataError>;

    /// El id con que este proveedor abre la ficha de un título ajeno, o `None` si `imdb_id` no
    /// tiene la forma esperada.
    ///
    /// # Errors
    ///
    /// El [`MetadataError`] del proveedor si no se puede consultar o guardar la equivalencia.
    fn identify(
        &self,
        kind: TitleKind,
        imdb_id: &str,
        tmdb_id: Option<u64>,
    ) -> Result<Option<u64>, MetadataError>;
}

/// Un catálogo que declara un addon instalado (HU-35).
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AddonCatalog {
    /// Nombre del addon.
    pub addon: String,
    /// Puede llevar claves: no se registra ni se muestra.
    pub manifest_url: String,
    /// Identificador del catálogo dentro del addon.
    pub id: String,
    /// Si contiene películas o series.
    pub kind: TitleKind,
    /// Nombre que le da el addon.
    pub name: String,
    /// Títulos por página, si se puede pedir más de una.
    pub page_size: Option<NonZeroU16>,
}

/// Un título de un catálogo de addon. Su portada no se usa: la sirve cualquier servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonTitle {
    /// Identificador de IMDb, por ejemplo `tt0000001`.
    pub imdb_id: String,
    /// Identificador de TMDB, si el addon lo da.
    pub tmdb_id: Option<u64>,
    /// Nombre que le da el addon.
    pub name: String,
    /// Año, si el addon lo da.
    pub year: Option<u16>,
    /// Resumen del argumento; puede venir vacío.
    pub synopsis: String,
}

/// Una página de un catálogo de addon.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AddonPage {
    /// Títulos que se pueden abrir, en el orden del addon.
    pub titles: Vec<AddonTitle>,
    /// Cuántos títulos traía, contando los que no se pueden abrir.
    pub received: usize,
}

/// Puerto de los catálogos de los addons instalados.
pub trait AddonCatalogSource: Send + Sync {
    /// Los catálogos de películas y series que `addon` deja ver sin pedir nada antes.
    ///
    /// # Errors
    ///
    /// [`StreamError`] si el addon no responde a tiempo, falla la red o su manifiesto no se
    /// entiende.
    fn catalogs(&self, addon: &Addon, wait: Duration) -> Result<Vec<AddonCatalog>, StreamError>;

    /// Títulos de `catalog` a partir de la posición `skip`. Espera como máximo `wait`.
    ///
    /// # Errors
    ///
    /// [`StreamError`] si el addon no responde a tiempo, falla la red o la respuesta no se
    /// entiende.
    fn titles(
        &self,
        catalog: &AddonCatalog,
        skip: usize,
        wait: Duration,
    ) -> Result<AddonPage, StreamError>;
}

/// Los catálogos de un addon, o por qué no se pudieron leer.
pub type AddonCatalogs = (String, Result<Vec<AddonCatalog>, StreamError>);

/// Los addons instalados, de dónde leer sus catálogos y los ya leídos en esta sesión.
#[derive(Clone)]
struct Shelves {
    store: Arc<dyn AddonStore>,
    source: Arc<dyn AddonCatalogSource>,
    known: Arc<Mutex<HashMap<String, Vec<AddonCatalog>>>>,
}

/// Caso de uso para explorar el catálogo por género y los catálogos de los addons.
#[derive(Clone)]
pub struct DiscoverCatalog {
    provider: Arc<dyn CatalogProvider>,
    shelves: Option<Shelves>,
}

impl DiscoverCatalog {
    /// Crea el caso de uso con el catálogo de `provider`, sin los de los addons.
    pub fn new(provider: Arc<dyn CatalogProvider>) -> Self {
        Self {
            provider,
            shelves: None,
        }
    }

    /// Añade los catálogos de los addons instalados (HU-35).
    #[must_use]
    pub fn with_addons(
        mut self,
        store: Arc<dyn AddonStore>,
        source: Arc<dyn AddonCatalogSource>,
    ) -> Self {
        self.shelves = Some(Shelves {
            store,
            source,
            known: Arc::default(),
        });
        self
    }

    /// Los catálogos de `kind` de cada addon que los declara, en su orden. El manifiesto de cada
    /// uno se lee una vez por sesión, salvo que falle.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si no se puede leer la lista de addons. El fallo de un addon va en
    /// su propio resultado.
    pub fn addon_catalogs(&self, kind: TitleKind) -> Result<Vec<AddonCatalogs>, AddonError> {
        let Some(shelves) = &self.shelves else {
            return Ok(vec![]);
        };
        let mut addons = shelves.store.list()?;
        addons.retain(|addon| {
            addon.resources.iter().any(|resource| resource == "catalog")
                && declares(&addon.types, type_name(kind))
        });
        let read = |addon: Addon| {
            let known = |url| shelves.known.lock().ok()?.get(url).cloned();
            let result = known(&addon.manifest_url).map_or_else(
                || {
                    let found = shelves
                        .source
                        .catalogs(&addon, Connection::Stable.addon_wait())?;
                    if let Ok(mut known) = shelves.known.lock() {
                        known.insert(addon.manifest_url.clone(), found.clone());
                    }
                    Ok(found)
                },
                Ok,
            );
            let of_kind = |mut found: Vec<AddonCatalog>| {
                found.retain(|catalog| catalog.kind == kind);
                found
            };
            (addon.name, result.map(of_kind))
        };
        Ok(std::thread::scope(|scope| {
            let asked: Vec<_> = (addons.into_iter())
                .map(|addon| scope.spawn(|| read(addon)))
                .collect();
            (asked.into_iter())
                .filter_map(|asked| asked.join().ok())
                .collect()
        }))
    }

    /// Una página de un catálogo de addon, con títulos que abren la misma ficha que los demás.
    ///
    /// # Errors
    ///
    /// [`MetadataError::Unavailable`] si no hay addons o el del catálogo no responde,
    /// [`MetadataError::InvalidResponse`] si su respuesta no se entiende, y los del proveedor al
    /// identificar un título.
    pub fn addon_page(
        &self,
        catalog: &AddonCatalog,
        page: NonZeroU16,
    ) -> Result<CatalogPage, MetadataError> {
        let shelves = (self.shelves.as_ref())
            .ok_or_else(|| MetadataError::Unavailable("sin addons".into()))?;
        let size = catalog.page_size.map_or(0, |size| usize::from(size.get()));
        let skip = size * usize::from(page.get() - 1);
        let wait = Connection::Stable.addon_wait();
        let found = (shelves.source.titles(catalog, skip, wait)).map_err(|error| match error {
            StreamError::InvalidResponse(why) => MetadataError::InvalidResponse(why),
            other => MetadataError::Unavailable(other.to_string()),
        })?;
        let mut entries = Vec::with_capacity(found.titles.len());
        for title in found.titles {
            let AddonTitle { imdb_id, .. } = &title;
            let Some(id) = self
                .provider
                .identify(catalog.kind, imdb_id, title.tmdb_id)?
            else {
                continue;
            };
            entries.push(CatalogEntry {
                title: Title {
                    id,
                    kind: catalog.kind,
                    poster: Some(format!(
                        "https://images.metahub.space/poster/small/{imdb_id}/img"
                    )),
                    name: title.name,
                    year: title.year,
                    synopsis: title.synopsis,
                    original_language: None,
                },
                primary_genre_id: None,
            });
        }
        let more = size > 0 && found.received >= size;
        Ok(CatalogPage {
            entries,
            next_page: page.checked_add(1).filter(|_| more),
        })
    }

    /// Géneros por los que se puede filtrar `kind`.
    ///
    /// # Errors
    ///
    /// El [`MetadataError`] del proveedor si no se puede consultar.
    pub fn genres(&self, kind: TitleKind) -> Result<Vec<Genre>, MetadataError> {
        self.provider.genres(kind)
    }

    /// Carga una sola página. Conserva el orden y la continuación del proveedor.
    ///
    /// # Errors
    ///
    /// El [`MetadataError`] del proveedor si no se puede consultar.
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

        fn identify(
            &self,
            _: TitleKind,
            imdb_id: &str,
            tmdb_id: Option<u64>,
        ) -> Result<Option<u64>, MetadataError> {
            Ok((imdb_id != "raro").then(|| tmdb_id.unwrap_or(99)))
        }
    }

    /// Un addon por entrada: «cine» declara dos catálogos, «caido» falla y «fuentes» no declara.
    #[derive(Default)]
    struct FakeAddons(Mutex<Vec<String>>);

    impl AddonStore for FakeAddons {
        fn list(&self) -> Result<Vec<Addon>, AddonError> {
            Ok(["cine", "caido", "fuentes"]
                .map(|name| Addon {
                    manifest_url: name.into(),
                    name: name.into(),
                    version: None,
                    resources: vec![
                        if name == "fuentes" {
                            "stream"
                        } else {
                            "catalog"
                        }
                        .into(),
                    ],
                    types: vec![],
                })
                .to_vec())
        }
        fn save(&self, _: &Addon) -> Result<(), AddonError> {
            Ok(())
        }
        fn remove(&self, _: &str) -> Result<(), AddonError> {
            Ok(())
        }
        fn warning_accepted(&self) -> Result<bool, AddonError> {
            Ok(true)
        }
        fn accept_warning(&self) -> Result<(), AddonError> {
            Ok(())
        }
    }

    impl AddonCatalogSource for FakeAddons {
        fn catalogs(&self, addon: &Addon, _: Duration) -> Result<Vec<AddonCatalog>, StreamError> {
            self.0.lock().unwrap().push(addon.name.clone());
            if addon.name == "caido" {
                return Err(StreamError::TimedOut);
            }
            Ok([TitleKind::Movie, TitleKind::Series]
                .map(|kind| AddonCatalog {
                    addon: addon.name.clone(),
                    manifest_url: addon.manifest_url.clone(),
                    id: "top".into(),
                    kind,
                    name: "Lo más visto".into(),
                    page_size: NonZeroU16::new(3),
                })
                .to_vec())
        }

        fn titles(
            &self,
            _: &AddonCatalog,
            skip: usize,
            _: Duration,
        ) -> Result<AddonPage, StreamError> {
            let title = |imdb_id: &str, tmdb_id| AddonTitle {
                imdb_id: imdb_id.into(),
                tmdb_id,
                name: format!("T{skip}"),
                year: None,
                synopsis: String::new(),
            };
            Ok(AddonPage {
                titles: vec![title("tt1", Some(7)), title("raro", None)],
                // La segunda página viene a medias.
                received: if skip == 0 { 3 } else { 2 },
            })
        }
    }

    /// HU-35: solo de los addons que los declaran y del tipo pedido; se leen una vez, salvo el
    /// que falla, que no quita los demás.
    #[test]
    fn addon_catalogs_are_read_once_and_their_titles_open_like_any_other() {
        let addons = Arc::new(FakeAddons::default());
        let failing = Arc::new(FakeCatalog {
            result: Err(MetadataError::Unauthorized),
        });
        let service = DiscoverCatalog::new(failing).with_addons(addons.clone(), addons.clone());
        service.addon_catalogs(TitleKind::Movie).unwrap();
        let found = service.addon_catalogs(TitleKind::Series).unwrap();
        assert_eq!(found.len(), 2);
        assert!(matches!(found[1], (_, Err(StreamError::TimedOut))));
        let asked = addons.0.lock().unwrap().clone();
        assert_eq!(asked.iter().filter(|name| *name == "cine").count(), 1);
        assert_eq!(asked.len(), 3);

        let catalog = &found[0].1.as_ref().unwrap()[0];
        assert_eq!(catalog.kind, TitleKind::Series);
        let page = service.addon_page(catalog, NonZeroU16::MIN).unwrap();
        assert_eq!(page.entries.len(), 1, "sin identificador no se puede abrir");
        let title = &page.entries[0].title;
        assert_eq!((title.id, title.kind), (7, TitleKind::Series));
        assert!(title.poster.as_ref().unwrap().contains("/tt1/"));
        let second = NonZeroU16::new(2);
        assert_eq!(page.next_page, second);
        let last = service.addon_page(catalog, second.unwrap()).unwrap();
        assert_eq!(last.entries[0].title.name, "T3");
        assert_eq!(last.next_page, None);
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
