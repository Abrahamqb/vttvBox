//! Deja libmpv junto a `vttvbox`, que es donde la busca `infra-player`; si falta, la descarga
//! (AD-85). Sin red avisa y sigue: la siguiente compilación lo vuelve a intentar.

use sha2::{Digest, Sha256};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

/// De dónde se descargan las compilaciones de libmpv.
const RELEASES: &str = "https://github.com/flow-vid/flowvid-libmpv-desktop/releases/download";

/// Biblioteca, archivo que la trae y su SHA-256. Las publicaciones de origen son inmutables.
const WINDOWS: [&str; 3] = [
    "libmpv-2.dll",
    "2026-12-07-afd386480c/mpv-dev-lgpl-x86_64-20261207-git-b0841e8c4d.7z",
    "d0b465799a7c9a4837a57159065bf79031e592fda043213c53554a07341e4286",
];
/// Lo mismo para Linux.
const LINUX: [&str; 3] = [
    "libmpv.so.2",
    "linux-lgpl-mpv-v0.42.0-ffmpeg-n9.0.2-r2/libmpv-linux-lgpl-amd64.tar.gz",
    "52ee7d4d5c468dc35267b98fc65230c87f4ac8156db2f2f8f86fbd9eea162a72",
];

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let target = |name| env::var(name).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") == "windows" {
        println!("cargo:rerun-if-changed=vttvbox.rc");
        println!("cargo:rerun-if-changed=../../assets/icons/mango/original/redondo/vttvbox.ico");
        embed_resource::compile_for("vttvbox.rc", ["vttvbox"], embed_resource::NONE)
            .manifest_required()
            .map_err(|error| format!("no se pudo incrustar el icono: {error:?}"))?;
    }
    let source = match (
        target("CARGO_CFG_TARGET_OS").as_str(),
        target("CARGO_CFG_TARGET_ARCH").as_str(),
    ) {
        ("windows", "x86_64") => WINDOWS,
        ("linux", "x86_64") => LINUX,
        _ => return Ok(()),
    };
    let out = PathBuf::from(env::var("OUT_DIR")?);
    // `OUT_DIR` está en `target/<perfil>/build/…/out`.
    let profile = out
        .ancestors()
        .find(|dir| dir.ends_with("build"))
        .and_then(Path::parent)
        .ok_or("OUT_DIR no está dentro de una carpeta build")?;
    let library = profile.join(source[0]);
    // Si alguien la borra, se vuelve a ejecutar este script.
    println!("cargo:rerun-if-changed={}", library.display());
    // La que ya esté se respeta: la LGPL permite poner otra.
    if !library.exists()
        && let Err(error) = install(source, &out, &library)
    {
        println!(
            "cargo:warning=no se pudo descargar {}; el video no funcionará: {error}",
            source[0]
        );
    }
    Ok(())
}

/// Descarga la biblioteca, comprueba su SHA-256 y la deja en `to`. `out` es la carpeta de trabajo.
fn install([name, asset, sha256]: [&str; 3], out: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
    let archive = out.join("libmpv-archive");
    run(Command::new("curl")
        .args(["-sSfL", "--proto", "=https", "--retry", "3"])
        .args(["--connect-timeout", "10", "--max-time", "300", "-o"])
        .arg(&archive)
        .arg(format!("{RELEASES}/{asset}")))?;
    let found: String = Sha256::digest(fs::read(&archive)?)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if found != sha256 {
        return Err(format!("el archivo descargado no es el esperado (SHA-256 {found})").into());
    }
    // El tar de Windows abre 7z; el de Git, que puede ir antes en PATH, no.
    let tar = match env::var_os("SystemRoot") {
        Some(root) => Path::new(&root).join("System32").join("tar.exe"),
        None => "tar".into(),
    };
    run(Command::new(tar)
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(out)
        .arg(name))?;
    // Se mueve ya completa, para que un corte no deje media biblioteca.
    fs::rename(out.join(name), to)?;
    fs::remove_file(archive)?;
    Ok(())
}

/// Ejecuta un programa y devuelve lo que escribió como error si falla.
fn run(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let output = command.output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().into())
}
