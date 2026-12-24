//! Lo que se añade a una ficha después de pintarla, cuando el proveedor no lo trae (AD-82).

use crate::{BrowseCatalog, MetadataError, browse::has_card_metadata};
use domain::{CastMember, Title, TitleDetails, TitleKind};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

/// Relacionados que se piden como máximo para una ficha.
pub const MAX_RELATED: usize = 12;

/// Persona del reparto según la fuente de fotos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Performer {
    /// Nombre de la persona.
    pub name: String,
    /// Archivo de su foto, si tiene.
    pub file: Option<String>,
    /// Cuanto mayor, más conocida; ordena a quienes completan el reparto.
    pub prominence: u32,
}

/// Lo que hay que decir junto a una foto libre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoCredit {
    /// Quién hizo la foto.
    pub author: String,
    /// Nombre de la licencia.
    pub license: String,
    /// Dirección del texto de la licencia.
    pub license_url: String,
    /// Página de la foto original.
    pub source_url: String,
}

/// Foto de una persona del reparto, sin descargar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portrait {
    /// Dirección de la imagen.
    pub url: String,
    /// Lo que hay que decir junto a ella.
    pub credit: PhotoCredit,
}

/// Puerto de la fuente de fotos del reparto (HU-48).
pub trait PortraitProvider: Send + Sync {
    /// Reparto del título con identificador de IMDb `imdb`.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar la fuente o su respuesta no se entiende.
    fn performers(&self, imdb: &str) -> Result<Vec<Performer>, MetadataError>;
    /// Una respuesta por archivo, en su orden: `None` si no se puede mostrar.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar la fuente o su respuesta no se entiende.
    fn portraits(&self, files: &[String]) -> Result<Vec<Option<Portrait>>, MetadataError>;
    /// Bytes de `Portrait::url`.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar la fuente o su respuesta no se entiende.
    fn photo(&self, url: &str) -> Result<Vec<u8>, MetadataError>;
}

/// Una foto que se va a mostrar, ya descargada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastPhoto {
    /// Nombre de la persona.
    pub name: String,
    /// La misma dirección que `CastMember::portrait`.
    pub url: String,
    /// Contenido de la imagen.
    pub bytes: Vec<u8>,
    /// Lo que hay que decir junto a ella.
    pub credit: PhotoCredit,
}

/// El reparto con fotos que sustituye al de la ficha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastPhotos {
    /// Reparto completo, con `portrait` en quien tiene foto.
    pub cast: Vec<CastMember>,
    /// Las fotos de ese reparto.
    pub photos: Vec<CastPhoto>,
}

/// Candidatos de más por si a alguno no se le puede mostrar la foto.
const SPARE: usize = 6;

/// Fuente de fotos y los repartos ya resueltos en esta sesión, por título. Un reparto con alguna
/// descarga fallida no se guarda.
pub(crate) struct Portraits {
    provider: Arc<dyn PortraitProvider>,
    known: Mutex<HashMap<(TitleKind, u64), CastPhotos>>,
}

/// Puerto que busca títulos relacionados cuando el proveedor de metadatos no los da (HU-47).
pub trait RelatedProvider: Send + Sync {
    /// Títulos relacionados con `details`, los más cercanos primero.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar la fuente o su respuesta no se entiende.
    fn related(&self, details: &TitleDetails) -> Result<Vec<Title>, MetadataError>;
}

