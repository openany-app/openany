//! Die Notizen-Arbeitsflaeche ist dieselbe wie in der Webapp
//! (`packages/oberflaeche/notizen`). Diese Befehle liefern ihr, was drueben
//! die Endpunkte unter /api/notes liefern -- in denselben Feldnamen (`id`,
//! `title`, `note_folder_id` …), damit `src/quellen/notizen.js` nur umverpackt
//! und nichts umbenennt.
//!
//! `id` ist hier die `zk_id` (Text), Mappen-Ids sind Abdruecke der Pfade
//! (openany_store::mappen_id).

use crate::Zustand;
use openany_store::{mappen_id, Filter, Notiz, Protokoll, Speicher};
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize)]
pub struct NotizKurz {
    id: String,
    title: String,
    note_folder_id: Option<u32>,
    updated_at: String,
    access: &'static str,
    /// Ein Board (packages/oberflaeche/notizen/boardnotiz.js): Die Liste
    /// kommt ohne Inhalt, das Symbol soll trotzdem stimmen.
    board: bool,
}

/// Der Anfang des Textes einer Board-Notiz -- wie `BOARD_KOPF` in boardnotiz.js.
pub(crate) const BOARD_KOPF: &str = "---\nopenany: board\n---\n";

#[derive(Serialize)]
pub struct NotizVoll {
    /// Von diesem Stand geht ein Editor aus, der die Notiz jetzt oeffnet --
    /// er nennt ihn beim Speichern wieder.
    stand: String,
    id: String,
    title: String,
    content: String,
    note_folder_id: Option<u32>,
    updated_at: String,
    access: &'static str,
}

#[derive(Serialize)]
pub struct Notizseite {
    items: Vec<NotizKurz>,
    next_page: Option<usize>,
}

#[derive(Serialize)]
pub struct MappeAnzeige {
    updated_at: Option<String>,
    id: u32,
    name: String,
    parent_id: Option<u32>,
    /// Die Angaben der Druckfassung -- wie drueben `note_folders.druckfassung`.
    druckfassung: Option<serde_json::Value>,
}

#[derive(Serialize)]
pub struct Titel {
    id: String,
    title: String,
}

#[derive(Serialize)]
pub struct TagAnzeige {
    tag: String,
    count: usize,
}

fn mappe_von(n: &Notiz) -> Option<u32> {
    n.mappe.as_deref().filter(|m| !m.is_empty()).map(mappen_id)
}

pub(crate) fn voll(n: Notiz) -> NotizVoll {
    NotizVoll {
        note_folder_id: mappe_von(&n),
        stand: openany_sync::notizstand(&n.titel, &n.inhalt),
        id: n.zk_id,
        title: n.titel,
        content: n.inhalt,
        updated_at: n.geaendert_at,
        access: "owner",
    }
}

/// Id -> Pfad. Eine unbekannte Id ist ein Fehler und nicht die Wurzel: Wer
/// eine Notiz in eine eben geloeschte Mappe schiebt, soll das hoeren, statt sie
/// still ganz oben wiederzufinden.
pub(crate) fn pfad_zu(speicher: &Speicher, id: Option<u32>) -> Result<Option<String>, String> {
    match id {
        None => Ok(None),
        Some(id) => speicher
            .mappen_pfad(id)
            .map_err(|e| e.to_string())?
            .map(Some)
            .ok_or_else(|| "This folder no longer exists.".to_string()),
    }
}

#[tauri::command]
pub async fn notizbuch_liste(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mappe: Option<u32>,
    seite: Option<usize>,
    tag: Option<String>,
    suche: Option<String>,
) -> Result<Notizseite, String> {
    let speicher = zustand.speicher.lock().await;
    let seite = seite.unwrap_or(1).max(1);
    let filter = Filter {
        mappe: pfad_zu(&speicher, mappe)?,
        ueberall: false,
        tag: tag.filter(|t| !t.is_empty()),
        suche,
    };
    let ergebnis = speicher
        .notizliste(&filter, seite)
        .map_err(|e| e.to_string())?;

    Ok(Notizseite {
        items: ergebnis
            .notizen
            .into_iter()
            .map(|n| NotizKurz {
                board: n.inhalt.starts_with(BOARD_KOPF),
                note_folder_id: mappe_von(&n),
                id: n.zk_id,
                title: n.titel,
                updated_at: n.geaendert_at,
                access: "owner",
            })
            .collect(),
        next_page: ergebnis.weitere.then_some(seite + 1),
    })
}

