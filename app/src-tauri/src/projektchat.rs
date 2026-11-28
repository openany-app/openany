//! Projektschluessel + Projektchat Ende-zu-Ende (docs/plan-projektchat-e2e.md, 3b).
//!
//! **Der Schluessel pflegt sich selbst**: Wer den Chat
//! oeffnet oder schreibt, holt seine Kiste -- und erledigt nebenbei, was der
//! Server als offen meldet:
//!
//! - noch keine Fassung: Fassung 1 anlegen, Kisten fuer alle Mitglieder mit
//!   Kontoschluessel;
//! - Wechsel faellig (jemand ist gegangen): neue Fassung, Kisten fuer alle
//!   Verbliebenen;
//! - einem Mitglied fehlt die Kiste der gueltigen Fassung: nachreichen.
//!
//! Gespeichert wird der Projektschluessel hier nicht: Die Kiste liegt beim
//! Server und ist in Millisekunden geoeffnet. So gibt es keinen zweiten Ort,
//! an dem ein Schluessel veralten kann.
//!
//! Die Antworten haben die Form des Servers (`ProjectMessageResource`) --
//! die Chat-Ansicht kommt aus dem Paket (`ProjectChat.vue`). `body` traegt
//! den entschluesselten Text, `e2e` sagt `verschluesselt` oder `unlesbar`.

use std::sync::Arc;

use openany_client::{Method, OpenanyClient};
use openany_direktpost::{Kontoschluessel, Verschluesselt};
use serde_json::{json, Value};

use crate::direktpost;
use crate::Zustand;

fn text(e: impl ToString) -> String {
    e.to_string()
}

fn gueltige_uuid(projekt: &str) -> Result<&str, String> {
    if projekt.is_empty() || projekt.contains('/') || projekt.contains("..") {
        return Err("No project given.".into());
    }
    Ok(projekt)
}

pub(crate) use openany_hub::hubschluessel::{schluessel_vergessen, Verzeichnisse};

/// Den Hub-Schluessel -- eine Minute lang aus dem Zwischenspeicher
/// (`openany_hub::hubschluessel`). `None`: Dieses Geraet hat (noch) keinen.
pub(crate) async fn schluessel(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
) -> Result<Option<Kontoschluessel>, String> {
    openany_hub::hubschluessel::schluessel(zustand.as_ref(), client, projekt).await
}

/// Eine Nachricht vom Server oeffnen -- an Ort und Stelle.
pub(crate) async fn oeffnen(
    p: Option<&Kontoschluessel>,
    projekt: &str,
    verz: &mut Verzeichnisse<'_>,
    m: &mut Value,
) {
    let von = m
        .pointer("/user/name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let version = m.get("version").and_then(Value::as_u64).unwrap_or(0) as u32;
    let geraet = m.get("geraet").and_then(Value::as_i64).unwrap_or(0);
    let v = Verschluesselt {
        inhalt: m
            .get("inhalt")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        signatur: m
            .get("signatur")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    };
    let mut gelesen = None;
    match (p, verz.ed25519(&von, geraet).await) {
        (Some(p), Some(ed)) => {
            match openany_direktpost::projekt_oeffnen(p, projekt, &von, version, &v, &ed) {
                Ok(i) => gelesen = Some(i.text),
                Err(e) => {
                    eprintln!("Hub {projekt}: von {von} (Geraet {geraet}) nicht zu oeffnen: {e}")
                }
            }
        }
        (None, _) => eprintln!("Hub {projekt}: kein Hub-Schluessel hier"),
        (_, None) => {
            eprintln!("Hub {projekt}: Geraet {geraet} von {von} nicht im vertrauten Verzeichnis")
        }
    }
    if let Some(o) = m.as_object_mut() {
        o.remove("inhalt");
        o.remove("signatur");
        match gelesen {
            Some(t) => {
                o.insert("body".into(), Value::String(t));
                o.insert("e2e".into(), Value::String("verschluesselt".into()));
            }
            None => {
                o.insert("body".into(), Value::String(String::new()));
                o.insert("e2e".into(), Value::String("unlesbar".into()));
            }
        }
    }
}

pub(crate) async fn verbunden(zustand: &Arc<Zustand>) -> Result<OpenanyClient, String> {
    crate::server_client(zustand)
        .await
        .ok_or_else(|| "Not connected to openany.de.".to_string())
}

// --- Projektname (3c) ----------------------------------------------------------

/// Den Namen aus einer Server-Antwort (ProjectResource, DeltaFeed) oeffnen --
/// `None`, wenn er nicht verschluesselt ist oder hier nicht aufgeht.
pub(crate) async fn name_oeffnen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    e: &serde_json::Map<String, Value>,
) -> Option<String> {
    openany_hub::hubschluessel::name_oeffnen(zustand.as_ref(), client, projekt, e).await
}

