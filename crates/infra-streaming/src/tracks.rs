//! Pistas de audio y subtítulos que declara un Matroska/WebM o un MP4/MOV (HU-59, HU-62,
//! AD-100). Todo es dato ajeno: cada lectura tiene tope y nada se reserva según un tamaño declarado.

use application::{TrackInfo, Tracks};
use std::io::{Read, Seek, SeekFrom};

/// Lo que se lee como mucho de un archivo, contando cabeceras y cuerpos.
const MAX_READ: u64 = 4 << 20;
/// Elementos o cajas que se recorren como mucho: cada salto puede pedir otra pieza.
const MAX_ELEMENTS: u32 = 4096;
/// Saltos largos hacia delante: cada uno puede descargar una pieza entera. Una película
/// salta como mucho un par de veces por pista.
const MAX_JUMPS: u32 = 128;
const JUMP: u64 = 64 << 10;
const MAX_TRACKS: usize = 64;
const MAX_TEXT: usize = 200;

const EBML: [u8; 4] = [0x1A, 0x45, 0xDF, 0xA3];
const SEGMENT: u64 = 0x1853_8067;
const SEEK_HEAD: u64 = 0x114D_9B74;
const SEEK: u64 = 0x4DBB;
const SEEK_ID: u64 = 0x53AB;
const SEEK_POSITION: u64 = 0x53AC;
const CLUSTER: u64 = 0x1F43_B675;
const TRACKS: u64 = 0x1654_AE6B;
const TRACK_ENTRY: u64 = 0xAE;
const TRACK_TYPE: u64 = 0x83;
const AUDIO: u64 = 2;
const SUBTITLE: u64 = 17;
const FLAG_FORCED: u64 = 0x55AA;
const FLAG_HEARING_IMPAIRED: u64 = 0x55AB;
const FLAG_COMMENTARY: u64 = 0x55AF;
const LANGUAGE: u64 = 0x22_B59C;
const LANGUAGE_BCP47: u64 = 0x22_B59D;
const NAME: u64 = 0x536E;

/// No es un formato conocido, está mal formado o pasa de los topes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unreadable;

type Result<T> = std::result::Result<T, Unreadable>;

/// `size` es el tamaño del archivo.
pub(crate) fn tracks(source: impl Read + Seek, size: u64) -> Result<Tracks> {
    let mut scan = Scan {
        source,
        size,
        left: MAX_READ,
        elements: MAX_ELEMENTS,
        reached: 0,
        jumps: MAX_JUMPS,
    };
    let head = scan.read(0, 8)?;
    if head.starts_with(&EBML) {
        matroska_tracks(&mut scan)
    } else if matches!(
        head.get(4..8),
        Some(b"ftyp" | b"moov" | b"mdat" | b"free" | b"skip" | b"wide" | b"pnot")
    ) {
        mp4_tracks(&mut scan)
    } else {
        Err(Unreadable)
    }
}

struct Scan<R> {
    source: R,
    size: u64,
    left: u64,
    elements: u32,
    /// Hasta dónde se ha leído.
    reached: u64,
    jumps: u32,
}

impl<R: Read + Seek> Scan<R> {
    /// Hasta `len` bytes desde `at`; menos solo si el archivo se acaba.
    fn read(&mut self, at: u64, len: u64) -> Result<Vec<u8>> {
        let len = len.min(self.size.saturating_sub(at));
        self.left = self.left.checked_sub(len).ok_or(Unreadable)?;
        if at > self.reached.saturating_add(JUMP) {
            self.jumps = self.jumps.checked_sub(1).ok_or(Unreadable)?;
        }
        self.reached = self.reached.max(at.saturating_add(len));
        self.source
            .seek(SeekFrom::Start(at))
            .map_err(|_| Unreadable)?;
        let mut data = Vec::new();
        (&mut self.source)
            .take(len)
            .read_to_end(&mut data)
            .map_err(|_| Unreadable)?;
        Ok(data)
    }

    /// Un cuerpo entero.
    fn exact(&mut self, at: u64, len: u64) -> Result<Vec<u8>> {
        let data = self.read(at, len)?;
        (data.len() as u64 == len).then_some(data).ok_or(Unreadable)
    }

