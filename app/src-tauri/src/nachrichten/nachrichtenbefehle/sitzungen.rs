//! Das Gerät bestätigen, und die Matrix-Sitzungen der anderen Geräte.

use super::*;

/// Der Client eines Kontos: der des laufenden Abgleichs -- zwei Clients auf
/// demselben Speicher stritten um die Datenbank --, sonst kurz aufgenommen.
pub(super) async fn client_fuer(zustand: &Zustand, mxid: &str) -> Result<matrix::Client, String> {
    if let Some(l) = zustand.matrix.lock().await.get(mxid) {
        return Ok(l.client.clone());
    }
    let s = sitzung(zustand, mxid).ok_or("This account is not connected.")?;
    matrix::wiederaufnehmen(
        wiederaufnahme(&s),
        &speicherordner(zustand, &s),
        &s.passphrase,
    )
    .await
    .map_err(|e| format!("{e:#}"))
}

/* ── Sitzungen der anderen Geräte (docs/plan-koppeln.md, K7) ─────────────
 *
 * Jedes Gerät nennt im Geheimnis-Stand seine eigenen Matrix-Sitzungen
 * (geheimnisse.rs); das andere merkt sie sich je Fingerabdruck. Wird ein
 * Gerät zurückgezogen, meldet dieses seine Sitzungen beim Homeserver ab --
 * soweit es sie kennt und das Passwort des Kontos hat.
 */

/// Eine Matrix-Sitzung: Konto und Sitzungs-Id beim Homeserver.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct MatrixSitzung {
    pub(crate) mxid: String,
    pub(crate) device_id: String,
}

/// Die eigenen Sitzungen dieses Geräts -- für den Stand.
pub(crate) fn eigene_sitzungen(zustand: &Zustand) -> Vec<MatrixSitzung> {
    sitzungen(zustand)
        .into_iter()
        .map(|s| MatrixSitzung {
            mxid: s.mxid,
            device_id: s.device_id,
        })
        .collect()
}

pub(super) fn fremde_pfad(ordner: &std::path::Path) -> PathBuf {
    ordner.join("nah").join("matrix-sitzungen.json")
}

pub(super) fn fremde_lesen(
    ordner: &std::path::Path,
) -> std::collections::BTreeMap<String, Vec<MatrixSitzung>> {
    std::fs::read_to_string(fremde_pfad(ordner))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub(super) fn fremde_schreiben(
    ordner: &std::path::Path,
    alle: &std::collections::BTreeMap<String, Vec<MatrixSitzung>>,
) {
    let _ = crate::system::sicherschreiben::json(&fremde_pfad(ordner), alle);
}

/// Was ein gekoppeltes Gerät über seine Sitzungen sagt, merken.
pub(crate) fn fremde_merken(ordner: &std::path::Path, fp: &str, liste: Vec<MatrixSitzung>) {
    let mut alle = fremde_lesen(ordner);
    if alle.get(fp) == Some(&liste) {
        return;
    }
    if liste.is_empty() {
        alle.remove(fp);
    } else {
        alle.insert(fp.to_string(), liste);
    }
    fremde_schreiben(ordner, &alle);
}

/// Ein Gerät ist vergessen: seine Sitzungen auch.
pub(crate) fn fremde_vergessen(ordner: &std::path::Path, fp: &str) {
    let mut alle = fremde_lesen(ordner);
    if alle.remove(fp).is_some() {
        fremde_schreiben(ordner, &alle);
    }
}

/// Die Sitzungen eines Geräts, die dieses abmelden kann: Das Konto ist
/// hier verbunden, sein Passwort bekannt, und es ist nicht die eigene.
pub(super) fn abmeldbare(zustand: &Zustand, fp: &str) -> Vec<(MatrixSitzung, Sitzung)> {
    let hier = sitzungen(zustand);
    fremde_lesen(&zustand.ordner)
        .remove(fp)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| {
            let s = hier.iter().find(|s| s.mxid == f.mxid)?;
            (s.passwort.is_some() && s.device_id != f.device_id).then(|| (f, s.clone()))
        })
        .collect()
}

