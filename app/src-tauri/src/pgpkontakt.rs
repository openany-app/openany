//! PGP-Schluessel am Kontakt (docs/plan-pgp-am-kontakt.md).
//!
//! Der oeffentliche Schluessel eines Gegenuebers liegt am E-Mail-Weg seines
//! Kontakts und reist mit dem Adressbuch Ende-zu-Ende verschluesselt auf alle
//! eigenen Geraete. openany.de sieht dadurch weder Schluessel noch, mit wem
//! verschluesselt geschrieben wird. Eine Sammlung nur auf dem Geraet gibt es
//! nicht.
//!
//! Zwei Arten, an einen Schluessel zu kommen:
//!
//! - **gesehen** (Autocrypt einer Mail, WKD beim Schreiben): Nur fuer einen
//!   Kontakt, den es schon gibt (F1). Ein abweichender Schluessel ersetzt den
//!   bisherigen nie, er wird als `neu` vermerkt. Ohne Kontakt bleibt nichts
//!   liegen (F2).
//! - **gesetzt** (Suchen, Datei, verschluesselt Senden an eine neue Adresse):
//!   Die Person will diesen Schluessel. Fehlt der Kontakt, entsteht einer,
//!   der wie die Adresse heisst (F3).

use openany_store::{adresse_gleich, Kontakt, PgpAmWeg, PgpGesehen, Protokoll, Speicher, Weg};

/// Groesser legt die App keinen Schluessel an einen Kontakt: Der ganze
/// Kontakt darf verschluesselt hoechstens 200 KB haben (Server), und ein
/// Schluessel voller fremder Unterschriften bringt nichts, was das
/// Verschluesseln braucht.
pub const HOECHSTENS: usize = 64 * 1024;

fn jetzt() -> String {
    chrono::Utc::now().to_rfc3339()
}

fn fehler(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Der Schluessel zu einer Adresse, aus dem Adressbuch.
pub fn schluessel(speicher: &Speicher, adresse: &str) -> Option<PgpAmWeg> {
    speicher
        .kontakt_mit_adresse(adresse)
        .ok()
        .flatten()
        .and_then(|k| k.pgp_fuer(adresse).cloned())
}

fn weg_mut<'a>(k: &'a mut Kontakt, adresse: &str) -> Option<&'a mut Weg> {
    k.wege
        .iter_mut()
        .find(|w| w.art == "email" && adresse_gleich(&w.wert, adresse))
}

fn schreiben(speicher: &Speicher, mut k: Kontakt) -> Result<(), String> {
    k.geaendert_at = String::new();
    speicher
        .kontakt_schreiben(&k, Protokoll::Merken)
        .map_err(fehler)
}

/// Ein gesehener Schluessel an einem Weg: setzt ihn, wenn dort keiner
/// haengt, vermerkt einen anderen als `neu` und laesst denselben stehen.
/// `true`, wenn sich etwas geaendert hat.
fn am_weg_gesehen(weg: &mut Weg, fingerabdruck: &str, schluessel: &str, quelle: &str) -> bool {
    match &mut weg.pgp {
        None => {
            weg.pgp = Some(PgpAmWeg {
                fingerabdruck: fingerabdruck.into(),
                schluessel: schluessel.into(),
                quelle: quelle.into(),
                seit: jetzt(),
                ..Default::default()
            });
            true
        }
        // Derselbe wie bisher: Ein vermerkter anderer ist damit nicht mehr
        // der aktuelle Stand des Gegenuebers -- der Hinweis geht.
        Some(p) if p.fingerabdruck == fingerabdruck => p.neu.take().is_some(),
        Some(p) => {
            if p.neu
                .as_ref()
                .is_some_and(|n| n.fingerabdruck == fingerabdruck)
            {
                return false;
            }
            p.neu = Some(PgpGesehen {
                fingerabdruck: fingerabdruck.into(),
                schluessel: schluessel.into(),
                quelle: quelle.into(),
                gesehen: jetzt(),
            });
            true
        }
    }
}

/// Ein Schluessel wurde gesehen (Autocrypt, WKD). `true`, wenn sich am
/// Kontakt etwas geaendert hat.
pub fn gesehen(
    speicher: &Speicher,
    adresse: &str,
    fingerabdruck: &str,
    schluessel: &str,
    quelle: &str,
) -> Result<bool, String> {
    if schluessel.len() > HOECHSTENS {
        return Ok(false);
    }
    let Some(mut k) = speicher.kontakt_mit_adresse(adresse).map_err(fehler)? else {
        return Ok(false);
    };
    let Some(weg) = weg_mut(&mut k, adresse) else {
        return Ok(false);
    };
    if !am_weg_gesehen(weg, fingerabdruck, schluessel, quelle) {
        return Ok(false);
    }
    schreiben(speicher, k)?;
    Ok(true)
}

