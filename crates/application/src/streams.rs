//! Streams de una película (HU-03) o de un episodio (HU-06): puerto de los addons y caso de uso.

use crate::{
    AddonError, AddonStore, ConnectionMonitor, Intro, IntroFinder, MetadataError, MetadataProvider,
    SourceTab,
};
use domain::{Addon, Episode, Language, Stream, StreamSource, Subtitle, Title, TitleKind, is_sdh};
use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Calidad de la conexión (RNF-04.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Connection {
    /// Más de 15 Mbps y sin caídas.
    #[default]
    Stable,
    /// 15 Mbps o menos, o con caídas.
    Slow,
}

impl Connection {
    /// Espera máxima a un addon, reintentos incluidos. La misma con buena conexión: los que juntan
    /// varios buscadores tardan más de 30 s, y la lista no los espera para mostrar los demás
    /// (AD-124).
    pub const fn addon_wait(self) -> Duration {
        Duration::from_secs(45)
    }
}

/// Error al pedir streams a un addon, sin detalles del adaptador concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StreamError {
    /// Agotó la espera.
    #[error("no respondió a tiempo")]
    TimedOut,
    /// Falló la red o el servidor. Lleva el motivo, sin la dirección.
    #[error("no se pudo contactar: {0}")]
    Unavailable(String),
    /// La respuesta no tiene la forma esperada. Lleva el motivo.
    #[error("respuesta inválida: {0}")]
    InvalidResponse(String),
}

/// Qué se le pide a un addon (AD-23, AD-32), con el id de IMDb que entienden los addons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamTarget {
    /// Una película.
    Movie {
        /// Identificador de IMDb.
        imdb_id: String,
    },
    /// Episodio `episode` de la temporada `season` de la serie `imdb_id`.
    Episode {
        /// Identificador de IMDb de la serie.
        imdb_id: String,
        /// Número de la temporada.
        season: u16,
        /// Número del episodio.
        episode: u16,
    },
}

/// Puerto del protocolo de addons para el recurso `stream` (AD-23).
pub trait StreamProvider: Send + Sync {
    /// Streams reproducibles de `target` en `addon`. Espera como máximo `wait`.
    ///
    /// # Errors
    ///
    /// [`StreamError`] si no responde a tiempo, falla la red o la respuesta no se entiende.
    fn streams(
        &self,
        addon: &Addon,
        target: &StreamTarget,
        wait: Duration,
    ) -> Result<Vec<Stream>, StreamError>;

    /// Descarga el archivo de un subtítulo que ofrece un addon (AD-28), como texto en UTF-8.
    /// Espera como máximo `wait`.
    ///
    /// # Errors
    ///
    /// [`StreamError`] si no responde a tiempo, falla la red o la respuesta no se entiende.
    fn subtitle(&self, subtitle: &Subtitle, wait: Duration) -> Result<String, StreamError>;

    /// Subtítulos de `target` que ofrece `addon` (HU-36). Espera como máximo `wait`.
    ///
    /// # Errors
    ///
    /// [`StreamError`] si no responde a tiempo, falla la red o la respuesta no se entiende.
    fn subtitles(
        &self,
        addon: &Addon,
        target: &StreamTarget,
        wait: Duration,
    ) -> Result<Vec<FoundSubtitle>, StreamError>;

    /// Comprueba que una dirección directa entrega el principio de su vídeo, sin descargar el
    /// resto (HU-122). Espera como máximo `wait`.
    ///
    /// # Errors
    ///
    /// [`StreamError`] si no entrega nada a tiempo o lo que entrega no es un vídeo. Un proveedor
    /// que no sabe probar devuelve siempre [`StreamError::Unavailable`].
    fn answers(&self, _url: &str, _wait: Duration) -> Result<(), StreamError> {
        Err(StreamError::Unavailable("no se puede probar".into()))
    }
}

/// Subtítulo de un addon o del servicio de respaldo, con el nombre de su archivo (puede venir vacío).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundSubtitle {
    /// Nombre del archivo, que suele decir para qué versión del vídeo es.
    pub file_name: String,
    /// Dirección e idioma.
    pub subtitle: Subtitle,
}

/// Puerto del servicio de subtítulos de respaldo (HU-41, AD-74).
pub trait SubtitleFinder: Send + Sync {
    /// Subtítulos que conoce para `target`. Espera como máximo `wait`.
    ///
    /// # Errors
    ///
    /// [`StreamError`] si no responde a tiempo, falla la red o la respuesta no se entiende.
    fn find(
        &self,
        target: &StreamTarget,
        wait: Duration,
    ) -> Result<Vec<FoundSubtitle>, StreamError>;
}

/// Lo que se espera a los subtítulos de un addon: retrasan al respaldo, no al video.
const SUBTITLES_WAIT: Duration = Duration::from_secs(15);

/// Lo que se espera a los primeros datos de una fuente directa al probarla (CA-122.4).
const ANSWER_WAIT: Duration = Duration::from_secs(30);

/// Lo que respondió un addon al pedirle subtítulos, listo para ofrecer.
pub struct AddonSubtitles {
    /// Nombre del addon.
    pub addon: String,
    /// Sus subtítulos elegidos y ordenados, o por qué falló.
    pub result: Result<Vec<Subtitle>, StreamError>,
}

/// Idiomas que se ofrecen, en el orden en que salen sin preferencia (AD-74).
const FALLBACK_LANGS: [Language; 4] = [
    Language::Spanish,
    Language::SpanishLatam,
    Language::SpanishSpain,
    Language::English,
];

/// El idioma de un subtítulo; `None` si no se reconoce.
fn fallback_language(code: &str, file_name: &str) -> Option<Language> {
    match code.to_ascii_lowercase().as_str() {
        // «spa» no dice qué español es; a veces lo dice el nombre de su versión.
        // shortcut: una palabra del título como «Spain» también contaría; separar el título
        // si llega a ocurrir.
        "spa" => Language::of_track(Some(code), Some(file_name)),
        "spl" => Some(Language::SpanishLatam),
        "spn" => Some(Language::SpanishSpain),
        // Los demás códigos, como «es-MX», y los idiomas que no se ofrecen.
        _ => Language::of_track(Some(code), None),
    }
}
/// Subtítulos por idioma de cada origen: puede tener decenas y se descargan todos.
const FALLBACK_PER_LANG: usize = 3;
/// Cómo dice el nombre de un archivo que sus subtítulos son forzados.
const FORCED: [&str; 3] = ["forced", "forzado", "forzados"];
/// Marcas de copias grabadas en cine: sus tiempos no suelen servir para otras versiones.
const CINEMA_COPY: [&str; 7] = [
    "cam", "camrip", "hdcam", "ts", "hdts", "telesync", "telecine",
];