/// Wie viele Matrix-Sitzungen eines gekoppelten Geräts sich beim
/// Zurückziehen abmelden lassen -- für die Rückfrage.
#[tauri::command]
pub async fn matrix_sitzungen_von(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<usize, String> {
    Ok(abmeldbare(&zustand, &fingerabdruck).len())
}

#[derive(Serialize)]
pub struct Abgemeldet {
    mxid: String,
    fehler: Option<String>,
}

/// Die Matrix-Sitzungen eines Geräts beim Homeserver abmelden, das
/// zurückgezogen wird. Was gelang, ist vergessen; der Rest bleibt gemerkt.
#[tauri::command]
pub async fn matrix_sitzungen_abmelden(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<Vec<Abgemeldet>, String> {
    let mut aus = Vec::new();
    let mut uebrig = Vec::new();
    for (f, s) in abmeldbare(&zustand, &fingerabdruck) {
        let passwort = s.passwort.clone().unwrap_or_default();
        let ergebnis = match client_fuer(&zustand, &s.mxid).await {
            Ok(c) => matrix::geraet_abmelden(&c, &f.device_id, &passwort)
                .await
                .map_err(|e| format!("{e:#}")),
            Err(e) => Err(e),
        };
        if ergebnis.is_err() {
            uebrig.push(f.clone());
        }
        aus.push(Abgemeldet {
            mxid: f.mxid,
            fehler: ergebnis.err(),
        });
    }
    fremde_merken(&zustand.ordner, &fingerabdruck, uebrig);
    Ok(aus)
}

/// Wie es um die Bestätigung dieses Geräts bei einem Konto steht.
#[tauri::command]
pub async fn matrix_bestaetigung(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mxid: String,
) -> Result<matrix::Bestaetigung, String> {
    let client = client_fuer(&zustand, &mxid).await?;
    matrix::bestaetigung(&client)
        .await
        .map_err(|e| format!("{e:#}"))
}

/// Den Wiederherstellungsschluessel zur Sitzung legen, sobald er passt.
pub(super) fn wiederherstellung_merken(
    zustand: &Zustand,
    mxid: &str,
    schluessel: &str,
) -> Result<(), String> {
    let mut liste = sitzungen(zustand);
    let Some(s) = liste.iter_mut().find(|s| s.mxid == mxid) else {
        return Ok(());
    };
    s.wiederherstellung = Some(schluessel.trim().to_string());
    sitzungen_speichern(zustand, &liste)
}

/// M1: mit dem Wiederherstellungsschlüssel bestätigen. Passt er, bleibt er
/// bei der Sitzung im Tresor.
#[tauri::command]
pub async fn matrix_bestaetigen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mxid: String,
    schluessel: String,
) -> Result<matrix::Bestaetigung, String> {
    let client = client_fuer(&zustand, &mxid).await?;
    matrix::bestaetigen(&client, &schluessel)
        .await
        .map_err(|e| format!("{e:#}"))?;
    wiederherstellung_merken(&zustand, &mxid, &schluessel)?;
    matrix::bestaetigung(&client)
        .await
        .map_err(|e| format!("{e:#}"))
}

/// M2: Identität, Sicherung und geheime Ablage anlegen -- zurück kommt der
/// neue Wiederherstellungsschlüssel, der nur dieses eine Mal zu sehen ist.
/// Aufbewahrt wird er bei der Sitzung im Tresor.
#[tauri::command]
pub async fn matrix_sicherung_anlegen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mxid: String,
) -> Result<String, String> {
    let client = client_fuer(&zustand, &mxid).await?;
    if matrix::bestaetigung(&client)
        .await
        .map_err(|e| format!("{e:#}"))?
        != matrix::Bestaetigung::Anlegen
    {
        return Err("This account already has an identity.".into());
    }
    let schluessel = matrix::sicherung_anlegen(&client)
        .await
        .map_err(|e| format!("{e:#}"))?;
    wiederherstellung_merken(&zustand, &mxid, &schluessel)?;
    Ok(schluessel)
}
