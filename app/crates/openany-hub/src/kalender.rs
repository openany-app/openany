//! Kalender und Termine Ende-zu-Ende (openany docs/plan-kalender-e2e.md, Schritt 4b).
//!
//! **Uebersetzt wird an der Grenze zum Server, sonst nirgends.** Das Geraet
//! kennt Kalender und Termine im Klartext; erst beim Schieben verschliesst
//! es sie, beim Ziehen oeffnet es sie. Verschluesselt wird an den
//! Kontoschluessel -- jedes freigegebene eigene Geraet liest.
//!
//! **Der Abdruck.** Der Server entscheidet bei Terminen weiter dreiseitig,
//! sieht aber nur einen verdeckten Abdruck
//! ([`Kontoschluessel::abdruck_verdecken`](openany_direktpost::Kontoschluessel::abdruck_verdecken)).
//! Hinaus geht der verdeckte, herein kommt -- nach dem Oeffnen -- wieder der
//! Klartext-Abdruck, mit dem der Laeufer rechnet.
//!
//! **Geteilte Kalender** (openany docs/plan-kalender-bearbeiten.md) sind eine
//! Freigabe der Art `kalender`: Kalender und Termine gehen dann mit deren
//! Schluessel hinaus (`freigabe` im Eintrag), und der Abdruck ist damit
//! verdeckt -- so rechnen Besitzer und Mitglieder denselben. Was ein
//! Mitglied schrieb, hat dessen Geraet unterschrieben.

use openany_client::{Art, Eintrag, Terminfelder, Was, VORFAHREN};
use openany_direktpost::{Kontoschluessel, Schluessel, Verschluesselt};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::freigaben::Freigabe;

