//! Integra la clave de TMDB en la versión optimizada (AD-168). En desarrollo la lee la aplicación.

/// Variable con la clave.
const KEY: &str = "TMDB_API_KEY";
/// Archivo de la raíz del repositorio; Git lo ignora.
const ENV_FILE: &str = "../../.env";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed={KEY}");
    // Vigilar un archivo que no existe obligaría a compilar siempre.
    if std::path::Path::new(ENV_FILE).exists() {
        println!("cargo:rerun-if-changed={ENV_FILE}");
    }
    if std::env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }
    let from_file = || {
        dotenvy::from_path_iter(ENV_FILE)
            .ok()?
            .flatten()
            .find_map(|(name, value)| (name == KEY).then_some(value))
    };
    let key = std::env::var(KEY)
        .ok()
        .filter(|key| !key.trim().is_empty())
        .or_else(from_file)
        .unwrap_or_default();
    match key.trim() {
        "" => println!("cargo:warning=sin {KEY}: la aplicación pedirá una clave de TMDB"),
        key => println!("cargo:rustc-env=VTTVBOX_TMDB_KEY={key}"),
    }
}
