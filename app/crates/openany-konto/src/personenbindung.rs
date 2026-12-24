//! Person am Konto (openany docs/plan-projekte-eine-art.md).
//!
//! **Wozu.** Wer jemanden aus der Ferne in ein Projekt einlaedt, muss die
//! PERSON hinter einem Konto kennen: ihre Personen-Id und ein Geraet, das
//! sicher zu ihr gehoert (der Anker in der Mitgliederliste). Vor Ort
//! bestaetigen das die 6 Ziffern. Aus der Ferne traegt es das
//! Schluesselverzeichnis der Konten.
//!
//! **Wie.** Jedes Geraet mit Konto unterschreibt mit seinem Schluessel aus
//! dem Verzeichnis: „mein TLS-Fingerabdruck ist im Nahbereich die Person P"
//! und legt das beim Server ab ([`melden`]). Wer einlaedt, holt Verzeichnis
//! und Bindungen und prueft jede Unterschrift selbst ([`pruefen`]). Der
//! Server prueft nichts; einem Verzeichnis, das er faelscht, hilft die
//! Sicherheitsnummer ab -- wie bei den Direktnachrichten.
//!
//! **Eine Person je Konto.** Geraete eines Kontos, die sich nie vor Ort
//! gepaart haben, haben verschiedene Personen-Ids. Beim Melden nimmt jedes die
//! kleinste, die ein freigegebenes eigenes Geraet gemeldet hat -- dieselbe
//! Regel wie beim Paaren (`Person::zusammenlegen`); die alte steht danach
//! unter `frueher`.
//!
//! **Eine Person, ein Konto.** Traegt ein Geraet die Personen-Id eines
//! ANDEREN Kontos -- etwa nach einem Koppeln ueber Kontogrenzen --, weist der
//! Server die Meldung ab (409). Dann nimmt das Geraet die Id seines Kontos
//! ([`ersatz_id`]), und die fremde kommt NICHT unter `frueher`: sonst hielte
//! es sich weiter fuer den anderen Menschen.

use std::collections::BTreeMap;

use openany_client::OpenanyClient;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Eintrag, Geraet};

/// Eine Bindung, wie der Server sie liefert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bindung {
    pub geraet: i64,
    pub personen_id: String,
    pub fingerabdruck: String,
    pub signatur: String,
}

/// Die Person hinter einem Konto, aus der Ferne geprueft.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FernePerson {
    pub personen_id: String,
    /// Fingerabdruecke der Geraete, fuer die das Verzeichnis buergt -- jeder
    /// taugt als Anker in der Mitgliederliste.
    pub anker: Vec<String>,
    /// ALLE Personen-Ids, die gueltige Bindungen des Kontos nennen -- auch
    /// die, die noch nicht zur kleinsten zusammengelegt sind.
    pub alle_ids: Vec<String>,
    /// ALLE Fingerabdruecke mit gueltiger Bindung, gleich unter welcher Id.
    /// Was hier fehlt, ist kein aktives Geraet des Kontos (zurueckgezogen
    /// oder nie gemeldet) -- woran vor Ort die Sperre haengt (openany
    /// docs/plan-zurueckziehen-siegel.md, Schritt 3).
    pub alle_geraete: Vec<String>,
}

fn marke(g: &dyn Geraet) -> std::path::PathBuf {
    g.ordner().join("personenbindung.json")
}

fn bindungen_aus(antwort: &Value) -> Vec<Bindung> {
    antwort
        .get("bindungen")
        .cloned()
        .and_then(|b| serde_json::from_value(b).ok())
        .unwrap_or_default()
}

/// Die Bindungen, deren Unterschrift zu einem aktiven Geraet im Verzeichnis
/// passt. `nur_freigegebene`: beim EIGENEN Konto zaehlt nur, wer den
/// Kontoschluessel hat -- ein Geraet, das noch auf Freigabe wartet, koennte
/// jedes sein.
fn gueltige<'a>(
    name: &str,
    geraete: &[Eintrag],
    bindungen: &'a [Bindung],
    nur_freigegebene: bool,
) -> Vec<&'a Bindung> {
    bindungen
        .iter()
        .filter(|b| {
            geraete.iter().any(|g| {
                g.geraet == b.geraet
                    && g.aktiv
                    && !g.abgelehnt
                    && (!nur_freigegebene || g.freigegeben)
                    && openany_direktpost::personenbindung_pruefen(
                        &g.ed25519,
                        name,
                        b.geraet,
                        &b.personen_id,
                        &b.fingerabdruck,
                        &b.signatur,
                    )
                    .is_ok()
            })
        })
        .collect()
}

