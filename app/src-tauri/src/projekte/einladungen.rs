//! Einladungen in einen Hub (docs/plan-nachrichten-anfragen.md).
//!
//! Mitglied wird nur, wer zustimmt. Die einladende Person unterschreibt den
//! Beitritt schon beim Einladen in der Mitgliederliste (`serverkette`); der
//! Server haelt die Person bis zum Annehmen als eingeladen. So lange gibt es
//! fuer sie keinen Hub-Schluessel. Damit sie trotzdem lesen kann, wohin sie
//! eingeladen ist, reist der Name des Hubs verschluesselt an sie mit.

use std::sync::Arc;

use openany_client::{OpenanyClient, OpenanyError};
use openany_nahbereich::{Gastgeber, Mitglied, Mitgliederliste, Person};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::nachrichten::direktpost;
use crate::projekte::serverkette;
use crate::{fehler, Zustand};

/// Was verschluesselt mitreist. Die Kennung gehoert dazu, damit der Server
/// den Namen eines Hubs nicht an die Einladung in einen anderen haengen kann.
#[derive(Serialize, Deserialize)]
struct Hubname {
    hub: String,
    name: String,
}

/// Eine Einladung, wie der Dialog „Anfragen" sie zeigt.
#[derive(Debug, Serialize, PartialEq)]
pub struct HubEinladung {
    projekt: String,
    von: String,
    /// `None`: Der Name liess sich nicht entschluesseln.
    hub: Option<String>,
    zeit: String,
}

/// Jemanden einladen: erst der Server, dann die Unterschrift. Lehnt der
/// Server ab (zu viele offene Einladungen), bleibt die Liste, wie sie ist;
/// scheitert die Unterschrift, geht die Einladung zurueck.
pub(crate) async fn einladen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    nutzer: i64,
    name: &str,
) -> Result<Value, String> {
    let antwort = beim_server(zustand, client, projekt, nutzer, name, "member")
        .await
        .map_err(satz)?;
    if let Err(e) = serverkette::einladen(zustand, client, projekt, name).await {
        if let Err(z) = zurueckziehen(client, projekt, nutzer).await {
            eprintln!("Einladung nicht zurueckgezogen ({projekt}): {z}");
        }
        return Err(e);
    }
    Ok(antwort)
}

/// Die Einladung beim Server hinterlegen. `rolle` gilt mit dem Annehmen.
pub(crate) async fn beim_server(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    nutzer: i64,
    name: &str,
    rolle: &str,
) -> Result<Value, OpenanyError> {
    let hub = {
        let speicher = zustand.speicher.lock().await;
        speicher
            .projekt(projekt)
            .ok()
            .flatten()
            .map(|p| p.name)
            .unwrap_or_default()
    };
    let text = serde_json::to_string(&Hubname {
        hub: projekt.to_string(),
        name: hub,
    })
    .map_err(|e| OpenanyError::Unlesbar(e.to_string()))?;
    let v = direktpost::versiegeln(zustand, client, name, &text).await?;
    client
        .hub_einladen(projekt, nutzer, rolle, &v.inhalt, &v.signatur)
        .await
}

pub(crate) async fn zurueckziehen(
    client: &OpenanyClient,
    projekt: &str,
    nutzer: i64,
) -> Result<Value, OpenanyError> {
    client
        .projekt_senden(
            openany_client::Method::DELETE,
            &format!("/projects/{projekt}/einladungen/{nutzer}"),
            None,
        )
        .await
}

fn satz(e: OpenanyError) -> String {
    match e {
        OpenanyError::OhneSchluessel(name) => format!("{name} has not set up the openany app with openany.de yet -- they can be invited once they have synced."),
        OpenanyError::Abgelehnt { meldung, .. } | OpenanyError::NichtErlaubt(meldung) => meldung,
        anders => anders.to_string(),
    }
}

/// Der Hub-Name aus dem entschluesselten Text -- nur, wenn er zu dieser
/// Einladung gehoert.
fn hubname(text: &str, projekt: &str) -> Option<String> {
    let h: Hubname = serde_json::from_str(text).ok()?;
    let name = h.name.trim();
    (h.hub == projekt && !name.is_empty() && name != "…").then(|| name.to_string())
}

/// Die offenen Einladungen aus der Antwort auf `nachrichten/anfragen`.
pub(crate) async fn lesen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    roh: &Value,
) -> Vec<HubEinladung> {
    let ich = direktpost::mein_name(zustand).unwrap_or_default();
    // In der Form einer Direktnachricht: So prueft und oeffnet sie derselbe Weg.
    let mut zeilen: Vec<Value> = roh
        .get("einladungen")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|e| e.get("projekt").is_some_and(Value::is_string))
        .map(|e| {
            json!({
                "projekt": e.get("projekt"),
                "created_at": e.get("created_at"),
                "sender": { "name": e.get("von") },
                "recipient": { "name": ich },
                "inhalt": e.get("inhalt"),
                "signatur": e.get("signatur"),
                "geraet": e.get("geraet"),
            })
        })
        .collect();
    direktpost::entschluesseln(zustand, client, zeilen.iter_mut().collect()).await;
    zeilen.iter().map(aus_zeile).collect()
}

