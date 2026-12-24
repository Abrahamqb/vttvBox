//! Servicio fijo de catálogo y fichas (AD-81). No instala ni interpreta addons.
use super::{
    ConfigError, TIMEOUT,
    details::{is_imdb_id, is_tmdb_id, synthetic_id, synthetic_imdb},
    http::{get_image, get_with_retries},
    images::{closed_redirects, fastest_sample, is_metahub_image},
};
use application::{
    CatalogEntry, CatalogPage, CatalogProvider, Genre, LinkProbe, MetadataError as Error,
    MetadataProvider, MetadataStore, SearchError, SearchFilter, SearchProvider, SpeedSample,
};
use domain::{CastMember, Episode, Season, Title, TitleDetails, TitleKind};
use reqwest::blocking::Client;
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    num::NonZeroU16,
    sync::{Arc, OnceLock},
};

mod related;
#[cfg(test)]
mod tests;

const BASE: &str = "https://v3-cinemeta.strem.io";
const PAGE_SIZE: usize = 50;
/// Fichas que se miran para reconocer por su nombre un título guardado.
const NAME_CANDIDATES: usize = 5;

/// Adaptador de Cinemeta: catálogo, fichas y búsqueda sin clave (AD-81).
pub struct CinemetaClient {
    http: Client,
    base: String,
    manifest: OnceLock<Manifest>,
    ids: Arc<dyn MetadataStore>,
}

#[derive(Deserialize)]
struct Manifest {
    id: String,
    resources: Vec<String>,
    catalogs: Vec<Catalog>,
}

#[derive(Deserialize)]
struct Catalog {
    id: String,
    r#type: String,
    #[serde(default)]
    extra: Vec<Extra>,
}

#[derive(Deserialize)]
struct Extra {
    name: String,
    #[serde(default)]
    options: Vec<String>,
}

#[derive(Deserialize)]
struct Page {
    metas: Vec<Record<Card>>,
}

