//! Reparto en Wikidata y fotos libres de Wikimedia Commons (AD-83). Solo salen el
//! identificador de IMDb y nombres de archivo.

use crate::{
    ConfigError,
    cinemeta::decode,
    details::is_imdb_id,
    http::{Pause, get_politely},
    images::{closed_redirects, is_wikimedia_image},
};
use application::{MetadataError as Error, Performer, PhotoCredit, Portrait, PortraitProvider};
use reqwest::{Url, blocking::Client};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::{collections::BTreeMap, time::Duration};

#[cfg(test)]
mod tests;

/// El servicio de consultas al que Wikidata pide migrar; el anterior se apaga en junio de 2027.
const SPARQL: &str = "https://query-next.wikidata.org/sparql";
const COMMONS: &str = "https://commons.wikimedia.org/w/api.php";
/// Genérico a propósito: ni datos de la persona ni del repositorio. Sin él, Wikimedia
/// responde 403.
pub(super) const USER_AGENT: &str = "desktop-media-player/1.0";
/// Si tarda más, la ficha se queda como está.
const TIMEOUT: Duration = Duration::from_secs(4);
/// Máximo de títulos que admite una consulta a Commons.
const MAX_FILES: usize = 50;
/// Se ve en un círculo pequeño.
const THUMB_WIDTH: &str = "185";
const AUTHOR_CHARS: usize = 160;
/// Sitios donde puede estar el texto de una licencia.
const LICENSE_HOSTS: [&str; 5] = [
    "creativecommons.org",
    "www.gnu.org",
    "gnu.org",
    "artlibre.org",
    "commons.wikimedia.org",
];

/// Adaptador de Wikidata y Wikimedia Commons, para las fotos del reparto (HU-48).
pub struct WikimediaClient {
    http: Client,
    sparql: String,
    commons: String,
    pause: Pause,
}

#[derive(Deserialize)]
struct Sparql {
    results: Bindings,
}

#[derive(Deserialize)]
struct Bindings {
    // Una fila mal formada no descarta a las demás.
    bindings: Vec<Value>,
}

#[derive(Deserialize)]
struct Row {
    person: Cell,
    #[serde(rename = "personLabel")]
    name: Cell,
    image: Option<Cell>,
    links: Option<Cell>,
}

#[derive(Deserialize)]
struct Cell {
    value: String,
}

#[derive(Deserialize)]
struct Commons {
    query: Query,
}

#[derive(Deserialize)]
struct Query {
    #[serde(default)]
    normalized: Vec<Renamed>,
    pages: Vec<Page>,
}

#[derive(Deserialize)]
struct Renamed {
    from: String,
    to: String,
}

#[derive(Deserialize)]
struct Page {
    title: String,
    #[serde(default)]
    imageinfo: Vec<Info>,
}

#[derive(Deserialize)]
struct Info {
    thumburl: Option<String>,
    descriptionurl: Option<String>,
    #[serde(default)]
    extmetadata: BTreeMap<String, Meta>,
}

#[derive(Deserialize)]
struct Meta {
    value: Value,
}

fn invalid() -> Error {
    Error::InvalidResponse("datos de Wikimedia inválidos".into())
}

impl WikimediaClient {
    /// Crea el cliente. No envía ningún dato de la persona.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Client`] si no se puede crear el cliente HTTP.
    pub fn new() -> Result<Self, ConfigError> {
        let http = Client::builder()
            .timeout(TIMEOUT)
            .user_agent(USER_AGENT)
            .redirect(closed_redirects())
            .build()
            .map_err(|e| ConfigError::Client(e.without_url().to_string()))?;
        Ok(Self {
            http,
            sparql: SPARQL.into(),
            commons: COMMONS.into(),
            pause: Pause::default(),
        })
    }

    fn get<T: DeserializeOwned>(&self, base: &str, params: &[(&str, &str)]) -> Result<T, Error> {
        let url = Url::parse_with_params(base, params).map_err(|_| invalid())?;
        let bytes = get_politely(&self.pause, || self.http.get(url.clone()))?;
        serde_json::from_slice(&bytes).map_err(|_| invalid())
    }
}

/// Nombre del archivo de una foto (`P18`), que Wikidata da como dirección codificada.
fn file_name(url: &str) -> Option<String> {
    let encoded = url.split_once("/wiki/Special:FilePath/")?.1;
    let mut bytes = Vec::new();
    let mut rest = encoded.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let hex = [rest.next()?, rest.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    let name = String::from_utf8(bytes).ok()?.replace('_', " ");
    // `|` separa títulos en la consulta a Commons; el resto no cabe en un nombre de archivo.
    let bad = |c: char| c.is_control() || "|#<>[]{}".contains(c);
    (!name.trim().is_empty() && !name.contains(bad)).then_some(name)
}

/// Texto plano de un campo de Commons, que puede traer HTML.
fn plain(html: &str) -> String {
    let mut text = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => {
                tag = false;
                // Lo que separaba una etiqueta no queda pegado.
                text.push(' ');
            }
            c if !tag => text.push(c),
            _ => {}
        }
    }
    let text = decode(&text.replace("&nbsp;", " ").replace("&#160;", " "));
    // Sin controles ni marcas que cambian el sentido de la lectura.
    let text: String = text
        .chars()
        .filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((end, _)) = text.char_indices().nth(AUTHOR_CHARS) {
        text.truncate(end);
        text.push('…');
    }
    text
}

