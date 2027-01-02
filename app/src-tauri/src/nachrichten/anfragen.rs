//! Anfragen von Unbekannten ueber openany, annehmen und blockieren
//! (docs/plan-nachrichten-anfragen.md).
//!
//! Gemerkt wird es auf dem Server: Nur er kann Blockierte aussperren, bevor
//! etwas ankommt, Speicher belegt oder das Geraet weckt. Hier wird
//! entschluesselt und angezeigt. Vor Ort gilt ein eigener Weg ohne Server
//! (direktbefehle.rs).

use crate::nachrichten::nachrichtenbefehle::{melden, server_zaehlung_vergessen};
use crate::projekte::einladungen::{self, HubEinladung};
use crate::Zustand;
use openany_client::{Kontaktschritt, OpenanyClient};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Was eine Person schrieb, bevor sie angenommen ist.
#[derive(Debug, Serialize, PartialEq)]
pub struct Anfrage {
    name: String,
    /// Aelteste zuerst.
    texte: Vec<Anfragetext>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Anfragetext {
    text: String,
    zeit: String,
    /// Liess sich nicht entschluesseln.
    unlesbar: bool,
}

/// Was der Dialog „Anfragen" zeigt.
#[derive(Serialize)]
pub struct Anfragen {
    personen: Vec<Anfrage>,
    hubs: Vec<HubEinladung>,
}

#[derive(Serialize)]
pub struct Blockiert {
    name: String,
    seit: Option<String>,
}

/// Filter fuer den Verlauf: Anfragen holt [`nachrichten_anfragen`].
pub(crate) fn ohne_anfragen() -> (String, String) {
    ("ohne_anfragen".into(), "1".into())
}

async fn verbunden(zustand: &Arc<Zustand>) -> Result<OpenanyClient, String> {
    crate::abgleich::serverabgleich::server_client(zustand)
        .await
        .ok_or_else(|| "Not connected to openany.de.".to_string())
}

/// Die Zeilen des Servers (neueste zuerst) je Absender zusammengefasst.
fn je_absender(zeilen: &[Value]) -> Vec<Anfrage> {
    let mut anfragen: Vec<Anfrage> = Vec::new();
    for z in zeilen {
        let Some(name) = z.pointer("/sender/name").and_then(Value::as_str) else {
            continue;
        };
        let feld = |f: &str| {
            z.get(f)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let text = Anfragetext {
            text: feld("body"),
            zeit: feld("created_at"),
            unlesbar: feld("e2e") == "unlesbar",
        };
        match anfragen.iter_mut().find(|a| a.name == name) {
            Some(a) => a.texte.insert(0, text),
            None => anfragen.push(Anfrage {
                name: name.to_string(),
                texte: vec![text],
            }),
        }
    }
    anfragen
}

/// Die openany-Namen aus dem Adressbuch, klein geschrieben.
async fn im_adressbuch(zustand: &Zustand) -> BTreeSet<String> {
    zustand
        .speicher
        .lock()
        .await
        .kontakte()
        .unwrap_or_default()
        .into_iter()
        .filter(|k| k.papierkorb_at.is_none())
        .flat_map(|k| k.wege)
        .filter(|w| w.art == "openany")
        .map(|w| w.wert.trim().to_lowercase())
        .filter(|n| !n.is_empty())
        .collect()
}

/// Offene Anfragen und Einladungen in Hubs. Wer mit seinem openany-Namen im Adressbuch steht, ist
/// bekannt und wird gleich angenommen -- das Adressbuch ist verschluesselt,
/// der Server kann das nicht selbst.
#[tauri::command]
pub async fn nachrichten_anfragen(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Anfragen, String> {
    let client = verbunden(&zustand).await?;
    let mut roh = client
        .nachrichten_anfragen()
        .await
        .map_err(|e| e.to_string())?;
    let bekannt = im_adressbuch(&zustand).await;
    let mut angenommen = BTreeSet::new();
    for name in unbekannte(&roh) {
        if bekannt.contains(&name.to_lowercase())
            && client
                .nachrichten_kontakt(Kontaktschritt::Annehmen, &name)
                .await
                .is_ok()
        {
            angenommen.insert(name);
        }
    }

    let hubs = einladungen::lesen(&zustand, &client, &roh).await;
    let Some(zeilen) = roh.get_mut("items").and_then(Value::as_array_mut) else {
        return Ok(Anfragen {
            personen: Vec::new(),
            hubs,
        });
    };
    if !angenommen.is_empty() {
        zeilen.retain(|z| {
            z.pointer("/sender/name")
                .and_then(Value::as_str)
                .is_none_or(|n| !angenommen.contains(n))
        });
        server_zaehlung_vergessen();
        melden(&app);
    }

    crate::nachrichten::direktpost::entschluesseln(&zustand, &client, zeilen.iter_mut().collect())
        .await;
    Ok(Anfragen {
        personen: je_absender(zeilen),
        hubs,
    })
}

/// Wer geschrieben oder eingeladen hat, ohne angenommen zu sein.
fn unbekannte(roh: &Value) -> BTreeSet<String> {
    let liste = |feld: &str| {
        roh.get(feld)
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
    };
    let schreibende = liste("items")
        .iter()
        .filter_map(|z| z.pointer("/sender/name"));
    let einladende = liste("einladungen")
        .iter()
        .filter(|e| e.get("bekannt").and_then(Value::as_bool) == Some(false))
        .filter_map(|e| e.get("von"));
    schreibende
        .chain(einladende)
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

async fn schritt(zustand: &Arc<Zustand>, was: Kontaktschritt, name: &str) -> Result<(), String> {
    verbunden(zustand)
        .await?
        .nachrichten_kontakt(was, name)
        .await
        .map_err(|e| e.to_string())?;
    server_zaehlung_vergessen();
    Ok(())
}

#[tauri::command]
pub async fn nachrichten_annehmen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
) -> Result<(), String> {
    schritt(&zustand, Kontaktschritt::Annehmen, &name).await
}

#[tauri::command]
pub async fn nachrichten_blockieren(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
) -> Result<(), String> {
    schritt(&zustand, Kontaktschritt::Blockieren, &name).await
}

#[tauri::command]
pub async fn nachrichten_freigeben(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
) -> Result<(), String> {
    schritt(&zustand, Kontaktschritt::Freigeben, &name).await
}

#[tauri::command]
pub async fn nachrichten_blockierte(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<Blockiert>, String> {
    let roh = verbunden(&zustand)
        .await?
        .nachrichten_blockierte()
        .await
        .map_err(|e| e.to_string())?;
    Ok(roh
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|z| {
            Some(Blockiert {
                name: z.get("name")?.as_str()?.to_string(),
                seit: z.get("seit").and_then(Value::as_str).map(str::to_string),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn je_absender_eine_anfrage_aelteste_nachricht_zuerst() {
        let zeile = |name: &str, text: &str, zeit: &str| json!({ "sender": { "name": name }, "body": text, "created_at": zeit, "e2e": "verschluesselt" });
        let a = je_absender(&[
            zeile("Beispiel A", "zwei", "2"),
            zeile("Beispiel B", "hallo", "2"),
            zeile("Beispiel A", "eins", "1"),
            json!({ "sender": null, "body": "ohne Absender" }),
        ]);
        let texte: Vec<(&str, Vec<&str>)> = a
            .iter()
            .map(|a| {
                (
                    a.name.as_str(),
                    a.texte.iter().map(|t| t.text.as_str()).collect(),
                )
            })
            .collect();
        assert_eq!(
            texte,
            [
                ("Beispiel A", vec!["eins", "zwei"]),
                ("Beispiel B", vec!["hallo"])
            ]
        );
    }

    #[test]
    fn unbekannte_schreiben_oder_laden_ein() {
        let roh = json!({
            "items": [{ "sender": { "name": "Beispiel A" } }, { "sender": null }],
            "einladungen": [
                { "von": "Beispiel B", "bekannt": false },
                { "von": "Beispiel C", "bekannt": true },
            ],
        });
        let namen: Vec<String> = unbekannte(&roh).into_iter().collect();
        assert_eq!(namen, ["Beispiel A", "Beispiel B"]);
        assert!(unbekannte(&json!({})).is_empty());
    }

    #[test]
    fn unlesbares_ist_als_solches_zu_erkennen() {
        let a = je_absender(&[
            json!({ "sender": { "name": "Beispiel A" }, "body": "", "e2e": "unlesbar" }),
        ]);
        assert!(a[0].texte[0].unlesbar);
    }
}
