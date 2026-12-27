//! Der Geheimnis-Stand: was ein gekoppeltes Gerät außer den Inhalten
//! mitbekommt (docs/plan-geraetepaket.md, K5).
//!
//! Postfächer samt Passwort und PGP-Schlüssel, Matrix-Zugänge, vor Ort
//! bestätigte Kontakte, Blockierte und „Anfragen erlauben“. Was nur einem
//! Gerät gehört (Matrix-Sitzung, Ausweise, Geräteschlüssel, die Identität für
//! die Nähe), steht nie darin.
//!
//! **Der Stand wird nur bei Bedarf gebildet** -- aus dem Tresor und den
//! Dateien, so wie sie liegen. Er wird nirgends abgelegt; die Geheimnisse
//! bleiben im Tresor.
//!
//! **Jeder Eintrag trägt einen Stand** (Zeit und Gerät, geheimnisstand.rs,
//! K6): Der neuere gewinnt, Gelöschtes reist als Grabstein. Bestand von vor
//! K6 trägt die Zeit 0 und ergänzt nur.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::nah::nahbefehle::NahGastgeber;
use crate::Zustand;

/// Die Form des Stands. Ein Gerät, das eine höhere nicht kennt, nimmt sie
/// nicht auf.
const FASSUNG: u32 = 2;

pub(crate) mod art {
    pub const POSTFACH: &str = "postfach";
    pub const MATRIX: &str = "matrix";
    pub const KONTAKT: &str = "kontakt";
    pub const BLOCKIERT: &str = "blockiert";
    pub const EINSTELLUNG: &str = "einstellung";
    pub const WEBSPEICHER: &str = "webspeicher";
}

/// Der Name der einzigen Einstellung, die heute mitreist.
const DIREKT: &str = "direkt";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub(crate) struct Stand {
    pub(crate) v: u32,
    pub(crate) eintraege: Vec<Eintrag>,
    /// Die eigenen Matrix-Sitzungen des Geräts, das den Stand gibt -- damit
    /// ein anderes sie beim Zurückziehen abmelden kann (K7). Kein Geheimnis
    /// und nichts zum Aufnehmen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) sitzungen: Vec<crate::nachrichten::nachrichtenbefehle::MatrixSitzung>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct Eintrag {
    pub(crate) art: String,
    pub(crate) schluessel: String,
    pub(crate) wert: serde_json::Value,
    /// Wann und auf welchem Gerät zuletzt geändert (geheimnisstand.rs).
    #[serde(default)]
    pub(crate) zeit: u64,
    #[serde(default)]
    pub(crate) geraet: String,
    /// Ein Grabstein: drüben gelöscht.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) weg: bool,
}

/// Ein vor Ort bestätigter Kontakt, wie er reist.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Kontakt {
    /// Die Geräte, an die die Bestätigung gebunden ist.
    geraete: BTreeSet<String>,
    #[serde(default)]
    name: String,
    /// Die Person mit ihrer Kette -- damit das Gerät hier auch ihre weiteren
    /// Geräte erkennt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    person: Option<openany_nahbereich::Person>,
}

/// Was beim Aufnehmen dazukam -- für die Zeile „Übernommen: …“.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
pub struct Uebernommen {
    pub postfaecher: u32,
    pub matrix: u32,
    pub kontakte: u32,
}

/// Den Stand dieses Geräts bilden.
///
/// Lässt sich eine Art nicht lesen (Tresor gesperrt, Datei kaputt), fehlt
/// sie in diesem Stand, und ihre Einträge gelten **nicht** als gelöscht.
pub(crate) fn bilden(zustand: &Zustand) -> Stand {
    let mut eintraege = Vec::new();
    let mut unlesbar = Vec::new();
    let quellen = [
        (
            art::POSTFACH,
            crate::nachrichten::mailbefehle::fuer_stand(zustand),
        ),
        (
            art::MATRIX,
            crate::nachrichten::nachrichtenbefehle::fuer_stand(zustand),
        ),
        (
            art::WEBSPEICHER,
            crate::konto::webspeicher::fuer_stand(&zustand.ordner),
        ),
    ];
    for (a, liste) in quellen {
        match liste {
            Ok(l) => dazu(&mut eintraege, a, l),
            Err(e) => {
                eprintln!("Geheimnis-Stand ohne {a}: {e}");
                unlesbar.push(a);
            }
        }
    }
    eintraege.extend(nah_bilden(&zustand.gastgeber));
    let ich = zustand.gastgeber.mein_fingerabdruck().unwrap_or_default();
    Stand {
        v: FASSUNG,
        eintraege: crate::konto::geheimnisstand::stempeln(
            &zustand.ordner,
            &ich,
            eintraege,
            &unlesbar,
            &zustand.gastgeber.direkt.kaputtes_nehmen(),
        ),
        sitzungen: crate::nachrichten::nachrichtenbefehle::eigene_sitzungen(zustand),
    }
}

