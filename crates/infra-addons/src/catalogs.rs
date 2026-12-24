//! Catálogos que declara un addon (HU-35): cuáles tiene y qué títulos trae cada uno.

use crate::{BUDGET, StremioAddons, get_with_retries, parse_manifest_url, stream_error};
use application::{AddonCatalog, AddonCatalogSource, AddonPage, AddonTitle, StreamError};
use domain::{Addon, TitleKind};
use http::Request;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::num::NonZeroU16;
use std::time::Duration;
use url::Url;

/// Lo que se acepta de un addon, para que no pueda llenar la interfaz.
const MAX_CATALOGS: usize = 200;
const MAX_TITLES: usize = 200;
/// Títulos por página de los que no lo dicen, según el protocolo.
const PAGE: u16 = 100;

#[derive(Deserialize)]
struct Manifest {
    #[serde(default)]
    catalogs: Vec<Value>,
}

#[derive(Deserialize)]
struct RawCatalog {
    id: String,
    r#type: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    extra: Vec<RawExtra>,
    /// Forma antigua de `extra`, que aún se usa.
    #[serde(default, rename = "extraSupported")]
    supported: Vec<String>,
    #[serde(default, rename = "extraRequired")]
    required: Vec<String>,
    #[serde(default, rename = "pageSize")]
    page_size: Option<NonZeroU16>,
}

#[derive(Deserialize)]
struct RawExtra {
    name: String,
    #[serde(default, rename = "isRequired")]
    required: bool,
}

impl RawCatalog {
    /// `None` si no es de películas ni de series, o si hay que darle algo antes (una búsqueda).
    fn into_catalog(self, addon: &Addon) -> Option<AddonCatalog> {
        let kind = match self.r#type.as_str() {
            "movie" => TitleKind::Movie,
            "series" => TitleKind::Series,
            _ => return None,
        };
        if !self.required.is_empty() || self.extra.iter().any(|extra| extra.required) {
            return None;
        }
        let pages = (self.extra.iter().map(|extra| &extra.name))
            .chain(&self.supported)
            .any(|name| name == "skip");
        let name = self.name.unwrap_or_default().trim().to_owned();
        Some(AddonCatalog {
            addon: addon.name.clone(),
            manifest_url: addon.manifest_url.clone(),
            name: if name.is_empty() {
                self.id.clone()
            } else {
                name
            },
            id: self.id,
            kind,
            page_size: self.page_size.or(NonZeroU16::new(PAGE)).filter(|_| pages),
        })
    }
}

#[derive(Deserialize)]
struct Page {
    metas: Vec<Value>,
}

#[derive(Deserialize)]
struct RawTitle {
    id: String,
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default, rename = "releaseInfo")]
    release: Option<Value>,
    #[serde(default)]
    imdb_id: Option<String>,
    #[serde(default)]
    moviedb_id: Option<Value>,
    #[serde(default)]
    links: Vec<Value>,
}

impl RawTitle {
    /// `None` si no dice su identificador de IMDb, sin el que no se puede abrir su ficha.
    fn into_title(self) -> Option<AddonTitle> {
        // Los que identifican con otro servicio enlazan su página de IMDb.
        let linked = || {
            let url = |link: &Value| Some(link.get("url")?.as_str()?.to_owned());
            (self.links.iter().filter_map(url))
                .find_map(|url| Some(url.split_once("imdb.com/title/")?.1.to_owned()))
        };
        let imdb_id = [Some(self.id.clone()), self.imdb_id.clone(), linked()]
            .into_iter()
            .flatten()
            .find_map(|id| imdb(&id))?;
        let tmdb_id = match self.id.strip_prefix("tmdb:") {
            Some(id) => id.parse().ok(),
            None => (self.moviedb_id.as_ref()).and_then(|id| match id {
                Value::String(id) => id.parse().ok(),
                id => id.as_u64(),
            }),
        };
        // «2022–», «2026-» o un número.
        let year = self.release.and_then(|release| match release {
            Value::String(text) => text.get(..4)?.parse().ok(),
            number => u16::try_from(number.as_u64()?).ok(),
        });
        let name = self.name.trim().to_owned();
        (!name.is_empty()).then(|| AddonTitle {
            imdb_id,
            tmdb_id,
            name,
            year,
            synopsis: self.description.unwrap_or_default().trim().to_owned(),
        })
    }
}

/// `tt` y sus cifras al principio de `text`, sin lo que siga.
fn imdb(text: &str) -> Option<String> {
    let digits = text.strip_prefix("tt")?;
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    (end > 0).then(|| format!("tt{}", &digits[..end]))
}

fn get<T: DeserializeOwned>(url: &Url, wait: Duration) -> Result<T, StreamError> {
    let request = Request::get(url.as_str())
        .body(())
        .map_err(|_| StreamError::InvalidResponse("dirección no válida".into()))?;
    let body = get_with_retries(&request, wait).map_err(stream_error)?;
    // El error de serde puede citar el contenido.
    serde_json::from_slice(&body)
        .map_err(|_| StreamError::InvalidResponse("no tiene la forma esperada".into()))
}

fn manifest(url: &str) -> Result<Url, StreamError> {
    parse_manifest_url(url)
        .map_err(|_| StreamError::InvalidResponse("la dirección del addon no es válida".into()))
}

