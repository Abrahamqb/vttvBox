//! Último Inicio de un proveedor, en un archivo JSON (AD-112).

use crate::images::MAX_AGE;
use application::{Catalog, HomeCache, SavedHome};
use domain::{Language, Title, TitleDetails, TitleKind};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;
use std::{fs, io};

/// La fecha de modificación del archivo es la de descarga de todo lo que contiene.
pub struct DiskHome {
    path: PathBuf,
    /// Dos guardados a la vez usarían el mismo archivo temporal.
    writing: Mutex<()>,
}

#[derive(Serialize, Deserialize)]
struct HomeRow {
    movies: Vec<TitleRow>,
    series: Vec<TitleRow>,
    art: Vec<ArtRow>,
}

#[derive(Serialize, Deserialize)]
struct TitleRow {
    id: u64,
    series: bool,
    name: String,
    year: Option<u16>,
    synopsis: String,
    poster: Option<String>,
    language: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct ArtRow {
    title: TitleRow,
    backdrop: Option<String>,
    genres: Vec<String>,
    runtime_minutes: Option<u16>,
}

impl DiskHome {
    /// Usa el archivo `path`. No lo crea ni lo lee hasta que haga falta.
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::default(),
        }
    }

    fn write(&self, home: &SavedHome) -> io::Result<()> {
        let rows = |titles: &[Title]| titles.iter().map(title_row).collect();
        let bytes = serde_json::to_vec(&HomeRow {
            movies: rows(&home.popular.movies),
            series: rows(&home.popular.series),
            art: home.art.iter().map(art_row).collect(),
        })?;
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        // Se escribe aparte y se renombra: un cierre a medias no deja un archivo cortado.
        let partial = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&partial, bytes)?;
        fs::rename(&partial, &self.path)
    }
}

impl HomeCache for DiskHome {
    fn get(&self) -> Option<SavedHome> {
        let saved = fs::metadata(&self.path).and_then(|m| m.modified()).ok()?;
        if SystemTime::now()
            .duration_since(saved)
            .is_ok_and(|age| age > MAX_AGE)
        {
            let _ = fs::remove_file(&self.path);
            return None;
        }
        // Un archivo dañado o de otra versión es como no tener ninguno: se reescribe.
        let home: HomeRow = serde_json::from_slice(&fs::read(&self.path).ok()?).ok()?;
        let titles = |rows: Vec<TitleRow>| rows.into_iter().map(title).collect();
        Some(SavedHome {
            popular: Catalog {
                movies: titles(home.movies),
                series: titles(home.series),
            },
            art: home.art.into_iter().map(art).collect(),
        })
    }

    fn put(&self, home: &SavedHome) {
        // Sin poder guardar, la próxima apertura espera a la red.
        let _ = self.write(home);
    }
}

fn title_row(title: &Title) -> TitleRow {
    TitleRow {
        id: title.id,
        series: title.kind == TitleKind::Series,
        name: title.name.clone(),
        year: title.year,
        synopsis: title.synopsis.clone(),
        poster: title.poster.clone(),
        language: title.original_language.map(|l| l.code().to_owned()),
    }
}

fn title(row: TitleRow) -> Title {
    Title {
        id: row.id,
        kind: if row.series {
            TitleKind::Series
        } else {
            TitleKind::Movie
        },
        name: row.name,
        year: row.year,
        synopsis: row.synopsis,
        poster: row.poster,
        original_language: row.language.as_deref().and_then(Language::from_code),
    }
}

fn art_row(details: &TitleDetails) -> ArtRow {
    ArtRow {
        title: title_row(&details.title),
        backdrop: details.backdrop.clone(),
        genres: details.genres.clone(),
        runtime_minutes: details.runtime_minutes,
    }
}

fn art(row: ArtRow) -> TitleDetails {
    TitleDetails {
        title: title(row.title),
        backdrop: row.backdrop,
        genres: row.genres,
        runtime_minutes: row.runtime_minutes,
        directors: Vec::new(),
        cast: Vec::new(),
        recommendations: Vec::new(),
        season_count: None,
        seasons: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, FileTimes};
    use std::time::Duration;

    #[test]
    fn the_last_home_survives_reopening_until_it_expires_or_breaks() {
        let path = std::env::temp_dir().join(format!("vttvbox-home-{}.json", std::process::id()));
        let _ = fs::remove_file(&path);
        let row = |id, series| TitleRow {
            id,
            series,
            name: format!("Título {id}"),
            year: Some(2026),
            synopsis: "Sinopsis".into(),
            poster: Some("cartel".into()),
            language: Some("ja".into()),
        };
        let home = SavedHome {
            popular: Catalog {
                movies: vec![title(row(1, false))],
                series: vec![title(row(2, true))],
            },
            art: vec![art(ArtRow {
                title: row(1, false),
                backdrop: Some("foto".into()),
                genres: vec!["Aventura".into()],
                runtime_minutes: Some(108),
            })],
        };
        let open = || DiskHome::new(path.clone());
        assert_eq!(open().get(), None);
        open().put(&home);
        assert_eq!(home.popular.series[0].kind, TitleKind::Series);
        assert_eq!(open().get(), Some(home.clone()));

        let expired = SystemTime::now() - MAX_AGE - Duration::from_secs(60);
        let file = File::options().write(true).open(&path).unwrap();
        file.set_times(FileTimes::new().set_modified(expired))
            .unwrap();
        drop(file);
        assert_eq!(open().get(), None);
        assert!(!path.exists(), "lo caducado se borra");

        fs::write(&path, b"{\"movies\":").unwrap();
        assert_eq!(open().get(), None, "archivo dañado");
        open().put(&home);
        assert_eq!(open().get(), Some(home));
        fs::remove_file(&path).unwrap();
    }
}
