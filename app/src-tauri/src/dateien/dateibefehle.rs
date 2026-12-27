/*
 * Dateien und Dokumente (Phase 3, Stufe A) -- dieselben Antworten wie drüben
 * unter /api/files, damit `src/quellen/dateien.js` nur umverpackt.
 *
 * `id` ist hier die uuid. Die Größe kommt wie drüben schon formatiert
 * (`FileNode::formattedSize`), weil die geteilte Arbeitsfläche sie so anzeigt.
 *
 * SPEICHERN IN STÜCKEN, ÜBER VIELE AUFRUFE. Eine 300-MB-Aufnahme als ein
 * Aufruf läge zweimal im Speicher des Telefons (Webansicht und Rust), und ein
 * Abbruch kostete alles. Jedes Stück wird sofort auf die Platte geschrieben
 * und mitgerechnet.
 */

use crate::{fehler, Zustand};
use openany_store::{Datei, Ladung, Protokoll, Speicher};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;

mod hochladen;
mod originale;
mod suche;

pub(crate) use hochladen::*;
pub(crate) use originale::*;
pub(crate) use suche::*;

/// Eine Ladung, die gerade ankommt, und wohin sie gehört.
pub struct Hochladen {
    pub ladung: Ladung,
    pub zone: String,
    pub ordner: Option<String>,
    pub name: String,
    pub mime: String,
}

/// Ein angemeldetes Speichern herausnehmen -- nur, wenn es zu dieser Zone gehört.
pub fn hochladen_nehmen(
    zustand: &Zustand,
    kennzeichen: &str,
    zone: &str,
) -> Result<Hochladen, String> {
    let mut alle = zustand.hochladungen.lock().map_err(fehler)?;
    match alle.get(kennzeichen) {
        Some(h) if h.zone == zone => Ok(alle.remove(kennzeichen).expect("just seen")),
        Some(_) => Err("This save belongs somewhere else.".into()),
        None => Err("This save is not (or no longer) registered.".into()),
    }
}

pub type Hochladungen = std::sync::Mutex<HashMap<String, Hochladen>>;

pub(crate) fn zone_pruefen(zone: &str) -> Result<&str, String> {
    match zone {
        "files" | "documents" | "galerie" => Ok(zone),
        _ => Err("This zone does not exist.".into()),
    }
}

/// Wie drüben: `1.5 MB`, bei Ordnern und leeren Dateien nichts.
fn groesse_text(d: &Datei) -> String {
    if d.ist_ordner {
        return String::new();
    }
    groesse_lesbar(d.groesse)
}

/// `1.5 MB`; leer bei 0 Bytes.
fn groesse_lesbar(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    let mut wert = bytes as f64;
    let mut i = 0;
    let einheiten = ["B", "KB", "MB", "GB"];
    while wert >= 1024.0 && i < einheiten.len() - 1 {
        wert /= 1024.0;
        i += 1;
    }
    let zahl = format!("{wert:.2}");
    let zahl = zahl.trim_end_matches('0').trim_end_matches('.');
    format!("{zahl} {}", einheiten[i])
}

/// Namen säubern wie in der Webapp: Zeichen, die in Dateinamen nichts
/// verloren haben, fallen weg.
pub(crate) fn name_saeubern(roh: &str) -> Result<String, String> {
    let name: String = roh
        .trim()
        .chars()
        .filter(|c| {
            !matches!(
                c,
                '/' | '\\' | '?' | '%' | '*' | ':' | '|' | '"' | '<' | '>'
            )
        })
        .collect();
    if name.is_empty() || name == "." || name == ".." {
        return Err("Please enter a valid name.".into());
    }
    Ok(name)
}

/// Der Name, unter dem ein Inhalt einem anderen Programm gegeben wird
/// ([`zum_oeffnen`]). Er stammt aus einem Kopf, den auch ein anderes
/// Hub-Mitglied geschrieben haben kann: nur der letzte Teil -- getrennt auch
/// an `\`, das unter Windows ein Pfadtrenner ist --, gesäubert, nie `.` oder
/// `..`. Sonst liefe `..\..\x` aus dem Zwischenspeicher hinaus.
pub(crate) fn name_zum_oeffnen(roh: &str) -> String {
    let letzter = roh.rsplit(['/', '\\']).next().unwrap_or(roh);
    name_saeubern(letzter).unwrap_or_else(|_| "Datei".into())
}

