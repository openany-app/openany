//! Der Kalender -- dieselbe Arbeitsflaeche wie in der Webapp
//! (`packages/oberflaeche/kalender`), mit den Feldnamen von /api/calendars und
//! /api/events. Ids sind hier die uuids. Zeiten gehen durch
//! `kalenderbuch::zeit`, damit der Abdruck dem des Servers gleicht.

use crate::kalender::projektkalender;
use crate::Zustand;
use openany_store::{kalenderbuch, Kalender, Protokoll, Speicher, Termin};
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize)]
pub struct KalenderAnzeige {
    id: String,
    name: String,
    color: String,
    /// Kein Abo-Abgleich und kein Abo-Link ohne Server.
    sync_url: Option<String>,
    /// Ein Kalender, den jemand in einem Hub teilt: Name, Farbe und Bestand
    /// bleiben beim Besitzer.
    nur_lesen: bool,
    /// Bei `nur_lesen`: ob Termine darin geschrieben werden duerfen (Stufe
    /// „bearbeiten", docs/plan-kalender-bearbeiten.md).
    termine_schreiben: bool,
    /// Aus welchem Projekt, von wem -- nur bei `nur_lesen`.
    projekt: Option<String>,
    von: Option<String>,
}

#[derive(Serialize)]
pub struct TerminAnzeige {
    id: String,
    calendar_id: String,
    title: String,
    description: String,
    location: String,
    start_date: String,
    end_date: String,
    is_all_day: bool,
    rrule: String,
    rrule_until: Option<String>,
    exdates: String,
    /// Minuten vor Beginn; leer = keine Erinnerung (K3).
    reminder: String,
    /// Der Rest der Wiederholungsregel (`INTERVAL=2;BYDAY=TU`), leer = nur
    /// die Frequenz.
    rrule_parts: String,
    /// Ein einzeln geändertes Vorkommen: die Serie und der ursprüngliche
    /// Beginn (`YYYYMMDDTHHMMSS`). Die Serie lässt es beim Auffalten aus.
    series: String,
    occurrence: String,
    color: String,
}

/// `sync_url` traegt hier doppelt: Die Oberflaeche zeigt die Adresse damit an
/// UND leitet daraus ab, dass in diesen Kalender nicht geschrieben wird
/// (`beschreibbare` in KalenderArbeitsflaeche.vue). Beides ist dasselbe
/// Merkmal, also soll es auch dasselbe Feld sein.
fn kalender_anzeige(k: Kalender) -> KalenderAnzeige {
    KalenderAnzeige {
        id: k.uuid,
        name: k.name,
        color: k.farbe,
        sync_url: k.abo_url,
        nur_lesen: false,
        termine_schreiben: true,
        projekt: None,
        von: None,
    }
}

pub(crate) fn termin_anzeige(t: Termin, farbe: &str) -> TerminAnzeige {
    let f = t.felder;
    TerminAnzeige {
        id: t.uuid,
        calendar_id: t.kalender_uuid,
        title: f.titel,
        description: f.beschreibung,
        location: f.ort,
        start_date: f.beginn,
        end_date: f.ende,
        is_all_day: f.ganztags,
        rrule: if f.rrule.is_empty() {
            "NONE".into()
        } else {
            f.rrule
        },
        rrule_until: Some(f.rrule_bis).filter(|s| !s.is_empty()),
        exdates: f.exdates,
        reminder: f.erinnerung,
        rrule_parts: f.regel,
        series: f.serie,
        occurrence: f.vorkommen,
        color: farbe.to_string(),
    }
}

fn kalender_holen(speicher: &Speicher, id: &str) -> Result<Kalender, String> {
    speicher
        .kalender(id)
        .map_err(|e| e.to_string())?
        .filter(|k| k.papierkorb_at.is_none())
        .ok_or_else(|| "This calendar no longer exists.".to_string())
}