/// Aus gueltigen Bindungen die Person: die kleinste Id (dieselbe Regel, nach
/// der sich die Geraete angleichen) und alle Geraete, die sie tragen.
fn person_aus(gueltige: &[&Bindung]) -> Option<FernePerson> {
    let mut nach_id: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for b in gueltige {
        nach_id
            .entry(b.personen_id.as_str())
            .or_default()
            .push(b.fingerabdruck.clone());
    }
    let alle_ids: Vec<String> = nach_id.keys().map(|k| (*k).to_string()).collect();
    let mut alle_geraete: Vec<String> = nach_id.values().flatten().cloned().collect();
    alle_geraete.sort();
    alle_geraete.dedup();
    let (id, mut anker) = nach_id.into_iter().next()?;
    anker.sort();
    anker.dedup();
    Some(FernePerson {
        personen_id: id.to_string(),
        anker,
        alle_ids,
        alle_geraete,
    })
}

/// Die Person hinter dem Konto `name`, geprueft gegen das Verzeichnis.
/// `None`, wenn keines ihrer Geraete eine gueltige Bindung hat (die App dort
/// noch nie mit openany.de abgeglichen).
pub async fn pruefen(
    g: &dyn Geraet,
    client: &OpenanyClient,
    name: &str,
) -> Result<Option<FernePerson>, String> {
    let verzeichnis = crate::verzeichnis_vertraut(g, client, name)
        .await
        .map_err(|e| e.to_string())?;
    let antwort = client
        .personen_bindungen(name)
        .await
        .map_err(|e| e.to_string())?;
    let bindungen = bindungen_aus(&antwort);
    Ok(person_aus(&gueltige(
        name,
        &verzeichnis.geraete,
        &bindungen,
        false,
    )))
}

/// Die eigenen Geraete: Geraet im Verzeichnis -> Fingerabdruck im
/// Nahbereich, nur mit gueltiger Unterschrift eines freigegebenen Geraets.
/// Damit fuehrt die App ihre Liste „Meine Geraete" zusammen: ein Geraet, das
/// ueber das Konto und vor Ort dabei ist, steht einmal da (openany
/// docs/plan-koppeln.md, K1).
pub async fn eigene_fingerabdruecke(
    g: &dyn Geraet,
    client: &OpenanyClient,
) -> Result<BTreeMap<i64, String>, String> {
    let Some(name) = crate::mein_name(g) else {
        return Ok(BTreeMap::new());
    };
    let verzeichnis = crate::verzeichnis_vertraut(g, client, &name)
        .await
        .map_err(|e| e.to_string())?;
    let antwort = client
        .personen_bindungen(&name)
        .await
        .map_err(|e| e.to_string())?;
    let bindungen = bindungen_aus(&antwort);
    Ok(gueltige(&name, &verzeichnis.geraete, &bindungen, true)
        .into_iter()
        .map(|b| (b.geraet, b.fingerabdruck.clone()))
        .collect())
}

/// Die neue Personen-Id dieses Geraets, wie [`melden`] sie bestimmt hat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeueId {
    pub id: String,
    /// Die bisherige gehoert einem anderen Konto: Sie faellt weg, statt
    /// unter `frueher` zu bleiben.
    pub bisherige_fremd: bool,
}

impl NeueId {
    /// Auf die eigene Person anwenden (Id und fruehere Ids).
    pub fn anwenden(&self, id: &mut String, frueher: &mut Vec<String>) {
        let alt = std::mem::replace(id, self.id.clone());
        if self.bisherige_fremd {
            frueher.retain(|f| *f != alt);
        } else if !frueher.contains(&alt) {
            frueher.push(alt);
        }
        frueher.retain(|f| *f != self.id);
    }
}