#[tauri::command]
pub async fn notizbuch_notiz(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<NotizVoll, String> {
    let speicher = zustand.speicher.lock().await;

    speicher
        .notiz(&id)
        .map_err(|e| e.to_string())?
        .filter(|n| !n.im_papierkorb())
        .map(voll)
        .ok_or_else(|| "This note no longer exists.".to_string())
}

#[tauri::command]
pub async fn notizbuch_anlegen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    titel: String,
    inhalt: String,
    mappe: Option<u32>,
) -> Result<NotizVoll, String> {
    let speicher = zustand.speicher.lock().await;
    let zk_id = freie_zk_id(&speicher)?;
    let notiz = Notiz {
        zk_id: zk_id.clone(),
        titel,
        inhalt,
        mappe: pfad_zu(&speicher, mappe)?,
        papierkorb_at: None,
        geaendert_at: String::new(),
    };

    // MERKEN: eine Aenderung dieses Geraets, beim naechsten Lauf hinueber.
    speicher
        .notiz_schreiben(&notiz, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    speicher
        .notiz(&zk_id)
        .map_err(|e| e.to_string())?
        .map(voll)
        .ok_or_else(|| "The note could not be created.".to_string())
}

/// Aendern, was mitkommt. `mappe_setzen` unterscheidet "nach ganz oben"
/// (`mappe: null`) von "Mappe nicht anfassen" -- beides waere sonst `null`.
///
/// `stand`: von welchem Stand der Editor ausging (`NotizVoll::stand`). Hat der
/// Abgleich die Notiz seither geaendert, bleibt die andere Fassung als Kopie
/// (`openany_sync::notiz_speichern`).
#[tauri::command]
pub async fn notizbuch_aendern(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    titel: Option<String>,
    inhalt: Option<String>,
    mappe_setzen: Option<bool>,
    mappe: Option<u32>,
    stand: Option<String>,
) -> Result<NotizVoll, String> {
    // BEARBEITET JEMAND VOR ORT diese Notiz (sie liegt in einer Mappe, die
    // dieses Geraet zum Bearbeiten in ein lokales Projekt freigibt)? Dann
    // wartet das eigene Speichern -- sonst gaebe es zwei Fassungen. Und
    // umgekehrt haelt, wer hier schreibt, die Sperre selbst (sperren.rs).
    {
        use openany_nahbereich::Gastgeber;
        let g = &zustand.gastgeber;
        if let Some(ich) = g.person() {
            let selbst = openany_nahbereich::sperren::Halter {
                personen_id: ich.personen_id.clone(),
                name: ich.name.clone(),
                geraet: String::new(),
            };
            if let Ok(mut s) = g.sperren.lock() {
                if let Err(h) = s.nehmen(&id, selbst) {
                    return Err(format!(
                        "{} is editing this note nearby right now -- saving works again once {} is done.",
                        h.name, h.name
                    ));
                }
            }
        }
    }
    let speicher = zustand.speicher.lock().await;
    let mut notiz = speicher
        .notiz(&id)
        .map_err(|e| e.to_string())?
        .filter(|n| !n.im_papierkorb())
        .ok_or_else(|| "This note no longer exists.".to_string())?;

    let fort = || "This note no longer exists.".to_string();
    if let Some(i) = inhalt {
        let neuer_stand =
            openany_sync::notiz_speichern(&speicher, &id, titel.as_deref(), &i, stand.as_deref())
                .map_err(|e| e.to_string())?
                .ok_or_else(fort)?;
        if !mappe_setzen.unwrap_or(false) {
            let gespeichert = speicher
                .notiz(&id)
                .map_err(|e| e.to_string())?
                .ok_or_else(fort)?;
            return Ok(NotizVoll {
                stand: neuer_stand,
                ..voll(gespeichert)
            });
        }
        notiz = speicher
            .notiz(&id)
            .map_err(|e| e.to_string())?
            .ok_or_else(fort)?;
    } else if let Some(t) = titel {
        notiz.titel = t;
    }
    if mappe_setzen.unwrap_or(false) {
        notiz.mappe = pfad_zu(&speicher, mappe)?;
    }
    notiz.geaendert_at = String::new();

    speicher
        .notiz_schreiben(&notiz, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    speicher
        .notiz(&id)
        .map_err(|e| e.to_string())?
        .map(voll)
        .ok_or_else(|| "The note could not be saved.".to_string())
}

/// Ein Anhang, wie ihn die geteilte Notiz-Oberflaeche braucht.
#[derive(Serialize)]
pub struct AnhangAnzeige {
    /// Mappenpfad|Pfad -- wie auf der Leitung. Die Oberflaeche reicht ihn
    /// nur durch (drueben ist es eine Nummer).
    id: String,
    /// Der relative Pfad, wie er im Notiztext steht -- der Schluessel, unter
    /// dem `assetResolver` nachschlaegt.
    path: String,
    target_type: String,
    target_uuid: String,
    /// Wo die Bytes auf DIESEM Geraet liegen -- `None`, wenn sie fehlen.
    ///
    /// **Er reist mit der Liste und wird nicht einzeln erfragt**, weil
    /// `assetResolver` synchron ist: Er bekommt einen Pfad und muss sofort
    /// eine Adresse liefern. Ein Nachschlagen je Bild waere ein Aufruf je
    /// Zeichenvorgang.
    pfad: Option<String>,
}

/// Die Anhaenge einer Mappe -- Zuordnung von Pfad im Text zu Bild oder Datei.
///
/// **Ein Bild wird als VORSCHAU eingebettet**, wenn eine da ist. Dieselbe
/// Wahl trifft die Webapp (`?thumb=1`): Im Flusstext ist das Vorschaubild die
/// richtige Groesse, und ein Geraet "bei Bedarf" hat das Original oft gar
/// nicht -- die Vorschau dagegen immer.
#[tauri::command]
pub async fn notizbuch_anhaenge(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mappe: Option<u32>,
) -> Result<Vec<AnhangAnzeige>, String> {
    let speicher = zustand.speicher.lock().await;

    // Die Oberflaeche kennt die Mappe als Id, der Anhang haengt am PFAD --
    // so kommt er ueber die Leitung, und so heisst die Mappe im Speicher.
    let pfad = match mappe {
        None => String::new(),
        Some(id) => speicher
            .mappen()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|m| m.id == id)
            .map(|m| m.pfad)
            .unwrap_or_default(),
    };

    let mut liste = Vec::new();

    for a in speicher
        .anhaenge_der_mappe(&pfad)
        .map_err(|e| e.to_string())?
    {
        /*
         * DIE ABDRUECKE STEHEN AM ANHANG, nicht am Ziel.
         *
         * Ein Bild an einer Notiz hat hier keine Bildzeile: Drueben haelt
         * "Regel 1" es aus dem `media`-Strom heraus, es reist als Anhang.
         * Wer `speicher.bild(ziel_uuid)` fragte, bekaeme `None` -- und die
         * Notiz zeigte weiter nichts.
         *
         * Vorschau zuerst: Im Flusstext ist sie die richtige Groesse, und auf
         * einem Geraet "bei Bedarf" ist sie oft die einzige, die da ist.
         */
        let abdruck = a.vorschau.clone().or_else(|| a.abdruck.clone());

        liste.push(AnhangAnzeige {
            id: a.schluessel(),
            pfad: abdruck.and_then(|a| {
                zustand
                    .inhalte
                    .pfad(&a)
                    .filter(|p| p.is_file())
                    .map(|p| p.to_string_lossy().to_string())
            }),
            path: a.pfad,
            target_type: a.ziel_art,
            target_uuid: a.ziel_uuid,
        });
    }

    Ok(liste)
}

#[tauri::command]
pub async fn notizbuch_mappen(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<MappeAnzeige>, String> {
    let speicher = zustand.speicher.lock().await;

    // Die Angaben einmal fuer alle Mappen, nicht je Mappe eine Abfrage.
    let angaben: std::collections::HashMap<String, serde_json::Value> = speicher
        .mappenangaben_alle()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter_map(|a| {
            let wert = serde_json::from_str(a.druckfassung.as_deref()?).ok()?;
            Some((a.pfad, wert))
        })
        .collect();
    let stand = speicher
        .mappen_letzte_aenderung()
        .map_err(|e| e.to_string())?;

    Ok(speicher
        .mappen()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|m| MappeAnzeige {
            druckfassung: angaben.get(&m.pfad).cloned(),
            updated_at: stand.get(&m.pfad).cloned(),
            id: m.id,
            name: m.name,
            parent_id: m.eltern_id,
        })
        .collect())
}

/// Die Angaben der Druckfassung an einer Mappe aufheben -- sie reisen im
/// Abgleich (`note_folder`). Die Quellenliste daneben bleibt, wie sie ist.
#[tauri::command]
pub async fn notizbuch_druckfassung_setzen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: u32,
    angaben: serde_json::Value,
) -> Result<(), String> {
    if !angaben.is_object() {
        return Err("Expected an object.".into());
    }
    let speicher = zustand.speicher.lock().await;
    let pfad = pfad_zu(&speicher, Some(id))?.unwrap_or_default();
    let mut m = speicher
        .mappenangaben(&pfad)
        .map_err(|e| e.to_string())?
        .unwrap_or(openany_store::Mappenangaben {
            pfad: pfad.clone(),
            ..Default::default()
        });
    m.druckfassung = Some(angaben.to_string());
    m.geaendert_at = String::new();
    speicher
        .mappenangaben_schreiben(&m, openany_store::Protokoll::Merken)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn notizbuch_mappe_anlegen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
    eltern: Option<u32>,
) -> Result<u32, String> {
    let speicher = zustand.speicher.lock().await;
    let eltern = pfad_zu(&speicher, eltern)?;
    let pfad = speicher
        .mappe_anlegen(eltern.as_deref(), &name)
        .map_err(|e| e.to_string())?;

    Ok(mappen_id(&pfad))
}