    fn count(&mut self) -> Result<()> {
        self.elements = self.elements.checked_sub(1).ok_or(Unreadable)?;
        Ok(())
    }

    /// Identificador, inicio del cuerpo y su tamaño del elemento EBML que empieza en `at`.
    fn element(&mut self, at: u64) -> Result<(u64, u64, Option<u64>)> {
        self.count()?;
        let head = self.read(at, 12)?;
        let (id, header, size) = ebml(&head).ok_or(Unreadable)?;
        Ok((id, at + header as u64, size))
    }

    /// Tipo y límites del cuerpo de la caja MP4 que empieza en `*at`, sin pasar de `end`;
    /// deja `*at` en la siguiente.
    fn next_box(&mut self, at: &mut u64, end: u64) -> Result<Option<([u8; 4], u64, u64)>> {
        if at.saturating_add(8) > end {
            return Ok(None);
        }
        self.count()?;
        let head = self.read(*at, 16)?;
        let (kind, header, len) = mp4_box(&head).ok_or(Unreadable)?;
        let body = *at + header;
        let next = len.map_or(end, |len| body.saturating_add(len));
        if body > end || next > end {
            return Err(Unreadable);
        }
        *at = next;
        Ok(Some((kind, body, next)))
    }
}

/// Número de longitud variable de EBML: el valor, con su marca, y cuántos bytes ocupa.
fn vint(data: &[u8], max: usize) -> Option<(u64, usize)> {
    let len = data.first()?.leading_zeros() as usize + 1;
    if len > max {
        return None;
    }
    Some((uint(data.get(..len)?)?, len))
}

fn uint(data: &[u8]) -> Option<u64> {
    (data.len() <= 8).then(|| data.iter().fold(0, |v, &b| v << 8 | u64::from(b)))
}

/// Identificador, largo de la cabecera y tamaño del cuerpo (`None` si es desconocido).
fn ebml(data: &[u8]) -> Option<(u64, usize, Option<u64>)> {
    let (id, n) = vint(data, 4)?;
    let (raw, m) = vint(data.get(n..)?, 8)?;
    let ones = (1 << (7 * m)) - 1;
    let size = raw & ones;
    Some((id, n + m, (size != ones).then_some(size)))
}

/// Los hijos de un cuerpo ya leído. Uno que no cabe es un error: una lista a medias engaña.
fn children(mut data: &[u8]) -> impl Iterator<Item = Result<(u64, &[u8])>> {
    std::iter::from_fn(move || {
        if data.is_empty() {
            return None;
        }
        let child = ebml(data).and_then(|(id, header, size)| {
            let end = header.checked_add(usize::try_from(size?).ok()?)?;
            Some((id, data.get(header..end)?, data.get(end..)?))
        });
        let (result, rest) = match child {
            Some((id, body, rest)) => (Ok((id, body)), rest),
            None => (Err(Unreadable), &[][..]),
        };
        data = rest;
        Some(result)
    })
}

fn matroska_tracks<R: Read + Seek>(scan: &mut Scan<R>) -> Result<Tracks> {
    let (_, body, len) = scan.element(0)?;
    let mut at = body.saturating_add(len.ok_or(Unreadable)?);
    let (start, end) = loop {
        let (id, body, len) = scan.element(at)?;
        if id == SEGMENT {
            let end = len.map_or(scan.size, |len| body.saturating_add(len).min(scan.size));
            break (body, end);
        }
        at = body.saturating_add(len.ok_or(Unreadable)?);
    };
    let mut at = start;
    let mut indexed = None;
    while at < end {
        let (id, body, len) = scan.element(at)?;
        // Desde aquí va el video: si `Tracks` no salió antes, solo sirve el índice.
        if id == CLUSTER {
            break;
        }
        let len = len.ok_or(Unreadable)?;
        match id {
            TRACKS => return entries(&scan.exact(body, len)?),
            SEEK_HEAD => indexed = indexed.or(tracks_position(&scan.exact(body, len)?)),
            _ => {}
        }
        at = body.saturating_add(len);
    }
    // La posición del índice cuenta desde el principio de los datos del Segment.
    let (id, body, len) = scan.element(start.saturating_add(indexed.ok_or(Unreadable)?))?;
    if id != TRACKS {
        return Err(Unreadable);
    }
    entries(&scan.exact(body, len.ok_or(Unreadable)?)?)
}

