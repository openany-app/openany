//! Das Adressbuch -- dieselbe Arbeitsflaeche wie in der Webapp
//! (`packages/oberflaeche/adressbuch`), mit den Feldnamen von /api/contacts.
//! Ids sind die uuids. Das Foto kommt als fertige Adresse (`data:`) mit: Es
//! gibt keinen Server, der es unter einer URL ausliefert.

use crate::abgleich::serverabgleich;
use crate::Zustand;
use openany_store::{Kontakt, Protokoll, Speicher};
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize)]
pub struct FotoAnzeige {
    hash: String,
    url: String,
}

#[derive(Serialize)]
pub struct KontaktAnzeige {
    id: String,
    display_name: String,
    channels: Vec<openany_store::Weg>,
    photo: Option<FotoAnzeige>,
}

/// Welche Bildart die Bytes tragen -- fuer die `data:`-Adresse.
fn bildart(bytes: &[u8]) -> &'static str {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        [b'G', b'I', b'F', ..] => "image/gif",
        _ => "image/jpeg",
    }
}

fn kontakt_anzeige(speicher: &Speicher, k: Kontakt) -> Result<KontaktAnzeige, String> {
    use base64::Engine;

    let photo = match &k.foto {
        Some(hash) => speicher
            .kontaktfoto(&k.uuid)
            .map_err(|e| e.to_string())?
            .map(|bytes| FotoAnzeige {
                hash: hash.clone(),
                url: format!(
                    "data:{};base64,{}",
                    bildart(&bytes),
                    base64::engine::general_purpose::STANDARD.encode(&bytes)
                ),
            }),
        None => None,
    };

    Ok(KontaktAnzeige {
        id: k.uuid,
        display_name: k.anzeigename,
        channels: k.wege,
        photo,
    })
}

fn kontakt_holen(speicher: &Speicher, id: &str) -> Result<Kontakt, String> {
    speicher
        .kontakt(id)
        .map_err(|e| e.to_string())?
        .filter(|k| k.papierkorb_at.is_none())
        .ok_or_else(|| "This contact no longer exists.".to_string())
}

#[tauri::command]
pub async fn adressbuch_kontakte(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<KontaktAnzeige>, String> {
    let speicher = zustand.speicher.lock().await;
    let liste = speicher.kontakte().map_err(|e| e.to_string())?;

    liste
        .into_iter()
        .map(|k| kontakt_anzeige(&speicher, k))
        .collect()
}

/// Anlegen oder aendern. Wie drueben (`Contact::wegeSetzen`): leere Zeilen
/// fallen weg, eine leere Beschriftung ist keine.
#[tauri::command]
pub async fn adressbuch_speichern(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: Option<String>,
    name: String,
    wege: Vec<openany_store::Weg>,
) -> Result<KontaktAnzeige, String> {
    let speicher = zustand.speicher.lock().await;
    let uuid = id
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

    // Foto, Pruefungen und PGP-Schluessel bleiben, wie sie sind -- das
    // Formular aendert keins davon (Schluessel: pgpkontakt.rs).
    let vorher = speicher.kontakt(&uuid).map_err(|e| e.to_string())?;
    let foto = vorher.as_ref().and_then(|k| k.foto.clone());
    let wege_vorher = vorher.as_ref().map(|k| k.wege.clone()).unwrap_or_default();
    let geprueft = vorher.map(|k| k.geprueft).unwrap_or_default();

    let wege = wege
        .into_iter()
        .filter_map(|mut w| {
            w.wert = w.wert.trim().to_string();
            w.beschriftung = w
                .beschriftung
                .map(|b| b.trim().to_string())
                .filter(|b| !b.is_empty());
            (!w.wert.is_empty()).then_some(w)
        })
        .collect();

    let mut k = Kontakt {
        uuid: uuid.clone(),
        anzeigename: name.trim().to_string(),
        wege,
        foto,
        papierkorb_at: None,
        geaendert_at: String::new(),
        geprueft,
    };
    k.pgp_uebernehmen(&wege_vorher);
    speicher
        .kontakt_schreiben(&k, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    kontakt_anzeige(&speicher, kontakt_holen(&speicher, &uuid)?)
}

/// Liegen beim Server verschluesselte Kontakte, die dieses Geraet noch nicht
/// lesen kann? Dann zeigt das Adressbuch „erscheint nach der Freigabe".
#[tauri::command]
pub async fn adressbuch_wartet(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<bool, String> {
    Ok(serverabgleich::adressbuch_wartet_marke(&zustand).exists())
}

#[tauri::command]
pub async fn adressbuch_loeschen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;

    speicher
        .papierkorb(&openany_client::Art::Kontakt, &id, Protokoll::Merken)
        .map_err(|e| e.to_string())?;

    Ok(())
}

/// Das Foto als Base64 -- die Oberflaeche hat es vorher verkleinert.
#[tauri::command]
pub async fn adressbuch_foto_setzen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    bild: String,
) -> Result<(), String> {
    use base64::Engine;

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(bild.trim())
        .map_err(|_| "The picture cannot be read.".to_string())?;
    let speicher = zustand.speicher.lock().await;
    kontakt_holen(&speicher, &id)?;

    speicher
        .kontaktfoto_setzen(&id, &bytes)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn adressbuch_foto_entfernen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;

    speicher
        .kontaktfoto_entfernen(&id)
        .map_err(|e| e.to_string())
}