// Un registro mal formado no descarta al resto de la página.
#[derive(Deserialize)]
#[serde(untagged)]
enum Record<T> {
    Valid(T),
    Other(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct Card {
    id: String,
    imdb_id: Option<String>,
    moviedb_id: Option<u64>,
    r#type: String,
    name: String,
    poster: Option<String>,
    description: Option<String>,
    #[serde(rename = "releaseInfo")]
    release: Option<String>,
    released: Option<String>,
    genres: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Response {
    /// Ausente en `{}`, que es como responde Cinemeta por un título sin ficha.
    meta: Option<Detail>,
}

#[derive(Deserialize)]
struct Detail {
    #[serde(flatten)]
    card: Card,
    background: Option<String>,
    runtime: Option<String>,
    director: Option<Vec<String>>,
    cast: Option<Vec<String>>,
    videos: Option<Vec<Record<Video>>>,
}

#[derive(Deserialize)]
struct Video {
    id: Option<String>,
    season: u16,
    episode: Option<u16>,
    number: Option<u16>,
    name: Option<String>,
    released: Option<String>,
}

fn kind_name(kind: TitleKind) -> &'static str {
    match kind {
        TitleKind::Movie => "movie",
        TitleKind::Series => "series",
    }
}

fn invalid() -> Error {
    Error::InvalidResponse("datos de Cinemeta inválidos".into())
}
fn storage(_: application::SettingsError) -> Error {
    Error::Unavailable("índice local de títulos".into())
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Nombre visible de un género, el mismo que da TMDB en español si tiene equivalente. A Cinemeta
/// se le sigue pidiendo en inglés.
fn spanish(genre: String) -> String {
    let name = match genre.as_str() {
        "Action" => "Acción",
        "Adventure" => "Aventura",
        "Animation" => "Animación",
        "Biography" => "Biografía",
        "Comedy" => "Comedia",
        "Crime" => "Crimen",
        "Documentary" => "Documental",
        "Family" => "Familia",
        "Fantasy" => "Fantasía",
        "Game-Show" => "Concurso",
        "History" => "Historia",
        "Horror" => "Terror",
        "Music" => "Música",
        "Mystery" => "Misterio",
        "Reality-TV" => "Reality",
        "Sci-Fi" => "Ciencia ficción",
        "Sport" => "Deporte",
        "Talk-Show" => "Talk",
        "Thriller" => "Suspense",
        "War" => "Bélica",
        _ => return genre,
    };
    name.into()
}

/// Cinemeta trae entidades HTML en algunos textos. Una sola pasada: `&amp;lt;` queda `&lt;`.
pub(crate) fn decode(text: &str) -> String {
    let mut parts = text.split('&');
    let mut decoded = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let entity = [
            ("apos;", '\''),
            ("#39;", '\''),
            ("quot;", '"'),
            ("amp;", '&'),
            ("lt;", '<'),
            ("gt;", '>'),
        ]
        .into_iter()
        .find_map(|(name, c)| Some((c, part.strip_prefix(name)?)));
        let (c, rest) = entity.unwrap_or(('&', part));
        decoded.push(c);
        decoded.push_str(rest);
    }
    decoded
}

impl Card {
    fn valid_for(&self, kind: TitleKind) -> bool {
        self.r#type == kind_name(kind)
            && is_imdb_id(&self.id)
            && self.imdb_id.as_ref().is_none_or(|id| id == &self.id)
            && !self.name.trim().is_empty()
    }

    fn title(self, kind: TitleKind, id: u64) -> Title {
        let year = self
            .release
            .or(self.released)
            .and_then(|date| date.get(..4)?.parse().ok());
        Title {
            original_language: None,
            id,
            kind,
            name: decode(&self.name),
            year,
            poster: self.poster.filter(|url| is_metahub_image(url)),
            synopsis: decode(&self.description.unwrap_or_default()),
        }
    }
}

impl CinemetaClient {
    /// Crea el cliente. `ids` guarda qué identificador le toca a cada título.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Client`] si no se puede crear el cliente HTTP.
    pub fn new(ids: Arc<dyn MetadataStore>) -> Result<Self, ConfigError> {
        let http = Client::builder()
            .timeout(TIMEOUT)
            .redirect(closed_redirects())
            .build()
            .map_err(|e| ConfigError::Client(e.without_url().to_string()))?;
        Ok(Self {
            http,
            ids,
            base: BASE.into(),
            manifest: OnceLock::new(),
        })
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        let url = format!("{}/{path}.json", self.base);
        let bytes = get_with_retries(|| self.http.get(&url))?;
        serde_json::from_slice(&bytes).map_err(|_| invalid())
    }

    fn catalog(&self, kind: TitleKind) -> Result<&Catalog, Error> {
        if self.manifest.get().is_none() {
            let m: Manifest = self.get("manifest")?;
            if m.id != "com.linvo.cinemeta"
                || !["catalog", "meta"]
                    .iter()
                    .all(|r| m.resources.iter().any(|s| s == r))
            {
                return Err(invalid());
            }
            let _ = self.manifest.set(m);
        }
        self.manifest
            .get()
            .and_then(|m| {
                m.catalogs
                    .iter()
                    .find(|c| c.id == "top" && c.r#type == kind_name(kind))
            })
            .ok_or_else(invalid)
    }

    /// Los géneros tal como los nombra Cinemeta, que es como hay que pedírselos.
    fn english_genres(&self, kind: TitleKind) -> Result<Vec<Genre>, Error> {
        Ok(self
            .catalog(kind)?
            .extra
            .iter()
            .filter(|e| e.name == "genre")
            .flat_map(|e| &e.options)
            .zip(1..)
            .map(|(name, id)| Genre {
                id,
                name: name.clone(),
            })
            .collect())
    }

    fn page(
        &self,
        kind: TitleKind,
        page: NonZeroU16,
        genre: Option<u32>,
        search: Option<&str>,
    ) -> Result<CatalogPage, Error> {
        let genres = self.english_genres(kind)?;
        let mut extras = vec![];
        if let Some(query) = search {
            extras.push(format!("search={}", encode(query)));
        }
        if let Some(id) = genre {
            let genre = genres.iter().find(|g| g.id == id).ok_or_else(invalid)?;
            extras.push(format!("genre={}", encode(&genre.name)));
        }
        let offset = usize::from(page.get() - 1) * PAGE_SIZE;
        if offset > 0 {
            extras.push(format!("skip={offset}"));
        }
        let mut path = format!("catalog/{}/top", kind_name(kind));
        if !extras.is_empty() {
            path.push('/');
            path.push_str(&extras.join("&"));
        }
        let result: Page = self.get(&path)?;
        let next_page = if result.metas.len() >= PAGE_SIZE {
            page.checked_add(1)
        } else {
            None
        };
        let cards: Vec<Card> = valid_cards(result, kind).collect();
        // La búsqueda no trae `moviedb_id`: esas fichas se consultan a la vez.
        let ids: Vec<Result<Option<u64>, Error>> = std::thread::scope(|scope| {
            let lookups: Vec<_> = cards
                .iter()
                .map(|card| {
                    card.moviedb_id
                        .is_none()
                        .then(|| scope.spawn(move || self.identify(kind, card)))
                })
                .collect();
            cards
                .iter()
                .zip(lookups)
                .map(|(card, lookup)| match lookup {
                    Some(lookup) => lookup.join().unwrap_or_else(|_| Err(invalid())),
                    None => self.identify(kind, card),
                })
                .collect()
        });
        let mut entries = Vec::new();
        let mut failure = None;
        for (card, id) in cards.into_iter().zip(ids) {
            let id = match id {
                Ok(Some(id)) => id,
                // Sin ficha no se podría abrir: se deja fuera, sin contar como fallo.
                Ok(None) => continue,
                Err(error) => {
                    failure = Some(error);
                    continue;
                }
            };
            let primary_genre_id = card
                .genres
                .as_ref()
                .and_then(|g| g.first())
                .and_then(|name| genres.iter().find(|g| g.name == *name))
                .map(|g| g.id);
            entries.push(CatalogEntry {
                title: card.title(kind, id),
                primary_genre_id,
            });
        }
        match failure {
            Some(error) if entries.is_empty() => Err(error),
            _ => Ok(CatalogPage { entries, next_page }),
        }
    }

    /// Identidad estable de un título: la que ya tenía; si no, la de TMDB que declara
    /// Cinemeta; si no declara ninguna, la derivada de IMDb. Nunca se consulta TMDB.
    /// `None` si hay que mirar su ficha y no la tiene.
    fn identify(&self, kind: TitleKind, card: &Card) -> Result<Option<u64>, Error> {
        if let Some(id) = self.ids.id_for(kind, &card.id).map_err(storage)? {
            return Ok(Some(id));
        }
        let tmdb = match card.moviedb_id {
            Some(id) => Some(id),
            None => match self.sheet(kind, &card.id)? {
                Some(sheet) => sheet.card.moviedb_id,
                None => return Ok(None),
            },
        };
        self.identity(kind, &card.id, tmdb).map(Some)
    }

    /// Como `identify`, cuando ya se sabe qué identificador de TMDB declara Cinemeta.
    fn identity(&self, kind: TitleKind, imdb: &str, tmdb: Option<u64>) -> Result<u64, Error> {
        if let Some(id) = self.ids.id_for(kind, imdb).map_err(storage)? {
            return Ok(id);
        }
        if let Some(id) = tmdb.filter(|id| is_tmdb_id(*id))
            && self.ids.remember(kind, id, imdb).map_err(storage)?
        {
            return Ok(id);
        }
        let id = synthetic_id(imdb);
        self.ids.remember(kind, id, imdb).map_err(storage)?;
        Ok(id)
    }

    fn meta(&self, kind: TitleKind, imdb: &str) -> Result<Detail, Error> {
        self.sheet(kind, imdb)?.ok_or_else(invalid)
    }

    fn sheet(&self, kind: TitleKind, imdb: &str) -> Result<Option<Detail>, Error> {
        let Response { meta } = self.get(&format!("meta/{}/{imdb}", kind_name(kind)))?;
        if meta
            .as_ref()
            .is_some_and(|meta| !meta.card.valid_for(kind) || meta.card.id != imdb)
        {
            return Err(invalid());
        }
        Ok(meta)
    }

    /// Un título guardado con TMDB antes de existir el índice se busca en Cinemeta por su
    /// nombre, y solo vale la ficha que declara ese mismo identificador.
    fn recover(&self, kind: TitleKind, id: u64) -> Result<Option<String>, Error> {
        let Some(name) = self.ids.saved_name(kind, id).map_err(storage)? else {
            return Ok(None);
        };
        self.catalog(kind)?;
        let found: Page = self.get(&format!(
            "catalog/{}/top/search={}",
            kind_name(kind),
            encode(&name)
        ))?;
        for card in valid_cards(found, kind).take(NAME_CANDIDATES) {
            let matches = self
                .meta(kind, &card.id)
                .is_ok_and(|meta| meta.card.moviedb_id == Some(id));
            if matches && self.ids.remember(kind, id, &card.id).map_err(storage)? {
                return Ok(Some(card.id));
            }
        }
        Ok(None)
    }

    fn titles(&self, kind: TitleKind, query: Option<&str>) -> Result<Vec<Title>, Error> {
        Ok(self
            .page(kind, NonZeroU16::MIN, None, query)?
            .entries
            .into_iter()
            .map(|e| e.title)
            .collect())
    }

    fn detail(&self, kind: TitleKind, id: u64) -> Result<Detail, Error> {
        let imdb = self.imdb_id(kind, id)?.ok_or_else(invalid)?;
        self.catalog(kind)?;
        self.meta(kind, &imdb)
    }
}

fn valid_cards(page: Page, kind: TitleKind) -> impl Iterator<Item = Card> {
    page.metas
        .into_iter()
        .filter_map(move |record| match record {
            Record::Valid(card) if card.valid_for(kind) => Some(card),
            _ => None,
        })
}

impl CatalogProvider for CinemetaClient {
    fn genres(&self, kind: TitleKind) -> Result<Vec<Genre>, Error> {
        let mut genres = self.english_genres(kind)?;
        for genre in &mut genres {
            genre.name = spanish(std::mem::take(&mut genre.name));
        }
        Ok(genres)
    }

    fn discover(
        &self,
        kind: TitleKind,
        genre_id: Option<u32>,
        page: NonZeroU16,
    ) -> Result<CatalogPage, Error> {
        self.page(kind, page, genre_id, None)
    }

    fn identify(
        &self,
        kind: TitleKind,
        imdb_id: &str,
        tmdb_id: Option<u64>,
    ) -> Result<Option<u64>, Error> {
        if !is_imdb_id(imdb_id) {
            return Ok(None);
        }
        self.identity(kind, imdb_id, tmdb_id).map(Some)
    }
}

impl SearchProvider for CinemetaClient {
    fn search(&self, query: &str, filter: SearchFilter) -> Result<Vec<Title>, SearchError> {
        let mut results = Vec::new();
        let mut unreadable = None;
        for (kind, excluded) in [
            (TitleKind::Movie, SearchFilter::Series),
            (TitleKind::Series, SearchFilter::Movies),
        ] {
            if filter != excluded {
                match self.titles(kind, Some(query)) {
                    Ok(titles) => results.extend(titles),
                    // Un tipo que no se entiende no esconde lo que sí trajo el otro.
                    Err(error @ Error::InvalidResponse(_)) => unreadable = Some(error),
                    Err(Error::Offline(_)) => return Err(SearchError::Offline),
                    Err(other) => return Err(SearchError::Provider(other)),
                }
            }
        }
        match unreadable {
            Some(error) if results.is_empty() => Err(SearchError::Provider(error)),
            _ => Ok(results),
        }
    }
}

impl Detail {
    fn episodes(&mut self) -> BTreeMap<(u16, u16), Episode> {
        let mut episodes = BTreeMap::new();
        for record in self.videos.take().unwrap_or_default() {
            let Record::Valid(v) = record else { continue };
            let Some(number) = v.episode.or(v.number).filter(|n| *n > 0) else {
                continue;
            };
            let season = v.season;
            if v.number.is_some_and(|n| n != number)
                || v.id
                    .is_some_and(|id| id != format!("{}:{season}:{number}", self.card.id))
            {
                continue;
            }
            let aired = v
                .released
                .as_deref()
                .and_then(|date| chrono::DateTime::parse_from_rfc3339(date).ok())
                .is_some_and(|d| d <= chrono::Utc::now());
            episodes.insert(
                (season, number),
                Episode {
                    season,
                    number,
                    name: decode(&v.name.unwrap_or_default()),
                    runtime_minutes: None,
                    // Todas redirigen a TMDB, que con Cinemeta no se consulta (AD-81).
                    thumbnail: None,
                    aired,
                },
            );
        }
        episodes
    }
}

impl MetadataProvider for CinemetaClient {
    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, Error> {
        self.titles(kind, None)
    }
    fn poster(&self, poster: &str) -> Result<Vec<u8>, Error> {
        let url = if is_metahub_image(poster) {
            poster.to_owned()
        } else {
            // Portada guardada con TMDB: se pide la de MetaHub del mismo título.
            let (kind, id) = self
                .ids
                .saved_by_poster(poster)
                .map_err(storage)?
                .ok_or_else(invalid)?;
            let imdb = self.imdb_id(kind, id)?.ok_or_else(invalid)?;
            format!("https://images.metahub.space/poster/small/{imdb}/img")
        };
        get_image(|| self.http.get(&url))
    }
    fn imdb_id(&self, kind: TitleKind, id: u64) -> Result<Option<String>, Error> {
        if let Some(imdb) = synthetic_imdb(id) {
            return Ok(Some(imdb));
        }
        match self.ids.lookup(kind, id).map_err(storage)? {
            Some(imdb) if is_imdb_id(&imdb) => Ok(Some(imdb)),
            _ => self.recover(kind, id),
        }
    }
    fn details(&self, kind: TitleKind, id: u64) -> Result<TitleDetails, Error> {
        let mut d = self.detail(kind, id)?;
        let mut counts = BTreeMap::<u16, u16>::new();
        if kind == TitleKind::Series {
            for (season, _) in d.episodes().into_keys() {
                *counts.entry(season).or_default() += 1;
            }
        }
        let seasons: Vec<_> = counts
            .into_iter()
            .map(|(number, episode_count)| Season {
                number,
                episode_count,
                name: if number == 0 {
                    "Especiales".into()
                } else {
                    format!("Temporada {number}")
                },
            })
            .collect();
        Ok(TitleDetails {
            genres: d
                .card
                .genres
                .take()
                .unwrap_or_default()
                .into_iter()
                .map(spanish)
                .collect(),
            title: d.card.title(kind, id),
            backdrop: d.background.filter(|url| is_metahub_image(url)),
            runtime_minutes: d.runtime.and_then(|s| s.strip_suffix(" min")?.parse().ok()),
            directors: d
                .director
                .unwrap_or_default()
                .iter()
                .map(|name| decode(name))
                .collect(),
            cast: d
                .cast
                .unwrap_or_default()
                .into_iter()
                .map(|name| CastMember {
                    name: decode(&name),
                    portrait: None,
                    character: None,
                })
                .collect(),
            recommendations: vec![],
            // Los especiales no cuentan como temporada, igual que en TMDB.
            season_count: u16::try_from(seasons.iter().filter(|s| s.number > 0).count())
                .ok()
                .filter(|count| *count > 0),
            seasons,
        })
    }
    fn episodes(&self, id: u64, season: u16) -> Result<Vec<Episode>, Error> {
        Ok(self
            .detail(TitleKind::Series, id)?
            .episodes()
            .into_values()
            .filter(|e| e.season == season)
            .collect())
    }
}

impl LinkProbe for CinemetaClient {
    /// El póster pequeño no alcanza para medir: se usa la foto grande del mismo título.
    // shortcut: algunas fotos pesan menos de MIN_SAMPLE_BYTES y entonces no hay medida.
    fn sample(&self, poster: &str) -> Result<SpeedSample, Error> {
        if !is_metahub_image(poster) {
            return Err(invalid());
        }
        fastest_sample(
            &self.http,
            &poster.replace("/poster/small/", "/background/large/"),
        )
    }
}