fn tracks_position(seek_head: &[u8]) -> Option<u64> {
    children(seek_head)
        .map_while(Result::ok)
        .filter(|&(id, _)| id == SEEK)
        .find_map(|(_, seek)| {
            let mut tracks = false;
            let mut position = None;
            for (id, value) in children(seek).map_while(Result::ok) {
                match id {
                    SEEK_ID => tracks = uint(value) == Some(TRACKS),
                    SEEK_POSITION => position = uint(value),
                    _ => {}
                }
            }
            position.filter(|_| tracks)
        })
}

/// Cada lista tiene su tope.
fn keep(found: &mut Tracks, subtitle: bool, track: TrackInfo) {
    let list = if subtitle {
        &mut found.subtitles
    } else {
        &mut found.audio
    };
    if list.len() < MAX_TRACKS {
        list.push(track);
    }
}

fn entries(tracks: &[u8]) -> Result<Tracks> {
    let mut found = Tracks::default();
    for child in children(tracks) {
        let (id, entry) = child?;
        if id != TRACK_ENTRY {
            continue;
        }
        let (mut kind, mut lang, mut bcp47) = (None, None, None);
        let mut track = TrackInfo::default();
        for child in children(entry) {
            let (id, value) = child?;
            match id {
                TRACK_TYPE => kind = uint(value),
                LANGUAGE => lang = Some(value),
                LANGUAGE_BCP47 => bcp47 = Some(value),
                NAME => track.title = text(value),
                FLAG_FORCED => track.forced = flag(value),
                FLAG_HEARING_IMPAIRED => track.hearing_impaired = flag(value),
                FLAG_COMMENTARY => track.commentary = flag(value),
                _ => {}
            }
        }
        if let Some(kind @ (AUDIO | SUBTITLE)) = kind {
            // Sin `Language` la norma dice «eng»; aquí es desconocido (AD-100).
            track.lang = bcp47.or(lang).and_then(language);
            keep(&mut found, kind == SUBTITLE, track);
        }
    }
    Ok(found)
}

fn flag(value: &[u8]) -> bool {
    uint(value).is_some_and(|value| value != 0)
}

fn text(data: &[u8]) -> Option<String> {
    let data = data.split(|&b| b == 0).next()?;
    let text: String = String::from_utf8_lossy(data)
        .trim()
        .chars()
        .take(MAX_TEXT)
        .collect();
    (!text.is_empty()).then_some(text)
}

/// «und» es «sin determinar»: lo mismo que no decir nada.
fn language(data: &[u8]) -> Option<String> {
    text(data).filter(|code| code.len() <= 35 && !code.eq_ignore_ascii_case("und"))
}

/// Tipo, largo de la cabecera y tamaño del cuerpo (`None` si llega hasta el final).
fn mp4_box(data: &[u8]) -> Option<([u8; 4], u64, Option<u64>)> {
    let size = u32::from_be_bytes(data.get(..4)?.try_into().ok()?);
    let kind = data.get(4..8)?.try_into().ok()?;
    let (header, total) = match size {
        0 => return Some((kind, 8, None)),
        1 => (16, u64::from_be_bytes(data.get(8..16)?.try_into().ok()?)),
        n => (8, u64::from(n)),
    };
    Some((kind, header, Some(total.checked_sub(header)?)))
}

/// Solo se leen las cabeceras y unas cajas pequeñas por pista: las tablas de muestras, que
/// en una película son varios MB, se saltan.
fn mp4_tracks<R: Read + Seek>(scan: &mut Scan<R>) -> Result<Tracks> {
    let mut at = 0;
    while let Some((kind, body, end)) = scan.next_box(&mut at, scan.size)? {
        if &kind != b"moov" {
            continue;
        }
        let mut at = body;
        let mut found = Tracks::default();
        while let Some((kind, body, end)) = scan.next_box(&mut at, end)? {
            if &kind == b"trak"
                && let Some((subtitle, track)) = media_track(scan, body, end)?
            {
                keep(&mut found, subtitle, track);
            }
        }
        return Ok(found);
    }
    Err(Unreadable)
}