fn words(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Los de nombre más parecido a `release`, el texto de la fuente elegida, van primero. Los de
/// una copia de cine van al final, salvo que la fuente también lo sea. Con `wanted`, primero los
/// de su idioma, los de personas sordas detrás de los completos y sin forzados.
fn pick_fallback(
    found: Vec<FoundSubtitle>,
    release: &str,
    wanted: Option<Language>,
) -> Vec<Subtitle> {
    let release = words(release);
    let is_cinema = |words: &HashSet<String>| CINEMA_COPY.iter().any(|mark| words.contains(*mark));
    let cinema_release = is_cinema(&release);
    let mut found: Vec<_> = found
        .into_iter()
        .filter_map(
            |FoundSubtitle {
                 file_name,
                 subtitle,
             }| {
                let language = fallback_language(&subtitle.lang, &file_name)?;
                let name = words(&file_name);
                // Elegirlos solo sería activar unos forzados, que no se pueden reconocer después.
                if wanted.is_some() && FORCED.iter().any(|mark| name.contains(*mark)) {
                    return None;
                }
                let common = name.intersection(&release).count();
                let other_copy = is_cinema(&name) && !cinema_release;
                let rank = (
                    other_copy,
                    wanted.is_some() && is_sdh(&file_name),
                    Reverse(common),
                    name.len() - common,
                );
                Some((rank, language, subtitle.url))
            },
        )
        .collect();
    found.sort_by_key(|(rank, ..)| *rank);
    let mut languages = FALLBACK_LANGS;
    if let Some(wanted) = wanted {
        languages.sort_by_key(|&language| wanted.distance(&[language]));
    }
    languages
        .iter()
        .flat_map(|&shown| {
            found
                .iter()
                .filter(move |(_, language, _)| *language == shown)
                .take(FALLBACK_PER_LANG)
                .map(move |(.., url)| Subtitle {
                    url: url.clone(),
                    lang: shown.code().to_owned(),
                })
        })
        .collect()
}

/// Error de `ListStreams`: lo que impide consultar a los addons. El fallo de un addon
/// concreto va en `StreamsReport`, no aquí.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StreamsError {
    /// El proveedor no conoce el id de IMDb del título.
    #[error("el título no tiene identificador de IMDb, así que los addons no lo reconocen")]
    NoImdbId,
    /// Falló el proveedor de metadatos.
    #[error("no se pudo obtener el identificador de la película: {0}")]
    Metadata(#[from] MetadataError),
    /// No se pudo leer la lista de addons.
    #[error(transparent)]
    Addons(#[from] AddonError),
    /// Falló el servicio de subtítulos de respaldo.
    #[error("el servicio de subtítulos falló: {0}")]
    Subtitles(#[from] StreamError),
}

/// Resultado de un addon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonStreams {
    /// Nombre del addon.
    pub addon: String,
    /// Sus streams, en su orden, o por qué falló.
    pub result: Result<Vec<Stream>, StreamError>,
}

/// Resultado de consultar a todos los addons instalados.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamsReport {
    /// Los addons consultados.
    pub addons: Vec<AddonStreams>,
    /// Addons instalados, se hayan consultado o no.
    pub installed: usize,
    /// Conexión con la que se decidió cuánto esperar a cada addon (AD-25).
    pub connection: Connection,
    /// Velocidad medida, en Mbps; `None` si no hubo medida.
    pub mbps: Option<f64>,
}

/// Una fuente con lo que dice su texto ya leído. Leerlo es lo caro de una lista larga y no cambia,
/// a diferencia de lo comprobado en el vídeo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadSource {
    /// La posición del addon y la del stream dentro de su respuesta, como en `ranked`.
    pub id: (usize, usize),
    /// El stream tal como llegó del addon.
    pub stream: Stream,
    /// Idiomas de audio que declara.
    pub audio: Vec<Language>,
    /// Idiomas de subtítulos que declara.
    pub subtitles: Vec<Language>,
    /// Dice que trae varios audios sin decir todos cuáles.
    pub many_dubs: bool,
    /// Semillas que declara, si las declara.
    pub seeders: Option<u32>,
    /// Tamaño en bytes, si se conoce.
    pub size: Option<u64>,
    /// Líneas verticales de la imagen, o 0 si no lo dice.
    pub resolution: u16,
    /// Nombre de la versión que se lee de su texto.
    pub version: String,
}

impl ReadSource {
    /// Lee el texto de `stream` y lo guarda con su posición `id`.
    pub fn new(id: (usize, usize), stream: &Stream) -> Self {
        Self {
            id,
            audio: stream.languages(),
            subtitles: stream.subtitle_languages(),
            many_dubs: stream.many_dubs(),
            seeders: stream.seeders(),
            size: stream.size(),
            resolution: stream.resolution(),
            version: stream.version_name(),
            stream: stream.clone(),
        }
    }

    /// Los idiomas de audio, para ordenar, filtrar y etiquetar: lo comprobado en el video si dice
    /// alguno y, si no, lo que declara su texto (CA-65.5).
    pub fn languages(&self, checked: Option<Vec<Language>>) -> Vec<Language> {
        checked
            .filter(|found| !found.is_empty())
            .unwrap_or_else(|| self.audio.clone())
    }

    /// Si el texto no dice todo el audio que trae: nada, o «multi audio».
    pub fn unsaid(&self) -> bool {
        self.many_dubs || self.audio.is_empty()
    }

    /// Con qué se reconoce la misma fuente otro día (AD-122): el archivo del torrent o, si es
    /// directa, lo que dice de ella el addon y no cambia. Nunca su dirección; `None` si el texto
    /// lleva una.
    pub fn fingerprint(&self) -> Option<String> {
        if let StreamSource::Torrent(file) = &self.stream.source {
            let index = file.file_index.map(|index| index.to_string());
            return Some(format!("{}/{}", file.info_hash, index.unwrap_or_default()));
        }
        let (addon, version) = (&self.stream.addon, &self.version);
        let size = self.size.unwrap_or_default();
        let print = format!("{addon}|{}|{size}|{version}", self.resolution);
        (!print.contains("://")).then_some(print)
    }

    /// Si es otro archivo del torrent de esa huella. Sin los dos índices no se sabe: el motor
    /// elegiría el video más grande, que puede ser el mismo episodio.
    pub fn same_pack(&self, fingerprint: &str) -> bool {
        let StreamSource::Torrent(file) = &self.stream.source else {
            return false;
        };
        let (Some(index), Some((hash, other))) = (file.file_index, fingerprint.split_once('/'))
        else {
            return false;
        };
        hash == file.info_hash && other.parse::<u32>().is_ok_and(|other| other != index)
    }
}

/// Las fuentes de un informe, ya leídas y en el orden de CA-17.10.
#[derive(Debug, Default)]
pub struct ReadSources(Vec<ReadSource>);

/// Las fuentes de una pestaña, en dos grupos (CA-66.3 y 66.4).
#[derive(Debug, Default)]
pub struct TabSources<'a> {
    /// Las de la pestaña, ya ordenadas.
    pub shown: Vec<&'a ReadSource>,
    /// Las que no dicen su idioma y las «multi audio», para la última fila.
    pub unknown: Vec<&'a ReadSource>,
}

/// Cuánto hay que bajar en la pestaña de `language` una fuente que trae `found`; `None` si no es
/// de ella. Las que solo dicen «español» van detrás de las exactas, la otra variante no entra y
/// «Español» acepta las dos.
fn behind_in_tab(language: Language, found: &[Language]) -> Option<u8> {
    match language.distance(found) {
        exact_or_unspecified @ (0 | 1) => Some(exact_or_unspecified),
        2 if language == Language::Spanish => Some(0),
        _ => None,
    }
}

impl StreamsReport {
    /// La fuente de esa huella (AD-122), si aún se ofrece y no es un torrent sin semillas.
    pub fn recognized(&self, fingerprint: &str) -> Option<&Stream> {
        self.streams().find(|stream| {
            // Leer el texto es lo caro: solo el de las que pueden ser.
            let start = match &stream.source {
                StreamSource::Torrent(file) => &file.info_hash,
                StreamSource::Url(_) => &stream.addon,
            };
            fingerprint.starts_with(start.as_str()) && {
                let source = ReadSource::new((0, 0), stream);
                source.seeders != Some(0) && source.fingerprint().as_deref() == Some(fingerprint)
            }
        })
    }

    /// Con qué seguir en otro episodio tras ver `played` (AD-128): otro archivo de su torrent o,
    /// si no, la fuente que su addon declara equivalente, con los mismos idiomas. `None` si no hay
    /// o si el paquete ofrece dos archivos distintos. Sin contar los torrents sin semillas.
    pub fn continuation(&self, played: &Stream) -> Option<Stream> {
        let hash = |stream: &Stream| match &stream.source {
            StreamSource::Torrent(file) => Some(file.info_hash.clone()),
            StreamSource::Url(_) => None,
        };
        let torrent = hash(played);
        let same_torrent = |stream: &Stream| torrent.is_some() && hash(stream) == torrent;
        let same_group = |stream: &Stream| {
            stream.binge_group.is_some()
                && stream.binge_group == played.binge_group
                && stream.addon == played.addon
                && !same_torrent(stream)
        };
        // Leer el texto es lo caro: solo el de las candidatas.
        let candidates: Vec<_> = (self.addons.iter())
            .flat_map(|addon| addon.result.iter().flatten())
            .filter(|stream| same_torrent(stream) || same_group(stream))
            .map(|stream| ReadSource::new((0, 0), stream))
            .filter(|source| source.seeders != Some(0))
            .collect();
        let played = ReadSource::new((0, 0), played);
        let print = played.fingerprint().unwrap_or_default();
        let mut pack = candidates.iter().filter(|source| source.same_pack(&print));
        if let Some(first) = pack.next() {
            let only = pack.all(|other| other.fingerprint() == first.fingerprint());
            return only.then(|| first.stream.clone());
        }
        (candidates.iter())
            .find(|source| same_group(&source.stream) && source.audio == played.audio)
            .map(|source| source.stream.clone())
    }

