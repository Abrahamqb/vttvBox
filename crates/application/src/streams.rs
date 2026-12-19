//! Streams de una película (HU-03): puerto de los addons y caso de uso.

use crate::{AddonError, AddonStore, MetadataError, MetadataProvider};
use domain::{Addon, Stream, Title};
use std::sync::Arc;
use std::time::Duration;

/// Calidad de la conexión, de la que depende cuánto se espera a un addon (RNF-04.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Connection {
    /// Más de 15 Mbps y sin caídas.
    #[default]
    Stable,
    /// 15 Mbps o menos, o con caídas.
    Slow,
}

impl Connection {
    /// Espera máxima a un addon, reintentos incluidos. Con conexión lenta se toma el
    /// punto medio del rango de RNF-04.1 (de 30 a 60 s).
    pub const fn addon_wait(self) -> Duration {
        match self {
            Self::Stable => Duration::from_secs(10),
            Self::Slow => Duration::from_secs(45),
        }
    }
}

/// Error al pedir streams a un addon, sin detalles del adaptador concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StreamError {
    #[error("no respondió a tiempo")]
    TimedOut,
    #[error("no se pudo contactar: {0}")]
    Unavailable(String),
    #[error("respuesta inválida: {0}")]
    InvalidResponse(String),
}

/// Puerto del protocolo de addons para el recurso `stream` (AD-23).
pub trait StreamProvider: Send + Sync {
    /// Streams reproducibles de la película `imdb_id` en `addon`. Espera como máximo `wait`.
    fn streams(
        &self,
        addon: &Addon,
        imdb_id: &str,
        wait: Duration,
    ) -> Result<Vec<Stream>, StreamError>;
}

/// Error de `ListStreams`: lo que impide consultar a los addons. El fallo de un addon
/// concreto va en `StreamsReport`, no aquí.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StreamsError {
    #[error("la película no tiene identificador de IMDb, así que los addons no la reconocen")]
    NoImdbId,
    #[error("no se pudo obtener el identificador de la película: {0}")]
    Metadata(#[from] MetadataError),
    #[error(transparent)]
    Addons(#[from] AddonError),
}

/// Resultado de un addon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonStreams {
    pub addon: String,
    pub result: Result<Vec<Stream>, StreamError>,
}

/// Resultado de consultar a todos los addons instalados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamsReport {
    pub addons: Vec<AddonStreams>,
}

impl StreamsReport {
    /// Todos los streams, en el orden de los addons.
    pub fn streams(&self) -> impl Iterator<Item = &Stream> {
        self.addons
            .iter()
            .filter_map(|a| a.result.as_ref().ok())
            .flatten()
    }

    /// Addons que fallaron y por qué.
    pub fn failures(&self) -> impl Iterator<Item = (&str, &StreamError)> {
        self.addons
            .iter()
            .filter_map(|a| a.result.as_ref().err().map(|e| (a.addon.as_str(), e)))
    }
}

/// Caso de uso de HU-03: pedir a cada addon instalado los streams de una película.
#[derive(Clone)]
pub struct ListStreams {
    metadata: Arc<dyn MetadataProvider>,
    addons: Arc<dyn AddonStore>,
    provider: Arc<dyn StreamProvider>,
}

impl ListStreams {
    pub fn new(
        metadata: Arc<dyn MetadataProvider>,
        addons: Arc<dyn AddonStore>,
        provider: Arc<dyn StreamProvider>,
    ) -> Self {
        Self {
            metadata,
            addons,
            provider,
        }
    }