/// Endungen, die das System beim Öffnen ausführt statt anzeigt. Solche
/// Dateien zeigt [`zum_oeffnen`] nur im Ordner -- ein Tipp auf einen fremden
/// Anhang soll kein Programm starten.
const AUSFUEHRBAR: &[&str] = &[
    // Windows
    "exe",
    "com",
    "bat",
    "cmd",
    "msi",
    "msp",
    "scr",
    "pif",
    "lnk",
    "url",
    "hta",
    "cpl",
    "reg",
    "inf",
    "msc",
    "ps1",
    "psm1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "scf",
    "application",
    "appref-ms",
    "settingcontent-ms",
    "jar",
    // macOS
    "app",
    "command",
    "tool",
    "terminal",
    "scpt",
    "workflow",
    "pkg",
    "mpkg",
    // Linux
    "desktop",
    "sh",
    "run",
    "appimage",
    "bin",
];

#[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
pub(crate) fn ausfuehrbar(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, endung)| AUSFUEHRBAR.contains(&endung.to_ascii_lowercase().as_str()))
}

const NAME_VERGEBEN: &str = "This name is already taken in this folder.";

#[derive(Serialize)]
pub struct DateiAnzeige {
    id: String,
    name: String,
    #[serde(rename = "type")]
    typ: &'static str,
    size: String,
    bytes: u64,
    mime: String,
    #[serde(rename = "updatedAt")]
    updated_at: String,
    /// Liegt der Inhalt auf diesem Gerät? (Stufe B: sonst „liegt auf …")
    vorhanden: bool,
    /// Ordner: auf diesem Gerät markiert zum Behalten.
    behalten: bool,
    /// Der Ordner, in dem die Sache liegt.
    parent_id: Option<String>,
    /// Soll genau diese Sache auf den Server?
    auf_server: bool,
    /// Sie liegt in einem Behälter, der auf den Server soll.
    auf_server_geerbt: bool,
}

#[derive(Serialize)]
pub struct Krume {
    id: String,
    name: String,
    behalten: bool,
    auf_server: bool,
    auf_server_geerbt: bool,
}

#[derive(Serialize)]
pub struct DateiSeite {
    files: Vec<DateiAnzeige>,
    /// Dieser Ordner ist auf diesem Gerät nicht gewählt.
    nur_name: bool,
    has_more: bool,
    next_page: Option<usize>,
    breadcrumbs: Vec<Krume>,
}

#[derive(Serialize)]
pub struct Baumordner {
    id: String,
    name: String,
    parent_id: Option<String>,
}

#[derive(Serialize)]
pub struct Baum {
    folders: Vec<Baumordner>,
}

fn anzeige(
    zustand: &Zustand,
    d: Datei,
    markiert: &[String],
    server: &crate::dateien::aufserver::Gewuenscht,
) -> DateiAnzeige {
    DateiAnzeige {
        behalten: markiert.contains(&d.uuid),
        auf_server: server.eigen(&d.uuid),
        auf_server_geerbt: server.geerbt(d.eltern.as_deref()),
        parent_id: d.eltern.clone(),
        vorhanden: d.ist_ordner || d.abdruck.as_deref().is_some_and(|a| zustand.inhalte.hat(a)),
        id: d.uuid.clone(),
        typ: d.anzeigetyp(),
        size: groesse_text(&d),
        bytes: d.groesse,
        name: d.name,
        mime: d.mime,
        updated_at: d.geaendert_at,
    }
}

pub(crate) fn ordner_holen(
    speicher: &Speicher,
    zone: &str,
    id: Option<&str>,
) -> Result<(), String> {
    let Some(id) = id else { return Ok(()) };
    match speicher.datei(id).map_err(fehler)? {
        Some(d) if d.ist_ordner && d.zone == zone && d.papierkorb_at.is_none() => Ok(()),
        _ => Err("This folder no longer exists.".into()),
    }
}