/// Die Id, auf die ein Geraet ausweicht, dessen Personen-Id `abgewiesen`
/// einem anderen Konto gehoert: die kleinste der anderen eigenen Geraete --
/// sonst eine neue.
pub fn ersatz_id(eigene: &[&Bindung], geraet: i64, abgewiesen: &str) -> String {
    eigene
        .iter()
        .filter(|b| b.geraet != geraet && b.personen_id != abgewiesen)
        .map(|b| b.personen_id.clone())
        .min()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
}

/// Hat der Server die Meldung abgewiesen, weil die Id einem anderen Konto
/// gehoert?
fn fremd_abgewiesen(e: &openany_client::OpenanyError) -> bool {
    matches!(e, openany_client::OpenanyError::Abgelehnt { status, .. } if status.as_u16() == 409)
}

/// Was [`melden`] beim Nachsehen erfahren hat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meldung {
    /// Die Id, auf die das Geraet wechselt.
    pub neue_id: Option<NeueId>,
    /// Die eigenen Geraete: Geraet im Verzeichnis -> Fingerabdruck im
    /// Nahbereich (wie [`eigene_fingerabdruecke`]).
    pub eigene: BTreeMap<i64, String>,
    /// Die eigenen Geraete, die zurueckgezogen sind ([`zurueckgezogene`]).
    pub zurueckgezogen: Vec<i64>,
}

/// Welche Geraete nennt das eigene Verzeichnis zurueckgezogen? Ohne die, die
/// ein aktives mit denselben Schluesseln abgeloest hat: Das ist dasselbe
/// Geraet nach dem Einspielen seiner Sicherung.
///
/// Gefragt wird das Verzeichnis, wie der Server es liefert, nicht nur sein
/// gesiegelter Teil: Wer hier steht, verliert nur etwas (die Kopplung vor
/// Ort), er gewinnt nichts.
fn zurueckgezogene(geraete: &[Eintrag]) -> Vec<i64> {
    geraete
        .iter()
        .filter(|g| !g.aktiv)
        .filter(|g| !geraete.iter().any(|o| o.aktiv && o.ed25519 == g.ed25519))
        .map(|g| g.geraet)
        .collect()
}

/// Eine Bindung unterschreiben und beim Server ablegen.
async fn setzen(
    client: &OpenanyClient,
    schluessel: &openany_direktpost::Schluessel,
    name: &str,
    geraet: i64,
    jetzt: &Gemeldet,
) -> Result<Value, openany_client::OpenanyError> {
    let signatur = openany_direktpost::personenbindung_unterschreiben(
        schluessel,
        name,
        geraet,
        &jetzt.personen_id,
        &jetzt.fingerabdruck,
    );
    client
        .personen_bindung_setzen(&jetzt.personen_id, &jetzt.fingerabdruck, &signatur)
        .await
}

/// Was zuletzt gemeldet wurde -- gemeldet wird nur, was sich geaendert hat.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Gemeldet {
    geraet: i64,
    personen_id: String,
    fingerabdruck: String,
}

