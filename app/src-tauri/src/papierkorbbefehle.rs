//! Der Papierkorb -- dieselbe Ansicht wie in der Webapp
//! (`packages/oberflaeche/papierkorb`), mit den Feldnamen von /api/trash.

use crate::dateien::dateibefehle;
use crate::Zustand;
use openany_store::Protokoll;
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize)]
pub struct WeggelegtAnzeige {
    #[serde(rename = "type")]
    art: &'static str,
    id: String,
    name: String,
    context: Option<String>,
    deleted_at: String,
}

#[derive(Serialize)]
pub struct PapierkorbSeite {
    items: Vec<WeggelegtAnzeige>,
    next_page: Option<usize>,
}

/// Nur die Arten, die dieses Programm traegt -- eine andere Zeichenkette von
/// der Oberflaeche wird abgewiesen und nicht in eine Tabelle uebersetzt.
fn papierkorb_art(art: &str) -> Result<openany_client::Art, String> {
    match openany_client::Art::aus(art) {
        a @ (openany_client::Art::Notiz
        | openany_client::Art::Kalender
        | openany_client::Art::Termin
        | openany_client::Art::Kontakt) => Ok(a),
        _ => Err("The trash here does not know this kind.".into()),
    }
}

#[tauri::command]
pub async fn papierkorb_liste(
    zustand: tauri::State<'_, Arc<Zustand>>,
    seite: Option<usize>,
) -> Result<PapierkorbSeite, String> {
    let speicher = zustand.speicher.lock().await;
    let seite = seite.unwrap_or(1).max(1);
    let (liste, weitere) = speicher
        .papierkorb_seite(seite)
        .map_err(|e| e.to_string())?;

    Ok(PapierkorbSeite {
        items: liste
            .into_iter()
            .map(|w| WeggelegtAnzeige {
                art: w.art,
                id: w.schluessel,
                name: w.name,
                context: w.kontext,
                deleted_at: w.seit,
            })
            .collect(),
        next_page: weitere.then_some(seite + 1),
    })
}

#[tauri::command]
pub async fn papierkorb_zurueck(
    zustand: tauri::State<'_, Arc<Zustand>>,
    art: String,
    id: String,
) -> Result<(), String> {
    // Dateien, Akten, Alben und Bilder (openany_store::papierkorb_ist_datei).
    if openany_store::papierkorb_ist_datei(&art) {
        return dateibefehle::wiederherstellen(&zustand, &id).await;
    }
    let art = papierkorb_art(&art)?;
    let speicher = zustand.speicher.lock().await;

    speicher
        .wiederherstellen(&art, &id, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    Ok(())
}

/// Endgueltig -- samt Grabstein im Protokoll, damit die Gegenseite es nicht
/// zurueckspielt. Ein Kontaktfoto geht mit.
#[tauri::command]
pub async fn papierkorb_endgueltig(
    zustand: tauri::State<'_, Arc<Zustand>>,
    art: String,
    id: String,
) -> Result<(), String> {
    if openany_store::papierkorb_ist_datei(&art) {
        return dateibefehle::endgueltig(&zustand, &id).await;
    }
    let art = papierkorb_art(&art)?;
    let speicher = zustand.speicher.lock().await;

    if art == openany_client::Art::Kontakt {
        speicher
            .kontaktfoto_uebernehmen(&id, None, None, Protokoll::Still)
            .map_err(|e| e.to_string())?;
    }

    speicher
        .loeschen(&art, &id, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    Ok(())
}
