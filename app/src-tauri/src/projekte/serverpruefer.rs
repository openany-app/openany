//! Mitglieder von Server-Projekten vor Ort erkennen (docs/plan-whiteboard.md,
//! W3a).
//!
//! Der Nahbereich kennt Geraete nur an ihrem TLS-Fingerabdruck. Wer in einem
//! SERVER-Projekt mitschreiben will, zeigt deshalb einen Ausweis: Name und
//! Geraet im Schluesselverzeichnis, die Zeit, unterschrieben mit dem
//! Geraeteschluessel -- gebunden an genau diese Leitung (beide
//! Fingerabdruecke, `openany_direktpost::ausweis_unterschreiben`). Dieses
//! Geraet, der Knoten, prueft:
//!
//! 1. die Zeit (fuenf Minuten),
//! 2. die Notiz liegt in einer EIGENEN Mappe, die in dem Projekt zum
//!    Bearbeiten geteilt ist -- bzw. das Whiteboard gehoert diesem Konto
//!    (W3b; mitzeichnen darf jedes Mitglied),
//! 3. der Name steht in der Mitgliederliste des Projekts (Server),
//! 4. die Unterschrift passt zum aktiven Geraet im Verzeichnis.
//!
//! Was der Server dabei erfaehrt: nichts Neues -- nur, dass dieses Geraet
//! Mitgliederliste und Verzeichnis liest, wie bei jedem Oeffnen.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use openany_client::OpenanyError;
use openany_nahbereich::sitzungen::{
    ist_whiteboard, Ausweis, Herkunft, ServerAnfrage, ServerPruefer,
};
use serde_json::Value;

use crate::nachrichten::direktpost;
use crate::projekte::{mappenteilen, projektchat};
use crate::{jetzt_sekunden, GETEILT};

/// Wie alt ein Ausweis hoechstens sein darf (Uhren gehen nicht gleich).
const AUSWEIS_GILT: u64 = 300;
/// Wie lange eine Antwort auf „ist diese Mappe hier geteilt?" gilt -- `hat`
/// fragt jeder in der Naehe, ohne Ausweis.
const MAPPE_GILT: Duration = Duration::from_secs(60);

/// (Projekt, Freigabe) → (wann gefragt, Pfad der Mappe, wenn sie dort zum
/// Bearbeiten geteilt ist).
type Merker = HashMap<(String, String), (Instant, Option<String>)>;
static GEMERKT: Mutex<Option<Merker>> = Mutex::new(None);

/// (Projekt, Konto, Geraet) → (wann gefragt, darf noch mitschreiben).
type Dabei = HashMap<(String, String, i64), (Instant, bool)>;
static DABEI: Mutex<Option<Dabei>> = Mutex::new(None);

/// Sagt der Server damit Nein -- oder war er nur nicht zu erreichen?
fn abgelehnt(e: &OpenanyError) -> bool {
    match e {
        OpenanyError::NichtErlaubt(_) => true,
        OpenanyError::Abgelehnt { status, .. } => status.is_client_error(),
        _ => false,
    }
}

/// Steht das Konto noch in der Mitgliederliste, und ist sein Geraet nicht
/// zurueckgezogen? `None`: gerade nicht zu erfahren.
async fn mitglied_und_geraet(h: &Herkunft) -> Option<bool> {
    let zustand = GETEILT.get().cloned()?;
    let client = projektchat::verbunden(&zustand).await.ok()?;
    let p = match client
        .projekt_json(&format!("/projects/{}", h.projekt), &[])
        .await
    {
        Ok(p) => p,
        Err(e) => return abgelehnt(&e).then_some(false),
    };
    if !ist_mitglied(&p, &h.konto) {
        return Some(false);
    }
    let v = match direktpost::verzeichnis_vertraut(&zustand, &client, &h.konto).await {
        Ok(v) => v,
        Err(e) => return abgelehnt(&e).then_some(false),
    };
    Some(
        v.geraete
            .iter()
            .any(|g| g.geraet == h.konto_geraet && g.aktiv && !g.abgelehnt),
    )
}

fn ist_mitglied(projekt: &Value, name: &str) -> bool {
    projekt
        .get("members")
        .and_then(Value::as_array)
        .is_some_and(|l| {
            l.iter()
                .any(|m| m.get("name").and_then(Value::as_str) == Some(name))
        })
}

