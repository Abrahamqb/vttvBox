//! Lista de addons en un archivo JSON que elige la persona (HU-67, AD-113).

use crate::storage;
use application::{AddonError, AddonFile, AddonLink};
use domain::Addon;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

/// Tope de lectura: por si se elige otro archivo por error.
const MAX_BYTES: u64 = 1 << 20;

/// `{"addons": [{"name": "…", "manifestUrl": "…"}]}`
pub struct JsonAddons;

#[derive(Serialize, Deserialize)]
struct Document {
    addons: Vec<Row>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    /// Solo para reconocerlo al leer el archivo: al importar manda el manifiesto.
    #[serde(default)]
    name: String,
    manifest_url: String,
}

impl AddonFile for JsonAddons {
    fn read(&self, path: &Path) -> Result<Vec<AddonLink>, AddonError> {
        let invalid = |reason: &str| AddonError::InvalidFile(reason.into());
        let mut bytes = Vec::new();
        File::open(path)
            .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(storage)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(AddonError::FileTooBig);
        }
        // El error de serde puede citar el contenido, que lleva direcciones con claves.
        let document: Document =
            serde_json::from_slice(&bytes).map_err(|_| invalid("no tiene la forma esperada"))?;
        let link = |row: Row| AddonLink {
            name: row.name,
            manifest_url: row.manifest_url,
        };
        Ok(document.addons.into_iter().map(link).collect())
    }

    fn write(&self, path: &Path, addons: &[Addon]) -> Result<(), AddonError> {
        let row = |addon: &Addon| Row {
            name: addon.name.clone(),
            manifest_url: addon.manifest_url.clone(),
        };
        let document = Document {
            addons: addons.iter().map(row).collect(),
        };
        let json = serde_json::to_vec_pretty(&document).map_err(storage)?;
        fs::write(path, json).map_err(storage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::addon;

    #[test]
    fn a_written_list_is_read_back_and_other_files_are_rejected() {
        let path = std::env::temp_dir().join(format!("vttvbox-addons-{}.json", std::process::id()));
        let url = "https://a.invalid/clave/manifest.json";
        JsonAddons.write(&path, &[addon(url, "A")]).unwrap();
        let link = |name: &str| AddonLink {
            name: name.into(),
            manifest_url: url.into(),
        };
        assert_eq!(JsonAddons.read(&path).unwrap(), [link("A")]);

        // El nombre es opcional, para escribir el archivo a mano.
        fs::write(
            &path,
            format!(r#"{{"addons":[{{"manifestUrl":"{url}"}}]}}"#),
        )
        .unwrap();
        assert_eq!(JsonAddons.read(&path).unwrap(), [link("")]);

        let huge = " ".repeat(MAX_BYTES as usize + 1);
        for bad in ["", "[]", r#"{"addons":[{"name":"A"}]}"#, "\u{0}\u{1}"] {
            fs::write(&path, bad).unwrap();
            assert!(matches!(
                JsonAddons.read(&path),
                Err(AddonError::InvalidFile(_))
            ));
        }
        fs::write(&path, huge).unwrap();
        assert_eq!(JsonAddons.read(&path), Err(AddonError::FileTooBig));
        fs::remove_file(&path).unwrap();
        assert!(matches!(
            JsonAddons.read(&path),
            Err(AddonError::Storage(_))
        ));
    }
}