/// Ein Schluessel aus einer vCard (`KEY`, etwa ueber CardDAV): an jede
/// Adresse des Kontakts, die er traegt, nach denselben Regeln wie ein
/// gesehener -- eine Karte, die ein anderes Programm zurueckschreibt, soll
/// keinen Schluessel still ersetzen. Geschrieben wird der Kontakt vom Aufrufer.
pub fn aus_karte(k: &mut Kontakt, s: &openany_post::schluessel::FremderSchluessel) {
    if s.oeffentlich.len() > HOECHSTENS {
        return;
    }
    for w in k
        .wege
        .iter_mut()
        .filter(|w| w.art == "email" && s.adressen.iter().any(|a| adresse_gleich(a, &w.wert)))
    {
        am_weg_gesehen(w, &s.fingerabdruck, &s.oeffentlich, "datei");
    }
}

/// Einen Schluessel ausdruecklich an die Adresse legen. Fehlt ein Kontakt
/// mit dieser Adresse, entsteht einer, der wie die Adresse heisst. Gibt die
/// Kennung des Kontakts zurueck und ob er neu ist.
pub fn setzen(
    speicher: &Speicher,
    adresse: &str,
    fingerabdruck: &str,
    schluessel: &str,
    quelle: &str,
) -> Result<(String, bool), String> {
    if schluessel.len() > HOECHSTENS {
        return Err("This key is too large to keep at a contact.".into());
    }
    let adresse = adresse.trim().to_lowercase();
    let vorhanden = speicher.kontakt_mit_adresse(&adresse).map_err(fehler)?;
    let neu = vorhanden.is_none();
    let mut k = vorhanden.unwrap_or_else(|| Kontakt {
        uuid: uuid::Uuid::new_v4().to_string(),
        anzeigename: adresse.clone(),
        wege: vec![Weg {
            art: "email".into(),
            wert: adresse.clone(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let uuid = k.uuid.clone();
    let weg = weg_mut(&mut k, &adresse).ok_or("No such address at the contact.")?;
    // Derselbe Schluessel behaelt seine Bestaetigung.
    let bestaetigt = weg
        .pgp
        .as_ref()
        .is_some_and(|p| p.fingerabdruck == fingerabdruck && p.bestaetigt);
    weg.pgp = Some(PgpAmWeg {
        fingerabdruck: fingerabdruck.into(),
        schluessel: schluessel.into(),
        quelle: quelle.into(),
        bestaetigt,
        seit: jetzt(),
        neu: None,
    });
    schreiben(speicher, k)?;
    Ok((uuid, neu))
}

/// Was man am Kontakt mit dem Schluessel einer Adresse tun kann.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Handlung {
    /// Der Fingerabdruck stimmt mit dem des Gegenuebers ueberein.
    Bestaetigen,
    /// Die Bestaetigung zuruecknehmen.
    Aufheben,
    /// Den gesehenen neuen Schluessel an die Stelle des bisherigen setzen.
    Uebernehmen,
    /// Den gesehenen neuen Schluessel verwerfen.
    Verwerfen,
    /// Den Schluessel von der Adresse nehmen.
    Entfernen,
}

pub fn handeln(speicher: &Speicher, adresse: &str, h: Handlung) -> Result<(), String> {
    let mut k = speicher
        .kontakt_mit_adresse(adresse)
        .map_err(fehler)?
        .ok_or("No contact has this address.")?;
    let weg = weg_mut(&mut k, adresse).ok_or("No contact has this address.")?;
    match h {
        Handlung::Entfernen => weg.pgp = None,
        _ => {
            let p = weg.pgp.as_mut().ok_or("This address has no key.")?;
            match h {
                Handlung::Bestaetigen => p.bestaetigt = true,
                Handlung::Aufheben => p.bestaetigt = false,
                Handlung::Verwerfen => p.neu = None,
                Handlung::Uebernehmen => {
                    let n = p.neu.take().ok_or("There is no new key.")?;
                    *p = PgpAmWeg {
                        fingerabdruck: n.fingerabdruck,
                        schluessel: n.schluessel,
                        quelle: n.quelle,
                        bestaetigt: false,
                        seit: jetzt(),
                        neu: None,
                    };
                }
                Handlung::Entfernen => unreachable!(),
            }
        }
    }
    schreiben(speicher, k)
}

/// Die Sammlung von frueher (`pgp_schluessel`, nur auf dem Geraet) an die
/// Kontakte geben (P4): An einen Kontakt mit dieser Adresse wie ein gesehener
/// Schluessel, alles ohne Kontakt faellt weg (F4). Danach ist die Sammlung
/// leer, und dieser Schritt hat nichts mehr zu tun.
///
/// Nur aufrufen, wenn das Adressbuch hier vollstaendig ist -- nach einem
/// durchgelaufenen Abgleich oder auf einem Geraet ohne openany.de --, sonst
/// fiele ein Schluessel weg, nur weil sein Kontakt noch nicht angekommen ist.
pub fn bestand_uebernehmen(speicher: &Speicher) {
    let Ok(liste) = speicher.pgp_liste() else {
        return;
    };
    for k in liste {
        let quelle = match k.quelle.as_str() {
            "keys.openpgp.org" => "keyserver",
            "hand" => "datei",
            andere => andere,
        };
        let _ = gesehen(
            speicher,
            &k.adresse,
            &k.fingerabdruck,
            &k.oeffentlich,
            quelle,
        );
        let _ = speicher.pgp_loeschen(&k.adresse);
    }
}

/// Einen Kontakt fuer einen Absender anlegen (F2), mit dem Schluessel aus
/// seiner juengsten Mail, wenn sie einen mitbrachte.
pub fn als_kontakt(speicher: &Speicher, adresse: &str, name: &str) -> Result<String, String> {
    let adresse = adresse.trim().to_lowercase();
    if let Some(k) = speicher.kontakt_mit_adresse(&adresse).map_err(fehler)? {
        return Ok(k.uuid);
    }
    let name = name.trim();
    let mut k = Kontakt {
        uuid: uuid::Uuid::new_v4().to_string(),
        anzeigename: if name.is_empty() {
            adresse.clone()
        } else {
            name.to_string()
        },
        wege: vec![Weg {
            art: "email".into(),
            wert: adresse.clone(),
            ..Default::default()
        }],
        ..Default::default()
    };
    if let Some((f, s)) = speicher.mail_autocrypt_von(&adresse).map_err(fehler)? {
        if s.len() <= HOECHSTENS {
            k.wege[0].pgp = Some(PgpAmWeg {
                fingerabdruck: f,
                schluessel: s,
                quelle: "autocrypt".into(),
                seit: jetzt(),
                ..Default::default()
            });
        }
    }
    let uuid = k.uuid.clone();
    schreiben(speicher, k)?;
    Ok(uuid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speicher_mit_max() -> Speicher {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        s.kontakt_schreiben(
            &Kontakt {
                uuid: "max".into(),
                anzeigename: "Max".into(),
                wege: vec![Weg {
                    art: "email".into(),
                    wert: "max@beispiel.test".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            Protokoll::Still,
        )
        .unwrap();
        s
    }

    #[test]
    fn gesehen_haengt_an_einen_bekannten_kontakt_und_ersetzt_nie() {
        let s = speicher_mit_max();
        assert!(gesehen(&s, "MAX@beispiel.test", "A", "ka", "autocrypt").unwrap());
        let k = schluessel(&s, "max@beispiel.test").unwrap();
        assert_eq!((k.fingerabdruck.as_str(), k.bestaetigt), ("A", false));

        // Derselbe noch einmal: nichts zu tun.
        assert!(!gesehen(&s, "max@beispiel.test", "A", "ka", "autocrypt").unwrap());
        // Ein anderer: vermerkt, nicht ersetzt.
        assert!(gesehen(&s, "max@beispiel.test", "B", "kb", "wkd").unwrap());
        let k = schluessel(&s, "max@beispiel.test").unwrap();
        assert_eq!(k.fingerabdruck, "A");
        assert_eq!(k.neu.as_ref().unwrap().fingerabdruck, "B");
        // Kommt wieder der alte, ist der Hinweis erledigt.
        assert!(gesehen(&s, "max@beispiel.test", "A", "ka", "autocrypt").unwrap());
        assert!(schluessel(&s, "max@beispiel.test").unwrap().neu.is_none());
    }

    #[test]
    fn gesehen_ohne_kontakt_legt_nichts_ab() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        assert!(!gesehen(&s, "fremd@beispiel.test", "A", "ka", "autocrypt").unwrap());
        assert_eq!(s.kontakte_anzahl().unwrap(), 0);
    }

    #[test]
    fn setzen_legt_bei_neuer_adresse_einen_kontakt_an() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        let (uuid, neu) = setzen(&s, " Rechnung@Beispiel.test", "A", "ka", "wkd").unwrap();
        assert!(neu);
        let k = s.kontakt(&uuid).unwrap().unwrap();
        assert_eq!(k.anzeigename, "rechnung@beispiel.test");
        assert_eq!(
            k.pgp_fuer("rechnung@beispiel.test").unwrap().fingerabdruck,
            "A"
        );
        // Ein zweites Mal: derselbe Kontakt.
        let (wieder, neu) = setzen(&s, "rechnung@beispiel.test", "B", "kb", "datei").unwrap();
        assert_eq!((wieder.as_str(), neu), (uuid.as_str(), false));
    }

    #[test]
    fn bestaetigen_uebernehmen_und_entfernen() {
        let s = speicher_mit_max();
        gesehen(&s, "max@beispiel.test", "A", "ka", "autocrypt").unwrap();
        handeln(&s, "max@beispiel.test", Handlung::Bestaetigen).unwrap();
        assert!(schluessel(&s, "max@beispiel.test").unwrap().bestaetigt);
        // Derselbe Schluessel noch einmal gesetzt: bleibt bestaetigt.
        setzen(&s, "max@beispiel.test", "A", "ka", "datei").unwrap();
        assert!(schluessel(&s, "max@beispiel.test").unwrap().bestaetigt);

        gesehen(&s, "max@beispiel.test", "B", "kb", "autocrypt").unwrap();
        handeln(&s, "max@beispiel.test", Handlung::Uebernehmen).unwrap();
        let k = schluessel(&s, "max@beispiel.test").unwrap();
        assert_eq!(
            (k.fingerabdruck.as_str(), k.bestaetigt, k.neu.is_none()),
            ("B", false, true)
        );

        handeln(&s, "max@beispiel.test", Handlung::Entfernen).unwrap();
        assert!(schluessel(&s, "max@beispiel.test").is_none());
    }

    #[test]
    fn der_bestand_kommt_an_kontakte_und_der_rest_faellt_weg() {
        let s = speicher_mit_max();
        s.pgp_ablegen("max@beispiel.test", "A", "ka", "keys.openpgp.org")
            .unwrap();
        s.pgp_ablegen("fremd@beispiel.test", "B", "kb", "autocrypt")
            .unwrap();
        bestand_uebernehmen(&s);

        let k = schluessel(&s, "max@beispiel.test").unwrap();
        assert_eq!(
            (k.fingerabdruck.as_str(), k.quelle.as_str()),
            ("A", "keyserver")
        );
        assert!(s.pgp_liste().unwrap().is_empty());
        assert_eq!(s.kontakte_anzahl().unwrap(), 1);
    }

    #[test]
    fn ein_schluessel_aus_einer_karte_ersetzt_keinen_anderen() {
        let mut k = Kontakt {
            wege: vec![
                Weg {
                    art: "email".into(),
                    wert: "max@beispiel.test".into(),
                    ..Default::default()
                },
                Weg {
                    art: "email".into(),
                    wert: "andere@beispiel.test".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let karte = |fp: &str| openany_post::schluessel::FremderSchluessel {
            oeffentlich: format!("k-{fp}"),
            fingerabdruck: fp.into(),
            adressen: vec!["max@beispiel.test".into()],
        };
        aus_karte(&mut k, &karte("A"));
        assert_eq!(k.pgp_fuer("max@beispiel.test").unwrap().fingerabdruck, "A");
        assert!(k.pgp_fuer("andere@beispiel.test").is_none());
        aus_karte(&mut k, &karte("B"));
        let p = k.pgp_fuer("max@beispiel.test").unwrap();
        assert_eq!(
            (
                p.fingerabdruck.as_str(),
                p.neu.as_ref().unwrap().fingerabdruck.as_str()
            ),
            ("A", "B")
        );
    }

    #[test]
    fn zu_grosse_schluessel_bleiben_draussen() {
        let s = speicher_mit_max();
        let riesig = "x".repeat(HOECHSTENS + 1);
        assert!(!gesehen(&s, "max@beispiel.test", "A", &riesig, "wkd").unwrap());
        assert!(setzen(&s, "max@beispiel.test", "A", &riesig, "wkd").is_err());
    }
}

/* ── Befehle ──────────────────────────────────────────────────────────── */

use crate::Zustand;
use openany_post as post;
use std::sync::Arc;

/// Was die Oberflaeche nach einer Suche erfaehrt.
#[derive(serde::Serialize)]
pub struct Gefunden {
    fingerabdruck: String,
    quelle: String,
    /// Der Kontakt, an dem der Schluessel jetzt haengt.
    kontakt: String,
    /// Ob der Kontakt dafuer neu angelegt wurde (Name = Adresse).
    neu_angelegt: bool,
}

/// Den Schluessel zu einer Adresse suchen: beim Mailanbieter (WKD), mit
/// `schluesselserver` auch bei keys.openpgp.org -- das erfaehrt dann, nach
/// wem gefragt wird, deshalb nur auf Knopfdruck. Gefunden kommt er an die
/// Adresse (`setzen`).
#[tauri::command]
pub async fn kontakt_pgp_suchen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    adresse: String,
    schluesselserver: Option<bool>,
) -> Result<Option<Gefunden>, String> {
    let adresse = adresse.trim().to_lowercase();
    if !adresse.contains('@') {
        return Err("Please enter an email address.".into());
    }
    let (k, quelle) = match post::schluessel::wkd_suchen(&adresse).await {
        Some(k) => (k, "wkd"),
        None if schluesselserver.unwrap_or(false) => {
            match post::schluessel::schluesselserver_suchen(&adresse).await {
                Some(k) => (k, "keyserver"),
                None => return Ok(None),
            }
        }
        None => return Ok(None),
    };
    let speicher = zustand.speicher.lock().await;
    let (kontakt, neu_angelegt) = setzen(
        &speicher,
        &adresse,
        &k.fingerabdruck,
        &k.oeffentlich,
        quelle,
    )?;
    Ok(Some(Gefunden {
        fingerabdruck: k.fingerabdruck,
        quelle: quelle.into(),
        kontakt,
        neu_angelegt,
    }))
}

/// Einen oeffentlichen Schluessel aus einer Datei (Text, armored) an eine
/// Adresse legen. Ohne `adresse` an jede, die er traegt. Zurueck kommen die
/// Adressen, an denen er jetzt haengt.
///
/// `nur_ergaenzen` (Einlesen einer vCard-Sicherung): wie ein gesehener
/// Schluessel -- nur an bestehende Kontakte, einen anderen ersetzt er nicht.
/// Eine alte Sicherung soll keinen neueren Schluessel verdraengen.
#[tauri::command]
pub async fn kontakt_pgp_datei(
    zustand: tauri::State<'_, Arc<Zustand>>,
    daten: String,
    adresse: Option<String>,
    nur_ergaenzen: Option<bool>,
) -> Result<Vec<String>, String> {
    // Auch, was eine vCard als `KEY` traegt (Base64 oder `data:`).
    let k = post::schluessel::aus_vcard(&daten).map_err(fehler)?;
    let ziele: Vec<String> = match adresse.map(|a| a.trim().to_lowercase()) {
        Some(a) if k.adressen.iter().any(|x| adresse_gleich(x, &a)) => vec![a],
        Some(_) => return Err("This key is for a different email address.".into()),
        None if k.adressen.is_empty() => return Err("This key carries no email address.".into()),
        None => k.adressen.clone(),
    };
    let speicher = zustand.speicher.lock().await;
    for a in &ziele {
        if nur_ergaenzen.unwrap_or(false) {
            gesehen(&speicher, a, &k.fingerabdruck, &k.oeffentlich, "datei")?;
        } else {
            setzen(&speicher, a, &k.fingerabdruck, &k.oeffentlich, "datei")?;
        }
    }
    Ok(ziele)
}

#[tauri::command]
pub async fn kontakt_pgp_handeln(
    zustand: tauri::State<'_, Arc<Zustand>>,
    adresse: String,
    handlung: Handlung,
) -> Result<(), String> {
    handeln(&*zustand.speicher.lock().await, &adresse, handlung)
}

/// „Als Kontakt anlegen“ in der Mail eines Absenders ohne Kontakt.
#[tauri::command]
pub async fn mail_als_kontakt(
    zustand: tauri::State<'_, Arc<Zustand>>,
    adresse: String,
    name: Option<String>,
) -> Result<String, String> {
    als_kontakt(
        &*zustand.speicher.lock().await,
        &adresse,
        name.as_deref().unwrap_or(""),
    )
}
