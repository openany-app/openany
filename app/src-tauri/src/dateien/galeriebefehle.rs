/*
 * Die Medien -- eine Ansicht auf die Dateien der Zone `galerie`
 * (docs/plan-medien-als-dateien.md). Ein Album ist ein Ordner dort, ein Bild,
 * Video oder Ton eine Datei. Anlegen von Ordnern, Verschieben, Papierkorb und
 * Baum gehen über die Dateibefehle; hier steht nur, was Medien besonders
 * macht: die Antworten für Raster und Alben, Vorschau und EXIF, Ton,
 * Standbilder, das Kamera-Album.
 *
 * BILDER KOMMEN ALS PFAD, NICHT ALS BYTES. Die geteilte Arbeitsfläche braucht
 * für jedes Bild sofort eine Adresse (`<img :src>`). Die Oberfläche macht aus
 * dem Pfad mit `convertFileSrc` eine Adresse des Asset-Protokolls; Tauri
 * liefert die Datei dann direkt aus der Ablage, ohne Umweg durch Rust-Aufrufe
 * und ohne Kopie im Speicher der Webansicht. Freigegeben ist nur `inhalte/`
 * (tauri.conf.json).
 *
 * VORSCHAU UND EXIF ENTSTEHEN BEIM SPEICHERN, hier auf dem Gerät: ein JPEG mit
 * langer Seite 480 px, gedreht, wie das Foto es verlangt, und Aufnahmedatum
 * und GPS (`custom_properties.exif`).
 */

use crate::{fehler, jetzt, Zustand};
use openany_store::{Datei, Protokoll, Speicher};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::Cursor;
use std::sync::Arc;

/// Die Zone der Medien.
pub(crate) const GALERIE: &str = "galerie";

/* ── Vorschau und EXIF ─────────────────────────────────────────────────── */

/// Ein Vorschaubild: JPEG, lange Seite höchstens 480 px, in der Drehung, die
/// das Foto angibt. `None`, wenn das Bild nicht zu lesen ist.
pub fn vorschau_jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    use image::{DynamicImage, ImageDecoder, ImageReader};

    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let drehung = decoder.orientation().ok();
    let mut bild = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(d) = drehung {
        bild.apply_orientation(d);
    }
    let klein = bild.thumbnail(480, 480).to_rgb8();
    let mut aus = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut aus, 80)
        .encode_image(&klein)
        .ok()?;
    Some(aus)
}

/// Aufnahmedatum und GPS: `{"date": "YYYY:MM:DD HH:MM:SS",
/// "gps": {"lat": …, "lng": …}}`. Leer, wenn nichts zu lesen ist.
pub fn exif_json(bytes: &[u8]) -> String {
    use exif::{In, Reader, Tag, Value as EV};

    let Ok(exif) = Reader::new().read_from_container(&mut Cursor::new(bytes)) else {
        return String::new();
    };
    let text = |tag| {
        exif.get_field(tag, In::PRIMARY)
            .and_then(|f| match &f.value {
                EV::Ascii(teile) => teile
                    .first()
                    .map(|b| String::from_utf8_lossy(b).trim().to_string()),
                _ => None,
            })
    };
    let grad = |tag, ref_tag| -> Option<f64> {
        let f = exif.get_field(tag, In::PRIMARY)?;
        let EV::Rational(r) = &f.value else {
            return None;
        };
        if r.len() < 3 {
            return None;
        }
        let mut wert = r[0].to_f64() + r[1].to_f64() / 60.0 + r[2].to_f64() / 3600.0;
        if matches!(text(ref_tag).as_deref(), Some("S") | Some("W")) {
            wert = -wert;
        }
        Some(wert)
    };

    let mut aus = serde_json::Map::new();
    if let Some(datum) = text(Tag::DateTimeOriginal).or_else(|| text(Tag::DateTime)) {
        aus.insert("date".into(), datum.into());
    }
    if let (Some(lat), Some(lng)) = (
        grad(Tag::GPSLatitude, Tag::GPSLatitudeRef),
        grad(Tag::GPSLongitude, Tag::GPSLongitudeRef),
    ) {
        aus.insert("gps".into(), json!({ "lat": lat, "lng": lng }));
    }
    if aus.is_empty() {
        String::new()
    } else {
        Value::Object(aus).to_string()
    }
}

pub(crate) fn ist_video_mime(mime: &str) -> bool {
    mime.starts_with("video/") || mime == "application/mp4"
}

pub(crate) fn ist_ton_mime(mime: &str) -> bool {
    mime.starts_with("audio/")
}

/* ── Anzeigen ──────────────────────────────────────────────────────────── */

#[derive(Serialize)]
pub struct BildAnzeige {
    auf_server: bool,
    auf_server_geerbt: bool,
    id: String,
    name: String,
    file_name: String,
    mime_type: String,
    size: u64,
    custom_properties: Value,
    /// Liegt das Original hier?
    vorhanden: bool,
    /// Pfade in der Ablage -- für `convertFileSrc`. `None`, wenn nicht hier.
    pfad: Option<String>,
    vorschau_pfad: Option<String>,
    /// Gibt es ein Standbild/Vorschau ueberhaupt -- auch wenn es nur „bei
    /// Bedarf" hier liegt und `vorschau_pfad` deshalb fehlt?
    hat_vorschau: bool,
    created_at: String,
}

#[derive(Serialize)]
pub struct AlbumAnzeige {
    id: String,
    name: String,
    parent_id: Option<String>,
    media_count: usize,
    /// Was darin liegt: `bilder`, `videos`, `aufnahmen` (Ton) oder
    /// `gemischt`. Danach heißt die Anzahl in der Liste.
    inhalt: &'static str,
    /// Auf diesem Gerät markiert zum Behalten.
    behalten: bool,
    auf_server: bool,
    auf_server_geerbt: bool,
}