/// La pista, si es de audio o de subtítulos, y si es lo segundo.
fn media_track<R: Read + Seek>(
    scan: &mut Scan<R>,
    body: u64,
    end: u64,
) -> Result<Option<(bool, TrackInfo)>> {
    let mut subtitle = None;
    let (mut lang, mut tag, mut name, mut handler) = (None, None, None, None);
    let mut at = body;
    while let Some((kind, body, end)) = scan.next_box(&mut at, end)? {
        let mut at = body;
        match &kind {
            b"mdia" => {
                while let Some((kind, body, end)) = scan.next_box(&mut at, end)? {
                    let len = end - body;
                    match &kind {
                        b"mdhd" => lang = mdhd_language(&scan.read(body, len.min(36))?),
                        b"elng" => tag = Some(scan.read(body, len.min(64))?),
                        b"hdlr" => {
                            let data = scan.read(body, len.min(24 + 256))?;
                            subtitle = match data.get(8..12) {
                                Some(b"soun") => Some(false),
                                // shortcut: los capítulos de QuickTime también son «text»;
                                // distinguirlos (`tref`/`chap`) pide leer más cajas.
                                Some(b"sbtl" | b"subt" | b"text" | b"clcp") => Some(true),
                                _ => None,
                            };
                            handler = data.get(24..).and_then(handler_name);
                        }
                        _ => {}
                    }
                }
            }
            // `udta` admite restos que no son cajas: si algo no cuadra, se queda sin nombre.
            b"udta" => {
                while let Ok(Some((kind, body, end))) = scan.next_box(&mut at, end) {
                    if &kind == b"name" {
                        name = text(&scan.read(body, (end - body).min(512))?);
                    }
                }
            }
            _ => {}
        }
    }
    // `elng` (BCP 47, tras 4 bytes de versión) manda sobre el código de `mdhd`.
    let lang = match tag {
        Some(tag) => tag.get(4..).and_then(language),
        None => lang,
    };
    Ok(subtitle.map(|subtitle| {
        let track = TrackInfo {
            lang,
            title: name.or(handler),
            ..TrackInfo::default()
        };
        (subtitle, track)
    }))
}

/// Tres letras de 5 bits. Los códigos numéricos de QuickTime y «und» no dicen nada.
fn mdhd_language(data: &[u8]) -> Option<String> {
    let at = if *data.first()? == 1 { 32 } else { 20 };
    let code = u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?);
    // QuickTime (.mov) escribe el número de idioma de Macintosh: 6 es español. El 0 es
    // inglés y también el valor por omisión, así que no dice nada (AD-100).
    if code == 6 {
        return Some("spa".into());
    }
    let letters = [10, 5, 0].map(|shift| ((code >> shift) & 31) as u8 + 0x60);
    letters
        .iter()
        .all(u8::is_ascii_lowercase)
        .then(|| language(&letters))
        .flatten()
}

/// Nombre del manejador, que algunos programas usan como nombre de la pista. Los genéricos
/// («SoundHandler») no lo son.
fn handler_name(data: &[u8]) -> Option<String> {
    // QuickTime lo escribe con su largo delante; MP4, terminado en cero.
    let data = match data.split_first() {
        Some((&len, rest)) if usize::from(len) == rest.len() => rest,
        _ => data,
    };
    text(data).filter(|name| !name.to_ascii_lowercase().contains("handler"))
}