fn dazu(eintraege: &mut Vec<Eintrag>, art: &str, liste: Vec<(String, serde_json::Value)>) {
    eintraege.extend(liste.into_iter().map(|(schluessel, wert)| Eintrag {
        art: art.into(),
        schluessel,
        wert,
        zeit: 0,
        geraet: String::new(),
        weg: false,
    }));
}

/// Was der Nahbereich beiträgt: Kontakte, Blockierte, Einstellungen.
fn nah_bilden(g: &NahGastgeber) -> Vec<Eintrag> {
    let mut eintraege = Vec::new();
    let angenommen = g
        .direkt
        .angenommen
        .lock()
        .map(|a| a.clone())
        .unwrap_or_default();
    let absender = g
        .direkt
        .absender
        .lock()
        .map(|a| a.clone())
        .unwrap_or_default();
    // Die eigene Person ist kein Kontakt und wird nie blockiert.
    let eigene = g.eigene_ids();
    let kontakte = angenommen
        .into_iter()
        .filter(|(id, _)| !eigene.contains(id))
        .filter_map(|(id, geraete)| {
            let k = Kontakt {
                geraete,
                name: absender
                    .get(&id)
                    .map(|a| a.name.clone())
                    .unwrap_or_default(),
                person: g.fremde_person(&id),
            };
            Some((id, serde_json::to_value(k).ok()?))
        })
        .collect();
    dazu(&mut eintraege, art::KONTAKT, kontakte);
    let blockiert = g
        .direkt
        .blockiert
        .lock()
        .map(|b| b.clone())
        .unwrap_or_default();
    dazu(
        &mut eintraege,
        art::BLOCKIERT,
        blockiert
            .into_iter()
            .filter(|id| !eigene.contains(id))
            .map(|id| (id, serde_json::Value::Null))
            .collect(),
    );
    let direkt = g
        .direkt
        .einstellungen
        .lock()
        .ok()
        .and_then(|e| serde_json::to_value(&*e).ok());
    if let Some(direkt) = direkt {
        dazu(
            &mut eintraege,
            art::EINSTELLUNG,
            vec![(DIREKT.into(), direkt)],
        );
    }
    eintraege
}

fn von_art<'a>(stand: &'a Stand, art: &str) -> Vec<&'a Eintrag> {
    stand.eintraege.iter().filter(|e| e.art == art).collect()
}

fn werte_von(stand: &Stand, art: &str) -> Vec<serde_json::Value> {
    von_art(stand, art)
        .into_iter()
        .map(|e| e.wert.clone())
        .collect()
}

/// Kennt dieses Gerät die Form des Stands? Eine neuere nimmt es nicht auf
/// -- es könnte darin übersehen, was nicht ergänzt werden darf.
fn lesbar(stand: &Stand) -> Result<(), String> {
    if stand.v > FASSUNG {
        return Err("This device sent a newer form. Please update openany.".into());
    }
    Ok(())
}

/// Den Stand eines gekoppelten Geräts hier aufnehmen: Was hier fehlt, kommt
/// dazu; was drüben später geändert oder gelöscht wurde, wird hier ersetzt
/// oder gelöscht (geheimnisstand.rs). Gibt zurück, was neu dazukam.
pub(crate) async fn aufnehmen(zustand: &Zustand, stand: &Stand) -> Result<Uebernommen, String> {
    use crate::konto::geheimnisstand::mit_buch;
    lesbar(stand)?;
    // Erst den eigenen Stand frisch stempeln: Eine Änderung hier seit dem
    // letzten Bilden soll nicht einer älteren von drüben weichen.
    bilden(zustand);
    let mut sichtung = mit_buch(&zustand.ordner, |b| b.sichten(&stand.eintraege));
    // Hell/Dunkel und Kalenderansicht nur beim Koppeln, nicht laufend.
    let nur_beim_koppeln = |e: &Eintrag| {
        e.art == art::WEBSPEICHER
            && crate::konto::webspeicher::NUR_BEIM_KOPPELN.contains(&e.schluessel.as_str())
    };
    sichtung.ersetzen.retain(|e| !nur_beim_koppeln(e));
    sichtung.loeschen.retain(|e| !nur_beim_koppeln(e));

    let neu = Stand {
        v: stand.v,
        eintraege: sichtung.neu,
        ..Default::default()
    };
    let u = ergaenzen(zustand, &neu)?;
    mit_buch(&zustand.ordner, |b| b.vermerken(&neu.eintraege));

    ersetzen(zustand, &sichtung.ersetzen)?;
    mit_buch(&zustand.ordner, |b| b.vermerken(&sichtung.ersetzen));

    let geloescht = loeschen(zustand, &sichtung.loeschen).await;
    mit_buch(&zustand.ordner, |b| b.vermerken(&geloescht));
    Ok(u)
}