#[tauri::command]
pub async fn kalenderbuch_kalender(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<KalenderAnzeige>, String> {
    let mut liste: Vec<KalenderAnzeige> = {
        let speicher = zustand.speicher.lock().await;
        speicher
            .kalender_alle()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(kalender_anzeige)
            .collect()
    };
    // Dahinter, was andere in meinen Projekten teilen (4c) -- aus der Ablage.
    for (projekt, g) in projektkalender::fremde(&zustand).await {
        liste.push(KalenderAnzeige {
            id: format!("p:{}", g.uuid),
            name: g.name,
            color: g.color,
            sync_url: None,
            nur_lesen: true,
            termine_schreiben: g.stufe == "edit"
                && projektkalender::freigabe_von_kalender(&format!("p:{}", g.uuid)).is_some(),
            projekt: Some(projekt),
            von: Some(g.von_name),
        });
    }
    Ok(liste)
}

/// Einen Kalender anlegen.
///
/// `abo_url` ist die Adresse eines ICS-Feeds; leer oder fehlend heisst: ein
/// eigener Kalender. Geprueft wird sie in `openany_sync::adresse_pruefen`.
#[tauri::command]
pub async fn kalenderbuch_kalender_anlegen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
    farbe: Option<String>,
    abo_url: Option<String>,
) -> Result<KalenderAnzeige, String> {
    let abo = abo_url
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());

    if let Some(u) = &abo {
        openany_sync::adresse_pruefen(u).map_err(|e| e.to_string())?;
    }

    let speicher = zustand.speicher.lock().await;
    let kalender = Kalender {
        uuid: uuid::Uuid::new_v4().to_string(),
        name,
        // Dieselbe Vorgabe wie drueben (CalendarController::store).
        farbe: farbe
            .filter(|f| !f.is_empty())
            .unwrap_or_else(|| "#4f46e5".into()),
        abo_url: abo,
        zuletzt_geholt: None,
        papierkorb_at: None,
        geaendert_at: String::new(),
    };

    speicher
        .kalender_schreiben(&kalender, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    Ok(kalender_anzeige(kalender_holen(&speicher, &kalender.uuid)?))
}

/// Einen abonnierten Kalender jetzt auffrischen.
///
/// Von Hand angestossen. Regelmaessig passiert dasselbe im Hintergrund --
/// das ist der naechste Schritt und steht noch nicht.
#[tauri::command]
pub async fn kalenderbuch_abo_auffrischen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<Abo, String> {
    // Die Quelle wird VOR dem Schloss gebaut und das Holen laeuft ausserhalb:
    // Ein Netzabruf kann dreissig Sekunden dauern, und so lange darf nichts
    // anderes in der App auf den Speicher warten muessen.
    let quelle = openany_sync::UeberDasNetz::neu().map_err(|e| e.to_string())?;

    let kalender = kalender_holen(&*zustand.speicher.lock().await, &id)?;

    if !kalender.ist_abo() {
        return Err("This calendar is not a subscription.".into());
    }

    let bericht = openany_sync::auffrischen(&*zustand.speicher, &kalender, &quelle)
        .await
        .map_err(|e| e.to_string())?;

    Ok(Abo {
        neu: bericht.neu,
        geaendert: bericht.geaendert,
        entfernt: bericht.entfernt,
        unveraendert: bericht.unveraendert,
        uebersprungen: bericht.uebersprungen,
    })
}

/// Was ein Auffrischen ergeben hat -- fuer die Oberflaeche.
#[derive(Serialize)]
pub struct Abo {
    neu: usize,
    geaendert: usize,
    entfernt: usize,
    unveraendert: usize,
    uebersprungen: Vec<String>,
}

/// Einen Kalender aendern.
///
/// Bei `abo_url` heisst ein leerer Text: Abo aufgeben, der Kalender bleibt
/// mit seinen Terminen stehen. Ein fehlendes Feld heisst: unveraendert.
#[tauri::command]
pub async fn kalenderbuch_kalender_aendern(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    name: Option<String>,
    farbe: Option<String>,
    abo_url: Option<String>,
) -> Result<KalenderAnzeige, String> {
    if let Some(u) = abo_url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        openany_sync::adresse_pruefen(u).map_err(|e| e.to_string())?;
    }

    let speicher = zustand.speicher.lock().await;
    let mut kalender = kalender_holen(&speicher, &id)?;

    if let Some(n) = name {
        kalender.name = n;
    }
    if let Some(f) = farbe {
        kalender.farbe = f;
    }
    if let Some(u) = abo_url {
        let u = u.trim().to_string();
        // Eine neue Adresse heisst: noch nie geholt. Sonst haelte der
        // Auffrischer die alte Stunde fuer die neue.
        if kalender.abo_url.as_deref() != Some(u.as_str()) {
            kalender.zuletzt_geholt = None;
        }
        kalender.abo_url = Some(u).filter(|u| !u.is_empty());
    }
    kalender.geaendert_at = String::new();

    speicher
        .kalender_schreiben(&kalender, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    Ok(kalender_anzeige(kalender_holen(&speicher, &id)?))
}