/// Den Namen verschluesselt setzen (nur der Eigentuemer; das prueft der Server).
pub(crate) async fn name_setzen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    name: &str,
) -> Result<Value, String> {
    let p = schluessel(zustand, client, projekt)
        .await?
        .ok_or("This device has no key for this project yet.")?;
    let ich = direktpost::schluessel(zustand)?;
    let (v, version) =
        openany_direktpost::projektfeld_verschluesseln(&ich, &p, projekt, "name", name.trim())
            .map_err(text)?;
    client
        .projekt_senden(
            Method::PUT,
            &format!("/projects/{projekt}"),
            Some(json!({ "name_inhalt": v.inhalt, "name_signatur": v.signatur, "name_version": version })),
        )
        .await
        .map_err(text)
}

/// Den Namen hier im Speicher nachziehen -- sonst stuende bis zum naechsten
/// Abgleich der alte da.
async fn name_hier(
    zustand: &Arc<Zustand>,
    projekt: &str,
    name: &str,
    rolle: &str,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;
    let mut p = speicher
        .projekt(projekt)
        .map_err(text)?
        .unwrap_or(openany_store::Projekt {
            uuid: projekt.to_string(),
            name: String::new(),
            rolle: rolle.to_string(),
            geaendert_at: String::new(),
            mitgliederliste: None,
            auf_server: true,
        });
    p.name = name.trim().to_string();
    // Wer hier einen Namen beim Server setzt, hat das Projekt dort.
    p.auf_server = true;
    speicher.projekt_schreiben(&p).map_err(text)
}

#[tauri::command]
pub async fn projekt_server_umbenennen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    name: String,
) -> Result<(), String> {
    let projekt = gueltige_uuid(&projekt)?;
    if name.trim().is_empty() {
        return Err("No name given.".into());
    }
    let client = verbunden(&zustand).await?;
    name_setzen(&zustand, &client, projekt, &name).await?;
    name_hier(&zustand, projekt, &name, "owner").await
}

/// Nach dem Abgleich: die Namen eigener Projekte, die noch im Klartext beim
/// Server liegen, verschluesseln (wie das Umstellen des Adressbuchs).
pub(crate) async fn namen_umstellen(zustand: &Arc<Zustand>, client: &OpenanyClient) {
    let Ok(liste) = client.projekt_json("/projects", &[]).await else {
        return;
    };
    let eintraege = liste
        .get("data")
        .or_else(|| liste.get("items"))
        .and_then(Value::as_array)
        .cloned()
        .or_else(|| liste.as_array().cloned())
        .unwrap_or_default();
    for p in eintraege {
        // Hier fehlt ein verschluesselter Name (leer oder „…"): vom Server
        // holen und oeffnen -- heilt auch, was ein aelterer Lauf geleert hat.
        if let (true, Some(uuid)) = (
            p.get("name_verschluesselt").and_then(Value::as_bool) == Some(true),
            p.get("uuid").and_then(Value::as_str),
        ) {
            let hier = {
                let speicher = zustand.speicher.lock().await;
                speicher.projekt(uuid).ok().flatten().map(|x| x.name)
            };
            if hier
                .as_deref()
                .is_none_or(|n| n.trim().is_empty() || n == "…")
            {
                if let Ok(voll) = client.projekt_json(&format!("/projects/{uuid}"), &[]).await {
                    if let Some(o) = voll.as_object() {
                        if let Some(name) = name_oeffnen(zustand, client, uuid, o).await {
                            let rolle =
                                p.get("my_role").and_then(Value::as_str).unwrap_or("member");
                            let _ = name_hier(zustand, uuid, &name, rolle).await;
                        }
                    }
                }
            }
        }
        let eigen = p.get("my_role").and_then(Value::as_str) == Some("owner");
        let klar = p
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty());
        let verschluesselt = p
            .get("name_verschluesselt")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        if let (true, Some(name), false, Some(uuid)) = (
            eigen,
            klar,
            verschluesselt,
            p.get("uuid").and_then(Value::as_str),
        ) {
            let _ = name_setzen(zustand, client, uuid, name).await;
        }
    }
}