fn aus_zeile(z: &Value) -> HubEinladung {
    let feld = |p: &str| {
        z.pointer(p)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let projekt = feld("/projekt");
    HubEinladung {
        hub: hubname(&feld("/body"), &projekt),
        von: feld("/sender/name"),
        zeit: feld("/created_at"),
        projekt,
    }
}

/// Annehmen oder ablehnen. Nach dem Annehmen steht der Hub gleich mit seinem
/// Namen hier; Inhalt und Schluessel bringt der Abgleich.
#[tauri::command]
pub async fn hub_einladung_beantworten(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    annehmen: bool,
    hub: Option<String>,
) -> Result<(), String> {
    let client = crate::projekte::projektchat::verbunden(&zustand).await?;
    client
        .hub_einladung_beantworten(&projekt, annehmen)
        .await
        .map_err(satz)?;
    if let (true, Some(name)) = (annehmen, hub.filter(|h| !h.trim().is_empty())) {
        let speicher = zustand.speicher.lock().await;
        if speicher.projekt(&projekt).map_err(fehler)?.is_none() {
            speicher
                .projekt_schreiben(&openany_store::Projekt {
                    uuid: projekt,
                    name,
                    rolle: "member".into(),
                    geaendert_at: String::new(),
                    mitgliederliste: None,
                    auf_server: true,
                })
                .map_err(fehler)?;
        }
    }
    Ok(())
}

/// Einladungen in Hubs annehmen, denen diese Person schon angehoert: Sie ist
/// vor Ort per 6 Ziffern beigetreten, und die Gruenderin hat den Hub danach
/// auf openany.de gelegt. Noch einmal zu fragen waere eine Frage zu viel.
///
/// Belegt ist es durch die Liste auf DIESEM Geraet, nicht durch den Server.
pub(crate) async fn bestaetigte_annehmen(zustand: &Arc<Zustand>, client: &OpenanyClient) {
    let Some(ich) = zustand.gastgeber.person() else {
        return;
    };
    let hier: Vec<(String, Mitgliederliste)> = {
        let speicher = zustand.speicher.lock().await;
        speicher
            .projekte()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !p.auf_server)
            .filter_map(|p| {
                let liste = serde_json::from_str(p.mitgliederliste.as_deref()?).ok()?;
                Some((p.uuid, liste))
            })
            .collect()
    };
    if hier.is_empty() {
        return;
    }
    let Ok(roh) = client.nachrichten_anfragen().await else {
        return;
    };
    for e in roh
        .get("einladungen")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some((projekt, liste)) = hier
            .iter()
            .find(|(p, _)| e.get("projekt").and_then(Value::as_str) == Some(p))
        else {
            continue;
        };
        let dabei = !liste.aufgeloest()
            && serverkette::mitglieder(zustand, liste).is_ok_and(|m| steht_darin(&m, &ich));
        if !dabei {
            continue;
        }
        if let Err(e) = client.hub_einladung_beantworten(projekt, true).await {
            eprintln!("Einladung nicht angenommen ({projekt}): {e}");
        }
    }
}

fn steht_darin(mitglieder: &[Mitglied], ich: &Person) -> bool {
    mitglieder
        .iter()
        .any(|m| m.personen_id == ich.personen_id || ich.frueher.contains(&m.personen_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openany_nahbereich::Identitaet;

    #[test]
    fn der_name_gilt_nur_fuer_diesen_hub() {
        let text = r#"{"hub":"h1","name":" Garten "}"#;
        assert_eq!(hubname(text, "h1").as_deref(), Some("Garten"));
        assert_eq!(hubname(text, "h2"), None);
        // Auf dem einladenden Geraet war der Name selbst noch nicht da.
        assert_eq!(hubname(r#"{"hub":"h1","name":"…"}"#, "h1"), None);
        assert_eq!(hubname("Hallo", "h1"), None);
    }

    #[test]
    fn unlesbar_bleibt_eine_einladung() {
        let e = aus_zeile(&json!({
            "projekt": "h1", "created_at": "2027-01-02", "sender": { "name": "Beispiel A" },
            "body": "", "e2e": "unlesbar",
        }));
        assert_eq!(
            e,
            HubEinladung {
                projekt: "h1".into(),
                von: "Beispiel A".into(),
                hub: None,
                zeit: "2027-01-02".into(),
            }
        );
    }

    #[test]
    fn von_selbst_nur_wer_in_der_liste_steht() {
        let mut ich = Person::neu(&Identitaet::erzeugen().unwrap(), "Telefon").unwrap();
        ich.personen_id = "p-neu".into();
        ich.frueher = vec!["p-alt".into()];
        let m = |id: &str| Mitglied {
            personen_id: id.into(),
            name: "Beispiel A".into(),
            rolle: "mitglied".into(),
            geraet: "fp".into(),
        };
        assert!(steht_darin(&[m("p-x"), m("p-neu")], &ich));
        assert!(steht_darin(&[m("p-alt")], &ich));
        assert!(!steht_darin(&[m("p-x")], &ich));
    }
}