#[tauri::command]
pub async fn notizbuch_mappe_umbenennen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: u32,
    name: String,
) -> Result<u32, String> {
    let speicher = zustand.speicher.lock().await;
    let pfad = pfad_zu(&speicher, Some(id))?.unwrap_or_default();
    let neu = speicher
        .mappe_umbenennen(&pfad, &name)
        .map_err(|e| e.to_string())?;

    Ok(mappen_id(&neu))
}

/// `modus`: `delete_notes` oder `move_to_parent` -- dieselben Woerter wie drueben.
#[tauri::command]
pub async fn notizbuch_mappe_loeschen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: u32,
    modus: String,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;
    let pfad = pfad_zu(&speicher, Some(id))?.unwrap_or_default();

    speicher
        .mappe_loeschen(&pfad, modus == "delete_notes")
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn notizbuch_titel(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<Titel>, String> {
    let speicher = zustand.speicher.lock().await;

    Ok(speicher
        .notiztitel()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(id, title)| Titel { id, title })
        .collect())
}

#[tauri::command]
pub async fn notizbuch_aufloesen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    ziel: String,
) -> Result<Option<Titel>, String> {
    let speicher = zustand.speicher.lock().await;

    Ok(speicher
        .verweisziel(&ziel)
        .map_err(|e| e.to_string())?
        .map(|n| Titel {
            id: n.zk_id,
            title: n.titel,
        }))
}