#[derive(Debug, Serialize, Deserialize)]
struct KalenderInhalt {
    v: u8,
    uuid: String,
    name: String,
    color: String,
    /// `None`: ein eigener Kalender, kein Abo.
    #[serde(default)]
    sync_url: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct TerminInhalt {
    v: u8,
    uuid: String,
    /// Auch drinnen: Der Server kann den Termin nicht in einen anderen
    /// Kalender schieben.
    calendar: String,
    /// Die neun Felder unter ihren Leitungsnamen ([`Terminfelder::als_eintrag`]).
    felder: Map<String, Value>,
    /// [`VORFAHREN`] -- nur mit dem Kontoschluessel verschlossen. In einer
    /// Freigabe laesen Mitglieder die Abdruecke mit, und eine Liste von ihnen
    /// koennte eine ungesendete Aenderung als veraltet ausgeben.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vorfahren: Option<Value>,
}

/// Ein Kalender oder Termin, den der Server verschluesselt liefert?
pub fn ist_verschluesselt(e: &Eintrag) -> bool {
    matches!(e.art, Art::Kalender | Art::Termin)
        && e.was == Was::Da
        && e.felder.contains_key("inhalt")
}

fn chiffrat(e: &Eintrag) -> Option<(Verschluesselt, u32, i64)> {
    Some((
        Verschluesselt {
            inhalt: e.text("inhalt")?.to_string(),
            signatur: e.text("signatur")?.to_string(),
        },
        e.felder.get("version").and_then(Value::as_u64)? as u32,
        e.felder.get("geraet").and_then(Value::as_i64)?,
    ))
}

fn hinaus(
    ich: &Ich<'_>,
    f: Option<&Freigabe>,
    e: &Eintrag,
    klartext: &[u8],
) -> Result<Eintrag, String> {
    let art = e.art.ueber_die_leitung();
    let schluessel = f.map_or(ich.konto, |f| &f.schluessel);
    let (v, version) =
        openany_direktpost::sache_verschluesseln(ich.schluessel, schluessel, art, &e.key, klartext)
            .map_err(|e| e.to_string())?;
    let mut aus = Eintrag::neu(e.art.clone(), e.key.clone(), Was::Da)
        .mit("inhalt", v.inhalt)
        .mit("signatur", v.signatur)
        .mit("geraet", ich.geraet)
        .mit("version", version);
    if let Some(f) = f {
        aus = aus.mit("freigabe", f.uuid.clone());
    }
    for feld in ["updated_at", "origin"] {
        if let Some(w) = e.felder.get(feld) {
            aus = aus.mit(feld, w.clone());
        }
    }
    Ok(aus)
}

fn herein(schluessel: &Kontoschluessel, ed25519: &str, e: &Eintrag) -> Option<Vec<u8>> {
    let (v, version, _) = chiffrat(e)?;
    openany_direktpost::sache_oeffnen(
        schluessel,
        e.art.ueber_die_leitung(),
        &e.key,
        version,
        &v,
        ed25519,
    )
    .ok()
}

/// Einen Kalender oeffnen -- mit dem Konto- oder Freigabeschluessel, gegen
/// den Geraeteschluessel dessen, der ihn schrieb.
pub fn kalender_oeffnen_mit(
    schluessel: &Kontoschluessel,
    ed25519: &str,
    e: &Eintrag,
) -> Option<Eintrag> {
    let inhalt: KalenderInhalt = serde_json::from_slice(&herein(schluessel, ed25519, e)?).ok()?;
    if inhalt.uuid != e.key {
        return None;
    }
    let mut aus = Eintrag::neu(Art::Kalender, e.key.clone(), Was::Da)
        .mit("name", inhalt.name)
        .mit("color", inhalt.color)
        // Immer dabei: `null` heisst „kein Abo", ein fehlendes Feld hiesse
        // „unbekannt" und liesse ein altes Abo stehen.
        .mit("sync_url", inhalt.sync_url.map_or(Value::Null, Value::from));
    if let Some(t) = e.felder.get("updated_at") {
        aus = aus.mit("updated_at", t.clone());
    }
    Some(aus)
}

/// Einen Termin oeffnen -- mit dem Klartext-Abdruck als `hash`.
pub fn termin_oeffnen_mit(
    schluessel: &Kontoschluessel,
    ed25519: &str,
    e: &Eintrag,
) -> Option<Eintrag> {
    let inhalt: TerminInhalt = serde_json::from_slice(&herein(schluessel, ed25519, e)?).ok()?;
    if inhalt.uuid != e.key || Some(inhalt.calendar.as_str()) != e.text("calendar") {
        return None;
    }
    let felder = Terminfelder::aus_eintrag(&inhalt.felder);
    let mut aus = Eintrag::neu(Art::Termin, e.key.clone(), Was::Da);
    aus.felder = felder.als_eintrag();
    aus = aus
        .mit("calendar", inhalt.calendar)
        .mit("hash", felder.abdruck());
    if let Some(v) = inhalt.vorfahren.filter(|_| !e.hat("freigabe")) {
        aus = aus.mit(VORFAHREN, v);
    }
    if let Some(t) = e.felder.get("updated_at") {
        aus = aus.mit("updated_at", t.clone());
    }
    Some(aus)
}

/// Einen Termin mit dem Schluessel einer Freigabe verschliessen -- fuer
/// Mitglieder, die in einen geteilten Kalender schreiben. Welches Geraet,
/// weiss der Server aus dem Zugang; `base_hash` (Klartext) wird verdeckt.
pub fn termin_zu(
    ich: &openany_direktpost::Schluessel,
    f_uuid: &str,
    schluessel: &Kontoschluessel,
    e: &Eintrag,
) -> Result<Eintrag, String> {
    let kalender = e
        .text("calendar")
        .ok_or("event without calendar")?
        .to_string();
    let felder = Terminfelder::aus_eintrag(&e.felder);
    let abdruck = felder.abdruck();
    let klartext = serde_json::to_vec(&TerminInhalt {
        v: 1,
        uuid: e.key.clone(),
        calendar: kalender.clone(),
        felder: felder.als_eintrag(),
        vorfahren: None,
    })
    .map_err(|e| e.to_string())?;
    let (v, version) =
        openany_direktpost::sache_verschluesseln(ich, schluessel, "event", &e.key, &klartext)
            .map_err(|e| e.to_string())?;
    let basis = e.text("base_hash").filter(|s| !s.is_empty());
    Ok(Eintrag::neu(Art::Termin, e.key.clone(), Was::Da)
        .mit("inhalt", v.inhalt)
        .mit("signatur", v.signatur)
        .mit("version", version)
        .mit("calendar", kalender)
        .mit("freigabe", f_uuid)
        .mit("hash", schluessel.abdruck_verdecken(&e.key, &abdruck))
        .mit(
            "base_hash",
            basis.map_or(Value::Null, |b| {
                schluessel.abdruck_verdecken(&e.key, b).into()
            }),
        ))
}

/// Wer verschliesst: das eigene Geraet mit seinem Kontoschluessel.
pub struct Ich<'a> {
    pub schluessel: &'a Schluessel,
    pub konto: &'a Kontoschluessel,
    /// Der eigene Eintrag im Verzeichnis -- er unterschreibt.
    pub geraet: i64,
}

/// Einen Kalender zum Hinausschicken verschliessen -- mit dem
/// Kontoschluessel, oder in einer eigenen Kalender-Freigabe (`f`) mit deren
/// Schluessel.
pub fn kalender_verschliessen(
    ich: &Ich<'_>,
    e: &Eintrag,
    f: Option<&Freigabe>,
) -> Result<Eintrag, String> {
    let klartext = serde_json::to_vec(&KalenderInhalt {
        v: 1,
        uuid: e.key.clone(),
        name: e.text("name").unwrap_or("Kalender").to_string(),
        color: e.text("color").unwrap_or_default().to_string(),
        sync_url: e
            .text("sync_url")
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string),
    })
    .map_err(|e| e.to_string())?;
    hinaus(ich, f, e, &klartext)
}