/// In den Papierkorb -- wie drueben (SoftDeletes). Die Termine bleiben liegen
/// und tauchen mit dem Kalender wieder auf, wenn er zurueckgeholt wird.
#[tauri::command]
pub async fn kalenderbuch_kalender_loeschen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;

    speicher
        .papierkorb(&openany_client::Art::Kalender, &id, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
pub async fn kalenderbuch_termine(
    zustand: tauri::State<'_, Arc<Zustand>>,
    von: String,
    bis: String,
) -> Result<Vec<TerminAnzeige>, String> {
    let mut liste: Vec<TerminAnzeige> = {
        let speicher = zustand.speicher.lock().await;

        // Nur Termine lebender Kalender -- wie drueben, wo die Abfrage ueber die
        // Kalender des Menschen laeuft. Die Farbe reist mit, wie dort.
        let farben: std::collections::HashMap<String, String> = speicher
            .kalender_alle()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|k| (k.uuid, k.farbe))
            .collect();

        speicher
            .termine_im_fenster(&von, &bis)
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter_map(|t| {
                let farbe = farben.get(&t.kalender_uuid)?.clone();
                Some(termin_anzeige(t, &farbe))
            })
            .collect()
    };

    // Geteilte Kalender aus Projekten (4c), dieselbe Fensterregel.
    let (von_t, bis_t) = (format!("{von}T00:00:00"), format!("{bis}T23:59:59"));
    for (_, g) in projektkalender::fremde(&zustand).await {
        for (uuid, f) in &g.termine {
            let t = Termin {
                uuid: format!("p:{}:{uuid}", g.uuid),
                kalender_uuid: format!("p:{}", g.uuid),
                felder: openany_client::Terminfelder::aus_eintrag(f),
                papierkorb_at: None,
                geaendert_at: String::new(),
            };
            if openany_store::kalenderbuch::im_fenster(&t, &von_t, &bis_t) {
                liste.push(termin_anzeige(t, &g.color));
            }
        }
    }
    Ok(liste)
}

/// Die Frequenz aus der Arbeitsfläche. Die Regel darüber hinaus (von außen
/// gekommen, siehe `Terminfelder::regel`) bleibt, solange die Frequenz
/// bleibt -- wer sie ändert, meint eine neue Wiederholung.
pub(crate) fn wiederholung_setzen(
    felder: &mut openany_client::Terminfelder,
    rrule: Option<String>,
) {
    let neu = rrule
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| "NONE".into());
    let alt = if felder.rrule.is_empty() {
        "NONE"
    } else {
        felder.rrule.as_str()
    };
    if !neu.eq_ignore_ascii_case(alt) {
        felder.regel.clear();
    }
    felder.rrule = neu;
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn kalenderbuch_termin_speichern(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: Option<String>,
    kalender: String,
    titel: String,
    beschreibung: Option<String>,
    ort: Option<String>,
    beginn: String,
    ende: String,
    ganztags: bool,
    rrule: Option<String>,
    erinnerung: Option<String>,
) -> Result<TerminAnzeige, String> {
    // Nur eine Zahl (Minuten vor Beginn) zählt, sonst keine Erinnerung.
    let erinnerung = erinnerung
        .map(|e| e.trim().to_string())
        .filter(|e| e.parse::<u32>().is_ok())
        .unwrap_or_default();
    // In einem fremden geteilten Kalender (Stufe „bearbeiten"): ueber den Hub.
    if let Some(freigabe) = projektkalender::freigabe_von_kalender(&kalender) {
        let uuid = id
            .as_deref()
            .and_then(projektkalender::termin_kennung)
            .map(|(_, u)| u.to_string());
        let (termin, farbe) =
            projektkalender::termin_speichern(&zustand, freigabe, uuid, |felder| {
                felder.titel = titel;
                felder.beschreibung = beschreibung.unwrap_or_default();
                felder.ort = ort.unwrap_or_default();
                felder.beginn = kalenderbuch::zeit(&beginn);
                felder.ende = kalenderbuch::zeit(&ende);
                felder.ganztags = ganztags;
                wiederholung_setzen(felder, rrule);
                felder.erinnerung = erinnerung;
            })
            .await?;
        return Ok(termin_anzeige(termin, &farbe));
    }
    let speicher = zustand.speicher.lock().await;
    let farbe = kalender_holen(&speicher, &kalender)?.farbe;
    let uuid = id
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

    // Was die Arbeitsflaeche nicht kennt (Serienende, Ausnahmen), bleibt
    // stehen: Ein Termin, der beim Umbenennen seine Ausnahmen verliert, ist
    // ein Datenverlust ohne Fehlermeldung.
    let mut felder = speicher
        .termin(&uuid)
        .map_err(|e| e.to_string())?
        .map(|t| t.felder)
        .unwrap_or_default();

    felder.titel = titel;
    felder.beschreibung = beschreibung.unwrap_or_default();
    felder.ort = ort.unwrap_or_default();
    felder.beginn = kalenderbuch::zeit(&beginn);
    felder.ende = kalenderbuch::zeit(&ende);
    felder.ganztags = ganztags;
    wiederholung_setzen(&mut felder, rrule);
    felder.erinnerung = erinnerung;

    let termin = Termin {
        uuid: uuid.clone(),
        kalender_uuid: kalender,
        felder,
        papierkorb_at: None,
        geaendert_at: String::new(),
    };

    speicher
        .termin_schreiben(&termin, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    Ok(termin_anzeige(termin, &farbe))
}

/// Eine ICS-Datei in einen eigenen Kalender einlesen (docs/plan-kalender-e2e.md).
///
/// Die uuid eines Termins folgt aus Kalender und `UID` der Datei: Wer
/// dieselbe Datei zweimal einliest, aendert die Termine, statt sie zu
/// verdoppeln.
#[tauri::command]
pub async fn kalenderbuch_ics_einlesen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    kalender: String,
    text: String,
) -> Result<IcsEingelesen, String> {
    let speicher = zustand.speicher.lock().await;
    if kalender_holen(&speicher, &kalender)?.ist_abo() {
        return Err("A subscription cannot be written to.".into());
    }
    let gelesen = openany_sync::ics_lesen(&text);
    let mut neu = 0;
    let kennung = |schluessel: &str| {
        uuid::Uuid::new_v5(
            &uuid::Uuid::NAMESPACE_URL,
            format!("{kalender}|{schluessel}").as_bytes(),
        )
    };
    for mut t in gelesen.termine {
        let uuid = if t.uid.is_empty() {
            uuid::Uuid::new_v4()
        } else if !t.felder.vorkommen.is_empty() {
            // Ein verschobenes Vorkommen: neben seiner Serie, nicht über ihr.
            t.felder.serie = kennung(&t.uid).to_string();
            kennung(&format!("{}#{}", t.uid, t.felder.vorkommen))
        } else {
            kennung(&t.uid)
        };
        speicher
            .termin_schreiben(
                &Termin {
                    uuid: uuid.to_string(),
                    kalender_uuid: kalender.clone(),
                    felder: t.felder,
                    papierkorb_at: None,
                    geaendert_at: String::new(),
                },
                Protokoll::Merken,
            )
            .map_err(|e| e.to_string())?;
        neu += 1;
    }
    Ok(IcsEingelesen {
        neu,
        uebersprungen: gelesen.uebersprungen,
    })
}

