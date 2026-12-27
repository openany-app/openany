//! Fremde Notizen bearbeiten, mit strenger Sperre.

use super::*;

//
// Die Sperre vergibt das Geraet der Person, die freigegeben hat; gespeichert
// wird dort (openany-nahbereich/src/sperren.rs). Ist es nicht in der Naehe,
// bleibt die Notiz nur lesbar.

/// Wer hat diese fremde Notiz freigegeben, und wo ist sie dort?
pub(crate) async fn notiz_herkunft(
    zustand: &Zustand,
    projekt: &str,
    id: &str,
) -> Result<(String, String, String), String> {
    use openany_nahbereich::Gastgeber;
    let g = zustand.gastgeber.clone();
    let speicher = zustand.speicher.lock().await;
    let s = speicher
        .projektsache(projekt, id)
        .map_err(fehler)?
        .ok_or("This note does not exist here.")?;
    let von = s.text("von").to_string();
    let zk_id = id
        .strip_prefix(&format!("{von}:"))
        .ok_or("This note does not exist here.")?
        .to_string();
    let (_, liste, _) = openany_nahbereich::projektnah::lesen(&speicher, projekt)?;
    let anker = liste
        .mitglieder(&|x| g.person_von(x))
        .map_err(fehler)?
        .into_iter()
        .find(|m| m.personen_id == von)
        .map(|m| m.geraet)
        .ok_or("Whoever shared this is no longer a member.")?;
    Ok((von, anker, zk_id))
}

#[derive(Serialize)]
pub struct GesperrteNotiz {
    titel: String,
    inhalt: String,
    /// Das fuehrende Geraet -- dort wird gespeichert und losgelassen.
    geraet: String,
}

/// Eine fremde Notiz zum Bearbeiten sperren -- beim Geraet dessen, der sie
/// freigegeben hat. Gibt den frischen Inhalt zurueck.
#[tauri::command]
pub async fn projekt_notiz_sperren(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    id: String,
) -> Result<GesperrteNotiz, String> {
    let (von, anker, zk_id) = notiz_herkunft(&zustand, &projekt, &id).await?;
    let geraete = geraete_von(&zustand, &von, &anker).await;
    if geraete.is_empty() {
        return Err("Read only: the device that shared this note is not nearby right now.".into());
    }
    let ident = crate::nah::nahbefehle::geraet_identitaet(&zustand)?;
    let mut letzter = String::new();
    for d in geraete {
        match openany_nahbereich::anruf::notiz_sperren(
            &ident,
            &d.adresse,
            openany_nahbereich::DIENST_PORT,
            &d.fingerabdruck,
            &projekt,
            &zk_id,
        )
        .await
        {
            Ok(n) => {
                return Ok(GesperrteNotiz {
                    titel: n.titel,
                    inhalt: n.inhalt,
                    geraet: d.fingerabdruck,
                })
            }
            Err(e) => letzter = e,
        }
    }
    Err(letzter)
}

/// Speichern -- auf dem fuehrenden Geraet; die Kopie hier zieht gleich mit.
#[tauri::command]
pub async fn projekt_notiz_speichern(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    id: String,
    geraet: String,
    titel: String,
    inhalt: String,
) -> Result<(), String> {
    let (_, _, zk_id) = notiz_herkunft(&zustand, &projekt, &id).await?;
    let adresse = crate::nah::nahbefehle::adresse_von_geraet(&zustand, &geraet).await?;
    let ident = crate::nah::nahbefehle::geraet_identitaet(&zustand)?;
    openany_nahbereich::anruf::notiz_speichern(
        &ident,
        &adresse,
        openany_nahbereich::DIENST_PORT,
        &geraet,
        &projekt,
        &zk_id,
        &titel,
        &inhalt,
    )
    .await?;
    let speicher = zustand.speicher.lock().await;
    if let Some(mut s) = speicher.projektsache(&projekt, &id).map_err(fehler)? {
        s.felder["titel"] = serde_json::json!(titel);
        s.felder["inhalt"] = serde_json::json!(inhalt);
        s.geaendert_at = String::new();
        speicher
            .projektsache_schreiben(&s, openany_store::Protokoll::Still)
            .map_err(fehler)?;
    }
    Ok(())
}

/// Fertig: die Sperre loslassen.
#[tauri::command]
pub async fn projekt_notiz_entsperren(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    id: String,
    geraet: String,
) -> Result<(), String> {
    let (_, _, zk_id) = notiz_herkunft(&zustand, &projekt, &id).await?;
    let adresse = crate::nah::nahbefehle::adresse_von_geraet(&zustand, &geraet).await?;
    let ident = crate::nah::nahbefehle::geraet_identitaet(&zustand)?;
    openany_nahbereich::anruf::notiz_entsperren(
        &ident,
        &adresse,
        openany_nahbereich::DIENST_PORT,
        &geraet,
        &projekt,
        &zk_id,
    )
    .await
}