fn werte_der_art(eintraege: &[Eintrag], art: &str) -> Vec<serde_json::Value> {
    eintraege
        .iter()
        .filter(|e| e.art == art)
        .map(|e| e.wert.clone())
        .collect()
}

/// Was drüben später geändert wurde, hier ersetzen.
fn ersetzen(zustand: &Zustand, eintraege: &[Eintrag]) -> Result<(), String> {
    if eintraege.is_empty() {
        return Ok(());
    }
    crate::nachrichten::mailbefehle::ersetzen(zustand, &werte_der_art(eintraege, art::POSTFACH))?;
    // Ein wartender Zugang mit neuem Passwort versucht es gleich noch einmal.
    if crate::nachrichten::nachrichtenbefehle::ersetzen(
        zustand,
        &werte_der_art(eintraege, art::MATRIX),
    )? > 0
    {
        crate::nachrichten::nachrichtenbefehle::wartende_anstossen();
    }
    nah_ersetzen(&zustand.gastgeber, eintraege);
    let web: Vec<(String, serde_json::Value)> = eintraege
        .iter()
        .filter(|e| e.art == art::WEBSPEICHER)
        .map(|e| (e.schluessel.clone(), e.wert.clone()))
        .collect();
    crate::konto::webspeicher::ersetzen(&zustand.ordner, &web);
    Ok(())
}