#[derive(Serialize)]
pub struct IcsEingelesen {
    neu: usize,
    uebersprungen: Vec<String>,
}

/// Einen Kalender als ICS-Text -- die Oberflaeche speichert ihn als Datei.
#[tauri::command]
pub async fn kalenderbuch_ics(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<String, String> {
    let speicher = zustand.speicher.lock().await;
    let kalender = kalender_holen(&speicher, &id)?;
    let termine: Vec<_> = speicher
        .termine_im_kalender(&id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|t| (t.uuid, t.felder))
        .collect();
    Ok(openany_sync::ics_schreiben(
        &kalender.name,
        &openany_sync::ics_ordnen(termine),
    ))
}

#[tauri::command]
pub async fn termin_papierkorb(
    zustand: tauri::State<'_, Arc<Zustand>>,
    uuid: String,
) -> Result<(), String> {
    // In einem fremden geteilten Kalender: endgueltig, ueber den Hub.
    if let Some((freigabe, termin)) = projektkalender::termin_kennung(&uuid) {
        return projektkalender::termin_loeschen(&zustand, freigabe, termin).await;
    }
    let speicher = zustand.speicher.lock().await;
    serie_wegwerfen(&speicher, &uuid)
}

/// Einen Termin in den Papierkorb -- eine Serie samt ihren verschobenen
/// Vorkommen, die ohne sie nichts bedeuten.
pub(crate) fn serie_wegwerfen(speicher: &Speicher, uuid: &str) -> Result<(), String> {
    let vorkommen: Vec<String> = match speicher.termin(uuid).map_err(|e| e.to_string())? {
        Some(t) => speicher
            .termine_im_kalender(&t.kalender_uuid)
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|v| v.felder.serie == uuid && v.papierkorb_at.is_none())
            .map(|v| v.uuid)
            .collect(),
        None => Vec::new(),
    };
    for u in std::iter::once(uuid.to_string()).chain(vorkommen) {
        speicher
            .papierkorb(&openany_client::Art::Termin, &u, Protokoll::Merken)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