    /// Consulta a todos los addons a la vez, para que uno lento no sume su espera a la de
    /// los demás, y no deja que el fallo de uno oculte los streams de otro.
    pub fn for_movie(
        &self,
        movie: &Title,
        connection: Connection,
    ) -> Result<StreamsReport, StreamsError> {
        let imdb_id = self
            .metadata
            .imdb_id(movie.id)?
            .ok_or(StreamsError::NoImdbId)?;
        let addons = self.addons.list()?;
        let wait = connection.addon_wait();
        let results = std::thread::scope(|scope| {
            let jobs: Vec<_> = addons
                .iter()
                .map(|addon| scope.spawn(|| self.provider.streams(addon, &imdb_id, wait)))
                .collect();
            jobs.into_iter()
                .map(|job| {
                    job.join().unwrap_or_else(|_| {
                        Err(StreamError::Unavailable("falló la consulta".into()))
                    })
                })
                .collect::<Vec<_>>()
        });
        Ok(StreamsReport {
            addons: addons
                .into_iter()
                .zip(results)
                .map(|(addon, result)| AddonStreams {
                    addon: addon.name,
                    result,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::TitleKind;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::Instant;

    struct FakeMetadata(Option<String>);

    impl MetadataProvider for FakeMetadata {
        fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
            Ok(vec![])
        }
        fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(vec![])
        }
        fn imdb_id(&self, _: u64) -> Result<Option<String>, MetadataError> {
            Ok(self.0.clone())
        }
    }

    struct FakeStore(Vec<Addon>);

    impl AddonStore for FakeStore {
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
        asked: Mutex<Vec<(String, String, Duration)>>,
    }

    impl StreamProvider for FakeProvider {
        fn streams(
            &self,
            addon: &Addon,
            imdb_id: &str,
            wait: Duration,
        ) -> Result<Vec<Stream>, StreamError> {
            self.asked
                .lock()
                .unwrap()
                .push((addon.name.clone(), imdb_id.into(), wait));
            let (delay, reply) = self.replies[&addon.name].clone();
            std::thread::sleep(delay);
            reply
        }
    }

    fn addon(name: &str) -> Addon {
        Addon {
            manifest_url: format!("http://127.0.0.1:1/{name}/manifest.json"),
            name: name.into(),
        }
    }

    fn stream(addon: &str, url: &str) -> Stream {
        Stream {
            addon: addon.into(),
            name: "HLS".into(),
            description: String::new(),
            url: url.into(),
        }
    }

    fn movie() -> Title {
        Title {
            id: 7,
            kind: TitleKind::Movie,
            name: "Película".into(),
            year: None,
            synopsis: "s".into(),
            poster: None,
        }
    }

    fn service(
        imdb: Option<&str>,
        addons: &[&str],
        provider: FakeProvider,
    ) -> (ListStreams, Arc<FakeProvider>) {
        let provider = Arc::new(provider);
        let service = ListStreams::new(
            Arc::new(FakeMetadata(imdb.map(Into::into))),
            Arc::new(FakeStore(addons.iter().map(|n| addon(n)).collect())),
            provider.clone(),
        );
        (service, provider)
    }

    #[test]
    fn asks_every_addon_with_the_imdb_id_and_the_connection_wait() {
        let mut provider = FakeProvider::default();
        for name in ["A", "B"] {
            provider.replies.insert(
                name.into(),
                (
                    Duration::ZERO,
                    Ok(vec![stream(name, "http://127.0.0.1:1/x")]),
                ),
            );
        }
        let (service, provider) = service(Some("tt0000001"), &["A", "B"], provider);
        let report = service.for_movie(&movie(), Connection::Slow).unwrap();
        assert_eq!(report.streams().count(), 2);
        let mut asked = provider.asked.lock().unwrap().clone();
        asked.sort();
        assert_eq!(
            asked,
            [
                ("A".into(), "tt0000001".into(), Duration::from_secs(45)),
                ("B".into(), "tt0000001".into(), Duration::from_secs(45)),
            ]
        );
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
        let report = service.for_movie(&movie(), Connection::Stable).unwrap();
        assert_eq!(report.streams().count(), 1);
        let failures: Vec<_> = report.failures().collect();
        assert_eq!(failures, [("lento", &StreamError::TimedOut)]);
    }

    #[test]
    fn addons_are_asked_in_parallel() {
        let mut provider = FakeProvider::default();
        for name in ["A", "B", "C"] {
            provider
                .replies
                .insert(name.into(), (Duration::from_millis(300), Ok(vec![])));
        }
        let (service, _) = service(Some("tt1"), &["A", "B", "C"], provider);
        let started = Instant::now();
        service.for_movie(&movie(), Connection::Stable).unwrap();
        assert!(started.elapsed() < Duration::from_millis(800));
    }

    #[test]
    fn no_addons_gives_an_empty_report() {
        let (service, _) = service(Some("tt1"), &[], FakeProvider::default());
        let report = service.for_movie(&movie(), Connection::Stable).unwrap();
        assert!(report.addons.is_empty());
    }

    #[test]
    fn a_movie_without_imdb_id_is_not_sent_to_addons() {
        let (service, provider) = service(None, &["A"], FakeProvider::default());
        assert_eq!(
            service.for_movie(&movie(), Connection::Stable),
            Err(StreamsError::NoImdbId)
        );
        assert!(provider.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn waits_follow_rnf_04_1() {
        assert_eq!(Connection::Stable.addon_wait(), Duration::from_secs(10));
        let slow = Connection::Slow.addon_wait();
        assert!((Duration::from_secs(30)..=Duration::from_secs(60)).contains(&slow));
    }
}