    /// Todos los streams, mezclados (AD-76): primero los directos, que empiezan al momento y
    /// conservan su orden; después los torrents de más a menos semillas y, a igualdad, por
    /// resolución; los que no declaran semillas detrás, y los de 0 al final.
    pub fn streams(&self) -> impl Iterator<Item = &Stream> {
        self.ranked().map(|(_, stream)| stream)
    }

    /// Lo mismo que `streams`, con la posición del addon y la del stream dentro de su respuesta:
    /// no cambian al responder otros, así que identifican la fila (AD-80).
    fn ranked(&self) -> impl Iterator<Item = ((usize, usize), &Stream)> {
        let mut all: Vec<_> = self
            .addons
            .iter()
            .enumerate()
            .filter_map(|(addon, a)| a.result.as_ref().ok().map(|streams| (addon, streams)))
            .flat_map(|(addon, streams)| {
                streams
                    .iter()
                    .enumerate()
                    .map(move |(i, stream)| ((addon, i), stream))
            })
            .collect();
        all.sort_by_cached_key(|(_, stream)| rank(stream));
        all.into_iter()
    }

    /// Lee el texto de todas las fuentes. Es lo caro de una lista larga: conviene hacerlo una vez
    /// por informe.
    pub fn read(&self) -> ReadSources {
        ReadSources(
            self.ranked()
                .map(|(id, stream)| ReadSource::new(id, stream))
                .collect(),
        )
    }

    /// Addons que fallaron y por qué.
    pub fn failures(&self) -> impl Iterator<Item = (&str, &StreamError)> {
        self.addons
            .iter()
            .filter_map(|a| a.result.as_ref().err().map(|e| (a.addon.as_str(), e)))
    }
}

impl ReadSources {
    /// Cuántas fuentes hay.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Si no hay ninguna fuente.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Las fuentes de `tab`; `known` son los idiomas ya comprobados. «Todas»: todas en el orden
    /// de CA-17.10, sin priorizar ningún idioma. Con idiomas: las que traen alguno y, aparte, las que
    /// no se sabe; las de otros no salen. Cada grupo en el orden de CA-17.10, con las de 0
    /// semillas al final del suyo.
    pub fn in_tab<'a>(
        &'a self,
        tab: &SourceTab,
        known: &dyn Fn(&Stream) -> Option<Vec<Language>>,
    ) -> TabSources<'a> {
        let languages = tab.languages();
        if languages.is_empty() {
            return TabSources {
                shown: self.0.iter().collect(),
                unknown: Vec::new(),
            };
        }
        // Con las dos variantes elegidas, un español sin precisar es una de ellas.
        let any_spanish = Language::SPANISH_VARIANTS
            .iter()
            .all(|variant| languages.contains(variant));
        let mut shown = Vec::new();
        let mut unknown = Vec::new();
        for source in &self.0 {
            let checked = known(&source.stream).filter(|found| !found.is_empty());
            // Lo comprobado dice qué trae: ya no importa que se anuncie como «multi audio».
            let many_dubs = checked.is_none() && source.many_dubs;
            let found = source.languages(checked);
            let behind = languages
                .iter()
                .filter_map(|&language| behind_in_tab(language, &found))
                .min();
            if let Some(behind) = behind {
                let behind = if any_spanish { 0 } else { behind };
                let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
                let no_seeders = torrent && source.seeders == Some(0);
                shown.push(((no_seeders, behind), source));
            } else if many_dubs || found.iter().all(|found| found.name().is_none()) {
                unknown.push(source);
            }
        }
        shown.sort_by_key(|&(key, _)| key);
        TabSources {
            shown: shown.into_iter().map(|(_, row)| row).collect(),
            unknown,
        }
    }

    /// Cuántas fuentes se ven en la pestaña de cada idioma que alguna declara, de más a menos.
    /// Un español sin precisar cuenta en sus dos variantes y no es un idioma aparte (AD-111).
    pub fn language_counts(
        &self,
        known: &dyn Fn(&Stream) -> Option<Vec<Language>>,
    ) -> Vec<(Language, usize)> {
        let found: Vec<_> = self
            .0
            .iter()
            .map(|source| source.languages(known(&source.stream)))
            .collect();
        let mut languages: Vec<_> = found
            .iter()
            .flatten()
            .copied()
            .filter(|language| language.name().is_some())
            .collect();
        if languages.contains(&Language::Spanish) {
            languages.retain(|&language| language != Language::Spanish);
            languages.extend(Language::SPANISH_VARIANTS);
        }
        languages.sort_unstable();
        languages.dedup();
        let mut counts: Vec<_> = languages
            .into_iter()
            .map(|language| {
                let count = found
                    .iter()
                    .filter(|found| behind_in_tab(language, found).is_some())
                    .count();
                (language, count)
            })
            .collect();
        counts.sort_by_key(|&(_, count)| Reverse(count));
        counts
    }
}

/// Lugar de un stream en la lista; el orden es estable.
fn rank(stream: &Stream) -> (u8, Reverse<u32>, Reverse<u16>) {
    if matches!(stream.source, StreamSource::Url(_)) {
        return (0, Reverse(0), Reverse(0));
    }
    let (group, seeders) = match stream.seeders() {
        Some(0) => (3, 0),
        Some(seeders) => (1, seeders),
        None => (2, 0),
    };
    (group, Reverse(seeders), Reverse(stream.resolution()))
}

/// Si el manifiesto declara que sirve streams de `kind` (HU-37). Un addon instalado antes de
/// guardar esos datos no los tiene y se sigue consultando.
fn offers_streams(addon: &Addon, kind: TitleKind) -> bool {
    declares(&addon.resources, "stream") && declares(&addon.types, type_name(kind))
}

/// Lo mismo con los subtítulos, pero sin suponerlos: de uno sin esos datos solo se esperan streams.
fn offers_subtitles(addon: &Addon, kind: TitleKind) -> bool {
    addon
        .resources
        .iter()
        .any(|resource| resource == "subtitles")
        && declares(&addon.types, type_name(kind))
}

/// Si `list`, los recursos o tipos de un manifiesto, incluye `wanted`. Una lista vacía cuenta como
/// que sí: es de un addon guardado sin esos datos.
pub(crate) fn declares(list: &[String], wanted: &str) -> bool {
    list.is_empty() || list.iter().any(|x| x == wanted)
}

/// Nombre de `kind` en el protocolo de addons.
pub(crate) const fn type_name(kind: TitleKind) -> &'static str {
    match kind {
        TitleKind::Movie => "movie",
        TitleKind::Series => "series",
    }
}

/// Lo necesario para preguntar a los addons de uno en uno (AD-80).
pub struct StreamsQuery {
    addons: Vec<Addon>,
    /// `None` solo si no hay ningún addon al que preguntar.
    target: Option<StreamTarget>,
    installed: usize,
    connection: Connection,
    mbps: Option<f64>,
}

impl StreamsQuery {
    /// Cuántos addons hay que preguntar.
    pub fn len(&self) -> usize {
        self.addons.len()
    }

    /// Si no hay ningún addon al que preguntar.
    pub fn is_empty(&self) -> bool {
        self.addons.is_empty()
    }

    /// El informe antes de ninguna respuesta: un hueco sin streams por addon, en el orden de
    /// instalación.
    pub fn report(&self) -> StreamsReport {
        StreamsReport {
            addons: self
                .addons
                .iter()
                .map(|addon| AddonStreams {
                    addon: addon.name.clone(),
                    result: Ok(vec![]),
                })
                .collect(),
            installed: self.installed,
            connection: self.connection,
            mbps: self.mbps,
        }
    }
}

/// Caso de uso de HU-03 y HU-06: pedir a cada addon instalado los streams de una película
/// o de un episodio.
#[derive(Clone)]
pub struct ListStreams {
    metadata: Arc<dyn MetadataProvider>,
    addons: Arc<dyn AddonStore>,
    provider: Arc<dyn StreamProvider>,
    monitor: Arc<ConnectionMonitor>,
    subtitles: Option<Arc<dyn SubtitleFinder>>,
    intros: Option<Arc<dyn IntroFinder>>,
}

impl ListStreams {
    /// Crea el caso de uso: `metadata` da el id de IMDb, `addons` los instalados, `provider` sus
    /// respuestas y `monitor` la calidad de la conexión.
    pub fn new(
        metadata: Arc<dyn MetadataProvider>,
        addons: Arc<dyn AddonStore>,
        provider: Arc<dyn StreamProvider>,
        monitor: Arc<ConnectionMonitor>,
    ) -> Self {
        Self {
            metadata,
            addons,
            provider,
            monitor,
            subtitles: None,
            intros: None,
        }
    }