fn lebendig(speicher: &Speicher, id: &str) -> Result<Datei, String> {
    match speicher.datei(id).map_err(fehler)? {
        Some(d) if d.papierkorb_at.is_none() => Ok(d),
        _ => Err("This file no longer exists.".into()),
    }
}

#[tauri::command]
pub async fn dateien_liste(
    zustand: tauri::State<'_, Arc<Zustand>>,
    zone: String,
    ordner: Option<String>,
) -> Result<DateiSeite, String> {
    let zone = zone_pruefen(&zone)?;
    let speicher = zustand.speicher.lock().await;
    let mut liste = speicher
        .dateien_im_ordner(zone, ordner.as_deref())
        .map_err(fehler)?;
    for d in liste.iter_mut().filter(|d| d.ist_ordner) {
        if let Some(stand) = speicher
            .letzte_aenderung_im_ordner(&d.uuid)
            .map_err(fehler)?
        {
            d.geaendert_at = stand;
        }
    }
    // Ordner zuerst, darin das zuletzt Geaenderte oben. Erst hier, weil ein
    // Ordner seinen Stand eben aus seinem Inhalt bekommen hat.
    liste.sort_by_key(|d| {
        (
            !d.ist_ordner,
            std::cmp::Reverse(
                chrono::DateTime::parse_from_rfc3339(&d.geaendert_at)
                    .map(|z| z.timestamp_millis())
                    .unwrap_or(0),
            ),
        )
    });
    let weg = speicher.ordnerweg(ordner.as_deref()).map_err(fehler)?;
    let server = crate::dateien::aufserver::Gewuenscht::lesen(&speicher, &Default::default())
        .map_err(fehler)?;
    let e = zustand.einstellungen.lock().await;
    // Ein nicht gewählter Ordner zeigt nur Unterordner, keine Dateien.
    let nur_name = sichtbare_bereiche(&e, &speicher)
        .zip(ordner.as_deref())
        .is_some_and(|(b, o)| !b.contains(o));
    let markiert = e.behalten.clone();
    drop(e);
    drop(speicher);
    let liste: Vec<Datei> = liste
        .into_iter()
        .filter(|d| !nur_name || d.ist_ordner)
        .collect();

    Ok(DateiSeite {
        files: liste
            .into_iter()
            .map(|d| anzeige(&zustand, d, &markiert, &server))
            .collect(),
        nur_name,
        has_more: false,
        next_page: None,
        breadcrumbs: weg
            .into_iter()
            .map(|d| Krume {
                behalten: markiert.contains(&d.uuid),
                auf_server: server.eigen(&d.uuid),
                auf_server_geerbt: server.geerbt(d.eltern.as_deref()),
                id: d.uuid,
                name: d.name,
            })
            .collect(),
    })
}

#[tauri::command]
pub async fn dateien_baum(
    zustand: tauri::State<'_, Arc<Zustand>>,
    zone: String,
) -> Result<Baum, String> {
    let zone = zone_pruefen(&zone)?;
    let speicher = zustand.speicher.lock().await;
    Ok(Baum {
        folders: speicher
            .ordner_der_zone(zone)
            .map_err(fehler)?
            .into_iter()
            .map(|d| Baumordner {
                id: d.uuid,
                name: d.name,
                parent_id: d.eltern,
            })
            .collect(),
    })
}

#[tauri::command]
pub async fn datei_ordner_anlegen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    zone: String,
    ordner: Option<String>,
    name: String,
) -> Result<String, String> {
    ordner_anlegen(&zustand, &zone, ordner, &name).await
}