fn pfad_wenn_da(zustand: &Zustand, abdruck: Option<&str>) -> Option<String> {
    let a = abdruck?;
    zustand
        .inhalte
        .pfad(a)
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
}

/// Der Pfad, unter dem die Webansicht ein Medium zeigen kann.
///
/// SVG BRAUCHT SEINE ENDUNG. Die Inhalte liegen unter ihrem Abdruck, ohne
/// Endung; das Asset-Protokoll raet den Typ dann aus den ersten Bytes, und
/// SVG erkennt es so nicht -- ein `<img>` zeigte nichts. Deshalb liegt fuer
/// SVG eine Kopie mit `.svg` in `ansicht/` (im Asset-Bereich freigegeben,
/// tauri.conf.json). Klappt das nicht, bleibt es beim Original.
fn anzeigepfad(zustand: &Zustand, abdruck: Option<&str>, mime: &str) -> Option<String> {
    let pfad = pfad_wenn_da(zustand, abdruck)?;
    if !mime.eq_ignore_ascii_case("image/svg+xml") {
        return Some(pfad);
    }
    let kopie = abdruck.and_then(|a| {
        let ziel = zustand.ordner.join("ansicht").join(format!("{a}.svg"));
        if !ziel.is_file() {
            std::fs::create_dir_all(ziel.parent()?).ok()?;
            std::fs::copy(&pfad, &ziel).ok()?;
        }
        Some(ziel.to_string_lossy().to_string())
    });
    Some(kopie.unwrap_or(pfad))
}

fn bild_anzeige(
    zustand: &Zustand,
    b: Datei,
    server: &crate::dateien::aufserver::Gewuenscht,
) -> BildAnzeige {
    let auf_server = server.eigen(&b.uuid);
    let auf_server_geerbt = server.geerbt(b.eltern.as_deref());
    let exif = serde_json::from_str::<Value>(&b.exif).unwrap_or(Value::Null);
    let pfad = anzeigepfad(zustand, b.abdruck.as_deref(), &b.mime);
    let ohne_bild = ist_video_mime(&b.mime) || ist_ton_mime(&b.mime);
    let dauer = exif.get("dauer").cloned();
    BildAnzeige {
        auf_server,
        auf_server_geerbt,
        id: b.uuid,
        file_name: b.name.clone(),
        name: b.name,
        mime_type: b.mime,
        size: b.groesse,
        custom_properties: match (exif.is_null(), dauer) {
            (true, _) => json!({}),
            (false, Some(dauer)) => json!({ "exif": exif, "dauer": dauer }),
            (false, None) => json!({ "exif": exif }),
        },
        vorhanden: pfad.is_some(),
        hat_vorschau: b.vorschau.is_some(),
        // Ohne Vorschau fällt ein BILD aufs Original zurück. Video und Ton nicht:
        // Ein <img> damit lädt die Datei für nichts, und die Kachel soll ihr
        // Symbol zeigen (MediaGrid.vue).
        vorschau_pfad: pfad_wenn_da(zustand, b.vorschau.as_deref()).or_else(|| {
            if ohne_bild {
                None
            } else {
                pfad.clone()
            }
        }),
        pfad,
        // Wann es zu openany kam -- nicht wann es zuletzt verschoben oder
        // umbenannt wurde; danach ordnet die Galerie, was kein EXIF-Datum hat.
        created_at: exif
            .get(HINZUGEFUEGT)
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or(b.geaendert_at),
    }
}

/// Die Medien in einem Album (`None`: ohne Album), ohne Unteralben.
///
/// Nebenbei bekommt, was noch kein Hinzufuege-Datum traegt, eines
/// (`hinzugefuegt_sichern`) -- bevor jemand es verschieben kann.
fn medien_in(speicher: &Speicher, album: Option<&str>) -> Result<Vec<Datei>, String> {
    Ok(speicher
        .dateien_im_ordner(GALERIE, album)
        .map_err(fehler)?
        .into_iter()
        .filter(|d| !d.ist_ordner)
        .map(|d| hinzugefuegt_sichern(speicher, d))
        .collect())
}

/// Im `exif`-Feld: wann das Medium zu openany kam (RFC 3339).
///
/// Die Datei selbst kennt nur `geaendert_at`, und das springt bei jedem
/// Verschieben und Umbenennen -- ein Foto ohne EXIF-Datum stand danach unter
/// dem Monat, in dem man es verschoben hatte. Das Feld geht mit dem Kopf in
/// den Abgleich; aeltere Fassungen reichen es unveraendert weiter.
const HINZUGEFUEGT: &str = "hinzugefuegt";

/// `zeit` als Hinzufuege-Datum eintragen, wenn noch keines dasteht.
pub(crate) fn hinzugefuegt_eintragen(exif: &str, zeit: &str) -> String {
    let mut aus = serde_json::from_str::<Value>(exif)
        .ok()
        .and_then(|w| w.as_object().cloned())
        .unwrap_or_default();
    if !aus.contains_key(HINZUGEFUEGT) {
        aus.insert(HINZUGEFUEGT.into(), zeit.into());
    }
    Value::Object(aus).to_string()
}

fn hat_hinzugefuegt(exif: &str) -> bool {
    serde_json::from_str::<Value>(exif)
        .ok()
        .is_some_and(|w| w.get(HINZUGEFUEGT).is_some())
}

