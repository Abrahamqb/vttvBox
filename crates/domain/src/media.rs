//! Qué archivos de un tercero se tratan como video, según su extensión (HU-40, AD-69).

/// Contenedores de video que se aceptan de un torrent.
const VIDEO: &[&str] = &[
    "3g2", "3gp", "asf", "avi", "divx", "f4v", "flv", "m1v", "m2ts", "m2v", "m4v", "mk3d", "mkv",
    "mov", "mp4", "mpe", "mpeg", "mpg", "mts", "mxf", "ogm", "ogv", "rm", "rmvb", "ts", "vob",
    "webm", "wmv",
];

/// Programas, scripts, comprimidos, imágenes de disco y documentos.
const NOT_MEDIA: &[&str] = &[
    "7z", "apk", "appx", "bat", "bin", "bz2", "cab", "chm", "cmd", "cpl", "dll", "dmg", "doc",
    "docx", "exe", "gz", "hta", "img", "iso", "jar", "js", "jse", "lnk", "msi", "msix", "msp",
    "pdf", "pif", "pkg", "ps1", "rar", "reg", "scr", "sh", "sys", "tar", "torrent", "txt", "url",
    "vbe", "vbs", "wsf", "xls", "xlsx", "xz", "zip",
];

fn has_extension(name: &str, list: &[&str]) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, ext)| list.iter().any(|known| ext.eq_ignore_ascii_case(known)))
}

/// Si `name` termina en una extensión de video. Lo desconocido y lo que no tiene extensión no
/// cuenta: en un torrent siempre se conoce el nombre completo del archivo.
pub fn is_video_file(name: &str) -> bool {
    has_extension(name, VIDEO)
}

/// Si `name` termina en una extensión que seguro no es multimedia. Sirve para direcciones, que
/// a menudo no llevan extensión: lo desconocido no se descarta.
pub fn is_known_non_media(name: &str) -> bool {
    has_extension(name, NOT_MEDIA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_extension_decides_and_case_does_not_matter() {
        for name in ["a.mkv", "A.MP4", "año.2024.webm", "x.exe.mkv"] {
            assert!(is_video_file(name), "{name}");
        }
        for name in [
            "a.exe",
            "a.mkv.exe",
            "a.bin",
            "a.mkv ",
            "a.mkv.",
            "a.nfo",
            "mkv",
            "",
        ] {
            assert!(!is_video_file(name), "{name}");
        }
    }

    #[test]
    fn unknown_or_missing_extensions_are_not_known_non_media() {
        for name in ["a.exe", "a.mkv.EXE", "a.bin", "a.zip"] {
            assert!(is_known_non_media(name), "{name}");
        }
        for name in ["index.m3u8", "a.mkv", "Título.2024", "play", "play.php", ""] {
            assert!(!is_known_non_media(name), "{name}");
        }
    }

    #[test]
    fn no_extension_is_in_both_lists() {
        assert!(VIDEO.iter().all(|ext| !NOT_MEDIA.contains(ext)));
    }
}
