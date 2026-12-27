//! Das Konto in der Nähe (docs/plan-geraetepaket.md, K5-6).
//!
//! Ein frisches Gerät ohne Konto, in der Nähe mit einem Gerät mit Konto
//! gekoppelt, bekommt auch das Konto -- über dieselbe Freischaltung wie per
//! Hand (Z4, freischalten.rs). Nur tippt niemand: Das neue Gerät schickt
//! seine 6 Ziffern über die schon bewiesene Verbindung, und das alte
//! beantwortet den PAKE selbst.
//!
//! - **Altes Gerät** (mit Kontoschlüssel): nennt Gekoppelten seinen
//!   Anmeldenamen und schaltet auf ihren Wunsch frei. Danach legt es die
//!   Kiste, sobald die Schlüssel des neuen Geräts im Verzeichnis stehen.
//! - **Neues Gerät** (ohne Konto): holt nach dem Koppeln den Namen, beginnt
//!   die Freischaltung, schickt Anfrage und Ziffern hinüber und fragt bei
//!   anyid nach, bis es angemeldet ist.
//!
//! Ohne Netz geht das nicht; dann bleibt das Koppeln, wie es ist, und der Weg
//! über Einstellungen → Abgleich mit 6 Ziffern steht offen.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use openany_nahbereich::dienst::Freischaltwunsch;
use serde::Serialize;

use crate::konto::freischalten::{self, Freischaltstand};
use crate::nachrichten::direktpost;
use crate::Zustand;

/// So lange fragt das neue Gerät bei anyid nach.
const ANMELDEN_HOECHSTENS: Duration = Duration::from_secs(5 * 60);
/// So oft sieht das alte Gerät nach, ob es die Kiste legen kann.
const KISTE_RUNDEN: u32 = 18;
const KISTE_TAKT: Duration = Duration::from_secs(10);

/// Wie es auf dem neuen Gerät um das Konto steht -- je gekoppeltem Gerät,
/// für die Zeile im Kopplungsdialog.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "stand", rename_all = "snake_case")]
pub enum KontoNah {
    Laeuft,
    Angemeldet { name: String },
    Fehler { fehler: String },
}

static STAND: Mutex<BTreeMap<String, KontoNah>> = Mutex::new(BTreeMap::new());

fn setzen(fp: &str, k: KontoNah) {
    if let Ok(mut s) = STAND.lock() {
        s.insert(fp.to_string(), k);
    }
}