/// Einen Termin verschliessen -- mit dem Kontoschluessel, oder in einer
/// eigenen Kalender-Freigabe (`f`) mit deren Schluessel. `base_alt`:
/// dieselbe Basis in den anderen Verdeckungen, fuer den Wechsel in eine
/// Freigabe oder heraus.
pub fn termin_verschliessen(
    ich: &Ich<'_>,
    e: &Eintrag,
    f: Option<&Freigabe>,
    base_alt: Value,
) -> Result<Eintrag, String> {
    let kalender = e
        .text("calendar")
        .ok_or("event without calendar")?
        .to_string();
    let felder = Terminfelder::aus_eintrag(&e.felder);
    let abdruck = felder.abdruck();
    let klartext = serde_json::to_vec(&TerminInhalt {
        v: 1,
        uuid: e.key.clone(),
        calendar: kalender.clone(),
        felder: felder.als_eintrag(),
        vorfahren: e.felder.get(VORFAHREN).filter(|_| f.is_none()).cloned(),
    })
    .map_err(|e| e.to_string())?;

    let basis = e.text("base_hash").filter(|s| !s.is_empty());
    let schluessel = f.map_or(ich.konto, |f| &f.schluessel);
    hinaus(ich, f, e, &klartext).map(|aus| {
        aus.mit("calendar", kalender)
            .mit("hash", schluessel.abdruck_verdecken(&e.key, &abdruck))
            .mit(
                "base_hash",
                basis.map_or(Value::Null, |b| {
                    schluessel.abdruck_verdecken(&e.key, b).into()
                }),
            )
            .mit("base_alt", base_alt)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Buch {
        schluessel: Schluessel,
        konto: Kontoschluessel,
    }

    impl Buch {
        fn neu() -> Self {
            Buch {
                schluessel: Schluessel::erzeugen().unwrap(),
                konto: Kontoschluessel::neu(),
            }
        }
        fn ich(&self) -> Ich<'_> {
            Ich {
                schluessel: &self.schluessel,
                konto: &self.konto,
                geraet: 7,
            }
        }
        fn ed(&self) -> String {
            self.schluessel.oeffentlich().1
        }
        fn termin_oeffnen(&self, e: &Eintrag) -> Option<Eintrag> {
            termin_oeffnen_mit(&self.konto, &self.ed(), e)
        }
        fn kalender_oeffnen(&self, e: &Eintrag) -> Option<Eintrag> {
            kalender_oeffnen_mit(&self.konto, &self.ed(), e)
        }
    }

    fn termin() -> Eintrag {
        let mut e = Eintrag::neu(Art::Termin, "t-1", Was::Da);
        e.felder = Terminfelder {
            titel: "Beispieltermin".into(),
            ort: "Beispielort".into(),
            beginn: "2026-11-02T10:00:00".into(),
            ende: "2026-11-02T11:00:00".into(),
            rrule: "NONE".into(),
            ..Default::default()
        }
        .als_eintrag();
        e.mit("calendar", "k-1")
            .mit("base_hash", "alt")
            .mit("updated_at", "2026-10-19T10:00:00+00:00")
    }

    #[test]
    fn termin_hin_und_zurueck() {
        let b = Buch::neu();
        let zu = termin_verschliessen(&b.ich(), &termin(), None, Value::Array(vec![])).unwrap();
        assert!(ist_verschluesselt(&zu));
        assert!(zu.felder.get("title").is_none());
        assert!(!zu.text("inhalt").unwrap().contains("Beispiel"));
        let abdruck = Terminfelder::aus_eintrag(&termin().felder).abdruck();
        assert_ne!(zu.text("hash"), Some(abdruck.as_str()));
        assert!(zu.felder.get("base_klar").is_none());
        assert_ne!(zu.text("base_hash"), Some("alt"));

        let auf = b.termin_oeffnen(&zu).unwrap();
        assert_eq!(auf.text("title"), Some("Beispieltermin"));
        assert_eq!(auf.text("calendar"), Some("k-1"));
        assert_eq!(auf.text("hash"), Some(abdruck.as_str()));
    }

    /// Die Vorfahren reisen im Chiffrat -- und in einer Freigabe weder hin
    /// noch zurueck.
    #[test]
    fn vorfahren_nur_unter_eigenen_geraeten() {
        let b = Buch::neu();
        let e = termin().mit(VORFAHREN, vec!["frueher"]);
        let zu = termin_verschliessen(&b.ich(), &e, None, Value::Array(vec![])).unwrap();
        assert!(!zu.hat(VORFAHREN));
        let auf = b.termin_oeffnen(&zu).unwrap();
        assert_eq!(auf.felder[VORFAHREN], serde_json::json!(["frueher"]));
        assert!(b
            .termin_oeffnen(&zu.mit("freigabe", "f-1"))
            .unwrap()
            .felder
            .get(VORFAHREN)
            .is_none());

        let f = Freigabe {
            uuid: "f-1".into(),
            art: "kalender".into(),
            pfad: String::new(),
            wurzel: Some("k-1".into()),
            schluessel: Kontoschluessel::neu(),
        };
        let mut zu = termin_verschliessen(&b.ich(), &e, Some(&f), Value::Array(vec![])).unwrap();
        zu.felder.remove("freigabe");
        assert!(!zu.hat(VORFAHREN));
        assert!(!termin_oeffnen_mit(&f.schluessel, &b.ed(), &zu)
            .unwrap()
            .hat(VORFAHREN));
    }

    #[test]
    fn verschoben_oder_fremd_geht_nicht_auf() {
        let b = Buch::neu();
        let mut zu = termin_verschliessen(&b.ich(), &termin(), None, Value::Array(vec![])).unwrap();
        zu.felder.insert("calendar".into(), "k-2".into());
        assert!(b.termin_oeffnen(&zu).is_none());

        let mut zu = termin_verschliessen(&b.ich(), &termin(), None, Value::Array(vec![])).unwrap();
        zu.art = Art::Kalender;
        assert!(b.kalender_oeffnen(&zu).is_none());

        let zu = termin_verschliessen(&b.ich(), &termin(), None, Value::Array(vec![])).unwrap();
        assert!(Buch::neu().termin_oeffnen(&zu).is_none());
    }

    #[test]
    fn kalender_hin_und_zurueck() {
        let b = Buch::neu();
        let e = Eintrag::neu(Art::Kalender, "k-1", Was::Da)
            .mit("name", "Beispiel")
            .mit("color", "#6366f1")
            .mit("sync_url", "https://beispiel.test/feed.ics");
        let zu = kalender_verschliessen(&b.ich(), &e, None).unwrap();
        assert!(zu.felder.get("name").is_none());
        assert!(zu.felder.get("sync_url").is_none());
        let auf = b.kalender_oeffnen(&zu).unwrap();
        assert_eq!(auf.text("name"), Some("Beispiel"));
        assert_eq!(auf.text("sync_url"), Some("https://beispiel.test/feed.ics"));

        let ohne = Eintrag::neu(Art::Kalender, "k-2", Was::Da).mit("name", "Eigen");
        let auf = b
            .kalender_oeffnen(&kalender_verschliessen(&b.ich(), &ohne, None).unwrap())
            .unwrap();
        assert_eq!(auf.felder.get("sync_url"), Some(&Value::Null));
    }

    #[test]
    fn in_einer_freigabe_mit_deren_schluessel() {
        let b = Buch::neu();
        let f = Freigabe {
            uuid: "f-1".into(),
            art: "kalender".into(),
            pfad: String::new(),
            wurzel: Some("k-1".into()),
            schluessel: Kontoschluessel::neu(),
        };
        let zu = termin_verschliessen(&b.ich(), &termin(), Some(&f), Value::Array(vec![])).unwrap();
        assert_eq!(zu.text("freigabe"), Some("f-1"));
        // Mit dem Kontoschluessel geht er nicht auf, mit dem der Freigabe schon.
        assert!(b.termin_oeffnen(&zu).is_none());
        let auf = termin_oeffnen_mit(&f.schluessel, &b.ed(), &zu).unwrap();
        assert_eq!(auf.text("title"), Some("Beispieltermin"));
        // Der Abdruck ist mit dem Schluessel der Freigabe verdeckt.
        let abdruck = Terminfelder::aus_eintrag(&termin().felder).abdruck();
        assert_eq!(
            zu.text("hash"),
            Some(f.schluessel.abdruck_verdecken("t-1", &abdruck).as_str())
        );
    }

    /// Ein Mitglied schreibt in einen geteilten Kalender: Der Besitzer
    /// oeffnet mit dem Schluessel der Freigabe.
    #[test]
    fn mitglied_schreibt_in_die_freigabe() {
        let mitglied = Schluessel::erzeugen().unwrap();
        let f = Kontoschluessel::neu();
        let zu = termin_zu(&mitglied, "f-1", &f, &termin()).unwrap();
        assert_eq!(zu.text("freigabe"), Some("f-1"));
        // Welches Geraet schrieb, traegt der Server aus dem Zugang ein.
        let zu = zu.mit("geraet", 3);
        let auf = termin_oeffnen_mit(&f, &mitglied.oeffentlich().1, &zu).unwrap();
        assert_eq!(auf.text("title"), Some("Beispieltermin"));
    }
}
