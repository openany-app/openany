//! Der Stand je Geheimnis: Zeit und Gerät der letzten Änderung
//! (docs/plan-geheimnisse-laufend.md, K6).
//!
//! Die Werte selbst bleiben im Tresor und in ihren Dateien. Hier steht je
//! Eintrag nur ein Abdruck des Werts mit Zeit und Gerät
//! (`geheimnisstand.json`). Beim Bilden des Stands vergleicht [`stempeln`]
//! die Abdrücke: ein anderer heißt geändert, ein fehlender heißt gelöscht.
//! Die Stellen, an denen Postfächer, Matrix oder Kontakte geändert werden,
//! müssen davon nichts wissen.
//!
//! **Der neuere Stand gewinnt** (Zeit, bei gleicher Zeit das Gerät). Die Zeit
//! geht nie zurück: Sie ist nie kleiner als die höchste, die dieses Gerät
//! gesehen hat, plus eins. **Zeit 0** trägt der Bestand von vor K6; er
//! ergänzt nur und ersetzt nie.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::geheimnisse::Eintrag;

const DATEI: &str = "geheimnisstand.json";

/// Ein Eintrag, wie er hier gemerkt wird.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub(crate) struct Marke {
    /// Abdruck des Werts; leer bei einem Grabstein.
    pub(crate) abdruck: String,
    pub(crate) zeit: u64,
    pub(crate) geraet: String,
    #[serde(default)]
    pub(crate) weg: bool,
    /// Lag der Eintrag hier schon einmal vor? Erst dann heißt Fehlen
    /// „gelöscht“ – ein eben aufgenommener Wert kann noch unterwegs sein
    /// (der Webspeicher etwa setzt erst die Oberfläche).
    #[serde(default)]
    pub(crate) gesehen: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Buch {
    /// Die höchste Zeit, die dieses Gerät kennt.
    #[serde(default)]
    hoechste: u64,
    #[serde(default)]
    eintraege: BTreeMap<String, Marke>,
    /// Fehlt die Datei, ist es der erste Stand nach dem Update.
    #[serde(skip)]
    neu_angelegt: bool,
}

/// Was beim Aufnehmen eines fremden Stands zu tun ist.
#[derive(Debug, Default)]
pub(crate) struct Sichtung {
    /// Hier fehlt der Eintrag (oder er war hier gelöscht und kam drüben
    /// später wieder): hinzufügen.
    pub(crate) neu: Vec<Eintrag>,
    /// Drüben neuer und anders: ersetzen.
    pub(crate) ersetzen: Vec<Eintrag>,
    /// Drüben später gelöscht: hier löschen.
    pub(crate) loeschen: Vec<Eintrag>,
}

fn schluessel(art: &str, schluessel: &str) -> String {
    format!("{art}\n{schluessel}")
}