/// Ein Medium ohne Hinzufuege-Datum bekommt sein jetziges `geaendert_at` --
/// das Beste, was bekannt ist. Still und mit unveraendertem `geaendert_at`:
/// Jedes Geraet leitet denselben Wert her, und der Abgleich bekommt das Feld
/// mit der naechsten echten Aenderung.
///
/// Ein Foto mit leerem `exif` bleibt, wie es ist: Leer heisst dort „noch
/// nicht gelesen“ (`aufnahmedaten_nachziehen`), und das Nachlesen traegt das
/// Datum selbst mit ein.
fn hinzugefuegt_sichern(speicher: &Speicher, mut d: Datei) -> Datei {
    let ungelesen = d.mime.starts_with("image/") && d.exif.is_empty();
    if ungelesen || hat_hinzugefuegt(&d.exif) || d.geaendert_at.is_empty() {
        return d;
    }
    d.exif = hinzugefuegt_eintragen(&d.exif, &d.geaendert_at);
    // Geht es nicht, bleibt es beim naechsten Mal offen.
    let _ = speicher.datei_schreiben(&d, Protokoll::Still);
    d
}

/// Die Alben unter einem Album (`None`: oberste Ebene), zuletzt Geändertes
/// zuerst -- auch wenn sich nur etwas darin geändert hat.
fn alben_unter(speicher: &Speicher, eltern: Option<&str>) -> Result<Vec<Datei>, String> {
    let mut alben: Vec<(Option<String>, Datei)> = speicher
        .dateien_im_ordner(GALERIE, eltern)
        .map_err(fehler)?
        .into_iter()
        .filter(|d| d.ist_ordner)
        .map(|a| {
            Ok((
                speicher
                    .letzte_aenderung_im_ordner(&a.uuid)
                    .map_err(fehler)?,
                a,
            ))
        })
        .collect::<Result<_, String>>()?;
    alben.sort_by(|(x, _), (y, _)| y.cmp(x));
    Ok(alben.into_iter().map(|(_, a)| a).collect())
}

fn album_anzeige(zustand: &Zustand, speicher: &Speicher, a: Datei) -> Result<AlbumAnzeige, String> {
    let (behalten, sichtbar) = zustand
        .einstellungen
        .try_lock()
        .map(|e| {
            let sichtbar = crate::dateien::dateibefehle::sichtbare_bereiche(&e, speicher)
                .is_none_or(|b| b.contains(&a.uuid));
            (e.behalten.contains(&a.uuid), sichtbar)
        })
        .unwrap_or((false, true));
    let medien = if sichtbar {
        medien_in(speicher, Some(&a.uuid))?
    } else {
        Vec::new()
    };
    let server = crate::dateien::aufserver::Gewuenscht::lesen(speicher, &Default::default())
        .map_err(fehler)?;
    Ok(AlbumAnzeige {
        auf_server: server.eigen(&a.uuid),
        auf_server_geerbt: server.geerbt(a.eltern.as_deref()),
        id: a.uuid,
        name: a.name,
        parent_id: a.eltern,
        media_count: medien.len(),
        inhalt: inhalt_von(&medien),
        behalten,
    })
}

/// Was in einem Album liegt -- leer zählt als Bilder.
fn inhalt_von(medien: &[Datei]) -> &'static str {
    let art = |b: &Datei| {
        if ist_ton_mime(&b.mime) {
            "aufnahmen"
        } else if ist_video_mime(&b.mime) {
            "videos"
        } else {
            "bilder"
        }
    };
    let mut arten = medien.iter().map(art);
    match arten.next() {
        None => "bilder",
        Some(erste) if arten.all(|a| a == erste) => erste,
        Some(_) => "gemischt",
    }
}

/// Ein Album, das es (außerhalb des Papierkorbs) gibt.
pub(crate) fn lebendiges_album(speicher: &Speicher, id: &str) -> Result<Datei, String> {
    match speicher.datei(id).map_err(fehler)? {
        Some(a) if a.ist_ordner && a.zone == GALERIE && a.papierkorb_at.is_none() => Ok(a),
        _ => Err("This album no longer exists.".into()),
    }
}

/// Ein Medium, das es gibt -- auch im Papierkorb (zum Abspielen, Holen).
fn medium(speicher: &Speicher, id: &str) -> Result<Datei, String> {
    match speicher.datei(id).map_err(fehler)? {
        Some(b) if !b.ist_ordner && b.zone == GALERIE => Ok(b),
        _ => Err("This picture no longer exists.".into()),
    }
}

fn wuensche(speicher: &Speicher) -> Result<crate::dateien::aufserver::Gewuenscht, String> {
    crate::dateien::aufserver::Gewuenscht::lesen(speicher, &Default::default()).map_err(fehler)
}

/* ── Befehle ───────────────────────────────────────────────────────────── */

#[derive(Serialize)]
pub struct Liste<T> {
    items: Vec<T>,
    next_page: Option<usize>,
}

