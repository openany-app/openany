//! Die Startseite -- dieselben Kacheln wie in der Webapp
//! (`packages/oberflaeche/start/HomeDashboard.vue`), mit der Antwortform von
//! /api/dashboard, aber nur fuer das, was dieses Programm traegt: Termine der
//! laufenden Woche, zuletzt bearbeitete Notizen, Zahl der Kontakte.

use crate::kalender::kalenderbefehle::{termin_anzeige, TerminAnzeige};
use crate::projekte::projektbefehle;
use crate::Zustand;
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize)]
pub struct StartKalender {
    id: String,
    color: String,
}

#[derive(Serialize)]
pub struct StartNotiz {
    id: String,
    title: String,
    updated_at: String,
}

#[derive(Serialize)]
pub struct StartKontakte {
    total: usize,
}

#[derive(Serialize)]
pub struct StartUebersicht {
    events: Vec<TerminAnzeige>,
    calendars: Vec<StartKalender>,
    notes: Vec<StartNotiz>,
    contacts: StartKontakte,
    files: Vec<StartDatei>,
    projects: Vec<projektbefehle::StartHub>,
}

#[derive(Serialize)]
pub struct StartDatei {
    id: String,
    name: String,
    zone: String,
    size: u64,
    /// Ordner, Akte oder Album, in dem die Datei liegt -- damit ein Klick auf
    /// der Startseite gleich dorthin springt. `None` = oberste Ebene.
    folder_id: Option<String>,
}

#[tauri::command]
pub async fn start_uebersicht(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<StartUebersicht, String> {
    use chrono::Datelike;

    let speicher = zustand.speicher.lock().await;

    // Die laufende Woche, Montag bis Sonntag -- wie die Kachel sie zeigt.
    let heute = chrono::Local::now().date_naive();
    let montag = heute - chrono::Duration::days(i64::from(heute.weekday().num_days_from_monday()));
    let sonntag = montag + chrono::Duration::days(6);

    let kalender = speicher.kalender_alle().map_err(|e| e.to_string())?;
    let farben: std::collections::HashMap<String, String> = kalender
        .iter()
        .map(|k| (k.uuid.clone(), k.farbe.clone()))
        .collect();

    let events = speicher
        .termine_im_fenster(&montag.to_string(), &sonntag.to_string())
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter_map(|t| {
            let farbe = farben.get(&t.kalender_uuid)?.clone();
            Some(termin_anzeige(t, &farbe))
        })
        .collect();

    let notes = speicher
        .neueste_notizen(3)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|n| StartNotiz {
            id: n.zk_id,
            title: n.titel,
            updated_at: n.geaendert_at,
        })
        .collect();

    let total = speicher.kontakte_anzahl().map_err(|e| e.to_string())?;

    let files = speicher
        .zuletzt_geaendert(3)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|d| StartDatei {
            folder_id: speicher
                .datei(&d.uuid)
                .ok()
                .flatten()
                .and_then(|v| v.eltern),
            id: d.uuid,
            name: d.name,
            zone: d.zone,
            size: d.groesse,
        })
        .collect();

    Ok(StartUebersicht {
        events,
        calendars: kalender
            .into_iter()
            .map(|k| StartKalender {
                id: k.uuid,
                color: k.farbe,
            })
            .collect(),
        notes,
        contacts: StartKontakte { total },
        files,
        projects: projektbefehle::start_hubs(&speicher, zustand.gastgeber.as_ref()),
    })
}