/// Buscador de relacionados y lo que ya encontró.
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

    /// Pone foto al reparto de cada ficha con lo que dé `provider`.
    pub fn with_portraits(mut self, provider: Arc<dyn PortraitProvider>) -> Self {
        self.portraits = Some(Arc::new(Portraits {
            provider,
            known: Mutex::default(),
        }));
        self
    }

    /// Si hay una fuente de fotos aparte de la del proveedor.
    pub fn shows_portraits(&self) -> bool {
        self.portraits.is_some()
    }

    /// El reparto de `details`, primero y en su orden, completado hasta `max` con quien tenga
    /// foto. `None` si no hay fuente de fotos o no conoce el título.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede identificar el título o consultar la fuente de fotos.
    pub fn cast_photos(
        &self,
        details: &TitleDetails,
        max: usize,
    ) -> Result<Option<CastPhotos>, MetadataError> {
        let Some(portraits) = &self.portraits else {
            return Ok(None);
        };
        let key = (details.title.kind, details.title.id);
        let known = || {
            portraits
                .known
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        if let Some(found) = known().get(&key) {
            return Ok(Some(found.clone()));
        }
        let Some(imdb) = self.provider.imdb_id(key.0, key.1)? else {
            return Ok(None);
        };
        let (found, whole) = gather(portraits.provider.as_ref(), &imdb, &details.cast, max)?;
        if whole {
            known().insert(key, found.clone());
        }
        Ok(Some(found))
    }

    /// Si los relacionados los busca la aplicación en vez del proveedor.
    pub fn suggests_related(&self) -> bool {
        self.related.is_some()
    }

    /// Relacionados con tarjeta completa, sin el propio título ni repetidos.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar la fuente o su respuesta no se entiende.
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

/// Mezcla el reparto de la ficha con el de la fuente de fotos. El `bool` dice si no falló
/// ninguna descarga.
fn gather(
    provider: &dyn PortraitProvider,
    imdb: &str,
    listed: &[CastMember],
    max: usize,
) -> Result<(CastPhotos, bool), MetadataError> {
    let people = provider.performers(imdb)?;
    let mut namesakes = HashMap::<String, Vec<&Performer>>::new();
    for person in &people {
        namesakes
            .entry(fold_name(&person.name))
            .or_default()
            .push(person);
    }
    // Solo vale una coincidencia sin dudas: dos personas con el mismo nombre no dan foto.
    let matched: Vec<Option<&String>> = listed
        .iter()
        .take(max)
        .map(
            |member| match namesakes.get(&fold_name(&member.name))?[..] {
                [person] => person.file.as_ref(),
                _ => None,
            },
        )
        .collect();
    let named: HashSet<_> = listed.iter().map(|m| fold_name(&m.name)).collect();
    let mut others: Vec<(&Performer, &String)> = namesakes
        .iter()
        .filter(|(name, same)| same.len() == 1 && !named.contains(*name))
        .filter_map(|(_, same)| Some((same[0], same[0].file.as_ref()?)))
        .collect();
    others.sort_by(|(a, _), (b, _)| (b.prominence, &a.name).cmp(&(a.prominence, &b.name)));
    let room = max.saturating_sub(listed.len());
    others.truncate(if room == 0 { 0 } else { room + SPARE });

    let files: Vec<String> = matched
        .iter()
        .flatten()
        .copied()
        .chain(others.iter().map(|(_, file)| *file))
        .cloned()
        .collect();
    let mut found = CastPhotos {
        cast: listed.to_vec(),
        photos: Vec::new(),
    };
    if files.is_empty() {
        return Ok((found, true));
    }
    let portraits: HashMap<&String, Portrait> = files
        .iter()
        .zip(provider.portraits(&files)?)
        .filter_map(|(file, portrait)| Some((file, portrait?)))
        .collect();
    let mut whole = true;
    // De una en una: Wikimedia pide pocas descargas a la vez.
    let mut download = |name: &str, file: &String| {
        let portrait = portraits.get(file)?;
        match provider.photo(&portrait.url) {
            Ok(bytes) => Some(CastPhoto {
                name: name.to_owned(),
                url: portrait.url.clone(),
                bytes,
                credit: portrait.credit.clone(),
            }),
            Err(_) => {
                whole = false;
                None
            }
        }
    };
    for (member, file) in found.cast.iter_mut().zip(matched) {
        if let Some(photo) = file.and_then(|file| download(&member.name, file)) {
            member.portrait = Some(photo.url.clone());
            found.photos.push(photo);
        }
    }
    for (person, file) in others {
        if found.cast.len() >= max {
            break;
        }
        if let Some(photo) = download(&person.name, file) {
            found.cast.push(CastMember {
                name: person.name.clone(),
                character: None,
                portrait: Some(photo.url.clone()),
            });
            found.photos.push(photo);
        }
    }
    Ok((found, whole))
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

    /// Reparto fijo; los archivos `sin-licencia` no se muestran y `roto` no se descarga.
    #[derive(Default)]
    struct Photos(AtomicUsize);

    fn performer(name: &str, file: Option<&str>, prominence: u32) -> Performer {
        Performer {
            name: name.into(),
            file: file.map(Into::into),
            prominence,
        }
    }

    impl PortraitProvider for Photos {
        fn performers(&self, imdb: &str) -> Result<Vec<Performer>, MetadataError> {
            assert_eq!(imdb, "tt0000001");
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(vec![
                performer("TIMOTHEE CHALAMET", Some("t"), 1),
                performer("Ana Doble", Some("a1"), 9),
                performer("Ana Doble", Some("a2"), 9),
                performer("Sin Foto", None, 9),
                performer("Poco Conocida", Some("p"), 2),
                performer("Muy Conocida", Some("m"), 50),
                performer("Sin Licencia", Some("sin-licencia"), 60),
                performer("Otra Más", Some("o"), 3),
            ])
        }
        fn portraits(&self, files: &[String]) -> Result<Vec<Option<Portrait>>, MetadataError> {
            Ok(files
                .iter()
                .map(|file| {
                    (file != "sin-licencia").then(|| Portrait {
                        url: format!("url/{file}"),
                        credit: PhotoCredit {
                            author: "Autora".into(),
                            license: "CC BY 4.0".into(),
                            license_url: "https://creativecommons.org/licenses/by/4.0".into(),
                            source_url: "https://commons.wikimedia.org/wiki/File:x".into(),
                        },
                    })
                })
                .collect())
        }
        fn photo(&self, url: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(url.as_bytes().to_vec())
        }
    }

    struct Indexed;

    impl MetadataProvider for Indexed {
        fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
            Ok(vec![])
        }
        fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(vec![])
        }
        fn imdb_id(&self, _: TitleKind, id: u64) -> Result<Option<String>, MetadataError> {
            Ok((id == 1).then(|| "tt0000001".into()))
        }
        fn details(&self, _: TitleKind, _: u64) -> Result<TitleDetails, MetadataError> {
            Err(MetadataError::Unauthorized)
        }
        fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
            Ok(vec![])
        }
    }

    fn member(name: &str) -> CastMember {
        CastMember {
            name: name.into(),
            character: None,
            portrait: None,
        }
    }

    #[test]
    fn listed_names_keep_their_order_and_only_clear_matches_get_a_photo() {
        let details = TitleDetails {
            cast: vec![
                member("Timothée Chalamet"),
                member("Ana Doble"),
                member("No Está"),
            ],
            ..sheet(1)
        };
        let source = Arc::new(Photos::default());
        let catalog = BrowseCatalog::new(Arc::new(Indexed)).with_portraits(source.clone());

        let found = catalog.cast_photos(&details, 6).unwrap().unwrap();

        let cast: Vec<_> = found
            .cast
            .iter()
            .map(|m| (m.name.as_str(), m.portrait.as_deref()))
            .collect();
        assert_eq!(
            cast,
            [
                ("Timothée Chalamet", Some("url/t")),
                ("Ana Doble", None),
                ("No Está", None),
                ("Muy Conocida", Some("url/m")),
                ("Otra Más", Some("url/o")),
                ("Poco Conocida", Some("url/p")),
            ]
        );
        assert_eq!(found.photos.len(), 4);
        assert_eq!(found.photos[0].bytes, b"url/t");
        // La segunda vez sale de la memoria, y sin fuente o sin identidad no hay nada.
        assert_eq!(catalog.cast_photos(&details, 6).unwrap(), Some(found));
        assert_eq!(source.0.load(Ordering::SeqCst), 1);
        assert_eq!(catalog.cast_photos(&sheet(2), 6).unwrap(), None);
        let plain = BrowseCatalog::new(Arc::new(Indexed));
        assert!(!plain.shows_portraits());
        assert_eq!(plain.cast_photos(&details, 6).unwrap(), None);
    }

    fn sheet(id: u64) -> TitleDetails {
        TitleDetails {
            title: Title {
                original_language: None,
                id,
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
        }
    }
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
        let details = sheet(1);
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