    /// Añade el servicio de subtítulos de respaldo (AD-74).
    #[must_use]
    pub fn with_fallback_subtitles(mut self, finder: Arc<dyn SubtitleFinder>) -> Self {
        self.subtitles = Some(finder);
        self
    }

    /// Añade el servicio que da los tiempos de las intros (AD-145).
    #[must_use]
    pub fn with_intros(mut self, finder: Arc<dyn IntroFinder>) -> Self {
        self.intros = Some(finder);
        self
    }

    /// Intros de `title`, o de `episode` si es una serie, en un vídeo que dura `duration_secs`
    /// (HU-101). Vacío si no hay servicio, no se conocen o el título no tiene id de IMDb.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede obtener el id de IMDb o falla el servicio.
    pub fn intros(
        &self,
        title: &Title,
        episode: Option<&Episode>,
        duration_secs: f64,
    ) -> Result<Vec<Intro>, MetadataError> {
        let Some(finder) = &self.intros else {
            return Ok(vec![]);
        };
        match self.target(title, episode)? {
            Some(target) => finder.find(&target, duration_secs),
            None => Ok(vec![]),
        }
    }

    /// El idioma original de `title` o, si llegó sin él (biblioteca, progreso), el de su
    /// ficha. `None` si el proveedor no lo da (CA-60.2).
    pub fn original_language(&self, title: &Title) -> Option<Language> {
        title.original_language.or_else(|| {
            let details = self.metadata.details(title.kind, title.id);
            details.ok()?.title.original_language
        })
    }

    /// Subtítulos del servicio de respaldo para `title`, o para `episode` si es una serie
    /// (HU-41), con los más parecidos a la fuente `release` primero. Vacío si no hay servicio o el título no tiene id de IMDb.
    ///
    /// # Errors
    ///
    /// [`StreamsError::Metadata`] si no se puede obtener el id de IMDb y
    /// [`StreamsError::Subtitles`] si falla el servicio.
    pub fn fallback_subtitles(
        &self,
        title: &Title,
        episode: Option<&Episode>,
        release: &str,
        wanted: Option<Language>,
        connection: Connection,
    ) -> Result<Vec<Subtitle>, StreamsError> {
        let Some(finder) = &self.subtitles else {
            return Ok(vec![]);
        };
        let Some(target) = self.target(title, episode)? else {
            return Ok(vec![]);
        };
        let found = finder.find(&target, connection.addon_wait())?;
        Ok(pick_fallback(found, release, wanted))
    }

    /// `None` si el título no tiene id de IMDb.
    fn target(
        &self,
        title: &Title,
        episode: Option<&Episode>,
    ) -> Result<Option<StreamTarget>, MetadataError> {
        let imdb_id = self.metadata.imdb_id(title.kind, title.id)?;
        Ok(imdb_id.map(|imdb_id| match episode {
            None => StreamTarget::Movie { imdb_id },
            Some(episode) => StreamTarget::Episode {
                imdb_id,
                season: episode.season,
                episode: episode.number,
            },
        }))
    }

    /// Pide subtítulos a la vez a los addons instalados que los declaran (HU-36), elegidos como
    /// los del respaldo. `each` recibe cada respuesta al llegar, para no esperar al más lento.
    ///
    /// # Errors
    ///
    /// [`StreamsError::Addons`] si no se puede leer la lista de addons y [`StreamsError::Metadata`]
    /// si no se puede obtener el id de IMDb. El fallo de un addon llega a `each`.
    pub fn addon_subtitles(
        &self,
        title: &Title,
        episode: Option<&Episode>,
        release: &str,
        wanted: Option<Language>,
        each: impl Fn(AddonSubtitles) + Sync,
    ) -> Result<(), StreamsError> {
        let mut addons = self.addons.list()?;
        addons.retain(|addon| offers_subtitles(addon, title.kind));
        if addons.is_empty() {
            return Ok(());
        }
        let Some(target) = self.target(title, episode)? else {
            return Ok(());
        };
        std::thread::scope(|scope| {
            for addon in addons {
                let (target, each) = (&target, &each);
                scope.spawn(move || {
                    let found = self.provider.subtitles(&addon, target, SUBTITLES_WAIT);
                    each(AddonSubtitles {
                        addon: addon.name,
                        result: found.map(|found| pick_fallback(found, release, wanted)),
                    });
                });
            }
        });
        Ok(())
    }

    /// Mide la conexión con `poster` (AD-25). Se llama al arrancar, con el primer póster
    /// de la lista; `for_movie` vuelve a medir al abrir cada película.
    pub fn measure_connection(&self, poster: Option<&str>) -> (Connection, Option<f64>) {
        self.monitor.refresh(poster)
    }

    /// Descarga un subtítulo de un addon, con la espera de `connection` (AD-28).
    ///
    /// # Errors
    ///
    /// [`StreamError`] si no responde a tiempo, falla la red o la respuesta no se entiende.
    pub fn subtitle(
        &self,
        subtitle: &Subtitle,
        connection: Connection,
    ) -> Result<String, StreamError> {
        self.provider.subtitle(subtitle, connection.addon_wait())
    }

    /// Lo que tarda una fuente directa en entregar sus primeros datos (HU-122). Bloquea.
    ///
    /// # Errors
    ///
    /// Los de [`StreamProvider::answers`].
    pub fn answers(&self, url: &str) -> Result<Duration, StreamError> {
        let start = Instant::now();
        self.provider.answers(url, ANSWER_WAIT)?;
        Ok(start.elapsed())
    }

    /// Mide la conexión y consulta después a todos los addons a la vez, para que uno lento
    /// no sume su espera a la de los demás, sin dejar que el fallo de uno oculte los
    /// streams de otro.
    ///
    /// # Errors
    ///
    /// Los de [`ListStreams::prepare`]. El fallo de un addon va en el informe.
    pub fn for_movie(&self, movie: &Title) -> Result<StreamsReport, StreamsError> {
        self.query(movie, None)
    }

    /// Lo mismo que `for_movie`, para el episodio `episode` de `series` (HU-06, AD-32).
    ///
    /// # Errors
    ///
    /// Los de [`ListStreams::prepare`]. El fallo de un addon va en el informe.
    pub fn for_episode(
        &self,
        series: &Title,
        episode: &Episode,
    ) -> Result<StreamsReport, StreamsError> {
        self.query(series, Some(episode))
    }

    /// Mide la conexión, elige a quién preguntar y busca el id de IMDb. `episode` es `None`
    /// para una película. Junto a `ask` y `record`, permite mostrar cada respuesta según
    /// llega (AD-80).
    ///
    /// # Errors
    ///
    /// [`StreamsError::Addons`] si no se puede leer la lista de addons, [`StreamsError::Metadata`]
    /// si falla el proveedor de metadatos y [`StreamsError::NoImdbId`] si no conoce el id de IMDb.
    pub fn prepare(
        &self,
        title: &Title,
        episode: Option<&Episode>,
    ) -> Result<StreamsQuery, StreamsError> {
        let (connection, mbps) = self.monitor.refresh(title.poster.as_deref());
        let mut addons = self.addons.list()?;
        let installed = addons.len();
        addons.retain(|addon| offers_streams(addon, title.kind));
        let target = if addons.is_empty() {
            None
        } else {
            let imdb_id = self
                .metadata
                .imdb_id(title.kind, title.id)?
                .ok_or(StreamsError::NoImdbId)?;
            Some(match episode {
                None => StreamTarget::Movie { imdb_id },
                Some(episode) => StreamTarget::Episode {
                    imdb_id,
                    season: episode.season,
                    episode: episode.number,
                },
            })
        };
        Ok(StreamsQuery {
            addons,
            target,
            installed,
            connection,
            mbps,
        })
    }