/// Einen Ordner anlegen -- auch ein Album (Zone `galerie`). Gibt seine uuid.
pub(crate) async fn ordner_anlegen(
    zustand: &Zustand,
    zone: &str,
    ordner: Option<String>,
    name: &str,
) -> Result<String, String> {
    let zone = zone_pruefen(zone)?;
    let name = name_saeubern(name)?;
    let speicher = zustand.speicher.lock().await;
    ordner_holen(&speicher, zone, ordner.as_deref())?;
    if speicher
        .dateiname_vergeben(zone, ordner.as_deref(), &name, None)
        .map_err(fehler)?
    {
        return Err(NAME_VERGEBEN.into());
    }
    let uuid = uuid::Uuid::new_v4().to_string();
    let eltern = ordner;
    speicher
        .datei_schreiben(
            &Datei {
                uuid: uuid.clone(),
                zone: zone.into(),
                ist_ordner: true,
                eltern: eltern.clone(),
                name,
                ..Default::default()
            },
            Protokoll::Merken,
        )
        .map_err(fehler)?;
    drop(speicher);
    neuen_behaelter_waehlen(zustand, &uuid, eltern.as_deref()).await;
    Ok(uuid)
}

#[tauri::command]
pub async fn datei_umbenennen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    name: String,
) -> Result<(), String> {
    let name = name_saeubern(&name)?;
    let speicher = zustand.speicher.lock().await;
    let mut d = lebendig(&speicher, &id)?;
    if d.name == name {
        return Ok(());
    }
    if speicher
        .dateiname_vergeben(&d.zone, d.eltern.as_deref(), &name, Some(&d.uuid))
        .map_err(fehler)?
    {
        return Err(NAME_VERGEBEN.into());
    }
    d.name = name;
    d.geaendert_at = String::new();
    speicher
        .datei_schreiben(&d, Protokoll::Merken)
        .map_err(fehler)
}

#[tauri::command]
pub async fn datei_verschieben(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    ordner: Option<String>,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;
    let mut d = lebendig(&speicher, &id)?;
    ordner_holen(&speicher, &d.zone, ordner.as_deref())?;
    if let Some(ziel) = ordner.as_deref() {
        if d.ist_ordner && speicher.liegt_in(ziel, &d.uuid).map_err(fehler)? {
            return Err("A folder cannot be inside itself.".into());
        }
    }
    if d.eltern == ordner {
        return Ok(());
    }
    // Zwei Fotos dürfen gleich heißen (`IMG_0001.jpg` von zwei Geräten):
    // In den Medien zählt der Name einer Datei nicht als Kennung.
    let name_zaehlt = d.ist_ordner || d.zone != "galerie";
    if name_zaehlt
        && speicher
            .dateiname_vergeben(&d.zone, ordner.as_deref(), &d.name, Some(&d.uuid))
            .map_err(fehler)?
    {
        return Err(NAME_VERGEBEN.into());
    }
    d.eltern = ordner;
    d.geaendert_at = String::new();
    speicher
        .datei_schreiben(&d, Protokoll::Merken)
        .map_err(fehler)
}

#[tauri::command]
pub async fn datei_papierkorb(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;
    speicher
        .datei_papierkorb(&id, Protokoll::Merken)
        .map_err(fehler)?;
    Ok(())
}

/// Zurück aus dem Papierkorb (vom Papierkorb aus gerufen).
pub async fn wiederherstellen(zustand: &Zustand, id: &str) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;
    speicher
        .datei_wiederherstellen(id, Protokoll::Merken)
        .map_err(fehler)?;
    Ok(())
}

/// Endgültig -- und die Inhalte, die danach niemand mehr nennt, gleich mit.
pub async fn endgueltig(zustand: &Zustand, id: &str) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;
    for abdruck in speicher
        .datei_loeschen(id, Protokoll::Merken)
        .map_err(fehler)?
    {
        if !speicher.abdruck_benutzt(&abdruck).map_err(fehler)? {
            let _ = zustand.inhalte.entfernen(&abdruck);
        }
    }
    Ok(())
}