/// Für `nah_lage`.
pub(crate) fn lage() -> BTreeMap<String, KontoNah> {
    STAND.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Der Dialog ist zu: kein Vermerk mehr (ein neues Koppeln fängt neu an).
pub(crate) fn vergessen(fp: &str) {
    if let Ok(mut s) = STAND.lock() {
        s.remove(fp);
    }
}

// --- Das alte Gerät ---------------------------------------------------------

/// Der Anmeldename -- nur, wenn dieses Gerät den Kontoschlüssel hat und also
/// freischalten kann.
pub(crate) fn kontoname(zustand: &Zustand) -> Option<String> {
    direktpost::konto(zustand)?;
    direktpost::mein_name(zustand)
}

/// Ein gekoppeltes Gerät bittet um die Freischaltung. Läuft im Hintergrund;
/// `false`, wenn dieses Gerät gar nicht freischalten kann.
pub(crate) fn freischalten(zustand: Arc<Zustand>, anrufer: &str, wunsch: Freischaltwunsch) -> bool {
    if kontoname(&zustand).is_none() {
        return false;
    }
    let anrufer = anrufer.to_string();
    tauri::async_runtime::spawn(async move {
        match freischalten::freischalten_mit(&zustand, &wunsch.anfrage, &wunsch.ziffern).await {
            Ok(()) => kiste_legen(&zustand).await,
            Err(e) => eprintln!("Freischalten für {anrufer} in der Nähe: {e}"),
        }
    });
    true
}

/// Die Kiste legt `direktpost::bereit`, sobald das neue Gerät seine
/// Schlüssel gemeldet hat -- das geschieht erst nach seiner Anmeldung. Bis
/// dahin im Takt nachsehen, statt auf den nächsten Abgleich zu warten.
async fn kiste_legen(zustand: &Arc<Zustand>) {
    for _ in 0..KISTE_RUNDEN {
        tokio::time::sleep(KISTE_TAKT).await;
        if freischalten::erwartete(zustand).is_empty() {
            return;
        }
        if let Some(client) = crate::abgleich::serverabgleich::server_client(zustand).await {
            let _ = direktpost::bereit(zustand, &client).await;
        }
    }
}

// --- Das neue Gerät ---------------------------------------------------------

/// Hat dieses Gerät schon ein Konto? Dann gibt es nichts zu holen.
fn hat_konto(zustand: &Zustand) -> bool {
    zustand.schluesselablage().lesen().ok().flatten().is_some()
}

/// Nach dem Koppeln (nahbefehle.rs, je fertiger Kopplung): Hat dieses Gerät
/// kein Konto und das andere eins, die Anmeldung anstoßen -- einmal je
/// Kopplung.
pub(crate) async fn versuchen(
    zustand: &Arc<Zustand>,
    ident: &openany_nahbereich::Identitaet,
    adresse: &str,
    fp: &str,
) {
    if hat_konto(zustand) || lage().contains_key(fp) {
        return;
    }
    let name = match openany_nahbereich::anruf::kontoname_holen(
        ident,
        adresse,
        openany_nahbereich::DIENST_PORT,
        fp,
    )
    .await
    {
        Ok(Some(name)) => name,
        // Drüben kein Konto: Dann bleibt es beim Koppeln.
        Ok(None) => return,
        // Kennt das andere Gerät dieses noch nicht als gekoppelt (gleich nach
        // dem Koppeln), beim nächsten Blick noch einmal.
        Err(e) if e == openany_nahbereich::dienst::NICHT_GEKOPPELT => return,
        Err(e) => {
            setzen(fp, KontoNah::Fehler { fehler: e });
            return;
        }
    };
    setzen(fp, KontoNah::Laeuft);
    let (zustand, ident, adresse, fp) = (
        zustand.clone(),
        ident.clone(),
        adresse.to_string(),
        fp.to_string(),
    );
    tauri::async_runtime::spawn(async move {
        let ergebnis = anmelden(&zustand, &ident, &adresse, &fp, name).await;
        setzen(
            &fp,
            match ergebnis {
                Ok(name) => KontoNah::Angemeldet { name },
                Err(fehler) => KontoNah::Fehler { fehler },
            },
        );
    });
}

async fn anmelden(
    zustand: &Arc<Zustand>,
    ident: &openany_nahbereich::Identitaet,
    adresse: &str,
    fp: &str,
    name: String,
) -> Result<String, String> {
    let (anzeige, anfrage) = freischalten::beginnen(zustand, Some(name)).await?;
    let wunsch = Freischaltwunsch {
        anfrage,
        ziffern: anzeige.ziffern().to_string(),
    };
    if let Err(e) = openany_nahbereich::anruf::konto_freischalten(
        ident,
        adresse,
        openany_nahbereich::DIENST_PORT,
        fp,
        &wunsch,
    )
    .await
    {
        *zustand.freischaltung.lock().await = None;
        return Err(e);
    }
    let bis = tokio::time::Instant::now() + ANMELDEN_HOECHSTENS;
    while tokio::time::Instant::now() < bis {
        match freischalten::schritt(zustand).await? {
            Freischaltstand::Wartet { intervall } => {
                tokio::time::sleep(Duration::from_secs(intervall.max(2))).await;
            }
            Freischaltstand::Gekoppelt { name } => return Ok(name),
            Freischaltstand::StimmtNicht => {
                return Err("The other device could not confirm this one.".into())
            }
            Freischaltstand::Ungueltig | Freischaltstand::Gesendet => {
                return Err("The request expired. Try again.".into())
            }
        }
    }
    *zustand.freischaltung.lock().await = None;
    Err("The request expired. Try again.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_oberflaeche_liest_stand_und_name() {
        assert_eq!(
            serde_json::to_value(KontoNah::Angemeldet {
                name: "beispiel".into()
            })
            .unwrap(),
            serde_json::json!({ "stand": "angemeldet", "name": "beispiel" })
        );
        assert_eq!(
            serde_json::to_value(KontoNah::Laeuft).unwrap(),
            serde_json::json!({ "stand": "laeuft" })
        );
        setzen("FP-PROBE", KontoNah::Laeuft);
        assert_eq!(lage().get("FP-PROBE"), Some(&KontoNah::Laeuft));
        vergessen("FP-PROBE");
        assert!(!lage().contains_key("FP-PROBE"));
    }
}