/// Archivos mínimos hechos en código, para estas pruebas y las del motor.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    pub(crate) fn element(id: u64, body: &[u8]) -> Vec<u8> {
        let mut out: Vec<u8> = id
            .to_be_bytes()
            .into_iter()
            .skip_while(|&b| b == 0)
            .collect();
        // El tamaño, siempre en 8 bytes: así las posiciones no dependen del contenido.
        out.extend((body.len() as u64 | 1 << 56).to_be_bytes());
        out.extend(body);
        out
    }

    pub(crate) fn number(id: u64, value: u64) -> Vec<u8> {
        element(id, &value.to_be_bytes())
    }

    pub(crate) fn entry(kind: u64, fields: &[(u64, &str)]) -> Vec<u8> {
        let mut body = number(TRACK_TYPE, kind);
        for &(id, value) in fields {
            body.extend(element(id, value.as_bytes()));
        }
        element(TRACK_ENTRY, &body)
    }

    /// Video, un audio latino con nombre, un audio sin idioma y un subtítulo, seguidos de un Cluster con
    /// `padding`.
    pub(crate) fn mkv(padding: &[u8]) -> Vec<u8> {
        let tracks = [
            entry(1, &[(LANGUAGE, "eng")]),
            entry(
                AUDIO,
                &[
                    (LANGUAGE, "spa"),
                    (LANGUAGE_BCP47, "es-419"),
                    (NAME, "Latino"),
                ],
            ),
            entry(AUDIO, &[]),
            entry(SUBTITLE, &[(LANGUAGE, "spa")]),
        ]
        .concat();
        let segment = [element(TRACKS, &tracks), element(CLUSTER, padding)].concat();
        [element(0x1A45_DFA3, b""), element(SEGMENT, &segment)].concat()
    }

    pub(crate) fn mp4box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = u32::try_from(body.len() + 8)
            .unwrap()
            .to_be_bytes()
            .to_vec();
        out.extend(kind);
        out.extend(body);
        out
    }

    pub(crate) fn packed(code: &str) -> u16 {
        code.bytes()
            .fold(0, |v, b| v << 5 | u16::from(b.wrapping_sub(0x60) & 31))
    }

    pub(crate) fn trak(handler: &[u8; 4], lang: &str, name: &str, version: u8) -> Vec<u8> {
        let mut mdhd = vec![version];
        mdhd.resize(if version == 1 { 32 } else { 20 }, 0);
        mdhd.extend(packed(lang).to_be_bytes());
        mdhd.extend([0, 0]);
        let mut hdlr = vec![0; 8];
        hdlr.extend(handler);
        hdlr.resize(24, 0);
        hdlr.extend(b"SoundHandler\0");
        let mdia = [mp4box(b"mdhd", &mdhd), mp4box(b"hdlr", &hdlr)].concat();
        let mut body = mp4box(b"mdia", &mdia);
        if !name.is_empty() {
            body.extend(mp4box(b"udta", &mp4box(b"name", name.as_bytes())));
        }
        mp4box(b"trak", &body)
    }

    /// Las mismas pistas que [`mkv`], con `moov` detrás de un `mdat` con `padding`.
    pub(crate) fn mp4(padding: &[u8]) -> Vec<u8> {
        let moov = [
            trak(b"vide", "eng", "", 0),
            trak(b"soun", "spa", "Latino", 1),
            trak(b"soun", "und", "", 0),
            trak(b"sbtl", "spa", "", 0),
        ]
        .concat();
        [
            mp4box(b"ftyp", b"isom\0\0\0\0"),
            mp4box(b"mdat", padding),
            mp4box(b"moov", &moov),
        ]
        .concat()
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use proptest::prelude::*;
    use std::io::Cursor;

    fn read(data: &[u8]) -> Result<Vec<TrackInfo>> {
        read_all(data).map(|found| found.audio)
    }

    fn read_all(data: &[u8]) -> Result<Tracks> {
        tracks(Cursor::new(data), data.len() as u64)
    }

    fn track(lang: Option<&str>, title: Option<&str>) -> TrackInfo {
        TrackInfo {
            lang: lang.map(String::from),
            title: title.map(String::from),
            ..TrackInfo::default()
        }
    }

    fn segment(body: &[u8]) -> Vec<u8> {
        [element(0x1A45_DFA3, b""), element(SEGMENT, body)].concat()
    }

    fn spanish() -> Vec<u8> {
        element(TRACKS, &entry(AUDIO, &[(LANGUAGE, "spa\0\0")]))
    }

    #[test]
    fn matroska_audio_tracks_prefer_bcp47_and_a_missing_language_is_unknown() {
        assert_eq!(
            read(&mkv(b"video")),
            Ok(vec![
                track(Some("es-419"), Some("Latino")),
                track(None, None)
            ])
        );
    }

    #[test]
    fn matroska_tracks_behind_the_video_are_found_through_the_seek_head() {
        let void = element(0xEC, &[0; 9]);
        let cluster = element(CLUSTER, &[7; 100]);
        // Las posiciones cuentan desde los datos del Segment; el tamaño del índice es fijo.
        let index = |position: u64| {
            let seek = [
                element(SEEK_ID, &TRACKS.to_be_bytes()[4..]),
                number(SEEK_POSITION, position),
            ]
            .concat();
            element(SEEK_HEAD, &element(SEEK, &seek))
        };
        let position = (index(0).len() + void.len() + cluster.len()) as u64;
        let body = [index(position), void, cluster, spanish()].concat();
        assert_eq!(read(&segment(&body)), Ok(vec![track(Some("spa"), None)]));
        // Sin índice no se recorre el video para buscarlas.
        let body = [element(CLUSTER, &[7; 100]), spanish()].concat();
        assert_eq!(read(&segment(&body)), Err(Unreadable));
    }

    #[test]
    fn a_segment_of_unknown_size_and_void_and_crc_are_accepted() {
        let mut data = element(0x1A45_DFA3, b"");
        data.extend(SEGMENT.to_be_bytes().into_iter().skip_while(|&b| b == 0));
        data.extend([0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        data.extend(element(0xBF, &[1, 2, 3, 4]));
        data.extend(element(0xEC, &[0; 3]));
        data.extend(spanish());
        assert_eq!(read(&data), Ok(vec![track(Some("spa"), None)]));
    }

    #[test]
    fn mp4_audio_tracks_are_read_with_the_movie_box_at_the_end() {
        assert_eq!(
            read(&mp4(b"video")),
            Ok(vec![track(Some("spa"), Some("Latino")), track(None, None)])
        );
    }

    #[test]
    fn matroska_subtitles_come_with_their_flags() {
        let flagged = |flag: u64| {
            let body = [number(TRACK_TYPE, SUBTITLE), number(flag, 1)].concat();
            element(TRACK_ENTRY, &body)
        };
        let tracks = [
            entry(SUBTITLE, &[(LANGUAGE, "spa"), (NAME, "Latino")]),
            flagged(FLAG_FORCED),
            flagged(FLAG_HEARING_IMPAIRED),
            flagged(FLAG_COMMENTARY),
        ]
        .concat();
        let found = read_all(&segment(&element(TRACKS, &tracks))).unwrap();
        assert!(found.audio.is_empty());
        assert_eq!(found.subtitles[0], track(Some("spa"), Some("Latino")));
        let flags: Vec<_> = found
            .subtitles
            .iter()
            .map(|t| (t.forced, t.hearing_impaired, t.commentary))
            .collect();
        assert_eq!(
            flags,
            [
                (false, false, false),
                (true, false, false),
                (false, true, false),
                (false, false, true)
            ]
        );
    }

    #[test]
    fn mp4_reads_every_kind_of_subtitle_handler() {
        let moov: Vec<u8> = [b"sbtl", b"subt", b"text", b"clcp", b"vide"]
            .iter()
            .flat_map(|handler| trak(handler, "eng", "", 0))
            .collect();
        let data = [mp4box(b"ftyp", b"isom"), mp4box(b"moov", &moov)].concat();
        let found = read_all(&data).unwrap();
        assert!(found.audio.is_empty());
        assert_eq!(found.subtitles, vec![track(Some("eng"), None); 4]);
        assert_eq!(read_all(&mp4(b"")).unwrap().subtitles.len(), 1);
        assert_eq!(read_all(&mkv(b"")).unwrap().subtitles.len(), 1);
    }

    #[test]
    fn mp4_boxes_of_64_bits_and_of_size_zero_and_the_extended_tag() {
        let mdia = [
            mp4box(b"mdhd", &[0; 24]),
            mp4box(b"elng", b"\0\0\0\0es-MX\0"),
            mp4box(
                b"hdlr",
                b"\0\0\0\0\0\0\0\0soun\0\0\0\0\0\0\0\0\0\0\0\0\x07Espanol",
            ),
        ]
        .concat();
        let trak = mp4box(b"trak", &mp4box(b"mdia", &mdia));
        let mut data = mp4box(b"ftyp", b"isom");
        // `mdat` con tamaño de 64 bits y `moov` hasta el final del archivo.
        data.extend(1u32.to_be_bytes());
        data.extend(b"mdat");
        data.extend(21u64.to_be_bytes());
        data.extend(b"video");
        data.extend(0u32.to_be_bytes());
        data.extend(b"moov");
        data.extend(trak);
        assert_eq!(read(&data), Ok(vec![track(Some("es-MX"), Some("Espanol"))]));
    }

    #[test]
    fn other_formats_and_declared_giants_are_unreadable() {
        assert_eq!(read(b"RIFF\0\0\0\0AVI LIST"), Err(Unreadable));
        assert_eq!(read(b""), Err(Unreadable));
        // Un `Tracks` que dice medir 2^55 bytes no reserva nada.
        let mut data = segment(&[]);
        data.truncate(data.len() - 8);
        data.extend([0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        data.extend([0x16, 0x54, 0xAE, 0x6B, 0x01, 0x7F, 0, 0, 0, 0, 0, 0]);
        assert_eq!(read(&data), Err(Unreadable));
        // Miles de elementos vacíos se cortan.
        let voids = element(0xEC, b"").repeat(MAX_ELEMENTS as usize);
        assert_eq!(
            read(&segment(&[voids, spanish()].concat())),
            Err(Unreadable)
        );
        // Una pista que no cabe en `Tracks` no deja una lista a medias.
        let cut = [entry(AUDIO, &[]), vec![0xAE, 0x88]].concat();
        assert_eq!(read(&segment(&element(TRACKS, &cut))), Err(Unreadable));
    }

    #[test]
    fn quicktime_numbers_say_spanish_and_nothing_else() {
        let mdhd = |code: u16| {
            let mut body = vec![0; 20];
            body.extend(code.to_be_bytes());
            mdhd_language(&body)
        };
        assert_eq!(mdhd(6), Some("spa".into()));
        for code in [0, 1, 0x7FFF] {
            assert_eq!(mdhd(code), None, "{code}");
        }
    }

    #[test]
    fn a_file_that_makes_the_reader_jump_too_often_is_given_up() {
        let free = mp4box(b"free", &vec![0; 70_000]);
        let file = |boxes: u32| {
            let moov = mp4box(b"moov", &trak(b"soun", "spa", "", 0));
            [free.repeat(boxes as usize), moov].concat()
        };
        assert_eq!(read(&file(MAX_JUMPS)).map(|t| t.len()), Ok(1));
        assert_eq!(read(&file(MAX_JUMPS + 1)), Err(Unreadable));
    }

    fn samples() -> [Vec<u8>; 3] {
        let flags = [FLAG_FORCED, FLAG_HEARING_IMPAIRED, FLAG_COMMENTARY].map(|id| number(id, 1));
        let body = [number(TRACK_TYPE, SUBTITLE), flags.concat()].concat();
        let flagged = segment(&element(TRACKS, &element(TRACK_ENTRY, &body)));
        [mkv(&[1; 64]), mp4(&[1; 64]), flagged]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2000))]

        #[test]
        fn random_bytes_never_break_the_reader(mut data: Vec<u8>, kind in 0..3, size: u64) {
            match kind {
                0 => drop(data.splice(0..0, EBML)),
                1 => drop(data.splice(0..0, *b"\0\0\0\x08ftyp")),
                _ => {}
            }
            let _ = read(&data);
            // Un tamaño que no es el del archivo tampoco.
            let _ = tracks(Cursor::new(&data), size);
        }

        #[test]
        fn cut_or_altered_files_never_break_the_reader(
            sample in 0..3usize,
            cut: prop::sample::Index,
            edits in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..6),
        ) {
            let mut data = samples()[sample].clone();
            for (at, byte) in edits {
                let at = at.index(data.len());
                data[at] = byte;
            }
            let _ = read(&data);
            data.truncate(cut.index(data.len()));
            let _ = read(&data);
        }
    }
}
