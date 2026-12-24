//! Mitglieder eines Projekts auf dem Server.

use super::*;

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
    let client = crate::server_client(&zustand)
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
        // Einladen, Entfernen, Rollen: ERST die unterschriebene
        // Mitgliederliste, dann der Server (docs/plan-projekte-eine-art.md,
        // E2). Scheitert die Liste, aendert sich auf dem Server nichts.
        "hinzufuegen" => {
            let name = daten
                .as_ref()
                .and_then(|d| d.get("name"))
                .and_then(|n| n.as_str())
                .ok_or("No member name given.")?;
            crate::serverkette::einladen(zustand.inner(), &client, &p()?, name).await?;
            client
                .projekt_senden(
                    Method::POST,
                    &format!("/projects/{}/members", p()?),
                    Some(serde_json::json!({ "user_id": n()? })),
                )
                .await
        }
        "entfernen" => {
            // Wer selbst geht, traegt sich nicht aus -- das tut beim
            // naechsten Abgleich ein Geraet einer Eigentuemerin
            // (`serverkette::nachziehen`).
            let (name, ich) = mitglied_name(&client, &p()?, n()?).await?;
            if !ich {
                crate::serverkette::entfernen(zustand.inner(), &client, &p()?, &name).await?;
            }
            client
                .projekt_senden(
                    Method::DELETE,
                    &format!("/projects/{}/members/{}", p()?, n()?),
                    None,
                )
                .await
        }
        "rolle" => {
            let (name, _) = mitglied_name(&client, &p()?, n()?).await?;
            let rolle = daten
                .as_ref()
                .and_then(|d| d.get("role"))
                .and_then(|r| r.as_str())
                .unwrap_or_default()
                .to_string();
            crate::serverkette::rolle(zustand.inner(), &client, &p()?, &name, &rolle).await?;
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