    /// Pregunta al addon número `addon` de `query`. Bloquea como mucho la espera de la conexión.
    ///
    /// # Errors
    ///
    /// [`StreamError`] si no responde a tiempo, falla la red o la respuesta no se entiende.
    pub fn ask(&self, query: &StreamsQuery, addon: usize) -> Result<Vec<Stream>, StreamError> {
        let (Some(addon), Some(target)) = (query.addons.get(addon), &query.target) else {
            return Ok(vec![]);
        };
        let wait = query.connection.addon_wait();
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.provider.streams(addon, target, wait)
        }))
        .unwrap_or_else(|_| Err(StreamError::Unavailable("falló la consulta".into())))
    }

    /// Anota el informe completo: si alguno agotó su espera, la conexión cuenta como lenta.
    pub fn record(&self, report: &StreamsReport) {
        self.monitor.record(report);
    }

    fn query(
        &self,
        title: &Title,
        episode: Option<&Episode>,
    ) -> Result<StreamsReport, StreamsError> {
        let query = self.prepare(title, episode)?;
        let mut report = query.report();
        if query.is_empty() {
            return Ok(report);
        }
        std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..query.len())
                .map(|i| {
                    let query = &query;
                    scope.spawn(move || self.ask(query, i))
                })
                .collect();
            for (slot, job) in report.addons.iter_mut().zip(jobs) {
                slot.result = job
                    .join()
                    .unwrap_or_else(|_| Err(StreamError::Unavailable("falló la consulta".into())));
            }
        });
        self.record(&report);
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LinkProbe, SAMPLE_BYTES, SpeedSample};
    use domain::TitleDetails;
    use std::collections::HashMap;
    use std::sync::Mutex;

    struct FakeMetadata(Option<String>);

    impl MetadataProvider for FakeMetadata {
        fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
            Ok(vec![])
        }
        fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(vec![])
        }
        fn imdb_id(&self, kind: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
            // Película y serie tienen ids distintos, para comprobar que se pide el del tipo.
            Ok(self.0.clone().map(|id| match kind {
                TitleKind::Movie => id,
                TitleKind::Series => format!("{id}9"),
            }))
        }
        fn details(&self, _: TitleKind, _: u64) -> Result<TitleDetails, MetadataError> {
            Err(MetadataError::Unauthorized)
        }
        fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
            Ok(vec![])
        }
    }

    struct FakeStore(Vec<Addon>);

    impl AddonStore for FakeStore {
        fn warning_accepted(&self) -> Result<bool, AddonError> {
            Ok(true)
        }
        fn accept_warning(&self) -> Result<(), AddonError> {
            Ok(())
        }
        fn list(&self) -> Result<Vec<Addon>, AddonError> {
            Ok(self.0.clone())
        }
        fn save(&self, _: &Addon) -> Result<(), AddonError> {
            Ok(())
        }
        fn remove(&self, _: &str) -> Result<(), AddonError> {
            Ok(())
        }
    }

    /// Respuesta por nombre de addon, con una demora opcional; anota lo que se le pidió.
    #[derive(Default)]
    struct FakeProvider {
        replies: HashMap<String, (Duration, Result<Vec<Stream>, StreamError>)>,
        asked: Mutex<Vec<(String, StreamTarget, Duration)>>,
        /// Si está, nadie responde hasta que se haya preguntado a todos.
        meeting: Option<(Mutex<usize>, std::sync::Condvar)>,
    }

    impl StreamProvider for FakeProvider {
        fn streams(
            &self,
            addon: &Addon,
            target: &StreamTarget,
            wait: Duration,
        ) -> Result<Vec<Stream>, StreamError> {
            self.asked
                .lock()
                .unwrap()
                .push((addon.name.clone(), target.clone(), wait));
            let (delay, reply) = self.replies[&addon.name].clone();
            std::thread::sleep(delay);
            if let Some((met, all)) = &self.meeting {
                let mut arrived = met.lock().unwrap();
                *arrived += 1;
                all.notify_all();
                // Plazo solo para no colgar la prueba si se preguntara de uno en uno.
                let (_arrived, timeout) = all
                    .wait_timeout_while(arrived, Duration::from_secs(30), |n| {
                        *n < self.replies.len()
                    })
                    .unwrap();
                if timeout.timed_out() {
                    return Err(StreamError::TimedOut);
                }
            }
            reply
        }

        fn subtitles(
            &self,
            addon: &Addon,
            target: &StreamTarget,
            wait: Duration,
        ) -> Result<Vec<FoundSubtitle>, StreamError> {
            let asked = (addon.name.clone(), target.clone(), wait);
            self.asked.lock().unwrap().push(asked);
            if addon.name.contains("caido") {
                return Err(StreamError::TimedOut);
            }
            Ok(vec![
                found("comun", "spa", ""),
                found(&addon.name, "es-MX", ""),
                found("frances", "fra", ""),
            ])
        }

        fn subtitle(&self, subtitle: &Subtitle, wait: Duration) -> Result<String, StreamError> {
            Ok(format!("{}|{}", subtitle.url, wait.as_secs()))
        }
    }

    /// Los que se llaman «sub…» solo declaran subtítulos.
    fn addon(name: &str) -> Addon {
        let resources = if name.starts_with("sub") {
            vec!["subtitles".into()]
        } else {
            Vec::new()
        };
        Addon {
            manifest_url: format!("http://127.0.0.1:1/{name}/manifest.json"),
            name: name.into(),
            version: None,
            resources,
            types: Vec::new(),
        }
    }

    fn stream(addon: &str, url: &str) -> Stream {
        Stream {
            addon: addon.into(),
            name: "HLS".into(),
            description: String::new(),
            size_bytes: None,
            binge_group: None,
            source: domain::StreamSource::Url(url.into()),
            subtitles: vec![],
        }
    }

    /// Mide siempre lo mismo: `SAMPLE_BYTES` en `ms` milisegundos.
    struct FixedProbe {
        ms: u64,
        calls: Mutex<u32>,
    }

    impl LinkProbe for FixedProbe {
        fn sample(&self, _: &str) -> Result<SpeedSample, MetadataError> {
            *self.calls.lock().unwrap() += 1;
            Ok(SpeedSample {
                bytes: SAMPLE_BYTES,
                elapsed: Duration::from_millis(self.ms),
            })
        }
    }

    /// 1 MiB en 100 ms son 84 Mbps; en 1 s, 8 Mbps.
    const FAST: u64 = 100;
    const SLOW: u64 = 1000;

    fn movie() -> Title {
        Title {
            original_language: None,
            id: 7,
            kind: TitleKind::Movie,
            name: "Película".into(),
            year: None,
            synopsis: "s".into(),
            poster: Some("poster".into()),
        }
    }

    fn service(
        imdb: Option<&str>,
        addons: &[&str],
        provider: FakeProvider,
    ) -> (ListStreams, Arc<FakeProvider>) {
        let (service, provider, _) = service_with_speed(imdb, addons, provider, FAST);
        (service, provider)
    }

    fn service_with_speed(
        imdb: Option<&str>,
        addons: &[&str],
        provider: FakeProvider,
        ms: u64,
    ) -> (ListStreams, Arc<FakeProvider>, Arc<FixedProbe>) {
        let provider = Arc::new(provider);
        let probe = Arc::new(FixedProbe {
            ms,
            calls: Mutex::new(0),
        });
        let service = ListStreams::new(
            Arc::new(FakeMetadata(imdb.map(Into::into))),
            Arc::new(FakeStore(addons.iter().map(|n| addon(n)).collect())),
            provider.clone(),
            Arc::new(ConnectionMonitor::new(probe.clone())),
        );
        (service, provider, probe)
    }

    fn replies(names: &[&str], reply: Result<Vec<Stream>, StreamError>) -> FakeProvider {
        let mut provider = FakeProvider::default();
        for name in names {
            provider
                .replies
                .insert((*name).into(), (Duration::ZERO, reply.clone()));
        }
        provider
    }

    #[derive(Default)]
    struct FakeFinder(Mutex<Vec<(StreamTarget, Duration)>>);

    impl SubtitleFinder for FakeFinder {
        fn find(
            &self,
            target: &StreamTarget,
            wait: Duration,
        ) -> Result<Vec<FoundSubtitle>, StreamError> {
            self.0.lock().unwrap().push((target.clone(), wait));
            Ok(["ara", "eng", "spa", "spa", "SPA", "spa"]
                .iter()
                .enumerate()
                .map(|(i, lang)| found(&i.to_string(), lang, ""))
                .collect())
        }
    }

    fn found(url: &str, lang: &str, file_name: &str) -> FoundSubtitle {
        FoundSubtitle {
            file_name: file_name.into(),
            subtitle: Subtitle {
                url: url.into(),
                lang: lang.into(),
            },
        }
    }

    #[test]
    fn fallback_subtitles_closest_to_the_release_go_first_and_cinema_copies_last() {
        let all = || {
            vec![
                found("cam", "spa", "Peli 2010.CAM.XviD-A.srt"),
                found("ts", "spa", "Peli.2010.1080p.TS.x264.srt"),
                found("web", "spa", "Peli.2010.WEB.srt"),
                found("bluray", "spa", "peli.2010.1080p.bluray.x264-B.srt"),
                found("corto", "spa", "Peli.srt"),
            ]
        };
        let urls = |release| -> Vec<String> {
            let picked = pick_fallback(all(), release, None);
            assert!(picked.iter().all(|s| s.lang == "es"));
            picked.into_iter().map(|s| s.url).collect()
        };
        assert_eq!(
            urls("Peli.2010.1080p.BluRay.x264-B.mkv"),
            ["bluray", "web", "corto"]
        );
        assert_eq!(urls("Peli 2010 1080p TS x264")[0], "ts");
        assert!(!urls("").contains(&"cam".to_owned()));
    }

    #[test]
    fn fallback_variants_are_told_apart_and_the_wanted_one_goes_first() {
        use Language::{English, SpanishLatam, SpanishSpain};
        let all = || {
            vec![
                found("en", "eng", "Peli.srt"),
                found("es", "spa", "Peli.srt"),
                found("lat", "spa", "Peli.Latino.srt"),
                found("spl", "SPL", "Peli.srt"),
                found("cast", "spa", "Peli.Castellano.srt"),
                found("spn", "spn", "Peli.Extra.srt"),
                found("sdh", "spa", "Peli.SDH.srt"),
                found("forced", "spa", "Peli.Forced.srt"),
                found("fr", "fre", "Peli.srt"),
            ]
        };
        let picked = |wanted| -> Vec<(String, String)> {
            pick_fallback(all(), "Peli", wanted)
                .into_iter()
                .map(|s| (s.url, s.lang))
                .collect()
        };
        let urls = |wanted| -> Vec<String> { picked(wanted).into_iter().map(|s| s.0).collect() };
        let tagged = picked(Some(SpanishLatam));
        for (url, lang) in [("spl", "es-419"), ("lat", "es-419"), ("spn", "es-ES")] {
            assert!(tagged.contains(&(url.into(), lang.into())), "{tagged:?}");
        }
        assert_eq!(
            urls(Some(SpanishLatam)),
            ["spl", "lat", "es", "sdh", "cast", "spn", "en"]
        );
        assert_eq!(urls(Some(SpanishSpain))[..2], ["cast", "spn"]);
        assert_eq!(urls(Some(English))[0], "en");
        // Sin preferencia el orden es el de siempre: solo el parecido con la fuente.
        assert_eq!(urls(None)[..3], ["es", "sdh", "forced"]);
    }

    /// HU-36: solo a los que los declaran, con espera corta; el fallo de uno no quita los de otro.
    #[test]
    fn subtitles_are_asked_to_the_addons_that_declare_them() {
        let addons = ["fuentes", "sub-a", "sub-caido"];
        let (service, provider) = service(Some("tt1"), &addons, FakeProvider::default());
        let wanted = Some(Language::SpanishLatam);
        let replies = Mutex::new(vec![]);
        service
            .addon_subtitles(&movie(), None, "", wanted, |reply| {
                replies.lock().unwrap().push(reply);
            })
            .unwrap();
        let mut replies = replies.into_inner().unwrap();
        replies.sort_by(|a, b| a.addon.cmp(&b.addon));
        assert_eq!(replies.len(), 2);
        let urls: Vec<_> = (replies[0].result.iter().flatten())
            .map(|s| s.url.as_str())
            .collect();
        assert_eq!(urls, ["sub-a", "comun"]);
        assert!(matches!(replies[1].result, Err(StreamError::TimedOut)));
        let asked = provider.asked.lock().unwrap();
        assert!(
            asked
                .iter()
                .all(|(name, _, wait)| name != "fuentes" && *wait == SUBTITLES_WAIT)
        );
    }

    #[test]
    fn fallback_subtitles_are_spanish_first_and_limited_by_language() {
        let finder = Arc::new(FakeFinder::default());
        let (service, _) = service(Some("tt1"), &[], FakeProvider::default());
        let service = service.with_fallback_subtitles(finder.clone());
        let episode = Episode {
            season: 2,
            number: 3,
            name: String::new(),
            runtime_minutes: None,
            thumbnail: None,
            aired: true,
        };
        let found = service
            .fallback_subtitles(&movie(), None, "", None, Connection::Stable)
            .unwrap();
        let urls: Vec<_> = found.iter().map(|s| s.url.as_str()).collect();
        assert_eq!(urls, ["2", "3", "4", "1"]);
        service
            .fallback_subtitles(&movie(), Some(&episode), "", None, Connection::Slow)
            .unwrap();
        let imdb_id = || "tt1".to_owned();
        assert_eq!(
            *finder.0.lock().unwrap(),
            [
                (
                    StreamTarget::Movie { imdb_id: imdb_id() },
                    Duration::from_secs(45)
                ),
                (
                    StreamTarget::Episode {
                        imdb_id: imdb_id(),
                        season: 2,
                        episode: 3
                    },
                    Duration::from_secs(45)
                ),
            ]
        );
    }

    #[test]
    fn without_a_service_or_an_imdb_id_there_are_no_fallback_subtitles() {
        let none = Ok(vec![]);
        let (plain, _) = service(Some("tt1"), &[], FakeProvider::default());
        assert_eq!(
            plain.fallback_subtitles(&movie(), None, "", None, Connection::Stable),
            none
        );
        let finder = Arc::new(FakeFinder::default());
        let (unknown, _) = service(None, &[], FakeProvider::default());
        let unknown = unknown.with_fallback_subtitles(finder.clone());
        assert_eq!(
            unknown.fallback_subtitles(&movie(), None, "", None, Connection::Stable),
            none
        );
        assert!(finder.0.lock().unwrap().is_empty());
    }

    /// Anota lo que se le pide y responde siempre lo mismo.
    #[derive(Default)]
    struct FakeIntros(Mutex<Vec<(StreamTarget, f64)>>);

    const INTRO: Intro = Intro {
        start_secs: 10.,
        end_secs: 40.,
    };

    impl IntroFinder for FakeIntros {
        fn find(&self, target: &StreamTarget, secs: f64) -> Result<Vec<Intro>, MetadataError> {
            self.0.lock().unwrap().push((target.clone(), secs));
            Ok(vec![INTRO])
        }
    }

    #[test]
    fn intros_are_asked_by_imdb_id_and_only_if_there_is_a_service_and_an_id() {
        let finder = Arc::new(FakeIntros::default());
        let (plain, _) = service(Some("tt1"), &[], FakeProvider::default());
        assert_eq!(plain.intros(&movie(), None, 600.), Ok(vec![]));
        let (unknown, _) = service(None, &[], FakeProvider::default());
        let unknown = unknown.with_intros(finder.clone());
        assert_eq!(unknown.intros(&movie(), None, 600.), Ok(vec![]));
        assert!(finder.0.lock().unwrap().is_empty());

        let known = plain.with_intros(finder.clone());
        assert_eq!(known.intros(&movie(), None, 600.), Ok(vec![INTRO]));
        let imdb_id = "tt1".into();
        let asked = [(StreamTarget::Movie { imdb_id }, 600.)];
        assert_eq!(*finder.0.lock().unwrap(), asked);
    }

    #[test]
    fn asks_every_addon_with_the_imdb_id_and_the_wait_of_a_slow_connection() {
        let ok = Ok(vec![stream("A", "http://127.0.0.1:1/x")]);
        let (service, provider, _) = service_with_speed(
            Some("tt0000001"),
            &["A", "B"],
            replies(&["A", "B"], ok),
            SLOW,
        );
        let report = service.for_movie(&movie()).unwrap();
        assert_eq!(report.connection, Connection::Slow);
        assert!(report.mbps.unwrap() < 15.0);
        assert_eq!(report.streams().count(), 2);
        let mut asked = provider.asked.lock().unwrap().clone();
        asked.sort_by(|a, b| a.0.cmp(&b.0));
        let movie = StreamTarget::Movie {
            imdb_id: "tt0000001".into(),
        };
        assert_eq!(
            asked,
            [
                ("A".into(), movie.clone(), Duration::from_secs(45)),
                ("B".into(), movie, Duration::from_secs(45)),
            ]
        );
    }

    #[test]
    fn an_episode_is_asked_with_the_series_imdb_id_season_and_number() {
        let (service, provider) = service(Some("tt1"), &["A"], replies(&["A"], Ok(vec![])));
        let series = Title {
            kind: TitleKind::Series,
            ..movie()
        };
        let episode = Episode {
            season: 2,
            number: 5,
            name: "E".into(),
            runtime_minutes: None,
            thumbnail: None,
            aired: true,
        };
        service.for_episode(&series, &episode).unwrap();
        assert_eq!(
            provider.asked.lock().unwrap()[0].1,
            StreamTarget::Episode {
                imdb_id: "tt19".into(),
                season: 2,
                episode: 5
            }
        );
    }

    #[test]
    fn a_fast_connection_waits_45_seconds_for_each_addon() {
        let (service, provider) = service(Some("tt1"), &["A"], replies(&["A"], Ok(vec![])));
        let report = service.for_movie(&movie()).unwrap();
        assert_eq!(report.connection, Connection::Stable);
        assert!(report.mbps.unwrap() > 15.0);
        assert_eq!(provider.asked.lock().unwrap()[0].2, Duration::from_secs(45));
    }

    #[test]
    fn the_connection_is_measured_again_for_every_movie() {
        let (service, _, probe) =
            service_with_speed(Some("tt1"), &[], FakeProvider::default(), FAST);
        service.for_movie(&movie()).unwrap();
        service.for_movie(&movie()).unwrap();
        assert_eq!(*probe.calls.lock().unwrap(), 2);
    }

    #[test]
    fn after_an_addon_times_out_the_connection_counts_as_slow() {
        let (service, provider) = service(
            Some("tt1"),
            &["A"],
            replies(&["A"], Err(StreamError::TimedOut)),
        );
        assert_eq!(
            service.for_movie(&movie()).unwrap().connection,
            Connection::Stable
        );
        assert_eq!(
            service.for_movie(&movie()).unwrap().connection,
            Connection::Slow
        );
        let waits: Vec<_> = provider.asked.lock().unwrap().iter().map(|a| a.2).collect();
        assert_eq!(waits, [Duration::from_secs(45), Duration::from_secs(45)]);
    }

    #[test]
    fn one_failing_addon_does_not_hide_the_streams_of_another() {
        let mut provider = FakeProvider::default();
        provider
            .replies
            .insert("lento".into(), (Duration::ZERO, Err(StreamError::TimedOut)));
        provider.replies.insert(
            "bueno".into(),
            (
                Duration::ZERO,
                Ok(vec![stream("bueno", "http://127.0.0.1:1/x")]),
            ),
        );
        let (service, _) = service(Some("tt1"), &["lento", "bueno"], provider);
        let report = service.for_movie(&movie()).unwrap();
        assert_eq!(report.streams().count(), 1);
        let failures: Vec<_> = report.failures().collect();
        assert_eq!(failures, [("lento", &StreamError::TimedOut)]);
    }

    #[test]
    fn addons_are_asked_in_parallel() {
        // Cada addon responde solo cuando los tres ya fueron preguntados.
        let mut provider = FakeProvider {
            meeting: Some(Default::default()),
            ..FakeProvider::default()
        };
        for name in ["A", "B", "C"] {
            provider
                .replies
                .insert(name.into(), (Duration::ZERO, Ok(vec![])));
        }
        let (service, _) = service(Some("tt1"), &["A", "B", "C"], provider);
        let report = service.for_movie(&movie()).unwrap();
        assert_eq!(report.failures().count(), 0);
    }

    fn torrent(name: &str) -> Stream {
        Stream {
            name: name.into(),
            source: StreamSource::Torrent(domain::TorrentFile {
                info_hash: "a".repeat(40),
                file_index: None,
                trackers: vec![],
            }),
            ..stream("x", "")
        }
    }

    fn one_addon(streams: Vec<Stream>) -> StreamsReport {
        StreamsReport {
            installed: 1,
            connection: Connection::Stable,
            mbps: None,
            addons: vec![AddonStreams {
                addon: "A".into(),
                result: Ok(streams),
            }],
        }
    }

    /// Los nombres de los dos grupos de una pestaña.
    fn tab(
        report: &StreamsReport,
        tab: SourceTab,
        known: &dyn Fn(&Stream) -> Option<Vec<Language>>,
    ) -> (Vec<String>, Vec<String>) {
        let read = report.read();
        let found = read.in_tab(&tab, known);
        let names = |rows: Vec<&ReadSource>| {
            rows.into_iter()
                .map(|source| source.stream.name.clone())
                .collect()
        };
        (names(found.shown), names(found.unknown))
    }

    #[test]
    fn a_language_tab_shows_its_sources_and_keeps_apart_the_unknown_ones() {
        let report = one_addon(vec![
            torrent("👤 90 English"),
            torrent("👤 80"),
            torrent("👤 70 Castellano"),
            torrent("👤 60 🇪🇸"),
            torrent("👤 50 Latino"),
            torrent("👤 45 Multi Audio 🇫🇷"),
            torrent("👤 40 Multi Audio Latino"),
            torrent("👤 0 Latino"),
            torrent("👤 0 🇪🇸"),
            torrent("👤 0"),
            torrent("👤 5"),
        ]);
        let none = |_: &Stream| None;
        let of = |language| tab(&report, SourceTab::language(language), &none);
        let unknown = ["👤 80", "👤 45 Multi Audio 🇫🇷", "👤 5", "👤 0"];
        let (shown, apart) = of(Language::SpanishLatam);
        assert_eq!(
            shown,
            [
                "👤 50 Latino",
                "👤 40 Multi Audio Latino",
                "👤 60 🇪🇸",
                "👤 0 Latino",
                "👤 0 🇪🇸",
            ]
        );
        assert_eq!(apart, unknown);
        assert_eq!(
            of(Language::SpanishSpain).0,
            ["👤 70 Castellano", "👤 60 🇪🇸", "👤 0 🇪🇸"]
        );
        // «Español» acepta las dos variantes, en el orden clásico.
        assert_eq!(
            of(Language::Spanish).0,
            [
                "👤 70 Castellano",
                "👤 60 🇪🇸",
                "👤 50 Latino",
                "👤 40 Multi Audio Latino",
                "👤 0 Latino",
                "👤 0 🇪🇸",
            ]
        );
        assert_eq!(of(Language::English).0, ["👤 90 English"]);
        // Las dos variantes son lo mismo que «español».
        let variants = SourceTab::Languages(Language::SPANISH_VARIANTS.into());
        assert_eq!(tab(&report, variants, &none), of(Language::Spanish));
        // Varios: las de cualquiera, sin apartar otras que antes.
        let two = SourceTab::language(Language::SpanishLatam).toggled(Language::English);
        assert_eq!(
            tab(&report, two, &none),
            (
                [
                    "👤 90 English",
                    "👤 50 Latino",
                    "👤 40 Multi Audio Latino",
                    "👤 60 🇪🇸",
                    "👤 0 Latino",
                    "👤 0 🇪🇸",
                ]
                .map(String::from)
                .into(),
                unknown.map(String::from).into()
            )
        );
        // «Todas»: el orden clásico entero, sin apartar ninguna.
        let (all, apart) = tab(&report, SourceTab::All, &none);
        let classic: Vec<_> = report.streams().map(|s| s.name.clone()).collect();
        assert_eq!((all, apart), (classic, Vec::new()));
    }

    #[test]
    fn what_was_checked_decides_the_tab_of_a_source() {
        let report = one_addon(vec![
            torrent("👤 9"),
            torrent("👤 8 Latino"),
            torrent("👤 7 Multi Audio"),
            torrent("👤 6 Multi Audio"),
        ]);
        let known = |stream: &Stream| match stream.name.as_str() {
            "👤 9" => Some(vec![Language::SpanishLatam]),
            "👤 8 Latino" => Some(vec![Language::English]),
            "👤 7 Multi Audio" => Some(vec![Language::English]),
            // Comprobada sin hallar idioma: sigue sin saberse.
            _ => Some(vec![]),
        };
        assert_eq!(
            tab(&report, SourceTab::language(Language::SpanishLatam), &known),
            (vec!["👤 9".into()], vec!["👤 6 Multi Audio".into()])
        );
    }

    #[test]
    fn each_language_counts_the_sources_of_its_tab() {
        let report = one_addon(vec![
            torrent("👤 9 Latino"),
            torrent("👤 8 🇪🇸"),
            torrent("👤 7 Castellano"),
            torrent("👤 6 English"),
            torrent("👤 5"),
            torrent("👤 4 🇸🇪"),
        ]);
        let none = |_: &Stream| None;
        let report = report.read();
        assert_eq!(
            report.language_counts(&none),
            [
                (Language::SpanishLatam, 2),
                (Language::SpanishSpain, 2),
                (Language::English, 1),
            ]
        );
        for (language, count) in report.language_counts(&none) {
            let shown = report.in_tab(&SourceTab::language(language), &none).shown;
            assert_eq!(shown.len(), count, "{language:?}");
        }
    }

    #[test]
    fn a_source_is_recognized_another_day_without_keeping_its_address() {
        let print = |stream: &Stream| ReadSource::new((0, 0), stream).fingerprint();
        let direct = |url: &str, text: &str| Stream {
            description: text.into(),
            ..stream("x", url)
        };
        let today = direct("https://h/clave-1/a.mkv", "Peli.1080p.mkv\n👤 45 💾 2.1 GB");
        let later = direct("https://h/clave-2/a.mkv", "Peli.1080p.mkv\n👤 7 💾 2.1 GB");
        assert_eq!(print(&today), print(&later));
        assert!(!print(&today).unwrap().contains("clave"));
        assert_ne!(
            print(&today),
            print(&direct("https://h/b", "Peli.720p.mkv"))
        );
        assert_eq!(print(&direct("https://h/b", "https://h/clave")), None);
        let named_as_address = Stream {
            addon: "https://h/clave".into(),
            ..today.clone()
        };
        assert_eq!(print(&named_as_address), None);
        let torrent = |file_index| Stream {
            source: StreamSource::Torrent(domain::TorrentFile {
                info_hash: "a".repeat(40),
                file_index,
                trackers: vec![],
            }),
            ..today.clone()
        };
        assert_ne!(print(&torrent(Some(0))), print(&torrent(Some(1))));

        let dead = Stream {
            description: "👤 0".into(),
            ..torrent(Some(2))
        };
        let offered = one_addon(vec![torrent(Some(0)), dead.clone(), later.clone()]);
        let found = |stream: &Stream| offered.recognized(&print(stream).unwrap());
        assert_eq!(found(&today), Some(&later));
        assert_eq!(found(&torrent(Some(0))), Some(&torrent(Some(0))));
        assert_eq!(found(&torrent(Some(1))), None);
        assert_eq!(found(&dead), None);

        let same_pack = |stream: &Stream, before: &Stream| {
            ReadSource::new((0, 0), stream).same_pack(&print(before).unwrap())
        };
        assert!(same_pack(&torrent(Some(1)), &torrent(Some(0))));
        assert!(!same_pack(&torrent(Some(1)), &torrent(Some(1))));
        assert!(!same_pack(&torrent(None), &torrent(Some(0))));
        assert!(!same_pack(&torrent(Some(1)), &torrent(None)));
        assert!(!same_pack(&torrent(Some(1)), &today));
        assert!(!same_pack(&today, &torrent(Some(0))));
    }

    #[test]
    fn another_episode_continues_with_the_same_torrent_or_the_same_group() {
        let file = |hash: &str, index, text: &str| Stream {
            source: StreamSource::Torrent(domain::TorrentFile {
                info_hash: hash.repeat(40),
                file_index: index,
                trackers: vec![],
            }),
            ..torrent(text)
        };
        let group = |mut stream: Stream, group: &str| {
            stream.binge_group = Some(group.into());
            stream
        };
        let next = |played: &Stream, found: &[&Stream]| {
            one_addon(found.iter().copied().cloned().collect()).continuation(played)
        };
        let played = group(file("a", Some(1), "Latino"), "g");
        let pack = file("a", Some(2), "👤 5");
        let other = group(file("b", Some(0), "👤 9 Latino"), "g");
        assert_eq!(next(&played, &[&other, &pack]), Some(pack.clone()));
        assert_eq!(next(&played, &[&pack, &pack]), Some(pack.clone()));
        assert_eq!(next(&played, &[&pack, &file("a", Some(3), "")]), None);
        assert_eq!(next(&played, &[&other]), Some(other.clone()));

        // Ni sin semillas, ni en otro idioma, ni el mismo torrent sin saber qué archivo es.
        let dead = group(file("b", Some(0), "👤 0 Latino"), "g");
        let english = group(file("b", Some(0), "👤 9 English"), "g");
        let unclear = group(file("a", None, "Latino"), "g");
        assert_eq!(next(&played, &[&dead, &english, &unclear]), None);

        let direct = |url: &str| stream("x", url);
        let grouped = group(direct("https://h/2"), "g");
        assert_eq!(
            next(&group(direct("https://h/1"), "g"), &[&grouped]),
            Some(grouped.clone())
        );
        let elsewhere = Stream {
            addon: "y".into(),
            ..grouped
        };
        assert_eq!(
            next(&group(direct("https://h/1"), "g"), &[&elsewhere]),
            None
        );
        assert_eq!(
            next(&direct("https://h/1"), &[&direct("https://h/2")]),
            None
        );
    }

    #[test]
    fn the_sources_of_every_addon_are_mixed_by_seeders() {
        let named = |name: &str, url: &str| Stream {
            name: name.into(),
            ..stream("x", url)
        };
        let addon = |name: &str, streams| AddonStreams {
            addon: name.into(),
            result: Ok(streams),
        };
        let report = StreamsReport {
            installed: 2,
            connection: Connection::Stable,
            mbps: None,
            addons: vec![
                addon(
                    "A",
                    vec![
                        torrent("sin dato 720p"),
                        torrent("👤 0 2160p"),
                        torrent("👤 5 720p"),
                        named("directa 480p", "http://127.0.0.1:1/1"),
                    ],
                ),
                addon(
                    "B",
                    vec![
                        torrent("👤 90"),
                        torrent("👤 5 1080p"),
                        torrent("sin dato 1080p"),
                        torrent("👤 5 720p b"),
                        named("directa 1080p", "http://127.0.0.1:1/2"),
                    ],
                ),
            ],
        };
        let order: Vec<_> = report.streams().map(|s| s.name.as_str()).collect();
        assert_eq!(
            order,
            [
                "directa 480p",
                "directa 1080p",
                "👤 90",
                "👤 5 1080p",
                "👤 5 720p",
                "👤 5 720p b",
                "sin dato 1080p",
                "sin dato 720p",
                "👤 0 2160p",
            ]
        );
    }

    #[test]
    fn only_addons_that_declare_streams_of_that_kind_are_asked() {
        let with = |resources: &[&str], types: &[&str]| Addon {
            resources: resources.iter().map(|s| (*s).to_owned()).collect(),
            types: types.iter().map(|s| (*s).to_owned()).collect(),
            ..addon("x")
        };
        let films = with(&["catalog", "stream"], &["movie"]);
        assert!(offers_streams(&films, TitleKind::Movie));
        assert!(!offers_streams(&films, TitleKind::Series));
        assert!(!offers_streams(
            &with(&["catalog", "subtitles"], &["movie"]),
            TitleKind::Movie
        ));
        // Instalado antes de guardar recursos y tipos.
        assert!(offers_streams(&with(&[], &[]), TitleKind::Series));
    }

    #[test]
    fn an_addon_without_streams_is_not_asked_but_still_counts_as_installed() {
        let provider = Arc::new(FakeProvider::default());
        let catalogue = Addon {
            resources: vec!["catalog".into()],
            ..addon("catalogo")
        };
        let service = ListStreams::new(
            Arc::new(FakeMetadata(None)),
            Arc::new(FakeStore(vec![catalogue])),
            provider.clone(),
            Arc::new(ConnectionMonitor::new(Arc::new(FixedProbe {
                ms: FAST,
                calls: Mutex::new(0),
            }))),
        );
        // Ni siquiera hace falta el id de IMDb.
        let report = service.for_movie(&movie()).unwrap();
        assert_eq!((report.installed, report.addons.len()), (1, 0));
        assert!(provider.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn no_addons_gives_an_empty_report() {
        let (service, _) = service(None, &[], FakeProvider::default());
        let report = service.for_movie(&movie()).unwrap();
        assert!(report.addons.is_empty());
    }

    #[test]
    fn a_movie_without_imdb_id_is_not_sent_to_addons() {
        let (service, provider) = service(None, &["A"], FakeProvider::default());
        assert_eq!(service.for_movie(&movie()), Err(StreamsError::NoImdbId));
        assert!(provider.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_subtitle_is_downloaded_with_the_wait_of_the_connection() {
        let (service, _) = service(Some("tt1"), &[], FakeProvider::default());
        let subtitle = Subtitle {
            url: "http://127.0.0.1:1/a.srt".into(),
            lang: "spa".into(),
        };
        assert_eq!(
            service.subtitle(&subtitle, Connection::Slow).unwrap(),
            "http://127.0.0.1:1/a.srt|45"
        );
    }
}
