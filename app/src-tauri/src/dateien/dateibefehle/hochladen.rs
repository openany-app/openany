//! Neue Dateien annehmen, stückweise, und Fassungen ersetzen.

use super::*;

/// Ein Hochladen anmelden. Gibt das Kennzeichen zurück, unter dem die Stücke
/// kommen.
#[tauri::command]
pub async fn datei_hochladen_beginnen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    zone: String,
    ordner: Option<String>,
    name: String,
    mime: String,
) -> Result<String, String> {
    let zone = zone_pruefen(&zone)?.to_string();
    let name = name_saeubern(&name)?;
    if zone != "galerie" {
        let speicher = zustand.speicher.lock().await;
        ordner_holen(&speicher, &zone, ordner.as_deref())?;
    }
    let ladung = zustand.inhalte.ladung().map_err(fehler)?;
    let kennzeichen = uuid::Uuid::new_v4().simple().to_string();
    zustand.hochladungen.lock().map_err(fehler)?.insert(
        kennzeichen.clone(),
        Hochladen {
            ladung,
            zone,
            ordner,
            name,
            mime,
        },
    );
    Ok(kennzeichen)
}

/// Ein Stück, Base64 (siehe `src/quellen/dateien.js`, warum nicht roh).
/// Gibt zurück, wie viel bisher angekommen ist.
#[tauri::command]
pub async fn datei_hochladen_stueck(
    zustand: tauri::State<'_, Arc<Zustand>>,
    kennzeichen: String,
    stueck: String,
) -> Result<u64, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(stueck.as_bytes())
        .map_err(|_| "A chunk arrived unreadable.".to_string())?;
    let mut alle = zustand.hochladungen.lock().map_err(fehler)?;
    let h = alle
        .get_mut(&kennzeichen)
        .ok_or("This save is not (or no longer) registered.")?;
    h.ladung.schreiben(&bytes).map_err(fehler)?;
    Ok(h.ladung.groesse())
}

/// Fertig: ablegen und eintragen. Ist der Name im Ordner vergeben, bekommt
/// die neue Datei „Name (2).pdf" -- ein Hochladen soll nichts überschreiben.
#[tauri::command]
pub async fn datei_hochladen_fertig(
    zustand: tauri::State<'_, Arc<Zustand>>,
    kennzeichen: String,
) -> Result<String, String> {
    let h = {
        let alle = zustand.hochladungen.lock().map_err(fehler)?;
        let zone = alle
            .get(&kennzeichen)
            .map(|h| h.zone.clone())
            .ok_or("This save is not (or no longer) registered.")?;
        drop(alle);
        if zone == "galerie" {
            return Err("Pictures are saved via the gallery.".into());
        }
        hochladen_nehmen(&zustand, &kennzeichen, &zone)?
    };
    let (abdruck, groesse) = zustand.inhalte.ablegen(h.ladung).map_err(fehler)?;
    datei_eintragen(
        &zustand, abdruck, groesse, h.zone, h.ordner, &h.name, h.mime,
    )
    .await
}

/// Eine abgelegte Datei eintragen -- unter einem freien Namen, damit nichts
/// überschrieben wird. Gemeinsam fuer das Hochladen aus der Oberflaeche und
/// die Warteschlange (`uebernahme.rs`).
pub(crate) async fn datei_eintragen(
    zustand: &Zustand,
    abdruck: String,
    groesse: u64,
    zone: String,
    ordner: Option<String>,
    name: &str,
    mime: String,
) -> Result<String, String> {
    let speicher = zustand.speicher.lock().await;
    let name = freier_name(&speicher, &zone, ordner.as_deref(), name)?;
    let uuid = uuid::Uuid::new_v4().to_string();
    speicher
        .datei_schreiben(
            &Datei {
                uuid: uuid.clone(),
                zone,
                ist_ordner: false,
                eltern: ordner,
                name,
                groesse,
                mime: if mime.is_empty() {
                    "application/octet-stream".into()
                } else {
                    mime
                },
                abdruck: Some(abdruck),
                ..Default::default()
            },
            Protokoll::Merken,
        )
        .map_err(fehler)?;
    Ok(uuid)
}