#[tauri::command]
pub async fn galerie_alben(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Liste<AlbumAnzeige>, String> {
    let speicher = zustand.speicher.lock().await;
    let items = alben_unter(&speicher, None)?
        .into_iter()
        .map(|a| album_anzeige(&zustand, &speicher, a))
        .collect::<Result<_, _>>()?;
    Ok(Liste {
        items,
        next_page: None,
    })
}

#[derive(Serialize)]
pub struct Krume {
    id: String,
    name: String,
}

#[derive(Serialize)]
pub struct AlbumDetail {
    #[serde(flatten)]
    album: AlbumAnzeige,
    /// Dieses Album ist auf diesem Gerät nicht gewählt: nur der Name.
    nur_name: bool,
    media: Vec<BildAnzeige>,
    children: Vec<AlbumAnzeige>,
    breadcrumb: Vec<Krume>,
    depth: usize,
}

#[tauri::command]
pub async fn galerie_album(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<AlbumDetail, String> {
    let speicher = zustand.speicher.lock().await;
    let a = lebendiges_album(&speicher, &id)?;
    // Der Weg bis über dem Album; `ordnerweg` nennt den genannten Ordner mit.
    let weg = speicher.ordnerweg(a.eltern.as_deref()).map_err(fehler)?;
    let nur_name = {
        let e = zustand.einstellungen.lock().await;
        crate::dateien::dateibefehle::sichtbare_bereiche(&e, &speicher)
            .is_some_and(|b| !b.contains(&id))
    };
    let server = wuensche(&speicher)?;
    let media = if nur_name {
        Vec::new()
    } else {
        medien_in(&speicher, Some(&id))?
            .into_iter()
            .map(|b| bild_anzeige(&zustand, b, &server))
            .collect()
    };
    let children = alben_unter(&speicher, Some(&id))?
        .into_iter()
        .map(|c| album_anzeige(&zustand, &speicher, c))
        .collect::<Result<_, _>>()?;
    Ok(AlbumDetail {
        depth: weg.len() + 1,
        breadcrumb: weg
            .into_iter()
            .map(|w| Krume {
                id: w.uuid,
                name: w.name,
            })
            .collect(),
        album: album_anzeige(&zustand, &speicher, a)?,
        nur_name,
        media,
        children,
    })
}

#[tauri::command]
pub async fn galerie_album_anlegen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
    eltern: Option<String>,
) -> Result<AlbumAnzeige, String> {
    let uuid =
        crate::dateien::dateibefehle::ordner_anlegen(&zustand, GALERIE, eltern, &name).await?;
    let speicher = zustand.speicher.lock().await;
    let a = lebendiges_album(&speicher, &uuid)?;
    album_anzeige(&zustand, &speicher, a)
}

/// Das Album für neue Kamerafotos. Es entsteht beim ersten Foto und bleibt auf
/// dem Gerät gewählt, das fotografiert.
#[tauri::command]
pub async fn galerie_kamera_album(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
) -> Result<String, String> {
    let da = {
        let speicher = zustand.speicher.lock().await;
        speicher
            .dateien_im_ordner(GALERIE, None)
            .map_err(fehler)?
            .into_iter()
            .find(|a| a.ist_ordner && a.name == name)
            .map(|a| a.uuid)
    };
    let uuid = match da {
        Some(uuid) => uuid,
        None => {
            crate::dateien::dateibefehle::ordner_anlegen(&zustand, GALERIE, None, &name).await?
        }
    };
    let mut e = zustand.einstellungen.lock().await;
    if e.regel() != "alles" && !e.behalten.contains(&uuid) {
        e.behalten.push(uuid.clone());
        e.schreiben(&zustand.einstellungspfad()).map_err(fehler)?;
    }
    Ok(uuid)
}

/// Die Medien ohne Album.
#[tauri::command]
pub async fn galerie_bilder(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Liste<BildAnzeige>, String> {
    let speicher = zustand.speicher.lock().await;
    let server = wuensche(&speicher)?;
    let items = medien_in(&speicher, None)?
        .into_iter()
        .map(|b| bild_anzeige(&zustand, b, &server))
        .collect();
    Ok(Liste {
        items,
        next_page: None,
    })
}

/// Ein Bild speichern: die Stücke kamen über `datei_hochladen_stueck`
/// (Zone `galerie`, Ordner = Album). Hier: ablegen, Vorschau und EXIF
/// erzeugen, eintragen.
#[tauri::command]
pub async fn galerie_bild_fertig(
    zustand: tauri::State<'_, Arc<Zustand>>,
    kennzeichen: String,
) -> Result<BildAnzeige, String> {
    let h = crate::dateien::dateibefehle::hochladen_nehmen(&zustand, &kennzeichen, GALERIE)?;
    let (abdruck, groesse) = zustand.inhalte.ablegen(h.ladung).map_err(fehler)?;
    let b = bild_eintragen(&zustand, abdruck, groesse, h.name, h.mime, h.ordner).await?;
    let server = wuensche(&*zustand.speicher.lock().await)?;
    Ok(bild_anzeige(&zustand, b, &server))
}

/// Ein abgelegtes Bild (Video, Ton) eintragen: Vorschau und EXIF erzeugen,
/// die Zeile schreiben. Gemeinsam fuer das Hochladen aus der Oberflaeche und
/// die Warteschlange (`uebernahme.rs`).
pub(crate) async fn bild_eintragen(
    zustand: &Zustand,
    abdruck: String,
    groesse: u64,
    name: String,
    mime: String,
    album: Option<String>,
) -> Result<Datei, String> {
    // Lesen, rechnen, ablegen -- nicht auf dem Laufzeitkern, ein 12-MP-Foto
    // zu dekodieren dauert auf einem Tablet eine Sekunde.
    //
    // EIN VIDEO ODER TON WIRD HIER NICHT GELESEN. `fs::read` holt die ganze
    // Datei in den Speicher -- bei einem Video ein Gigabyte, und das Programm
    // fiele auf dem Tablet um. Das Standbild zieht das Betriebssystem
    // (`standbilder_nachziehen`, weiter unten in dieser Funktion).
    let ist_video = ist_video_mime(&mime);
    let pfad = zustand
        .inhalte
        .pfad(&abdruck)
        .ok_or("fingerprint without path")?;
    let (vorschau, exif) = if ist_video || ist_ton_mime(&mime) {
        (None, String::new())
    } else {
        tauri::async_runtime::spawn_blocking(move || {
            let bytes = std::fs::read(&pfad).unwrap_or_default();
            // HEIC/HEIF kann das `image`-Crate nicht -- dann das System.
            let vorschau =
                vorschau_jpeg(&bytes).or_else(|| crate::dateien::standbild::vorschau(&pfad));
            (vorschau, exif_fuer_ablage(&bytes))
        })
        .await
        .map_err(fehler)?
    };
    let exif = hinzugefuegt_eintragen(&exif, &jetzt());
    let vorschau = match vorschau {
        Some(jpeg) => {
            let mut l = zustand.inhalte.ladung().map_err(fehler)?;
            l.schreiben(&jpeg).map_err(fehler)?;
            Some(zustand.inhalte.ablegen(l).map_err(fehler)?.0)
        }
        None => None,
    };

    let b = Datei {
        uuid: uuid::Uuid::new_v4().to_string(),
        zone: GALERIE.into(),
        eltern: album,
        name,
        mime,
        groesse,
        abdruck: Some(abdruck),
        vorschau,
        exif,
        ..Default::default()
    };
    {
        let speicher = zustand.speicher.lock().await;
        if let Some(a) = b.eltern.as_deref() {
            lebendiges_album(&speicher, a)?;
        }
        speicher
            .datei_schreiben(&b, Protokoll::Merken)
            .map_err(fehler)?;
    }

    // Ein Video bekommt sein Standbild gleich -- vom Betriebssystem.
    if ist_video {
        let id = b.uuid.clone();
        standbilder_nachziehen(zustand).await;
        if let Ok(Some(neu)) = zustand.speicher.lock().await.datei(&id) {
            return Ok(neu);
        }
    }
    Ok(b)
}

/// Die Dauer gehört zum Ton wie das Aufnahmedatum zum Foto: Sie steht im
/// `exif`-Feld und geht so in den Abgleich.
fn dauer_eintragen(exif: &str, dauer: f64) -> String {
    let mut aus = serde_json::from_str::<Value>(exif)
        .ok()
        .and_then(|w| w.as_object().cloned())
        .unwrap_or_default();
    aus.insert("dauer".into(), json!((dauer * 10.0).round() / 10.0));
    Value::Object(aus).to_string()
}

/// Die Dauer einer Tondatei, die die Oberfläche beim Hinzufügen gelesen hat.
#[tauri::command]
pub async fn galerie_ton_dauer(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    dauer: f64,
) -> Result<BildAnzeige, String> {
    let speicher = zustand.speicher.lock().await;
    let mut b = medium(&speicher, &id)?;
    if !ist_ton_mime(&b.mime) {
        return Err("Only audio has a duration here.".into());
    }
    b.exif = dauer_eintragen(&b.exif, dauer);
    speicher
        .datei_schreiben(&b, Protokoll::Merken)
        .map_err(fehler)?;
    let server = wuensche(&speicher)?;
    drop(speicher);
    Ok(bild_anzeige(&zustand, b, &server))
}

/// Die Bytes einer Tondatei für den Player der Oberfläche.
///
/// WARUM NICHT ÜBER `asset:`: Auf Android spielen Medien aus der Ablage dort
/// nicht zuverlässig (siehe `galerie_oeffnen`). Als Blob schon -- darum die
/// Grenze; was größer ist, spielt der Player des Systems.
#[tauri::command]
pub async fn galerie_inhalt(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    const HOECHSTENS: u64 = 64 * 1024 * 1024;
    let b = medium(&*zustand.speicher.lock().await, &id)?;
    let abdruck = b.abdruck.ok_or("This recording has no content.")?;
    if b.groesse > HOECHSTENS {
        return Err("This file is too large for the player.".into());
    }
    let bytes = zustand
        .inhalte
        .lesen(&abdruck, 0, HOECHSTENS as usize)
        .map_err(fehler)?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Eine fertige Aufnahme des Android-Recorders (`Tonaufnahme.kt`) in die
/// Medien. Der Pfad steht hier fest und kommt nicht von der Seite: So kann
/// sie keine andere Datei des Programms hineinziehen.
#[tauri::command]
pub async fn galerie_aufnahme_ablegen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    album: Option<String>,
    name: String,
    dauer: Option<f64>,
) -> Result<BildAnzeige, String> {
    let datei = zustand.zwischenspeicher.join("aufnahme").join("fertig.m4a");
    if !datei.is_file() {
        return Err("There is no finished recording.".into());
    }
    if let Some(a) = album.as_deref() {
        lebendiges_album(&*zustand.speicher.lock().await, a)?;
    }
    // Eine lange Aufnahme zu prüfsummen dauert: nicht auf dem Laufzeitkern und
    // nicht unter der Sperre der Datenbank.
    let inhalte = zustand.inhalte.clone();
    let (abdruck, groesse) =
        tauri::async_runtime::spawn_blocking(move || inhalte.uebernehmen(&datei))
            .await
            .map_err(fehler)?
            .map_err(fehler)?;
    let b = Datei {
        uuid: uuid::Uuid::new_v4().to_string(),
        zone: GALERIE.into(),
        eltern: album,
        name,
        mime: "audio/mp4".into(),
        groesse,
        abdruck: Some(abdruck),
        exif: hinzugefuegt_eintragen(
            &dauer.map(|d| dauer_eintragen("", d)).unwrap_or_default(),
            &jetzt(),
        ),
        ..Default::default()
    };
    let speicher = zustand.speicher.lock().await;
    speicher
        .datei_schreiben(&b, Protokoll::Merken)
        .map_err(fehler)?;
    let server = wuensche(&speicher)?;
    drop(speicher);
    Ok(bild_anzeige(&zustand, b, &server))
}

/// Ein Standbild, das die Oberflaeche aus dem Video gezogen hat -- auf dem
/// Schreibtisch, wo es keinen `MediaMetadataRetriever` gibt
/// (docs/plan-desktop.md, 1d). Wie aus standbild.rs: hier ablegen und, wenn
/// verbunden, zum Server schicken. Die Dauer kommt mit, wo das System sie
/// kennt, und steht danach im EXIF.
#[tauri::command]
pub async fn galerie_standbild_setzen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    jpeg: String,
    dauer: Option<f64>,
) -> Result<(), String> {
    use base64::Engine;
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(jpeg.as_bytes())
        .map_err(fehler)?;
    if jpeg.is_empty() {
        return Err("No still image.".into());
    }
    standbild_ablegen(&zustand, &id, jpeg, dauer).await
}

/// Ablegen, eintragen und zum Server schicken.
///
/// LOKAL `Still`, NICHT `Merken`: Zum Server geht das Standbild über seinen
/// eigenen Weg (`datei_vorschau`); geht es dort an, wird die Datei vorgemerkt,
/// damit ihr Kopf die Vorschau nennt (`vorschau_hinauf`).
async fn standbild_ablegen(
    zustand: &Zustand,
    id: &str,
    jpeg: Vec<u8>,
    dauer: Option<f64>,
) -> Result<(), String> {
    let mut l = zustand.inhalte.ladung().map_err(fehler)?;
    l.schreiben(&jpeg).map_err(fehler)?;
    let abdruck = zustand.inhalte.ablegen(l).map_err(fehler)?.0;

    let b = {
        let speicher = zustand.speicher.lock().await;
        let mut b = medium(&speicher, id)?;
        // Auch Fotos: Der Server rechnet keine Vorschau, die App reicht ihre
        // nach (siehe `standbilder_nachziehen`).
        if !ist_video_mime(&b.mime) && !b.mime.starts_with("image/") {
            return Err("Only a picture or a video gets a preview.".into());
        }
        b.vorschau = Some(abdruck);
        if let Some(d) = dauer {
            b.exif = dauer_eintragen(&b.exif, d);
        }
        speicher
            .datei_schreiben(&b, Protokoll::Still)
            .map_err(fehler)?;
        b
    };

    vorschau_hinauf(zustand, &b, jpeg).await;
    Ok(())
}

/// Fehlende Vorschauen machen: für jedes Video und jedes Foto der Medien,
/// dessen Inhalt auf diesem Gerät liegt und das noch keine Vorschau hat. Beim
/// Video mit dem Werkzeug des Betriebssystems (`standbild.rs`, auf Android
/// `MediaMetadataRetriever`), beim Foto mit `vorschau_jpeg`.
///
/// Der Server rechnet keine Vorschau. Kommt ein Foto über den Abgleich ohne
/// Vorschau an, entsteht sie hier neu und geht hinauf. Ein Foto, das nie zum
/// Server reist, hat seine Vorschau seit dem Speichern und kommt hier gar
/// nicht vorbei.
///
/// Läuft nach dem Hochladen, nach dem Holen eines Videos und nach jedem
/// Abgleich, auch im Hintergrund. Scheitert das Schicken zum Server (offline,
/// noch nicht angekommen), bleibt die Vorschau hier; fehlt sie nach dem
/// nächsten Abgleich wieder, wird sie neu gezogen und geschickt -- so kommt
/// sie am Ende an. Gibt zurück, wie viele entstanden sind.
pub(crate) async fn standbilder_nachziehen(zustand: &Zustand) -> usize {
    let offen: Vec<(String, std::path::PathBuf, bool)> = {
        let speicher = zustand.speicher.lock().await;
        let Ok(dateien) = speicher.lebendige_dateien() else {
            return 0;
        };
        dateien
            .into_iter()
            .filter(|b| {
                b.zone == GALERIE
                    && (ist_video_mime(&b.mime) || b.mime.starts_with("image/"))
                    && b.vorschau.is_none()
            })
            .filter_map(|b| {
                let pfad = zustand.inhalte.pfad(b.abdruck.as_deref()?)?;
                let video = ist_video_mime(&b.mime);
                pfad.is_file().then_some((b.uuid, pfad, video))
            })
            .collect()
    };

    let mut entstanden = 0;
    for (id, pfad, video) in offen {
        let gezogen = tauri::async_runtime::spawn_blocking(move || {
            if video {
                crate::dateien::standbild::ziehen(&pfad).map(|s| (s.jpeg, s.dauer))
            } else {
                let bytes = std::fs::read(&pfad).ok()?;
                Some((vorschau_jpeg(&bytes), None))
            }
        })
        .await;
        let Ok(Some((Some(jpeg), dauer))) = gezogen else {
            continue;
        };
        if standbild_ablegen(zustand, &id, jpeg, dauer).await.is_ok() {
            entstanden += 1;
        }
    }
    aufnahmedaten_nachziehen(zustand).await;
    entstanden
}

/// Was ins `exif`-Feld eines Fotos kommt: Aufnahmedatum und Ort, wenn die
/// Bytes sie tragen, sonst `{}` -- „gelesen, nichts darin“. Ein leeres Feld
/// heisst dagegen „noch nicht gelesen“.
fn exif_fuer_ablage(bytes: &[u8]) -> String {
    let gelesen = exif_json(bytes);
    if gelesen.is_empty() {
        "{}".into()
    } else {
        gelesen
    }
}

/// Aufnahmedatum und Ort fuer Fotos unter Medien nachlesen, die ohne kamen
/// -- etwa aus „Dateien“ gewechselt (S5, bereichswechsel.rs), wo beim
/// Hinzufuegen niemand danach fragte. Nur, wenn der Inhalt hier liegt; sonst
/// beim naechsten Mal. Der Kopf geht danach in den Abgleich, die anderen
/// Geraete lesen nicht selbst nach.
pub(crate) async fn aufnahmedaten_nachziehen(zustand: &Zustand) -> usize {
    let offen: Vec<(String, std::path::PathBuf)> = {
        let speicher = zustand.speicher.lock().await;
        let Ok(dateien) = speicher.lebendige_dateien() else {
            return 0;
        };
        dateien
            .into_iter()
            .filter(|b| b.zone == GALERIE && b.mime.starts_with("image/") && b.exif.is_empty())
            .filter_map(|b| {
                let pfad = zustand.inhalte.pfad(b.abdruck.as_deref()?)?;
                pfad.is_file().then_some((b.uuid, pfad))
            })
            .collect()
    };
    let mut gelesen = 0;
    for (id, pfad) in offen {
        let exif = tauri::async_runtime::spawn_blocking(move || {
            std::fs::read(&pfad).ok().map(|b| exif_fuer_ablage(&b))
        })
        .await;
        let Ok(Some(exif)) = exif else {
            continue;
        };
        let speicher = zustand.speicher.lock().await;
        if let Ok(Some(mut d)) = speicher.datei(&id) {
            if d.exif.is_empty() {
                // Hier, nicht beim Anzeigen: siehe `hinzugefuegt_sichern`.
                d.exif = hinzugefuegt_eintragen(&exif, &d.geaendert_at);
                if speicher
                    .datei_schreiben(&d, openany_store::Protokoll::Merken)
                    .is_ok()
                {
                    gelesen += 1;
                }
            }
        }
    }
    gelesen
}

/// Die Vorschau zum Server -- verschlüsselt mit dem Schlüssel der Datei
/// (docs/plan-dateien-e2e.md, 7b). Nur, wenn die Datei dort schon liegt;
/// danach wird sie vorgemerkt, damit ihr Kopf die Vorschau nennt.
async fn vorschau_hinauf(zustand: &Zustand, b: &Datei, jpeg: Vec<u8>) -> bool {
    let id = b.uuid.as_str();
    let e = zustand.einstellungen.lock().await.clone();
    if !e.verbunden() {
        return false;
    }
    let Ok(Some(zugang)) = zustand.schluesselablage().lesen() else {
        return false;
    };
    let Ok(client) =
        openany_client::OpenanyClient::neu_mit_ca(&e.openany_basis, &zugang, e.ca().as_deref())
    else {
        return false;
    };
    let (schluessel, liegt_dort) = {
        let speicher = zustand.speicher.lock().await;
        (
            b.abdruck
                .as_deref()
                .and_then(|a| speicher.inhaltsschluessel(a).ok().flatten()),
            speicher
                .sachen_dort(openany_client::OpenanyClient::basis(&client))
                .is_ok_and(|d| d.contains_key(id)),
        )
    };
    let (true, Some(k)) = (liegt_dort, schluessel) else {
        return false;
    };
    let Ok(c) = openany_direktpost::dateischloss::bytes_verschluesseln(&k.schluessel, &jpeg) else {
        return false;
    };
    let chiffrat: String = {
        use sha2::{Digest, Sha256};
        Sha256::digest(&c)
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect()
    };
    if client.datei_vorschau(id, c).await.is_err() {
        return false;
    }
    if let Some(v) = &b.vorschau {
        let speicher = zustand.speicher.lock().await;
        let _ = speicher.inhaltsschluessel_merken(&openany_store::Inhaltsschluessel {
            abdruck: v.clone(),
            schluessel: k.schluessel,
            chiffrat,
            groesse: 0,
        });
        let _ = speicher.merken(&openany_client::Art::Datei, id, openany_client::Was::Da);
    }
    true
}

/// Das Original von einem gepaarten Gerät holen. Gibt den Pfad zurück.
#[tauri::command]
pub async fn galerie_bild_holen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<String, String> {
    let b = medium(&*zustand.speicher.lock().await, &id)?;
    let abdruck = b.abdruck.ok_or("This picture has no content.")?;
    crate::dateien::dateibefehle::von_geraeten_holen(&zustand, &abdruck, b.groesse).await?;
    if ist_video_mime(&b.mime) {
        standbilder_nachziehen(&zustand).await;
    }
    anzeigepfad(&zustand, Some(&abdruck), &b.mime)
        .ok_or_else(|| "The picture did not arrive.".into())
}

/// Wo die Oberfläche ein Video (oder Ton) abspielt: eine Adresse beim
/// Medienserver auf diesem Gerät (medienserver.rs). Liegt der Inhalt noch
/// nicht hier, holt ihn vorher `galerie_bild_holen`.
#[tauri::command]
pub async fn galerie_abspieladresse(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<String, String> {
    let b = medium(&*zustand.speicher.lock().await, &id)?;
    let abdruck = b.abdruck.ok_or("This video has no content.")?;
    crate::dateien::medienserver::adresse(&zustand.inhalte, &abdruck, &b.mime).await
}

/// Ein Bild aufs Gerät legen; siehe `dateibefehle::original_aufs_geraet`.
#[tauri::command]
pub async fn galerie_bild_aufs_geraet(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<Option<String>, String> {
    let b = medium(&*zustand.speicher.lock().await, &id)?;
    let abdruck = b.abdruck.ok_or("This picture has no content.")?;
    crate::dateien::dateibefehle::original_aufs_geraet(app, &zustand, &abdruck, b.groesse, b.name)
        .await
}

/// Ein Video mit dem Videoplayer des Systems abspielen.
///
/// WARUM NICHT IN DER WEBANSICHT: Inhalte aus der Ablage kommen dort über
/// abgefangene Anfragen (`asset:`), und damit spielen Videos nicht
/// zuverlässig -- der Player holt die ersten Stücke und hängt dann am Ende
/// der Datei. Der Player des Systems liest die Datei direkt.
/// Gibt wie `datei_oeffnen` auf Android den Pfad zurück (MainActivity.kt gibt
/// ihn über den FileProvider weiter), am Schreibtisch öffnet die Schale selbst.
#[tauri::command]
pub async fn galerie_oeffnen(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<Option<String>, String> {
    let b = medium(&*zustand.speicher.lock().await, &id)?;
    let abdruck = b.abdruck.ok_or("This video has no content.")?;
    crate::dateien::dateibefehle::zum_oeffnen(app, &zustand, &abdruck, &b.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vorschau_eines_gedrehten_pngs() {
        let mut png = Vec::new();
        image::RgbImage::from_pixel(1200, 600, image::Rgb([200, 30, 30]))
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let jpeg = vorschau_jpeg(&png).expect("lesbar");
        let klein = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((klein.width(), klein.height()), (480, 240));
    }

    #[test]
    fn hinzugefuegt_kommt_dazu_und_bleibt() {
        let exif: Value = serde_json::from_str(&hinzugefuegt_eintragen(
            r#"{"date":"2026:08:15 14:03:00"}"#,
            "2026-11-08T20:00:00+00:00",
        ))
        .expect("JSON");
        assert_eq!(exif["date"], json!("2026:08:15 14:03:00"));
        assert_eq!(exif[HINZUGEFUEGT], json!("2026-11-08T20:00:00+00:00"));
        // Ein zweites Eintragen ueberschreibt nicht.
        let wieder: Value = serde_json::from_str(&hinzugefuegt_eintragen(
            &exif.to_string(),
            "2026-12-01T09:00:00+00:00",
        ))
        .expect("JSON");
        assert_eq!(wieder[HINZUGEFUEGT], json!("2026-11-08T20:00:00+00:00"));
    }

    #[test]
    fn verschieben_aendert_das_datum_der_galerie_nicht() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        let bild = |uuid: &str, exif: &str| Datei {
            uuid: uuid.into(),
            zone: GALERIE.into(),
            name: format!("{uuid}.jpg"),
            mime: "image/jpeg".into(),
            exif: exif.into(),
            geaendert_at: "2026-11-08T20:00:00+00:00".into(),
            ..Default::default()
        };
        s.datei_schreiben(&bild("gelesen", "{}"), Protokoll::Still)
            .unwrap();
        s.datei_schreiben(&bild("ungelesen", ""), Protokoll::Still)
            .unwrap();

        let medien = medien_in(&s, None).unwrap();
        assert_eq!(medien.len(), 2);
        // Gelesen: bekommt sein Datum, still und ohne neues geaendert_at.
        let g = s.datei("gelesen").unwrap().unwrap();
        assert!(hat_hinzugefuegt(&g.exif));
        assert_eq!(g.geaendert_at, "2026-11-08T20:00:00+00:00");
        // Noch nicht gelesen: bleibt leer, sonst liest es niemand nach.
        assert_eq!(s.datei("ungelesen").unwrap().unwrap().exif, "");

        // Verschoben: geaendert_at springt, das Hinzufuege-Datum bleibt.
        let mut v = g.clone();
        v.name = "umbenannt.jpg".into();
        v.geaendert_at = String::new();
        s.datei_schreiben(&v, Protokoll::Still).unwrap();
        let nachher = s.datei("gelesen").unwrap().unwrap();
        assert_ne!(nachher.geaendert_at, "2026-11-08T20:00:00+00:00");
        let exif: Value = serde_json::from_str(&nachher.exif).unwrap();
        assert_eq!(exif[HINZUGEFUEGT], json!("2026-11-08T20:00:00+00:00"));
    }

    #[test]
    fn dauer_steht_neben_den_fotodaten() {
        let exif: Value =
            serde_json::from_str(&dauer_eintragen(r#"{"date":"2026:08:15 14:03:00"}"#, 75.26))
                .expect("JSON");
        assert_eq!(exif["dauer"], json!(75.3));
        assert_eq!(exif["date"], json!("2026:08:15 14:03:00"));
        let leer: Value = serde_json::from_str(&dauer_eintragen("", 3.0)).expect("JSON");
        assert_eq!(leer["dauer"], json!(3.0));
    }

    #[test]
    fn nachgelesen_wird_das_datum_oder_ein_leeres_objekt() {
        // Ein JPEG aus SOI, einem APP1 mit TIFF (IFD0: DateTime) und EOI.
        let mut tiff = b"II*\0\x08\0\0\0".to_vec();
        tiff.extend([1, 0]); // ein Eintrag
        tiff.extend([0x32, 0x01, 2, 0, 20, 0, 0, 0, 26, 0, 0, 0]); // DateTime, ASCII, 20, @26
        tiff.extend([0, 0, 0, 0]); // kein weiteres IFD
        tiff.extend(b"2026:08:15 14:03:00\0");
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend(&tiff);
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpeg.extend(((app1.len() + 2) as u16).to_be_bytes());
        jpeg.extend(&app1);
        jpeg.extend([0xFF, 0xD9]);

        let mit: Value = serde_json::from_str(&exif_fuer_ablage(&jpeg)).expect("JSON");
        assert_eq!(mit["date"], json!("2026:08:15 14:03:00"));
        assert_eq!(exif_fuer_ablage(b"kein Bild"), "{}");
    }

    #[test]
    fn kein_bild_keine_vorschau_und_kein_exif() {
        assert!(vorschau_jpeg(b"kein Bild").is_none());
        assert_eq!(exif_json(b"kein Bild"), "");
    }

    fn mit(mime: &str) -> Datei {
        Datei {
            mime: mime.into(),
            ..Default::default()
        }
    }

    #[test]
    fn benennt_den_inhalt_eines_albums() {
        assert_eq!(inhalt_von(&[]), "bilder");
        assert_eq!(inhalt_von(&[mit("image/jpeg"), mit("image/png")]), "bilder");
        assert_eq!(inhalt_von(&[mit("video/mp4")]), "videos");
        assert_eq!(
            inhalt_von(&[mit("image/jpeg"), mit("video/mp4")]),
            "gemischt"
        );
        assert_eq!(
            inhalt_von(&[mit("audio/mp4"), mit("audio/mpeg")]),
            "aufnahmen"
        );
        assert_eq!(
            inhalt_von(&[mit("image/png"), mit("audio/mp4")]),
            "gemischt"
        );
    }
}