/// Der Abdruck eines Werts. Beim Kontakt zählt der Name nicht: Ihn vergibt
/// jedes Gerät selbst.
pub(crate) fn abdruck(art: &str, wert: &serde_json::Value) -> String {
    let mut w = wert.clone();
    if art == crate::geheimnisse::art::KONTAKT {
        if let Some(o) = w.as_object_mut() {
            o.remove("name");
        }
    }
    let roh = serde_json::to_vec(&w).unwrap_or_default();
    Sha256::digest(&roh)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn jetzt_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Lesen, ändern, schreiben – immer nur einer zugleich.
static SPERRE: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn mit_buch<T>(ordner: &Path, f: impl FnOnce(&mut Buch) -> T) -> T {
    let _sperre = SPERRE.lock().unwrap_or_else(|e| e.into_inner());
    let pfad = ordner.join(DATEI);
    let mut buch = match std::fs::read_to_string(&pfad) {
        Ok(t) => serde_json::from_str(&t).unwrap_or_default(),
        Err(_) => Buch {
            neu_angelegt: true,
            ..Default::default()
        },
    };
    let vorher = serde_json::to_string(&buch).unwrap_or_default();
    let ergebnis = f(&mut buch);
    let nachher = serde_json::to_string(&buch).unwrap_or_default();
    if buch.neu_angelegt || nachher != vorher {
        let tmp = pfad.with_extension("json.neu");
        if std::fs::write(&tmp, nachher).is_ok() {
            let _ = std::fs::rename(&tmp, &pfad);
        }
    }
    ergebnis
}

impl Buch {
    fn uhr(&mut self, jetzt: u64) -> u64 {
        let z = jetzt.max(self.hoechste + 1);
        self.hoechste = z;
        z
    }

    /// Die Einträge dieses Geräts stempeln: Geänderte und neue bekommen eine
    /// neue Zeit, verschwundene einen Grabstein. Gibt die Einträge samt
    /// Grabsteinen zurück.
    ///
    /// Einträge einer Art in `unlesbar` gelten nicht als verschwunden: Sie
    /// fehlen, weil sich die Art gerade nicht lesen ließ.
    pub(crate) fn stempeln(
        &mut self,
        ich: &str,
        roh: Vec<Eintrag>,
        unlesbar: &[&str],
        jetzt: u64,
    ) -> Vec<Eintrag> {
        let erstmals = self.neu_angelegt;
        let mut da = BTreeSet::new();
        let mut aus = Vec::with_capacity(roh.len());
        for mut e in roh {
            let k = schluessel(&e.art, &e.schluessel);
            let a = abdruck(&e.art, &e.wert);
            let marke = match self.eintraege.get(&k) {
                Some(m) if !m.weg && m.abdruck == a => Marke {
                    gesehen: true,
                    ..m.clone()
                },
                Some(_) => Marke {
                    abdruck: a,
                    zeit: self.uhr(jetzt),
                    geraet: ich.into(),
                    weg: false,
                    gesehen: true,
                },
                None => Marke {
                    abdruck: a,
                    zeit: if erstmals { 0 } else { self.uhr(jetzt) },
                    geraet: ich.into(),
                    weg: false,
                    gesehen: true,
                },
            };
            e.zeit = marke.zeit;
            e.geraet = marke.geraet.clone();
            e.weg = false;
            self.eintraege.insert(k.clone(), marke);
            da.insert(k);
            aus.push(e);
        }
        // Was hier lag und fehlt, ist gelöscht.
        let fort: Vec<String> = self
            .eintraege
            .iter()
            .filter(|(k, m)| !m.weg && m.gesehen && !da.contains(*k))
            .filter(|(k, _)| {
                let art = k.split_once('\n').map_or("", |(a, _)| a);
                !unlesbar.contains(&art)
            })
            .map(|(k, _)| k.clone())
            .collect();
        for k in fort {
            let zeit = self.uhr(jetzt);
            self.eintraege.insert(
                k,
                Marke {
                    abdruck: String::new(),
                    zeit,
                    geraet: ich.into(),
                    weg: true,
                    gesehen: true,
                },
            );
        }
        for (k, m) in &self.eintraege {
            if !m.weg {
                continue;
            }
            let Some((art, s)) = k.split_once('\n') else {
                continue;
            };
            aus.push(Eintrag {
                art: art.into(),
                schluessel: s.into(),
                wert: serde_json::Value::Null,
                zeit: m.zeit,
                geraet: m.geraet.clone(),
                weg: true,
            });
        }
        self.neu_angelegt = false;
        aus
    }

    /// Einen fremden Stand sichten: was hier hinzu, ersetzt oder gelöscht
    /// werden soll. Vermerkt gleich, was nichts zu tun braucht (gleicher Wert
    /// mit neuerer Zeit, ein Grabstein für Unbekanntes). Was getan wird,
    /// vermerkt danach [`Buch::vermerken`].
    pub(crate) fn sichten(&mut self, eintraege: &[Eintrag]) -> Sichtung {
        let mut s = Sichtung::default();
        for e in eintraege {
            self.hoechste = self.hoechste.max(e.zeit);
            let k = schluessel(&e.art, &e.schluessel);
            let Some(m) = self.eintraege.get(&k).cloned() else {
                if e.weg {
                    self.eintraege.insert(k, fremde_marke(e, false));
                } else {
                    s.neu.push(e.clone());
                }
                continue;
            };
            // Alter Bestand ersetzt nie; älter oder gleich alt auch nicht.
            if e.zeit == 0 || (e.zeit, e.geraet.as_str()) <= (m.zeit, m.geraet.as_str()) {
                continue;
            }
            match (e.weg, m.weg) {
                (true, true) => {
                    self.eintraege.insert(k, fremde_marke(e, true));
                }
                (true, false) => s.loeschen.push(e.clone()),
                (false, true) => s.neu.push(e.clone()),
                (false, false) if abdruck(&e.art, &e.wert) == m.abdruck => {
                    self.eintraege.insert(k, fremde_marke(e, true));
                }
                (false, false) => s.ersetzen.push(e.clone()),
            }
        }
        s
    }

    /// Aufgenommene Einträge mit ihrem fremden Stand vermerken. Ein neuer
    /// gilt erst als gesehen, wenn er hier tatsächlich vorliegt.
    pub(crate) fn vermerken(&mut self, eintraege: &[Eintrag]) {
        for e in eintraege {
            let k = schluessel(&e.art, &e.schluessel);
            let gesehen = self.eintraege.get(&k).is_some_and(|m| m.gesehen && !e.weg);
            self.eintraege.insert(k, fremde_marke(e, gesehen));
        }
    }
}

fn fremde_marke(e: &Eintrag, gesehen: bool) -> Marke {
    Marke {
        abdruck: if e.weg {
            String::new()
        } else {
            abdruck(&e.art, &e.wert)
        },
        zeit: e.zeit,
        geraet: e.geraet.clone(),
        weg: e.weg,
        gesehen,
    }
}

/// Den Stand dieses Geräts stempeln (siehe [`Buch::stempeln`]).
pub(crate) fn stempeln(
    ordner: &Path,
    ich: &str,
    roh: Vec<Eintrag>,
    unlesbar: &[&str],
) -> Vec<Eintrag> {
    mit_buch(ordner, |b| b.stempeln(ich, roh, unlesbar, jetzt_ms()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn e(art: &str, s: &str, wert: serde_json::Value) -> Eintrag {
        Eintrag {
            art: art.into(),
            schluessel: s.into(),
            wert,
            zeit: 0,
            geraet: String::new(),
            weg: false,
        }
    }

    fn frisch() -> Buch {
        Buch {
            neu_angelegt: false,
            ..Default::default()
        }
    }

    fn finde<'a>(liste: &'a [Eintrag], s: &str) -> &'a Eintrag {
        liste.iter().find(|x| x.schluessel == s).unwrap()
    }

    #[test]
    fn alter_bestand_traegt_zeit_null_und_eine_aenderung_eine_echte() {
        let mut b = Buch {
            neu_angelegt: true,
            ..Default::default()
        };
        let aus = b.stempeln(
            "A",
            vec![e("postfach", "a@x", json!({"pw": "1"}))],
            &[],
            1000,
        );
        assert_eq!(finde(&aus, "a@x").zeit, 0);
        // Unverändert: bleibt bei 0.
        let aus = b.stempeln(
            "A",
            vec![e("postfach", "a@x", json!({"pw": "1"}))],
            &[],
            2000,
        );
        assert_eq!(finde(&aus, "a@x").zeit, 0);
        // Geändert: jetzt mit Zeit und Gerät.
        let aus = b.stempeln(
            "A",
            vec![e("postfach", "a@x", json!({"pw": "2"}))],
            &[],
            3000,
        );
        assert_eq!(finde(&aus, "a@x").zeit, 3000);
        assert_eq!(finde(&aus, "a@x").geraet, "A");
        // Ein neuer Eintrag nach dem ersten Stand ist nicht mehr alt.
        let aus = b.stempeln(
            "A",
            vec![
                e("postfach", "a@x", json!({"pw": "2"})),
                e("postfach", "b@x", json!({})),
            ],
            &[],
            4000,
        );
        assert_eq!(finde(&aus, "b@x").zeit, 4000);
    }

    #[test]
    fn geloeschtes_hinterlaesst_einen_grabstein() {
        let mut b = frisch();
        b.stempeln("A", vec![e("blockiert", "p1", json!(null))], &[], 1000);
        let aus = b.stempeln("A", vec![], &[], 2000);
        let g = finde(&aus, "p1");
        assert!(g.weg);
        assert_eq!((g.zeit, g.geraet.as_str()), (2000, "A"));
        // Der Grabstein bleibt und behält seine Zeit.
        let aus = b.stempeln("A", vec![], &[], 3000);
        assert_eq!(finde(&aus, "p1").zeit, 2000);
    }

    #[test]
    fn der_neuere_stand_gewinnt() {
        let mut hier = frisch();
        hier.stempeln(
            "B",
            vec![e("postfach", "a@x", json!({"pw": "alt"}))],
            &[],
            1000,
        );

        let mut drueben = e("postfach", "a@x", json!({"pw": "neu"}));
        drueben.zeit = 2000;
        drueben.geraet = "A".into();
        let s = hier.sichten(std::slice::from_ref(&drueben));
        assert_eq!(s.ersetzen.len(), 1);

        // Älter: nichts zu tun.
        drueben.zeit = 500;
        let s = hier.sichten(std::slice::from_ref(&drueben));
        assert!(s.ersetzen.is_empty() && s.neu.is_empty() && s.loeschen.is_empty());

        // Gleiche Zeit: das Gerät entscheidet, auf allen Geräten gleich.
        drueben.zeit = 1000;
        drueben.geraet = "A".into();
        assert!(hier
            .sichten(std::slice::from_ref(&drueben))
            .ersetzen
            .is_empty());
        drueben.geraet = "C".into();
        assert_eq!(
            hier.sichten(std::slice::from_ref(&drueben)).ersetzen.len(),
            1
        );
    }

    #[test]
    fn alter_bestand_von_drueben_ersetzt_nie_ergaenzt_aber() {
        let mut hier = frisch();
        hier.stempeln(
            "B",
            vec![e("postfach", "a@x", json!({"pw": "hier"}))],
            &[],
            1000,
        );
        let alt = e("postfach", "a@x", json!({"pw": "drueben"}));
        let fehlt = e("postfach", "b@x", json!({}));
        let s = hier.sichten(&[alt, fehlt]);
        assert!(s.ersetzen.is_empty());
        assert_eq!(s.neu.len(), 1);
        assert_eq!(s.neu[0].schluessel, "b@x");
    }

    #[test]
    fn ein_spaeterer_grabstein_loescht_ein_frueherer_nicht() {
        let mut hier = frisch();
        hier.stempeln(
            "B",
            vec![e("kontakt", "p1", json!({"geraete": ["f"]}))],
            &[],
            1000,
        );
        let mut grab = e("kontakt", "p1", json!(null));
        grab.weg = true;
        grab.geraet = "A".into();
        grab.zeit = 900;
        assert!(hier
            .sichten(std::slice::from_ref(&grab))
            .loeschen
            .is_empty());
        grab.zeit = 1100;
        assert_eq!(hier.sichten(std::slice::from_ref(&grab)).loeschen.len(), 1);
    }

    #[test]
    fn ein_grabstein_fuer_unbekanntes_wird_gemerkt_und_weitergegeben() {
        let mut hier = frisch();
        let mut grab = e("postfach", "a@x", json!(null));
        grab.weg = true;
        grab.zeit = 5000;
        grab.geraet = "A".into();
        let s = hier.sichten(std::slice::from_ref(&grab));
        assert!(s.neu.is_empty() && s.loeschen.is_empty());
        let aus = hier.stempeln("B", vec![], &[], 6000);
        let g = finde(&aus, "a@x");
        assert!(g.weg);
        assert_eq!((g.zeit, g.geraet.as_str()), (5000, "A"));
    }

    #[test]
    fn eine_nachgehende_uhr_verliert_trotzdem_nicht() {
        let mut hier = frisch();
        hier.stempeln(
            "B",
            vec![e("postfach", "a@x", json!({"pw": "1"}))],
            &[],
            1000,
        );
        // Drüben geht die Uhr weit vor.
        let mut drueben = e("postfach", "a@x", json!({"pw": "2"}));
        drueben.zeit = 9_000_000;
        drueben.geraet = "A".into();
        let s = hier.sichten(std::slice::from_ref(&drueben));
        hier.vermerken(&s.ersetzen);
        // Hier danach geändert, mit nachgehender Uhr: trotzdem neuer.
        let aus = hier.stempeln(
            "B",
            vec![e("postfach", "a@x", json!({"pw": "3"}))],
            &[],
            2000,
        );
        assert!(finde(&aus, "a@x").zeit > 9_000_000);
    }

    #[test]
    fn ein_aufgenommener_wert_wird_nicht_gleich_als_geloescht_gemeldet() {
        let mut hier = frisch();
        let mut drueben = e("webspeicher", "openany_design", json!("klar"));
        drueben.zeit = 1000;
        drueben.geraet = "A".into();
        let s = hier.sichten(std::slice::from_ref(&drueben));
        hier.vermerken(&s.neu);
        // Die Oberfläche hat ihn noch nicht gesetzt: kein Grabstein.
        let aus = hier.stempeln("B", vec![], &[], 2000);
        assert!(aus.iter().all(|x| !x.weg));
        // Jetzt liegt er vor, mit dem Stand von drüben weitergegeben.
        let aus = hier.stempeln(
            "B",
            vec![e("webspeicher", "openany_design", json!("klar"))],
            &[],
            3000,
        );
        let x = finde(&aus, "openany_design");
        assert_eq!((x.zeit, x.geraet.as_str()), (1000, "A"));
        // Und erst danach heißt Fehlen gelöscht.
        let aus = hier.stempeln("B", vec![], &[], 4000);
        assert!(finde(&aus, "openany_design").weg);
    }

    #[test]
    fn eine_unlesbare_art_gilt_nicht_als_geloescht() {
        let mut b = frisch();
        b.stempeln(
            "A",
            vec![
                e("postfach", "a@x", json!({})),
                e("blockiert", "p1", json!(null)),
            ],
            &[],
            1000,
        );
        // Der Tresor lässt sich nicht lesen: keine Postfächer im Stand, aber
        // auch kein Grabstein. Was wirklich fehlt, schon.
        let aus = b.stempeln("A", vec![], &["postfach"], 2000);
        assert_eq!(aus.len(), 1);
        assert!(finde(&aus, "p1").weg);
        // Wieder lesbar und unverändert: der alte Stand.
        let aus = b.stempeln("A", vec![e("postfach", "a@x", json!({}))], &[], 3000);
        assert_eq!(finde(&aus, "a@x").zeit, 1000);
    }

    #[test]
    fn der_kontaktname_zaehlt_nicht_zum_abdruck() {
        assert_eq!(
            abdruck("kontakt", &json!({"geraete": ["f"], "name": "Anna"})),
            abdruck("kontakt", &json!({"geraete": ["f"], "name": "A."}))
        );
        assert_ne!(
            abdruck("postfach", &json!({"name": "1"})),
            abdruck("postfach", &json!({"name": "2"}))
        );
    }
}
