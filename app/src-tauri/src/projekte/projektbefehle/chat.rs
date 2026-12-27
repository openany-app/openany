//! Der Chat vor Ort.

use super::*;

#[derive(Serialize)]
pub struct ChatZeile {
    id: String,
    name: String,
    text: String,
    at: String,
    /// Von mir (meiner Person).
    ich: bool,
}

pub(super) fn chat_zeile(
    n: openany_nahbereich::chat::Nachricht,
    ich: &openany_nahbereich::Person,
) -> ChatZeile {
    ChatZeile {
        ich: n.personen_id == ich.personen_id || ich.frueher.contains(&n.personen_id),
        id: n.id,
        name: n.name,
        text: n.text,
        at: n.at,
    }
}

/*
 * UNGELESEN IM CHAT.
 * Bis wohin gelesen ist, merkt sich dieses Geraet als Projektsache
 * `chat_gelesen` -- still, sie reist weder zum Server noch zu Mitgliedern:
 * Gelesen ist, was HIER gelesen ist.
 */
pub(super) const CHAT_GELESEN: &str = "chat_gelesen";

pub(super) fn chat_gelesen_bis(
    speicher: &openany_store::Speicher,
    projekt: &str,
) -> Option<String> {
    speicher
        .projektsache(projekt, CHAT_GELESEN)
        .ok()
        .flatten()
        .map(|s| s.text("bis").to_string())
        .filter(|b| !b.is_empty())
}

pub(super) fn spaeter_als(at: &str, bis: Option<&str>) -> bool {
    let Some(bis) = bis else { return true };
    match (
        chrono::DateTime::parse_from_rfc3339(at),
        chrono::DateTime::parse_from_rfc3339(bis),
    ) {
        (Ok(a), Ok(b)) => a > b,
        _ => at > bis,
    }
}

/// Ungelesen im Chat eines Projekts -- `None` ohne eigene Person.
pub(crate) fn chat_ungelesen(
    speicher: &openany_store::Speicher,
    projekt: &str,
    ich: Option<&openany_nahbereich::Person>,
) -> Result<usize, String> {
    let Some(ich) = ich else { return Ok(0) };
    let bis = chat_gelesen_bis(speicher, projekt);
    let alle = openany_nahbereich::projektnah::chat_lesen(speicher, projekt)?;
    Ok(alle
        .into_iter()
        .map(|n| chat_zeile(n, ich))
        .filter(|z| !z.ich && spaeter_als(&z.at, bis.as_deref()))
        .count())
}

/// Ein Hub für die Startseite (Kachel „Hubs", HomeDashboard.vue).
#[derive(serde::Serialize)]
pub struct StartHub {
    id: String,
    name: String,
    unread_messages: usize,
    /// `None`, wenn die Mitgliederliste hier (noch) nicht vorliegt.
    members_count: Option<usize>,
}

/// Die Hubs für die Startseite, nach Namen.
pub(crate) fn start_hubs(
    speicher: &openany_store::Speicher,
    gastgeber: &dyn openany_nahbereich::Gastgeber,
) -> Vec<StartHub> {
    let ich = gastgeber.person();
    let mut hubs: Vec<StartHub> = speicher
        .projekte()
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let members_count = p
                .mitgliederliste
                .as_deref()
                .and_then(|l| serde_json::from_str::<openany_nahbereich::Mitgliederliste>(l).ok())
                .and_then(|l| l.mitglieder(&|id| gastgeber.person_von(id)).ok())
                .map(|m| m.len());
            StartHub {
                unread_messages: chat_ungelesen(speicher, &p.uuid, ich.as_ref()).unwrap_or(0),
                id: p.uuid,
                name: p.name,
                members_count,
            }
        })
        .collect();
    hubs.sort_by_key(|h| h.name.to_lowercase());
    hubs
}

/// Wie viele Chat-Nachrichten anderer hier noch niemand gelesen hat.
#[tauri::command]
pub async fn projekt_chat_ungelesen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<usize, String> {
    use openany_nahbereich::Gastgeber;
    let ich = zustand.gastgeber.person();
    let speicher = zustand.speicher.lock().await;
    chat_ungelesen(&speicher, &projekt, ich.as_ref())
}

/// Der Chat ist gelesen -- bis zur juengsten Nachricht.
#[tauri::command]
pub async fn projekt_chat_gelesen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;
    let alle = openany_nahbereich::projektnah::chat_lesen(&speicher, &projekt)?;
    let Some(juengste) = alle.iter().map(|n| n.at.clone()).max() else {
        return Ok(());
    };
    if !spaeter_als(&juengste, chat_gelesen_bis(&speicher, &projekt).as_deref()) {
        return Ok(());
    }
    speicher
        .projektsache_schreiben(
            &openany_store::Projektsache {
                projekt: projekt.clone(),
                art: CHAT_GELESEN.into(),
                uuid: CHAT_GELESEN.into(),
                eltern: None,
                felder: serde_json::json!({ "bis": juengste }),
                geaendert_at: String::new(),
            },
            openany_store::Protokoll::Still,
        )
        .map_err(fehler)
}

/// Einen Hub auf openany.de loeschen -- fuer alle Mitglieder. ERST die
/// Aufloesung in der Mitgliederliste (`serverkette::aufloesen`): An ihr
/// erkennen die Geraete der anderen, dass der Hub fort soll. Dann das Loeschen
/// beim Server (nur die alleinige Eigentuemerin); danach ist er auch hier
/// fort. Schlaegt das Loeschen fehl, bleibt der Hub hier stehen, und ein
/// zweiter Versuch holt es nach. Die freigegebenen Inhalte bleiben bei ihren
/// Eigentuemern.
#[tauri::command]
pub async fn projekt_server_loeschen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<(), String> {
    let client = crate::abgleich::serverabgleich::server_client(&zustand)
        .await
        .ok_or("Not connected to openany.de.")?;
    crate::projekte::serverkette::aufloesen(zustand.inner(), &client, &projekt).await?;
    client
        .projekt_senden(
            openany_client::Method::DELETE,
            &format!("/projects/{projekt}"),
            None,
        )
        .await
        .map_err(|e| match e {
            openany_client::OpenanyError::Abgelehnt { meldung, .. }
            | openany_client::OpenanyError::NichtErlaubt(meldung) => meldung,
            anders => anders.to_string(),
        })?;
    zustand
        .speicher
        .lock()
        .await
        .projekt_vergessen(client.basis(), &projekt)
        .map_err(fehler)?;
    Ok(())
}

/// Ein lokales Projekt loeschen -- auf diesem Geraet. Nur fuer Projekte, die
/// es nur hier gibt; einen Hub auf openany.de loescht
/// [`projekt_server_loeschen`].
#[tauri::command]
pub async fn projekt_lokal_loeschen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;
    let ist_lokal = speicher
        .projekt(&projekt)
        .map_err(fehler)?
        .is_some_and(|p| !p.auf_server && p.mitgliederliste.is_some());
    if !ist_lokal {
        return Err("Only a local project can be deleted here.".into());
    }
    speicher
        .projekt_vergessen("lokal", &projekt)
        .map_err(fehler)?;
    Ok(())
}