/// Der Pfad einer eigenen Mappe, die in `projekt` zum Bearbeiten geteilt ist.
/// Ist der Server nicht zu erreichen, gilt die letzte Antwort weiter.
async fn geteilte_mappe(projekt: &str, freigabe: &str) -> Option<String> {
    let schluessel = (projekt.to_string(), freigabe.to_string());
    let gemerkt = GEMERKT
        .lock()
        .ok()
        .and_then(|m| m.as_ref().and_then(|m| m.get(&schluessel).cloned()));
    if let Some((wann, pfad)) = &gemerkt {
        if wann.elapsed() < MAPPE_GILT {
            return pfad.clone();
        }
    }
    let pfad = mappe_erfragen(projekt, freigabe)
        .await
        .unwrap_or_else(|| gemerkt.and_then(|(_, pfad)| pfad));
    if let Ok(mut m) = GEMERKT.lock() {
        m.get_or_insert_with(HashMap::new)
            .insert(schluessel, (Instant::now(), pfad.clone()));
    }
    pfad
}

/// `None`: gerade nicht zu erfahren. `Some(None)`: nicht (mehr) geteilt.
async fn mappe_erfragen(projekt: &str, freigabe: &str) -> Option<Option<String>> {
    let zustand = GETEILT.get().cloned()?;
    let client = projektchat::verbunden(&zustand).await.ok()?;
    let roh = client.projekt_json("/mappen-freigaben", &[]).await.ok()?;
    let geteilt = || {
        roh.get("freigaben")?
            .as_array()?
            .iter()
            .find(|f| f.get("uuid").and_then(Value::as_str) == Some(freigabe))?
            .get("projekte")?
            .as_array()?
            .iter()
            .any(|p| {
                p.get("projekt").and_then(Value::as_str) == Some(projekt)
                    && p.get("stufe").and_then(Value::as_str) == Some("edit")
            })
            .then_some(())
    };
    if geteilt().is_none() {
        return Some(None);
    }
    let eigene = mappenteilen::eigene(&zustand, &client).await.ok()?;
    Some(
        eigene
            .into_iter()
            .find(|f| f.uuid == freigabe && f.art == "mappe")
            .map(|f| f.pfad),
    )
}

/// Liegt die Notiz in dieser Mappe (oder darunter)?
async fn in_mappe(pfad: &str, notiz: &str) -> bool {
    let Some(zustand) = GETEILT.get().cloned() else {
        return false;
    };
    let mappe = zustand
        .speicher
        .lock()
        .await
        .notiz(notiz)
        .ok()
        .flatten()
        .filter(|n| !n.im_papierkorb())
        .and_then(|n| n.mappe);
    mappe.is_some_and(|m| m == pfad || m.starts_with(&format!("{pfad}/")))
}

/// Die Zeit eines Ausweises: nicht zu alt, nicht aus der Zukunft.
fn zeit_gilt(a: &Ausweis, jetzt: u64) -> bool {
    a.zeit.abs_diff(jetzt) <= AUSWEIS_GILT
}

pub(crate) struct ServerPruefen;

#[async_trait::async_trait]
impl ServerPruefer for ServerPruefen {
    async fn hat(&self, projekt: &str, freigabe: &str, notiz: &str) -> bool {
        match geteilte_mappe(projekt, freigabe).await {
            Some(pfad) => in_mappe(&pfad, notiz).await,
            None => false,
        }
    }

    async fn noch_dabei(&self, notiz: &str, h: &Herkunft) -> bool {
        if ist_whiteboard(notiz).is_none() && !self.hat(&h.projekt, &h.freigabe, notiz).await {
            return false;
        }
        let schluessel = (h.projekt.clone(), h.konto.clone(), h.konto_geraet);
        let gemerkt = DABEI
            .lock()
            .ok()
            .and_then(|m| m.as_ref().and_then(|m| m.get(&schluessel).copied()));
        if let Some((wann, ja)) = gemerkt {
            if wann.elapsed() < MAPPE_GILT {
                return ja;
            }
        }
        // Nicht zu erfahren: die letzte Antwort, sonst die vom Beitritt.
        let ja = mitglied_und_geraet(h)
            .await
            .unwrap_or_else(|| gemerkt.is_none_or(|(_, ja)| ja));
        if let Ok(mut m) = DABEI.lock() {
            m.get_or_insert_with(HashMap::new)
                .insert(schluessel, (Instant::now(), ja));
        }
        ja
    }

