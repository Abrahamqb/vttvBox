//! Búsqueda de títulos, que descarta las respuestas de consultas ya reemplazadas (HU-22).

use crate::MetadataError;
use domain::Title;
use std::sync::Arc;

/// Qué tipo de títulos se busca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchFilter {
    /// Películas y series.
    All,
    /// Solo películas.
    Movies,
    /// Solo series.
    Series,
}

/// Error de la búsqueda.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SearchError {
    /// No hay conexión con el proveedor.
    #[error("sin conexión con el proveedor de metadatos")]
    Offline,
    /// Otro error del proveedor.
    #[error(transparent)]
    Provider(#[from] MetadataError),
}

/// Lo que da una búsqueda.
#[derive(Debug, PartialEq, Eq)]
pub enum SearchResult {
    /// No había texto que buscar; no se consultó al proveedor.
    EmptyQuery,
    /// Títulos encontrados, que pueden ser ninguno.
    Matches(Vec<Title>),
}

/// Puerto de búsqueda de títulos. Solo recibe el texto buscado y el filtro.
pub trait SearchProvider: Send + Sync {
    /// Títulos que coinciden con `query`.
    ///
    /// # Errors
    ///
    /// [`SearchError::Offline`] sin conexión y [`SearchError::Provider`] con cualquier otro fallo
    /// del proveedor.
    fn search(&self, query: &str, filter: SearchFilter) -> Result<Vec<Title>, SearchError>;
}

/// Una instancia por pantalla de búsqueda (HU-22).
pub struct SearchTitles {
    provider: Arc<dyn SearchProvider>,
    current: Arc<()>,
}

impl SearchTitles {
    /// Crea la búsqueda sobre `provider`.
    pub fn new(provider: Arc<dyn SearchProvider>) -> Self {
        Self {
            provider,
            current: Arc::new(()),
        }
    }

    /// Registra la consulta en orden de entrada, antes de lanzarla en segundo plano.
    /// Borrar el texto también invalida la petición anterior.
    pub fn start(&mut self, query: &str, filter: SearchFilter) -> SearchRequest {
        self.current = Arc::new(());
        SearchRequest {
            provider: self.provider.clone(),
            token: self.current.clone(),
            query: query.trim().to_owned(),
            filter,
        }
    }

    /// Comprueba la vigencia al aplicar la respuesta, de vuelta en el hilo de la interfaz.
    pub fn accept(&self, response: SearchResponse) -> Option<Result<SearchResult, SearchError>> {
        Arc::ptr_eq(&self.current, &response.token).then_some(response.result)
    }
}

/// Consulta lista para ejecutarse en segundo plano.
pub struct SearchRequest {
    provider: Arc<dyn SearchProvider>,
    token: Arc<()>,
    query: String,
    filter: SearchFilter,
}

impl SearchRequest {
    /// Ejecuta la petición bloqueante en segundo plano.
    pub fn run(self) -> SearchResponse {
        let result = if self.query.is_empty() {
            Ok(SearchResult::EmptyQuery)
        } else {
            self.provider
                .search(&self.query, self.filter)
                .map(SearchResult::Matches)
        };
        SearchResponse {
            token: self.token,
            result,
        }
    }
}

/// Respuesta de una consulta. Se entrega a [`SearchTitles::accept`], que la descarta si ya hay otra
/// posterior.
pub struct SearchResponse {
    token: Arc<()>,
    result: Result<SearchResult, SearchError>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Barrier, Mutex};

    #[derive(Default)]
    struct RecordingProvider(Mutex<Vec<(String, SearchFilter)>>);

    impl SearchProvider for RecordingProvider {
        fn search(&self, query: &str, filter: SearchFilter) -> Result<Vec<Title>, SearchError> {
            self.0.lock().unwrap().push((query.to_owned(), filter));
            Ok(vec![])
        }
    }

    #[test]
    fn blank_input_skips_provider_and_invalidates_completed_response() {
        let provider = Arc::new(RecordingProvider::default());
        let mut search = SearchTitles::new(provider.clone());
        let completed = search.start("Anterior", SearchFilter::All).run();
        for query in ["", "  \t\n", "\u{2003}"] {
            let response = search.start(query, SearchFilter::All).run();
            assert_eq!(search.accept(response), Some(Ok(SearchResult::EmptyQuery)));
        }
        assert_eq!(search.accept(completed), None);
        assert_eq!(
            *provider.0.lock().unwrap(),
            [("Anterior".into(), SearchFilter::All)]
        );
    }

    #[test]
    fn search_trims_text_and_passes_each_filter_to_the_provider() {
        let provider = Arc::new(RecordingProvider::default());
        let mut search = SearchTitles::new(provider.clone());
        let filters = [
            SearchFilter::All,
            SearchFilter::Movies,
            SearchFilter::Series,
        ];
        for filter in filters {
            let response = search.start("  Acción & aventura  ", filter).run();
            assert_eq!(
                search.accept(response),
                Some(Ok(SearchResult::Matches(vec![])))
            );
        }
        assert_eq!(
            *provider.0.lock().unwrap(),
            filters.map(|filter| ("Acción & aventura".into(), filter))
        );
    }

    struct DelayedProvider {
        started: Barrier,
        finish: Barrier,
    }

    impl SearchProvider for DelayedProvider {
        fn search(&self, query: &str, _: SearchFilter) -> Result<Vec<Title>, SearchError> {
            if query == "Anterior" {
                self.started.wait();
                self.finish.wait();
                return Err(SearchError::Offline);
            }
            Ok(vec![])
        }
    }

    #[test]
    fn old_response_arriving_after_the_current_one_is_rejected() {
        let provider = Arc::new(DelayedProvider {
            started: Barrier::new(2),
            finish: Barrier::new(2),
        });
        let mut search = SearchTitles::new(provider.clone());
        let old = search.start("Anterior", SearchFilter::All);
        let worker = std::thread::spawn(|| old.run());
        provider.started.wait();
        let latest = search.start("Actual", SearchFilter::Movies).run();
        let accepted = search.accept(latest);
        provider.finish.wait();
        let outdated = search.accept(worker.join().unwrap());
        assert_eq!(accepted, Some(Ok(SearchResult::Matches(vec![]))));
        assert_eq!(outdated, None);
    }
}