#[tauri::command]
pub async fn notizbuch_tags(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<TagAnzeige>, String> {
    let speicher = zustand.speicher.lock().await;

    Ok(speicher
        .notiztags()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(tag, count)| TagAnzeige { tag, count })
        .collect())
}

#[tauri::command]
pub async fn notizbuch_rueckverweise(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<Vec<Titel>, String> {
    let speicher = zustand.speicher.lock().await;

    Ok(speicher
        .rueckverweise(&id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(id, title)| Titel { id, title })
        .collect())
}

/// Der Notiz-Graph in der Form, die drueben `/api/notes/graph` liefert --
/// `NotesGraph.vue` (im Paket) zeichnet beides.
#[tauri::command]
pub async fn notizbuch_graph(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<serde_json::Value, String> {
    let speicher = zustand.speicher.lock().await;
    let g = speicher.notizgraph().map_err(|e| e.to_string())?;
    // Boards (boardnotiz.js) zeichnet der Graph mit eigener Form.
    let ist_board = |id: &str| {
        speicher
            .notiz(id)
            .ok()
            .flatten()
            .is_some_and(|n| n.inhalt.starts_with(BOARD_KOPF))
    };
    Ok(serde_json::json!({
        "nodes": g.knoten.iter().map(|k| serde_json::json!({
            "id": k.id,
            "title": k.titel,
            "folder": k.mappe,
            "group": k.gruppe,
            "groupName": k.gruppenname,
            "board": ist_board(&k.id),
        })).collect::<Vec<_>>(),
        "edges": g.kanten.iter().map(|(von, nach)| serde_json::json!({ "from": von, "to": nach })).collect::<Vec<_>>(),
        "tags": g.tags.iter().map(|(tag, zahl)| serde_json::json!({ "tag": tag, "count": zahl })).collect::<Vec<_>>(),
        "tagEdges": g.tag_kanten.iter().map(|(notiz, tag)| serde_json::json!({ "note": notiz, "tag": tag })).collect::<Vec<_>>(),
    }))
}

#[tauri::command]
pub async fn notiz_papierkorb(
    zustand: tauri::State<'_, Arc<Zustand>>,
    zk_id: String,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;

    speicher
        .papierkorb(&openany_client::Art::Notiz, &zk_id, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    Ok(())
}

/// Eine freie `zk_id` im Zettlr-Format -- dieselbe Regel wie drueben in
/// `Note::generateZkId()`: bei Kollision je eine Sekunde weiter.
fn freie_zk_id(speicher: &Speicher) -> Result<String, String> {
    let mut moment = chrono::Local::now();

    for _ in 0..86_400 {
        let vorschlag = moment.format("%Y%m%d%H%M%S").to_string();

        if speicher
            .notiz(&vorschlag)
            .map_err(|e| e.to_string())?
            .is_none()
        {
            return Ok(vorschlag);
        }

        moment += chrono::Duration::seconds(1);
    }

    Err("No free ID found.".into())
}