/// `…/catalog/movie/<id>.json` o, desde la segunda página, `…/<id>/skip=<n>.json`.
fn page_url(catalog: &AddonCatalog, skip: usize) -> Result<Url, StreamError> {
    let mut url = manifest(&catalog.manifest_url)?;
    let kind = match catalog.kind {
        TitleKind::Movie => "movie",
        TitleKind::Series => "series",
    };
    let mut path = url
        .path_segments_mut()
        .map_err(|()| StreamError::InvalidResponse("la dirección del addon no es válida".into()))?;
    path.pop().extend(["catalog", kind]);
    if skip == 0 {
        path.push(&format!("{}.json", catalog.id));
    } else {
        path.extend([&catalog.id, &format!("skip={skip}.json")]);
    }
    drop(path);
    Ok(url)
}

impl AddonCatalogSource for StremioAddons {
    fn catalogs(&self, addon: &Addon, wait: Duration) -> Result<Vec<AddonCatalog>, StreamError> {
        let found: Manifest = get(&manifest(&addon.manifest_url)?, wait.min(BUDGET))?;
        Ok(found
            .catalogs
            .into_iter()
            .filter_map(|raw| serde_json::from_value::<RawCatalog>(raw).ok())
            .filter_map(|raw| raw.into_catalog(addon))
            .take(MAX_CATALOGS)
            .collect())
    }

    fn titles(
        &self,
        catalog: &AddonCatalog,
        skip: usize,
        wait: Duration,
    ) -> Result<AddonPage, StreamError> {
        let page: Page = get(&page_url(catalog, skip)?, wait)?;
        let received = page.metas.len();
        let titles: Vec<_> = page
            .metas
            .into_iter()
            .filter_map(|raw| serde_json::from_value::<RawTitle>(raw).ok())
            .filter_map(RawTitle::into_title)
            .take(MAX_TITLES)
            .collect();
        if titles.len() < received {
            tracing::info!(
                addon = catalog.addon,
                received,
                shown = titles.len(),
                "títulos de un catálogo sin identificador de IMDb o de más"
            );
        }
        Ok(AddonPage { titles, received })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    fn addon() -> Addon {
        Addon {
            manifest_url: "http://127.0.0.1:1/cfg/manifest.json".into(),
            name: "Prueba".into(),
            version: None,
            resources: vec![],
            types: vec![],
        }
    }

    fn catalog(raw: Value) -> Option<AddonCatalog> {
        serde_json::from_value::<RawCatalog>(raw)
            .unwrap()
            .into_catalog(&addon())
    }

    #[test]
    fn only_catalogs_that_can_be_opened_as_they_are_count() {
        let paged = catalog(json!({"id": "a b", "type": "movie", "name": " Cine ",
            "extra": [{"name": "skip"}, {"name": "genre"}], "pageSize": 20}))
        .unwrap();
        assert_eq!(
            (paged.name.as_str(), paged.page_size),
            ("Cine", NonZeroU16::new(20))
        );
        let url = |skip| page_url(&paged, skip).unwrap().to_string();
        assert_eq!(url(0), "http://127.0.0.1:1/cfg/catalog/movie/a%20b.json");
        assert_eq!(
            url(20),
            "http://127.0.0.1:1/cfg/catalog/movie/a%20b/skip=20.json"
        );

        let old =
            catalog(json!({"id": "x", "type": "series", "extraSupported": ["skip"]})).unwrap();
        assert_eq!(
            (old.name.as_str(), old.page_size),
            ("x", NonZeroU16::new(PAGE))
        );
        assert_eq!(
            catalog(json!({"id": "x", "type": "movie"}))
                .unwrap()
                .page_size,
            None
        );
        for closed in [
            json!({"id": "x", "type": "channel"}),
            json!({"id": "x", "type": "movie", "extra": [{"name": "search", "isRequired": true}]}),
            json!({"id": "x", "type": "movie", "extraRequired": ["genre"]}),
        ] {
            assert!(catalog(closed).is_none());
        }
    }

    #[test]
    fn a_title_is_identified_by_imdb_wherever_the_addon_says_it() {
        let read = |raw: Value| {
            serde_json::from_value::<RawTitle>(raw)
                .ok()
                .and_then(RawTitle::into_title)
        };
        let direct = read(
            json!({"id": "tt0063350", "name": "Peli", "releaseInfo": "1968–",
            "moviedb_id": "10331", "poster": "file:///C:/x"}),
        )
        .unwrap();
        assert_eq!(
            (direct.imdb_id.as_str(), direct.tmdb_id, direct.year),
            ("tt0063350", Some(10331), Some(1968))
        );
        let linked = read(
            json!({"id": "tmdb:45745", "name": "Peli", "releaseInfo": 2010, "links": [
            {"name": "x"}, {"name": "7", "url": "https://imdb.com/title/tt1727587/?ref"}]}),
        )
        .unwrap();
        assert_eq!(
            (linked.imdb_id.as_str(), linked.tmdb_id, linked.year),
            ("tt1727587", Some(45745), Some(2010))
        );
        assert!(read(json!({"id": "kitsu:1", "name": "Sin IMDb"})).is_none());
        assert!(read(json!({"id": "tt1", "name": " "})).is_none());
    }

    proptest! {
        #[test]
        fn any_identifier_is_read_without_failing(text in ".{0,40}") {
            if let Some(id) = imdb(&text) {
                prop_assert!(text.starts_with(&id));
            }
        }
    }
}