/// Die eigene Bindung melden: „mein TLS-Fingerabdruck `fingerabdruck` ist im
/// Nahbereich die Person `personen_id`".
///
/// Vorher angleichen: Hat ein freigegebenes eigenes Geraet eine kleinere
/// Personen-Id gemeldet, gilt die. Dann kommt sie zurueck (`Some`), und das
/// Geraet merkt sie sich als seine Person (die alte unter `frueher`);
/// gemeldet ist dann schon die neue.
///
/// Gehoert die Id einem anderen Konto (409), weicht das Geraet aus
/// ([`ersatz_id`]); dann kommt sie mit `bisherige_fremd` zurueck.
///
/// Ohne Eintrag im Verzeichnis (Konto noch nicht bereit) gibt es nichts zu
/// binden: eine leere [`Meldung`].
pub async fn melden(
    g: &dyn Geraet,
    client: &OpenanyClient,
    personen_id: &str,
    fingerabdruck: &str,
) -> Result<Meldung, String> {
    let (Some(geraet), Some(name)) = (crate::mein_geraet(g), crate::mein_name(g)) else {
        return Ok(Meldung::default());
    };

    let verzeichnis = crate::verzeichnis(client, &name)
        .await
        .map_err(|e| e.to_string())?;
    let zurueckgezogen = zurueckgezogene(&verzeichnis.geraete);
    let verzeichnis = crate::vertraut_machen(g, &name, verzeichnis);
    let antwort = client
        .personen_bindungen(&name)
        .await
        .map_err(|e| e.to_string())?;
    let bindungen = bindungen_aus(&antwort);
    let eigene = gueltige(&name, &verzeichnis.geraete, &bindungen, true);
    let meldung = |neue_id| Meldung {
        neue_id,
        eigene: eigene
            .iter()
            .map(|b| (b.geraet, b.fingerabdruck.clone()))
            .collect(),
        zurueckgezogen: zurueckgezogen.clone(),
    };
    let angeglichen = eigene
        .iter()
        .filter(|b| b.geraet != geraet)
        .map(|b| b.personen_id.as_str())
        .min()
        .filter(|kleinste| *kleinste < personen_id)
        .map(str::to_string);

    let jetzt = Gemeldet {
        geraet,
        personen_id: angeglichen
            .clone()
            .unwrap_or_else(|| personen_id.to_string()),
        fingerabdruck: fingerabdruck.to_string(),
    };
    let schon = std::fs::read_to_string(marke(g))
        .ok()
        .and_then(|t| serde_json::from_str::<Gemeldet>(&t).ok());
    // Auch melden, wenn der Server die eigene Bindung nicht (mehr) hat.
    let beim_server = bindungen.iter().any(|b| {
        b.geraet == geraet
            && b.personen_id == jetzt.personen_id
            && b.fingerabdruck == jetzt.fingerabdruck
    });
    let angeglichen = angeglichen.map(|id| NeueId {
        id,
        bisherige_fremd: false,
    });
    if schon.as_ref() == Some(&jetzt) && beim_server {
        return Ok(meldung(angeglichen));
    }

    let schluessel = crate::schluessel(g)?;
    let neu = match setzen(client, &schluessel, &name, geraet, &jetzt).await {
        Ok(_) => angeglichen,
        Err(e) if fremd_abgewiesen(&e) => {
            let ersatz = Gemeldet {
                personen_id: ersatz_id(&eigene, geraet, &jetzt.personen_id),
                ..jetzt
            };
            setzen(client, &schluessel, &name, geraet, &ersatz)
                .await
                .map_err(|e| e.to_string())?;
            let neu = Some(NeueId {
                id: ersatz.personen_id.clone(),
                bisherige_fremd: true,
            });
            let _ = crate::sicher::json(&marke(g), &ersatz);
            return Ok(meldung(neu));
        }
        Err(e) => return Err(e.to_string()),
    };
    let _ = crate::sicher::json(&marke(g), &jetzt);
    Ok(meldung(neu))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(geraet: i64, id: &str) -> Bindung {
        Bindung {
            geraet,
            personen_id: id.into(),
            fingerabdruck: String::new(),
            signatur: String::new(),
        }
    }

    #[test]
    fn ausweichen_auf_die_id_des_eigenen_kontos() {
        // Das Tablet (Geraet 131) trug die Id eines anderen Kontos; ein
        // anderes eigenes Geraet traegt die eigene.
        let eigene = [b(1, "2898abe0"), b(131, "08927df6"), b(7, "08927df6")];
        let refs: Vec<&Bindung> = eigene.iter().collect();
        assert_eq!(ersatz_id(&refs, 131, "08927df6"), "2898abe0");
    }

    #[test]
    fn ohne_andere_eigene_geraete_eine_neue_id() {
        let eigene = [b(131, "08927df6")];
        let refs: Vec<&Bindung> = eigene.iter().collect();
        let neu = ersatz_id(&refs, 131, "08927df6");
        assert_ne!(neu, "08927df6");
        assert!(uuid::Uuid::parse_str(&neu).is_ok());
    }

    #[test]
    fn eine_fremde_id_kommt_nicht_unter_frueher() {
        let mut id = "08927df6".to_string();
        let mut frueher = vec!["2898abe0".to_string(), "5f60d120".to_string()];
        NeueId {
            id: "2898abe0".into(),
            bisherige_fremd: true,
        }
        .anwenden(&mut id, &mut frueher);
        assert_eq!(id, "2898abe0");
        assert_eq!(frueher, ["5f60d120"]);
    }

    #[test]
    fn eine_eigene_id_bleibt_unter_frueher() {
        let mut id = "9239a9da".to_string();
        let mut frueher = vec![];
        NeueId {
            id: "08927df6".into(),
            bisherige_fremd: false,
        }
        .anwenden(&mut id, &mut frueher);
        assert_eq!(id, "08927df6");
        assert_eq!(frueher, ["9239a9da"]);
    }
    use openany_direktpost::{personenbindung_unterschreiben, Schluessel};

    fn eintrag(geraet: i64, ed: &str, aktiv: bool, freigegeben: bool) -> Eintrag {
        serde_json::from_value(serde_json::json!({
            "geraet": geraet, "ed25519": ed, "aktiv": aktiv, "freigegeben": freigegeben,
        }))
        .unwrap()
    }

    fn bindung(s: &Schluessel, name: &str, geraet: i64, id: &str, fp: &str) -> Bindung {
        Bindung {
            geraet,
            personen_id: id.into(),
            fingerabdruck: fp.into(),
            signatur: personenbindung_unterschreiben(s, name, geraet, id, fp),
        }
    }

    #[test]
    fn zurueckgezogen_ist_nur_wer_nicht_abgeloest_wurde() {
        let geraete = vec![
            eintrag(1, "mac", true, true),
            // Zurueckgezogen.
            eintrag(2, "telefon", false, true),
            // Dasselbe Geraet nach dem Einspielen seiner Sicherung.
            eintrag(3, "tablet", false, true),
            eintrag(4, "tablet", true, true),
        ];
        assert_eq!(zurueckgezogene(&geraete), vec![2]);
        assert!(zurueckgezogene(&[]).is_empty());
    }

    #[test]
    fn nur_gueltige_unterschriften_aktiver_geraete_zaehlen() {
        let tablet = Schluessel::erzeugen().unwrap();
        let telefon = Schluessel::erzeugen().unwrap();
        let fremd = Schluessel::erzeugen().unwrap();
        let geraete = vec![
            eintrag(1, &tablet.oeffentlich().1, true, true),
            eintrag(2, &telefon.oeffentlich().1, false, true),
        ];
        let bindungen = vec![
            bindung(&tablet, "anna", 1, "b-person", "fp-tablet"),
            // Entferntes Geraet: zaehlt nicht mehr.
            bindung(&telefon, "anna", 2, "a-person", "fp-telefon"),
            // Fremder Schluessel unter Geraet 1: zaehlt nicht.
            bindung(&fremd, "anna", 1, "a-person", "fp-fremd"),
        ];
        let g = gueltige("anna", &geraete, &bindungen, false);
        assert_eq!(
            person_aus(&g),
            Some(FernePerson {
                personen_id: "b-person".into(),
                anker: vec!["fp-tablet".into()],
                alle_ids: vec!["b-person".into()],
                alle_geraete: vec!["fp-tablet".into()],
            })
        );
        // Fuer ein anderes Konto unterschrieben: nichts.
        assert!(gueltige("ben", &geraete, &bindungen, false).is_empty());
    }

    #[test]
    fn eigene_geraete_zaehlen_nur_freigegeben_und_die_kleinste_id_gilt() {
        let a = Schluessel::erzeugen().unwrap();
        let b = Schluessel::erzeugen().unwrap();
        let c = Schluessel::erzeugen().unwrap();
        let geraete = vec![
            eintrag(1, &a.oeffentlich().1, true, true),
            eintrag(2, &b.oeffentlich().1, true, true),
            // Wartet noch auf Freigabe.
            eintrag(3, &c.oeffentlich().1, true, false),
        ];
        let bindungen = vec![
            bindung(&a, "anna", 1, "p-2", "fp-a"),
            bindung(&b, "anna", 2, "p-1", "fp-b"),
            bindung(&c, "anna", 3, "p-0", "fp-c"),
        ];
        assert_eq!(gueltige("anna", &geraete, &bindungen, true).len(), 2);
        let p = person_aus(&gueltige("anna", &geraete, &bindungen, true)).unwrap();
        assert_eq!(p.personen_id, "p-1");
        assert_eq!(p.anker, vec!["fp-b".to_string()]);
        // Fuer die Sperre zaehlen alle Geraete, auch unter der anderen Id.
        assert_eq!(p.alle_ids, vec!["p-1".to_string(), "p-2".to_string()]);
        assert_eq!(p.alle_geraete, vec!["fp-a".to_string(), "fp-b".to_string()]);
    }
}