fn https_on(url: &str, hosts: &[&str]) -> Option<String> {
    // Muchas licencias están declaradas con `http`.
    let url = match url.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_owned(),
    };
    let parsed = Url::parse(&url).ok()?;
    (parsed.scheme() == "https"
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.port().is_none()
        && parsed.host_str().is_some_and(|h| hosts.contains(&h)))
    .then(|| parsed.into())
}

/// La foto con lo necesario para acreditarla; `None` si falta algo.
fn portrait(info: &Info) -> Option<Portrait> {
    let field = |name: &str| {
        info.extmetadata
            .get(name)
            .and_then(|meta| meta.value.as_str())
            .unwrap_or_default()
    };
    let mut url = Url::parse(info.thumburl.as_deref()?).ok()?;
    // Commons añade parámetros de seguimiento que no hacen falta.
    url.set_query(None);
    url.set_fragment(None);
    let url: String = url.into();
    if !is_wikimedia_image(&url) {
        return None;
    }
    let source_url = https_on(info.descriptionurl.as_deref()?, &["commons.wikimedia.org"])?;
    let license = plain(field("LicenseShortName"));
    if license.is_empty() {
        return None;
    }
    let lower = license.to_lowercase();
    let free_of_rights = lower.starts_with("public domain") || lower.starts_with("cc0");
    let license_url = match https_on(field("LicenseUrl"), &LICENSE_HOSTS) {
        Some(url) => url,
        // El dominio público no tiene licencia que enlazar: lo explica la página del archivo.
        None if free_of_rights => source_url.clone(),
        None => return None,
    };
    let mut author = plain(field("Attribution"));
    if author.is_empty() {
        author = plain(field("Artist"));
    }
    if author.is_empty() {
        if !free_of_rights && field("AttributionRequired") != "false" {
            return None;
        }
        author = "Autor no indicado".into();
    }
    Some(Portrait {
        url,
        credit: PhotoCredit {
            author,
            license,
            license_url,
            source_url,
        },
    })
}

impl PortraitProvider for WikimediaClient {
    fn performers(&self, imdb: &str) -> Result<Vec<Performer>, Error> {
        if !is_imdb_id(imdb) {
            return Err(invalid());
        }
        let query = format!(
            "SELECT ?person ?personLabel ?image ?links WHERE {{ \
             ?title wdt:P345 \"{imdb}\"; wdt:P161 ?person. \
             ?person wikibase:sitelinks ?links. \
             OPTIONAL {{ ?person wdt:P18 ?image. }} \
             SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en,mul,es\". }} \
             }} LIMIT 500"
        );
        let found: Sparql = self.get(&self.sparql, &[("format", "json"), ("query", &query)])?;
        // Una fila por persona y foto: cada persona una vez.
        let mut people = BTreeMap::<String, Performer>::new();
        for row in found.results.bindings {
            let Ok(row) = serde_json::from_value::<Row>(row) else {
                continue;
            };
            let name = row.name.value.trim();
            // Sin nombre, el servicio devuelve el identificador (`Q123`).
            let unnamed = name
                .strip_prefix('Q')
                .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
            if name.is_empty() || unnamed {
                continue;
            }
            let file = row.image.and_then(|image| file_name(&image.value));
            let person = people.entry(row.person.value).or_insert_with(|| Performer {
                name: name.to_owned(),
                file: None,
                prominence: row.links.and_then(|l| l.value.parse().ok()).unwrap_or(0),
            });
            // Con varias fotos, siempre la misma.
            if file.is_some() && (person.file.is_none() || file < person.file) {
                person.file = file;
            }
        }
        Ok(people.into_values().collect())
    }

    fn portraits(&self, files: &[String]) -> Result<Vec<Option<Portrait>>, Error> {
        let asked: Vec<String> = files
            .iter()
            .take(MAX_FILES)
            .map(|file| format!("File:{file}"))
            .collect();
        let found: Commons = self.get(
            &self.commons,
            &[
                ("action", "query"),
                ("format", "json"),
                ("formatversion", "2"),
                ("prop", "imageinfo"),
                ("iiprop", "url|extmetadata"),
                ("iiurlwidth", THUMB_WIDTH),
                (
                    "iiextmetadatafilter",
                    "LicenseShortName|LicenseUrl|Artist|Attribution|AttributionRequired",
                ),
                ("titles", &asked.join("|")),
            ],
        )?;
        // Commons no responde en el orden pedido y puede reescribir el título.
        let mut portraits: Vec<_> = asked
            .iter()
            .map(|title| {
                let title = found
                    .query
                    .normalized
                    .iter()
                    .find(|r| r.from == *title)
                    .map_or(title, |r| &r.to);
                let page = found.query.pages.iter().find(|p| p.title == *title)?;
                portrait(page.imageinfo.first()?)
            })
            .collect();
        portraits.resize_with(files.len(), || None);
        Ok(portraits)
    }

    fn photo(&self, url: &str) -> Result<Vec<u8>, Error> {
        if !is_wikimedia_image(url) {
            return Err(invalid());
        }
        get_politely(&self.pause, || self.http.get(url)).map_err(Into::into)
    }
}