/// Kontakte und „Anfragen erlauben“ ersetzen. Ein Kontakt behält hier seinen
/// Namen; seine Geräte kommen dazu.
fn nah_ersetzen(g: &NahGastgeber, eintraege: &[Eintrag]) {
    let eigene = g.eigene_ids();
    let mut geaendert = false;
    for e in eintraege {
        match e.art.as_str() {
            art::KONTAKT if !eigene.contains(&e.schluessel) => {
                let Ok(k) = serde_json::from_value::<Kontakt>(e.wert.clone()) else {
                    continue;
                };
                if let Some(p) = k.person.filter(|p| p.personen_id == e.schluessel) {
                    use openany_nahbereich::Gastgeber;
                    g.person_fremd_merken(p);
                }
                g.direkt.annehmen(&e.schluessel, k.geraete);
                geaendert = true;
            }
            art::EINSTELLUNG if e.schluessel == DIREKT => {
                if let Ok(d) = serde_json::from_value(e.wert.clone()) {
                    geaendert |= g.direkt.einstellungen_ersetzen(&d);
                }
            }
            _ => {}
        }
    }
    if geaendert {
        g.direkt
            .zaehler
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Was drüben später gelöscht wurde, hier löschen: Postfach trennen,
/// Matrix-Zugang abmelden, Bestätigung oder Block aufheben, Webspeicher-Wert
/// entfernen. Gibt zurück, was erledigt ist; der Rest kommt beim nächsten
/// Mal wieder.
async fn loeschen(zustand: &Zustand, eintraege: &[Eintrag]) -> Vec<Eintrag> {
    let g = &zustand.gastgeber;
    let mut erledigt = Vec::new();
    let mut nah_geaendert = false;
    for e in eintraege {
        let k = e.schluessel.as_str();
        let ergebnis = match e.art.as_str() {
            art::POSTFACH => crate::nachrichten::mailbefehle::trennen(zustand, k).await,
            art::MATRIX => crate::nachrichten::nachrichtenbefehle::trennen(zustand, k).await,
            art::KONTAKT => {
                nah_geaendert |= g.direkt.kontakt_aufheben(k);
                Ok(())
            }
            art::BLOCKIERT => {
                nah_geaendert |= g.direkt.block_aufheben(k);
                Ok(())
            }
            art::WEBSPEICHER => {
                crate::konto::webspeicher::entfernen(&zustand.ordner, &[k.to_string()]);
                Ok(())
            }
            _ => Ok(()),
        };
        match ergebnis {
            Ok(()) => erledigt.push(e.clone()),
            Err(f) => eprintln!("Geheimnis {}/{k} nicht gelöscht: {f}", e.art),
        }
    }
    if nah_geaendert {
        g.direkt
            .zaehler
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    erledigt
}

/// Was im Stand steht, hier ergänzen.
fn ergaenzen(zustand: &Zustand, stand: &Stand) -> Result<Uebernommen, String> {
    let u = Uebernommen {
        postfaecher: crate::nachrichten::mailbefehle::ergaenzen(
            zustand,
            &werte_von(stand, art::POSTFACH),
        )?,
        matrix: crate::nachrichten::nachrichtenbefehle::ergaenzen(
            zustand,
            &werte_von(stand, art::MATRIX),
        )?,
        kontakte: nah_aufnehmen(&zustand.gastgeber, stand),
    };
    // Webspeicher-Werte holt die Oberfläche ab (webspeicher.rs).
    let web: Vec<(String, serde_json::Value)> = von_art(stand, art::WEBSPEICHER)
        .into_iter()
        .map(|e| (e.schluessel.clone(), e.wert.clone()))
        .collect();
    crate::konto::webspeicher::ergaenzen(&zustand.ordner, &web);
    // Mitgereiste Matrix-Zugänge melden sich gleich an (K5-4).
    if u.matrix > 0 {
        crate::nachrichten::nachrichtenbefehle::wartende_anstossen();
    }
    Ok(u)
}

/// Kontakte, Blockierte und Einstellungen ergänzen. Gibt zurück, wie viele
/// Kontakte neu sind.
fn nah_aufnehmen(g: &NahGastgeber, stand: &Stand) -> u32 {
    // Sich selbst nimmt man nicht als Kontakt auf und blockiert man nicht.
    let eigene = g.eigene_ids();
    let mut neue = 0;
    for e in von_art(stand, art::KONTAKT) {
        if eigene.contains(&e.schluessel) {
            continue;
        }
        let Ok(k) = serde_json::from_value::<Kontakt>(e.wert.clone()) else {
            continue;
        };
        if k.geraete.is_empty() {
            continue;
        }
        let neu = g.direkt.angenommen_von(&e.schluessel).is_none();
        if let Some(p) = k.person.filter(|p| p.personen_id == e.schluessel) {
            if g.fremde_person(&e.schluessel).is_none() {
                use openany_nahbereich::Gastgeber;
                g.person_fremd_merken(p);
            }
        }
        for fp in &k.geraete {
            // Den Namen nur für einen neuen Kontakt -- einen vorhandenen
            // benennt dieses Gerät nicht um.
            g.direkt
                .absender_merken(&e.schluessel, if neu { &k.name } else { "" }, fp);
        }
        g.direkt.annehmen(&e.schluessel, k.geraete);
        if neu {
            neue += 1;
        }
    }

    let blockiert: BTreeSet<String> = von_art(stand, art::BLOCKIERT)
        .into_iter()
        .map(|e| e.schluessel.clone())
        .filter(|id| !eigene.contains(id))
        .collect();
    let mut geaendert = neue > 0;
    geaendert |= g.direkt.blockiert_ergaenzen(&blockiert);

    if let Some(e) = von_art(stand, art::EINSTELLUNG)
        .into_iter()
        .find(|e| e.schluessel == DIREKT)
    {
        if let Ok(d) = serde_json::from_value(e.wert.clone()) {
            geaendert |= g.direkt.einstellungen_ergaenzen(&d);
        }
    }
    // Die Ansichten lesen Kontakte und „Anfragen erlauben“ dann neu.
    if geaendert {
        g.direkt
            .zaehler
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    neue
}

#[cfg(test)]
mod tests {
    use super::*;
    use openany_nahbereich::{Gastgeber, Identitaet, Person};
    use std::sync::Arc;

    fn gastgeber(name: &str) -> (NahGastgeber, tempfile::TempDir) {
        let ordner = tempfile::tempdir().unwrap();
        let ident = Identitaet::erzeugen().unwrap();
        let g = NahGastgeber::laden(
            &ordner.path().join("gepaart.json"),
            name.into(),
            Arc::new(tokio::sync::Mutex::new(
                openany_store::Speicher::im_arbeitsspeicher().unwrap(),
            )),
            Arc::new(openany_store::Inhalte::oeffnen(ordner.path().join("inhalte")).unwrap()),
        );
        g.person_merken(Person::neu(&ident, name).unwrap());
        (g, ordner)
    }

    fn stand_von(g: &NahGastgeber) -> Stand {
        // Wie über die Leitung: einmal als JSON hin und zurück.
        let s = Stand {
            v: FASSUNG,
            eintraege: nah_bilden(g),
            ..Default::default()
        };
        serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap()
    }

    #[test]
    fn kontakte_blockierte_und_einstellungen_reisen_mit() {
        let (a, _oa) = gastgeber("Tablet");
        let (b, _ob) = gastgeber("Mac");
        let anna_tel = Identitaet::erzeugen().unwrap();
        let anna = Person::neu(&anna_tel, "Anna").unwrap();
        a.person_fremd_merken(anna.clone());
        a.direkt
            .absender_merken(&anna.personen_id, "Anna", &anna_tel.fingerabdruck);
        a.direkt
            .annehmen(&anna.personen_id, [anna_tel.fingerabdruck.clone()].into());
        a.direkt
            .blockiert_ergaenzen(&["p-laestig".to_string()].into());
        a.direkt.anfragen_erlauben(true);

        assert_eq!(nah_aufnehmen(&b, &stand_von(&a)), 1);
        assert_eq!(
            b.direkt.angenommen_von(&anna.personen_id),
            Some([anna_tel.fingerabdruck.clone()].into())
        );
        assert!(b.fremde_person(&anna.personen_id).is_some());
        assert!(b.direkt.ist_blockiert("p-laestig", "-"));
        assert!(b.direkt.anfragen_erlaubt());

        // Ein zweites Mal ist nichts neu.
        assert_eq!(nah_aufnehmen(&b, &stand_von(&a)), 0);
    }

    #[test]
    fn ergaenzen_ersetzt_keine_eigene_einstellung_und_nimmt_sich_nicht_selbst_auf() {
        let (a, _oa) = gastgeber("Tablet");
        let (b, _ob) = gastgeber("Mac");
        // Hier schon eingestellt: bleibt, auch wenn drüben anders.
        b.direkt.anfragen_erlauben(false);
        a.direkt.anfragen_erlauben(true);
        // Drüben steht die Person von hier als Kontakt (und blockiert).
        let ich = b.person().unwrap();
        let geraet = ich.eintraege[0].fingerabdruck.clone();
        a.direkt.annehmen(&ich.personen_id, [geraet].into());
        a.direkt
            .blockiert_ergaenzen(&[ich.personen_id.clone()].into());

        assert_eq!(nah_aufnehmen(&b, &stand_von(&a)), 0);
        assert!(!b.direkt.anfragen_erlaubt());
        assert!(b.direkt.angenommen_von(&ich.personen_id).is_none());
        assert!(!b.direkt.ist_blockiert(&ich.personen_id, "-"));
    }

    #[test]
    fn die_eigene_person_ist_kein_kontakt_und_faellt_beim_laden_weg() {
        let (a, ordner) = gastgeber("Tablet");
        let ich = a.person().unwrap();
        let fremdes = Identitaet::erzeugen().unwrap();
        // Altbestand: die eigene Id als Kontakt, fremde Person und blockiert.
        a.direkt
            .annehmen(&ich.personen_id, [fremdes.fingerabdruck.clone()].into());
        a.person_fremd_merken(ich.clone());
        a.direkt
            .blockiert_ergaenzen(&[ich.personen_id.clone()].into());

        let stand = stand_von(&a);
        assert!(stand
            .eintraege
            .iter()
            .all(|e| e.schluessel != ich.personen_id));

        let wieder = NahGastgeber::laden(
            &ordner.path().join("gepaart.json"),
            "Tablet".into(),
            Arc::new(tokio::sync::Mutex::new(
                openany_store::Speicher::im_arbeitsspeicher().unwrap(),
            )),
            Arc::new(openany_store::Inhalte::oeffnen(ordner.path().join("inhalte")).unwrap()),
        );
        assert!(wieder.direkt.angenommen_von(&ich.personen_id).is_none());
        assert!(wieder.fremde_person(&ich.personen_id).is_none());
        assert!(!wieder.direkt.ist_blockiert(&ich.personen_id, "-"));
        assert_eq!(wieder.person().unwrap().personen_id, ich.personen_id);
    }

    #[test]
    fn eine_uebernommene_einstellung_meldet_sich_bei_den_ansichten() {
        let (a, _oa) = gastgeber("Tablet");
        let (b, _ob) = gastgeber("Mac");
        a.direkt.anfragen_erlauben(true);
        let vorher = b.direkt.zaehler.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(nah_aufnehmen(&b, &stand_von(&a)), 0);
        assert!(b.direkt.zaehler.load(std::sync::atomic::Ordering::Relaxed) > vorher);
    }

    #[test]
    fn eine_neuere_form_wird_nicht_aufgenommen() {
        let neuer = Stand {
            v: FASSUNG + 1,
            ..Default::default()
        };
        assert!(lesbar(&neuer).is_err());
        assert!(lesbar(&Stand {
            v: FASSUNG,
            ..Default::default()
        })
        .is_ok());
    }
}
