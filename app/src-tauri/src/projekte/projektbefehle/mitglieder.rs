//! Mitglieder eines Projekts auf dem Server.

use super::*;
use crate::projekte::einladungen;

/// Die Mitgliederliste eines Server-Projekts -- dieselbe Ansicht wie in der
/// Webapp (`ProjectMembers.vue`). Hier fragt die App ausnahmsweise den
/// Server statt ihres Speichers: Wer Mitglied ist, ist Verwaltungswissen des
/// Servers, auch mit Ende-zu-Ende-Verschluesselung (docs/plan-ende-zu-ende.md,
/// Schritt 1). Erlaubt sind genau diese Aktionen; was davon wer darf, prueft
/// der Server.
#[tauri::command]
pub async fn projekt_mitglieder_server(
    zustand: tauri::State<'_, Arc<Zustand>>,
    aktion: String,
    projekt: Option<String>,
    nutzer: Option<i64>,
    daten: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    use openany_client::Method;
    let client = crate::abgleich::serverabgleich::server_client(&zustand)
        .await
        .ok_or("Not connected to openany.de.")?;
    let p = || {
        projekt
            .clone()
            .filter(|p| !p.is_empty() && !p.contains('/'))
            .ok_or_else(|| "No project given.".to_string())
    };
    let n = || nutzer.ok_or_else(|| "No member given.".to_string());
    let antwort = match aktion.as_str() {
        "projekt" => {
            client
                .projekt_json(&format!("/projects/{}", p()?), &[])
                .await
        }
        "suche" => {
            let q = daten
                .as_ref()
                .and_then(|d| d.get("q"))
                .and_then(|q| q.as_str())
                .unwrap_or_default()
                .to_string();
            client
                .projekt_json("/projects/user-search", &[("q", q)])
                .await
        }
        // Mitglied wird die Person erst, wenn sie annimmt (einladungen.rs).
        "einladen" => {
            let name = daten
                .as_ref()
                .and_then(|d| d.get("name"))
                .and_then(|n| n.as_str())
                .ok_or("No member name given.")?;
            return einladungen::einladen(zustand.inner(), &client, &p()?, n()?, name).await;
        }
        "zurueckziehen" => {
            let antwort = einladungen::zurueckziehen(&client, &p()?, n()?).await;
            // Aus der Liste nimmt sie das Nachziehen: Es fragt den Server, ob
            // die Person nicht doch gerade angenommen hat.
            if antwort.is_ok() {
                crate::projekte::serverkette::nachziehen(zustand.inner(), &client, &p()?).await;
            }
            antwort
        }
        // Entfernen, Rollen: ERST die unterschriebene Mitgliederliste, dann
        // der Server (docs/plan-projekte-eine-art.md, E2). Scheitert die
        // Liste, aendert sich auf dem Server nichts.
        "entfernen" => {
            let (name, ich) = mitglied_name(&client, &p()?, n()?).await?;
            if ich {
                selbst_gehen(zustand.inner(), &client, &p()?, n()?).await
            } else {
                crate::projekte::serverkette::entfernen(zustand.inner(), &client, &p()?, &name)
                    .await?;
                client
                    .projekt_senden(
                        Method::DELETE,
                        &format!("/projects/{}/members/{}", p()?, n()?),
                        None,
                    )
                    .await
            }
        }
        "rolle" => {
            let (name, _) = mitglied_name(&client, &p()?, n()?).await?;
            let rolle = daten
                .as_ref()
                .and_then(|d| d.get("role"))
                .and_then(|r| r.as_str())
                .unwrap_or_default()
                .to_string();
            crate::projekte::serverkette::rolle(zustand.inner(), &client, &p()?, &name, &rolle)
                .await?;
            client
                .projekt_senden(
                    Method::PUT,
                    &format!("/projects/{}/members/{}/role", p()?, n()?),
                    daten,
                )
                .await
        }
        "aendern" => {
            client
                .projekt_senden(Method::PUT, &format!("/projects/{}", p()?), daten)
                .await
        }
        _ => return Err(format!("Unknown member action: {aktion}")),
    };
    // Der Satz des Servers („Der letzte Owner kann nicht gehen") so, wie er
    // dort steht -- die Ansicht zeigt ihn wörtlich.
    antwort.map_err(|e| match e {
        openany_client::OpenanyError::Abgelehnt { meldung, .. }
        | openany_client::OpenanyError::NichtErlaubt(meldung) => meldung,
        anders => anders.to_string(),
    })
}

/// Einen Hub selbst verlassen. Der unterschriebene Austritt geht mit: An ihm
/// erkennen die anderen Geraete dieses Kontos, dass der Hub fort soll
/// (docs/plan-hub-aufloesen.md). Hier verschwindet er sofort.
///
/// Laesst er sich nicht unterschreiben, geht es trotzdem -- niemand wird in
/// einem Hub festgehalten. Die anderen Geraete behalten ihn dann vor Ort.
pub(crate) async fn selbst_gehen(
    zustand: &Arc<Zustand>,
    client: &openany_client::OpenanyClient,
    projekt: &str,
    nutzer: i64,
) -> Result<serde_json::Value, openany_client::OpenanyError> {
    use openany_client::{Method, OpenanyError};
    let pfad = format!("/projects/{projekt}/members/{nutzer}");
    let mut antwort = None;
    // 409: Die Liste ging inzwischen weiter -- mit der frischen noch einmal.
    for _versuch in 0..2 {
        let austritt =
            match crate::projekte::serverkette::eigener_austritt(zustand, client, projekt).await {
                Ok(Some(e)) => e,
                Ok(None) => break,
                Err(e) => {
                    eprintln!("Austritt nicht unterschrieben ({projekt}): {e}");
                    break;
                }
            };
        match client
            .projekt_senden(
                Method::DELETE,
                &pfad,
                Some(serde_json::json!({ "austritt": austritt })),
            )
            .await
        {
            Err(OpenanyError::Abgelehnt { status, .. }) if status.as_u16() == 409 => {}
            fertig => {
                antwort = Some(fertig?);
                break;
            }
        }
    }
    let antwort = match antwort {
        Some(a) => a,
        None => client.projekt_senden(Method::DELETE, &pfad, None).await?,
    };
    // Der Austritt steht schon -- scheitert das Raeumen, holt es der
    // Grabstein beim naechsten Abgleich nach.
    if let Err(e) = zustand
        .speicher
        .lock()
        .await
        .projekt_vergessen(client.basis(), projekt)
    {
        eprintln!("Verlassener Hub nicht geraeumt ({projekt}): {e}");
    }
    Ok(antwort)
}

/// Der Kontoname eines Mitglieds auf dem Server -- und ob es dieses Konto
/// selbst ist.
pub(super) async fn mitglied_name(
    client: &openany_client::OpenanyClient,
    projekt: &str,
    nutzer: i64,
) -> Result<(String, bool), String> {
    let kopf = client
        .projekt_json(&format!("/projects/{projekt}"), &[])
        .await
        .map_err(|e| e.to_string())?;
    let ich = kopf.get("me_id").and_then(serde_json::Value::as_i64) == Some(nutzer);
    let name = kopf
        .get("members")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .find(|m| m.get("user_id").and_then(serde_json::Value::as_i64) == Some(nutzer))
        .and_then(|m| m.get("name").and_then(serde_json::Value::as_str))
        .ok_or("Not a member.")?
        .to_string();
    Ok((name, ich))
}