    async fn pruefen(&self, a: ServerAnfrage) -> Result<(String, String), String> {
        let w = &a.ausweis;
        if !zeit_gilt(w, jetzt_sekunden()) {
            return Err("This identification has expired.".into());
        }
        let zustand = GETEILT.get().cloned().ok_or("Not started yet.")?;
        match ist_whiteboard(&a.notiz) {
            Some(wb) => {
                if crate::projekte::projektwhiteboard::eigenes(&zustand, &a.projekt, wb)
                    .await
                    .is_none()
                {
                    return Err("This whiteboard is not here.".into());
                }
            }
            None => {
                if !self.hat(&a.projekt, &a.freigabe, &a.notiz).await {
                    return Err("This note is not shared for editing.".into());
                }
            }
        }
        let client = projektchat::verbunden(&zustand).await?;
        let p = client
            .projekt_json(&format!("/projects/{}", a.projekt), &[])
            .await
            .map_err(|e| e.to_string())?;
        if !ist_mitglied(&p, &w.name) {
            return Err("Not a member of this project.".into());
        }
        let ed = direktpost::aktives_geraet(&zustand, &client, &w.name, w.geraet)
            .await
            .ok_or("This device is not in the key directory.")?;
        let ich = crate::nah::nahbefehle::geraet_identitaet(&zustand)?.fingerabdruck;
        openany_direktpost::ausweis_pruefen(
            &ed,
            &ich,
            &a.anrufer,
            &w.name,
            w.geraet,
            w.zeit,
            &w.signatur,
        )
        .map_err(|_| "The identification does not match.".to_string())?;
        // Frisch geprueft: Ein frueheres Nein gilt fuer die neue Sitzung nicht.
        if let Ok(mut m) = DABEI.lock() {
            m.get_or_insert_with(HashMap::new).insert(
                (a.projekt.clone(), w.name.clone(), w.geraet),
                (Instant::now(), true),
            );
        }
        Ok((format!("konto:{}", w.name), w.name.clone()))
    }

    async fn whiteboard(&self, projekt: &str, whiteboard: &str) -> Option<(String, String)> {
        let zustand = GETEILT.get().cloned()?;
        crate::projekte::projektwhiteboard::eigenes(&zustand, projekt, whiteboard).await
    }

    async fn whiteboard_speichern(
        &self,
        projekt: &str,
        whiteboard: &str,
        titel: Option<String>,
        inhalt: String,
    ) -> Result<(), String> {
        let zustand = GETEILT.get().cloned().ok_or("Not started yet.")?;
        crate::projekte::projektwhiteboard::fuer_sitzung_speichern(
            &zustand, projekt, whiteboard, titel, &inhalt,
        )
        .await
    }
}

/// Der eigene Ausweis fuer eine Leitung zu `ziel` (Fingerabdruck).
pub(crate) fn ausweis(zustand: &crate::Zustand, ziel: &str) -> Result<Ausweis, String> {
    let ich = direktpost::schluessel(zustand)?;
    let name = direktpost::mein_name(zustand).ok_or("This device is not set up yet.")?;
    let geraet = direktpost::mein_geraet(zustand).ok_or("This device is not set up yet.")?;
    let anrufer = crate::nah::nahbefehle::geraet_identitaet(zustand)?.fingerabdruck;
    let zeit = jetzt_sekunden();
    Ok(Ausweis {
        signatur: openany_direktpost::ausweis_unterschreiben(
            &ich, ziel, &anrufer, &name, geraet, zeit,
        ),
        name,
        geraet,
        zeit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ein_ausweis_gilt_fuenf_minuten_in_beide_richtungen() {
        let a = |zeit| Ausweis {
            zeit,
            ..Default::default()
        };
        assert!(zeit_gilt(&a(1000), 1000));
        assert!(zeit_gilt(&a(700), 1000));
        assert!(zeit_gilt(&a(1300), 1000));
        assert!(!zeit_gilt(&a(699), 1000));
        assert!(!zeit_gilt(&a(1301), 1000));
    }
}