/// Der Inhalt einer Datei als rohe Bytes -- für Vorschau und Öffnen.
///
/// Mit Obergrenze: Was größer ist, gehört nicht durch die Webansicht, sondern
/// an ein anderes Programm (Öffnen, A6).
#[tauri::command]
pub async fn datei_inhalt(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    const HOECHSTENS: u64 = 64 * 1024 * 1024;
    let d = {
        let speicher = zustand.speicher.lock().await;
        lebendig(&speicher, &id)?
    };
    let abdruck = d.abdruck.ok_or("A folder has no content.")?;
    if d.groesse > HOECHSTENS {
        return Err("This file is too large for the preview.".into());
    }
    if !zustand.inhalte.hat(&abdruck) {
        return Err("The content is not on this device.".into());
    }
    let bytes = zustand
        .inhalte
        .lesen(&abdruck, 0, HOECHSTENS as usize)
        .map_err(fehler)?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Eine Datei mit einem anderen Programm öffnen.
///
/// Die Ablage kennt nur Abdrücke, kein anderes Programm weiß mit
/// `ab/abcdef…` etwas anzufangen. Deshalb entsteht im Zwischenspeicher
/// `oeffnen/<zufall>/<Name>` -- als harte Verknüpfung (kostet keinen Platz,
/// dieselbe Partition), sonst als Kopie. Beim nächsten Start wird der Ordner
/// geleert.
///
/// Am Schreibtisch öffnet die Schale selbst und gibt `None` zurück. Auf
/// Android gibt sie den Pfad zurück; die Oberfläche reicht ihn an
/// `window.openanyOeffnen` (MainActivity.kt), das ihn über den FileProvider
/// an ein anderes Programm gibt.
#[tauri::command]
pub async fn datei_oeffnen(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<Option<String>, String> {
    let d = {
        let speicher = zustand.speicher.lock().await;
        lebendig(&speicher, &id)?
    };
    let abdruck = d.abdruck.ok_or("A folder cannot be opened.")?;
    zum_oeffnen(app, &zustand, &abdruck, &d.name)
}

/// Eine Datei aufs Gerät legen; siehe [`original_aufs_geraet`].
#[tauri::command]
pub async fn datei_aufs_geraet(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<Option<String>, String> {
    let d = {
        let speicher = zustand.speicher.lock().await;
        lebendig(&speicher, &id)?
    };
    let abdruck = d.abdruck.ok_or("A folder cannot be saved as a file.")?;
    original_aufs_geraet(app, &zustand, &abdruck, d.groesse, d.name).await
}

/// Ein Original aufs Gerät legen. Am Schreibtisch wählt der Mensch den Ort, die
/// Antwort ist der Zielpfad (`None`: abgebrochen). Auf dem Handy ist sie der
/// Pfad in der Ablage: MainActivity.kt streamt ihn in den Download-Ordner, ohne
/// die Datei ganz in den Speicher zu laden. Unter iOS kommt eine Kopie in den
/// Ordner der App (`ablagebefehle::dokumente`), die Antwort nennt sie.
pub(crate) async fn original_aufs_geraet(
    app: tauri::AppHandle,
    zustand: &Arc<Zustand>,
    abdruck: &str,
    groesse: u64,
    name: String,
) -> Result<Option<String>, String> {
    von_geraeten_holen(zustand, abdruck, groesse).await?;
    let pfad = zustand
        .inhalte
        .pfad(abdruck)
        .filter(|_| zustand.inhalte.hat(abdruck))
        .ok_or("The content did not arrive.")?;

    #[cfg(target_os = "android")]
    {
        let _ = (app, name);
        Ok(Some(pfad.to_string_lossy().to_string()))
    }
    #[cfg(target_os = "ios")]
    {
        crate::dateien::ablagebefehle::dokumente::ablegen(&app, &pfad, &name, false).map(Some)
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        crate::dateien::ablagebefehle::datei_ablegen_mit_dialog(app, pfad, name).await
    }
}

/// Einen Inhalt der Ablage einem anderen Programm geben -- für Dateien und
/// für Videos der Galerie, die der Videoplayer des Systems
/// abspielt. Siehe `datei_oeffnen` für den Weg über `oeffnen/<zufall>/<Name>`.
pub(crate) fn zum_oeffnen(
    app: tauri::AppHandle,
    zustand: &Zustand,
    abdruck: &str,
    name: &str,
) -> Result<Option<String>, String> {
    let quelle = zustand
        .inhalte
        .pfad(abdruck)
        .filter(|p| p.is_file())
        .ok_or("The content is not on this device.")?;

    let ordner = zustand
        .zwischenspeicher
        .join("oeffnen")
        .join(uuid::Uuid::new_v4().simple().to_string());
    std::fs::create_dir_all(&ordner).map_err(fehler)?;
    let name = name_zum_oeffnen(name);
    let ziel = ordner.join(&name);
    if std::fs::hard_link(&quelle, &ziel).is_err() {
        std::fs::copy(&quelle, &ziel).map_err(fehler)?;
    }

    #[cfg(desktop)]
    {
        use tauri_plugin_opener::OpenerExt;
        if ausfuehrbar(&name) {
            app.opener().reveal_item_in_dir(&ziel).map_err(fehler)?;
        } else {
            app.opener()
                .open_path(ziel.to_string_lossy(), None::<&str>)
                .map_err(fehler)?;
        }
        Ok(None)
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Ok(Some(ziel.to_string_lossy().to_string()))
    }
}

/* ── Inhalte zwischen Geräten (Stufe B) ─────────────────────────────── */

#[cfg(test)]
mod tests {
    #[test]
    fn vorfassungs_name_setzt_den_zusatz_vor_die_endung() {
        use super::vorfassungs_name;
        assert_eq!(
            vorfassungs_name("Antrag.pdf", "vor Bearbeitung"),
            "Antrag (vor Bearbeitung).pdf"
        );
        assert_eq!(
            vorfassungs_name("Antrag", "vor Bearbeitung"),
            "Antrag (vor Bearbeitung)"
        );
        assert_eq!(vorfassungs_name(".pdf", "x"), ".pdf (x)");
    }

    use super::*;

    #[test]
    fn groesse_wie_drueben() {
        let d = |g| Datei {
            groesse: g,
            ..Default::default()
        };
        assert_eq!(groesse_text(&d(0)), "");
        assert_eq!(groesse_text(&d(512)), "512 B");
        assert_eq!(groesse_text(&d(1536)), "1.5 KB");
        assert_eq!(groesse_text(&d(33_594_508)), "32.04 MB");
    }

    #[test]
    fn namen_ohne_verbotene_zeichen() {
        assert_eq!(name_saeubern(" a/b:c ").unwrap(), "abc");
        assert!(name_saeubern("  ").is_err());
        assert!(name_saeubern("..").is_err());
    }

    #[test]
    fn name_zum_oeffnen_bleibt_im_ordner() {
        use super::name_zum_oeffnen;
        assert_eq!(name_zum_oeffnen("Mappe/bild.png"), "bild.png");
        assert_eq!(name_zum_oeffnen(r"..\..\Startup\x.bat"), "x.bat");
        assert_eq!(name_zum_oeffnen("../../.."), "Datei");
        assert_eq!(name_zum_oeffnen(r"a\.."), "Datei");
        assert_eq!(name_zum_oeffnen("C:x.pdf"), "Cx.pdf");
    }

    #[test]
    fn ausfuehrbares_wird_erkannt() {
        use super::ausfuehrbar;
        for name in ["setup.EXE", "x.bat", "start.command", "a.desktop", "b.lnk"] {
            assert!(ausfuehrbar(name), "{name}");
        }
        for name in [
            "Antrag.pdf",
            "bild.png",
            "notiz.md",
            "ohne_endung",
            "archiv.tar.gz",
        ] {
            assert!(!ausfuehrbar(name), "{name}");
        }
    }

    #[test]
    fn die_suche_ignoriert_gross_und_klein_auch_bei_umlauten() {
        assert!(name_passt("Ärztliche Bescheinigung.pdf", "ärzt"));
        assert!(name_passt("05 HGB 02-2026.pdf", "hgb"));
        assert!(!name_passt("Rechnung.pdf", "hgb"));
    }

    #[test]
    fn der_ausschnitt_steht_um_die_fundstelle() {
        let text = format!(
            "{}Die Kündigungsfrist beträgt\ndrei Monate.",
            "x ".repeat(50)
        );
        let a = ausschnitt(&text, "kündigungsfrist").unwrap();
        assert!(a.starts_with('…'));
        assert!(a.contains("Die Kündigungsfrist beträgt drei Monate."));
        assert_eq!(ausschnitt("kurz", "kurz").as_deref(), Some("kurz"));
        assert!(ausschnitt("nichts", "anderes").is_none());
    }
}

#[derive(serde::Serialize)]
pub struct Abgelegt {
    id: String,
    name: String,
    parent_id: String,
}

/// Ein PDF (oder eine Markdown-Fassung) aus den Notizen in eine Akte unter
/// Dokumente: Notiz-Fassungen nach „Notizen", Druckfassungen nach
/// „Druckfassungen". Die Akte entsteht beim ersten Mal. `daten` ist Base64,
/// wie bei `aufs_geraet`; `mime` fehlt bei einem PDF.
///
/// **Mit `verlinken` steht die Fassung auch in der Mappe `mappe`**
/// (docs/plan-verlinkungen-in-mappen.md, V3). Gibt es dort schon eine
/// Fassung unter diesem Namen, wandert sie in den Papierkorb und die neue
/// nimmt ihren Platz ein. Ohne `verlinken` bleibt jede Fassung
/// („Titel (2).pdf").
#[tauri::command]
pub async fn dokument_ablegen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    akte: String,
    name: String,
    daten: String,
    mime: Option<String>,
    verlinken: Option<bool>,
    mappe: Option<u32>,
) -> Result<Abgelegt, String> {
    use base64::Engine;
    let akte = akte.trim().replace(['/', '\\'], "-");
    if akte.is_empty() {
        return Err("No file name.".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(daten.as_bytes())
        .map_err(fehler)?;
    let mut ladung = zustand.inhalte.ladung().map_err(fehler)?;
    ladung.schreiben(&bytes).map_err(fehler)?;
    let (abdruck, groesse) = zustand.inhalte.ablegen(ladung).map_err(fehler)?;

    let speicher = zustand.speicher.lock().await;
    let ordner = match speicher
        .dateien_im_ordner("documents", None)
        .map_err(fehler)?
        .into_iter()
        .find(|d| d.ist_ordner && d.papierkorb_at.is_none() && d.name == akte)
    {
        Some(o) => o.uuid,
        None => {
            let o = Datei {
                uuid: uuid::Uuid::new_v4().to_string(),
                zone: "documents".into(),
                ist_ordner: true,
                name: akte.clone(),
                ..Default::default()
            };
            speicher
                .datei_schreiben(&o, Protokoll::Merken)
                .map_err(fehler)?;
            o.uuid
        }
    };
    let gewuenscht = name.trim().to_string();
    // Die Mappe, in der verlinkt wird. Gibt es sie nicht (mehr), wird nur
    // abgelegt -- die Fassung ist das Wichtigere.
    let mappenpfad = if verlinken == Some(true) {
        crate::notizen::notizbefehle::pfad_zu(&speicher, mappe)
            .ok()
            .map(Option::unwrap_or_default)
    } else {
        None
    };
    if let Some(mp) = &mappenpfad {
        if let Some(vorige) =
            crate::notizen::verlinkungen::vorige_fassung(&speicher, mp, &gewuenscht)
        {
            speicher
                .datei_papierkorb(&vorige, Protokoll::Merken)
                .map_err(fehler)?;
        }
    }
    let name = freier_name(&speicher, "documents", Some(&ordner), &gewuenscht)?;
    let uuid = uuid::Uuid::new_v4().to_string();
    let datei = Datei {
        uuid: uuid.clone(),
        zone: "documents".into(),
        ist_ordner: false,
        eltern: Some(ordner.clone()),
        name: name.clone(),
        groesse,
        mime: mime
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| "application/pdf".into()),
        abdruck: Some(abdruck),
        ..Default::default()
    };
    speicher
        .datei_schreiben(&datei, Protokoll::Merken)
        .map_err(fehler)?;
    if let Some(mp) = &mappenpfad {
        crate::notizen::verlinkungen::fassung_verlinken(&speicher, mp, &gewuenscht, &datei)?;
    }
    drop(speicher);
    // Wer hier ablegt, will die Akte hier sehen -- auch eine, die ein anderes
    // Gerät angelegt hat. Sonst meldet die Oberfläche „abgelegt“, und die
    // Akte zeigt auf einem Telefon mit „ausgewählt“ nur „Nicht auf diesem
    // Gerät“.
    neuen_behaelter_waehlen(&zustand, &ordner, None).await;
    Ok(Abgelegt {
        id: uuid,
        name,
        parent_id: ordner,
    })
}

#[cfg(test)]
mod suche_tests {
    use super::in_dateien;
    use openany_store::{Datei, Protokoll, Speicher};

    fn speicher() -> (Speicher, tempfile::TempDir) {
        let ordner = tempfile::tempdir().unwrap();
        let s = Speicher::oeffnen(ordner.path().join("t.sqlite")).unwrap();
        (s, ordner)
    }

    fn datei(s: &Speicher, uuid: &str, zone: &str, eltern: Option<&str>, name: &str, ordner: bool) {
        let d = Datei {
            uuid: uuid.into(),
            zone: zone.into(),
            ist_ordner: ordner,
            eltern: eltern.map(Into::into),
            name: name.into(),
            groesse: if ordner { 0 } else { 2048 },
            abdruck: (!ordner).then(|| format!("abdruck-{uuid}")),
            ..Default::default()
        };
        s.datei_schreiben(&d, Protokoll::Still).unwrap();
    }

    #[test]
    fn findet_in_dateien_medien_und_dokumenten_mit_weg() {
        let (s, _o) = speicher();
        datei(&s, "o1", "files", None, "Garten", true);
        datei(&s, "d1", "files", Some("o1"), "garten-plan.txt", false);
        datei(&s, "a1", "documents", None, "Gartenvertrag.pdf", false);
        datei(&s, "x1", "files", None, "anderes.txt", false);
        datei(&s, "al1", "galerie", None, "Reisen", true);
        datei(&s, "al2", "galerie", Some("al1"), "Gartenfest", true);
        let bild = Datei {
            uuid: "b1".into(),
            zone: "galerie".into(),
            eltern: Some("al2".into()),
            name: "garten-01.jpg".into(),
            mime: "image/jpeg".into(),
            groesse: 1024,
            abdruck: Some("abdruck-b1".into()),
            ..Default::default()
        };
        s.datei_schreiben(&bild, Protokoll::Still).unwrap();

        let dateien = in_dateien(&s, "files", "garten").unwrap();
        let namen: Vec<_> = dateien.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(namen, ["Garten", "garten-plan.txt"]);
        assert_eq!(dateien[1].pfad, ["Garten"]);
        assert_eq!(dateien[1].size, "2 KB");

        let medien = in_dateien(&s, "galerie", "Garten").unwrap();
        let namen: Vec<_> = medien.iter().map(|f| (f.name.as_str(), f.typ)).collect();
        assert_eq!(
            namen,
            [("Gartenfest", "folder"), ("garten-01.jpg", "image")]
        );
        assert_eq!(medien[0].pfad, ["Reisen"]);
        assert_eq!(medien[1].pfad, ["Reisen", "Gartenfest"]);
        assert!(medien.iter().all(|f| f.bereich == "gallery"));

        let akten = in_dateien(&s, "documents", "garten").unwrap();
        assert_eq!(akten.len(), 1);
        assert_eq!(akten[0].bereich, "documents");
    }

    #[test]
    fn medien_im_papierkorb_fallen_heraus() {
        let (s, _o) = speicher();
        let a = Datei {
            uuid: "al1".into(),
            zone: "galerie".into(),
            ist_ordner: true,
            name: "Alt".into(),
            papierkorb_at: Some("2026-11-01 10:00:00".into()),
            ..Default::default()
        };
        s.datei_schreiben(&a, Protokoll::Still).unwrap();
        datei(&s, "b1", "galerie", Some("al1"), "alt-01.jpg", false);
        assert!(in_dateien(&s, "galerie", "alt").unwrap().is_empty());
    }
}