/// Den INHALT einer Datei ersetzen -- gleiche Kennung, gleicher Platz,
/// gleicher Name. Die Stuecke kommen wie beim Hochladen
/// (`datei_hochladen_beginnen` + `_stueck`), nur das Ende ist ein anderes.
///
/// Gebraucht von der Texterkennung (`@oberflaeche/texterkennung`): Sie
/// schreibt eine unsichtbare Textebene in ein eingescanntes PDF. Eine NEUE
/// Datei daneben waere falsch -- Verweise, Freigaben und der Platz in der
/// Akte haengen an der alten. Der Abgleich sieht einen neuen Abdruck und
/// traegt den Inhalt hinaus wie jede andere Aenderung.
///
/// Der alte Inhalt wird weggeraeumt, wenn ihn sonst niemand mehr nennt.
///
/// MIT `vorfassung` (der PDF-Betrachter beim Speichern ausgefuellter
/// Formulare) bleibt er stattdessen als eigene Datei
/// „Name (vor Bearbeitung).pdf" im Papierkorb. `vorfassung` ist der Zusatz in
/// der Sprache der Oberflaeche („vor Bearbeitung", „before editing" …) -- der
/// Rueckweg ohne Versionsgeschichte.
#[tauri::command]
pub async fn datei_ersetzen_fertig(
    zustand: tauri::State<'_, Arc<Zustand>>,
    kennzeichen: String,
    id: String,
    vorfassung: Option<String>,
) -> Result<(), String> {
    let d = {
        let speicher = zustand.speicher.lock().await;
        lebendig(&speicher, &id)?
    };
    if d.ist_ordner {
        return Err("A folder has no content.".into());
    }
    let h = hochladen_nehmen(&zustand, &kennzeichen, &d.zone)?;
    let (abdruck, groesse) = zustand.inhalte.ablegen(h.ladung).map_err(fehler)?;

    let speicher = zustand.speicher.lock().await;
    // Noch einmal lesen: Waehrend die Stuecke kamen, kann die Datei
    // umbenannt oder verschoben worden sein -- das soll nicht verloren gehen.
    let mut d = lebendig(&speicher, &id)?;
    let vorher = d.clone();
    let alt = d.abdruck.replace(abdruck);
    d.groesse = groesse;
    if !h.mime.is_empty() {
        d.mime = h.mime;
    }
    d.geaendert_at = String::new();
    speicher
        .datei_schreiben(&d, Protokoll::Merken)
        .map_err(fehler)?;
    let zusatz = vorfassung
        .map(|z| z.trim().to_string())
        .filter(|z| !z.is_empty());
    if let (Some(zusatz), true) = (zusatz, alt.is_some()) {
        // Eine zweite Zeile mit dem alten Abdruck, gleich in den Papierkorb.
        // Der Inhalt bleibt in der Ablage, weil diese Zeile ihn nennt.
        let name = freier_name(
            &speicher,
            &vorher.zone,
            vorher.eltern.as_deref(),
            &vorfassungs_name(&vorher.name, &zusatz),
        )?;
        let kopie = Datei {
            uuid: uuid::Uuid::new_v4().to_string(),
            name,
            geaendert_at: String::new(),
            ..vorher
        };
        speicher
            .datei_schreiben(&kopie, Protokoll::Merken)
            .map_err(fehler)?;
        speicher
            .datei_papierkorb(&kopie.uuid, Protokoll::Merken)
            .map_err(fehler)?;
    } else if let Some(alt) = alt {
        if !speicher.abdruck_benutzt(&alt).map_err(fehler)? {
            let _ = zustand.inhalte.entfernen(&alt);
        }
    }
    Ok(())
}

/// („Vertrag.pdf", „vor Bearbeitung") → „Vertrag (vor Bearbeitung).pdf".
pub(super) fn vorfassungs_name(name: &str, zusatz: &str) -> String {
    match name.rfind('.') {
        Some(punkt) if punkt > 0 => format!("{} ({zusatz}){}", &name[..punkt], &name[punkt..]),
        _ => format!("{name} ({zusatz})"),
    }
}

#[tauri::command]
pub async fn datei_hochladen_abbrechen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    kennzeichen: String,
) -> Result<(), String> {
    if let Some(h) = zustand
        .hochladungen
        .lock()
        .map_err(fehler)?
        .remove(&kennzeichen)
    {
        zustand.inhalte.verwerfen(h.ladung);
    }
    Ok(())
}

pub(crate) fn freier_name(
    speicher: &Speicher,
    zone: &str,
    ordner: Option<&str>,
    name: &str,
) -> Result<String, String> {
    if !speicher
        .dateiname_vergeben(zone, ordner, name, None)
        .map_err(fehler)?
    {
        return Ok(name.to_string());
    }
    let (stamm, endung) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 2..1000 {
        let versuch = format!("{stamm} ({n}){endung}");
        if !speicher
            .dateiname_vergeben(zone, ordner, &versuch, None)
            .map_err(fehler)?
        {
            return Ok(versuch);
        }
    }
    Err(NAME_VERGEBEN.into())
}
