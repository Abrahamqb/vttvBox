//! Lo que se añade a una ficha después de pintarla, cuando el proveedor no lo trae (AD-82).

use crate::{BrowseCatalog, MetadataError, browse::has_card_metadata};
use domain::{Title, TitleDetails, TitleKind};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Relacionados que se piden como máximo para una ficha.
pub const MAX_RELATED: usize = 12;

pub trait RelatedProvider: Send + Sync {
    /// Títulos relacionados con `details`, los más cercanos primero.
    fn related(&self, details: &TitleDetails) -> Result<Vec<Title>, MetadataError>;
}

pub(crate) struct Related {
    provider: Arc<dyn RelatedProvider>,
    /// Lo ya calculado en esta sesión. Un fallo no se guarda.
    known: Mutex<HashMap<(TitleKind, u64), Vec<Title>>>,
}

impl BrowseCatalog {
    /// Calcula con `provider` los relacionados de cada ficha.
    pub fn with_related(mut self, provider: Arc<dyn RelatedProvider>) -> Self {
        self.related = Some(Arc::new(Related {
            provider,
            known: Mutex::default(),
        }));
        self
    }

    pub fn suggests_related(&self) -> bool {
        self.related.is_some()
    }

    /// Relacionados con tarjeta completa, sin el propio título ni repetidos.
    pub fn related(&self, details: &TitleDetails) -> Result<Vec<Title>, MetadataError> {
        let Some(related) = &self.related else {
            return Ok(Vec::new());
        };
        let key = (details.title.kind, details.title.id);
        let known = || related.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(titles) = known().get(&key) {
            return Ok(titles.clone());
        }
        let mut seen = vec![details.title.id];
        let mut titles = related.provider.related(details)?;
        titles.retain(|title| {
            let new = has_card_metadata(title) && !seen.contains(&title.id);
            seen.push(title.id);
            new
        });
        titles.truncate(MAX_RELATED);
        known().insert(key, titles.clone());
        Ok(titles)
    }
}

/// Nombre sin mayúsculas, acentos ni espacios de más, para reconocer a una persona.
// shortcut: cubre las letras latinas; otros alfabetos se comparan tal cual.
pub fn fold_name(name: &str) -> String {
    let words: Vec<_> = name.split_whitespace().collect();
    words
        .join(" ")
        .to_lowercase()
        .chars()
        // Acentos sueltos, como los de un texto descompuesto.
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'ď' | 'đ' => 'd',
            'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ğ' => 'g',
            'í' | 'ì' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => 'i',
            'ĺ' | 'ľ' | 'ł' => 'l',
            'ñ' | 'ń' | 'ň' => 'n',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' | 'ő' => 'o',
            'ŕ' | 'ř' => 'r',
            'ś' | 'š' | 'ş' | 'ș' => 's',
            'ť' | 'ţ' | 'ț' => 't',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            '’' => '\'',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MetadataProvider;
    use domain::Episode;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Unused;

    impl MetadataProvider for Unused {
        fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
            Ok(vec![])
        }
        fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(vec![])
        }
        fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
            Ok(None)
        }
        fn details(&self, _: TitleKind, _: u64) -> Result<TitleDetails, MetadataError> {
            Err(MetadataError::Unauthorized)
        }
        fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
            Ok(vec![])
        }
    }

    /// Falla la primera vez y después repite el propio título, uno sin portada y 20 más.
    struct Suggests(AtomicUsize);

    impl RelatedProvider for Suggests {
        fn related(&self, details: &TitleDetails) -> Result<Vec<Title>, MetadataError> {
            if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err(MetadataError::Unavailable("prueba".into()));
            }
            let other = |id| Title {
                id,
                ..details.title.clone()
            };
            let mut titles = vec![details.title.clone(), other(2), other(2)];
            titles.push(Title {
                poster: None,
                ..other(3)
            });
            titles.extend((4..24).map(other));
            Ok(titles)
        }
    }

    #[test]
    fn related_titles_are_filtered_capped_and_remembered_but_failures_are_not() {
        let details = TitleDetails {
            title: Title {
                id: 1,
                kind: TitleKind::Movie,
                name: "Título".into(),
                year: None,
                synopsis: "Sinopsis".into(),
                poster: Some("p".into()),
            },
            backdrop: None,
            genres: vec![],
            runtime_minutes: None,
            directors: vec![],
            cast: vec![],
            recommendations: vec![],
            season_count: None,
            seasons: vec![],
        };
        let asked = Arc::new(Suggests(AtomicUsize::new(0)));
        let catalog = BrowseCatalog::new(Arc::new(Unused)).with_related(asked.clone());
        assert!(catalog.related(&details).is_err());

        let ids: Vec<u64> = catalog
            .related(&details)
            .unwrap()
            .iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids.len(), MAX_RELATED);
        assert_eq!(&ids[..3], &[2, 4, 5]);
        assert_eq!(
            catalog.clone().related(&details).unwrap().len(),
            MAX_RELATED
        );
        assert_eq!(asked.0.load(Ordering::SeqCst), 2);
        assert!(!BrowseCatalog::new(Arc::new(Unused)).suggests_related());
    }

    #[test]
    fn names_are_compared_without_case_accents_or_extra_spaces() {
        assert_eq!(fold_name(" Timothée  CHALAMET "), "timothee chalamet");
        assert_eq!(fold_name("Timothe\u{301}e Chalamet"), "timothee chalamet");
        assert_eq!(fold_name("Stellan Skarsgård"), "stellan skarsgard");
        assert_ne!(fold_name("Chris Evans"), fold_name("Chris Evan"));
    }
}
