//! Der Buerge fuer die weiteren Geraete eines Mitglieds (openany docs/plan-buergen.md).
//!
//! Die Mitgliederliste eines Hubs nennt je Person ein Geraet. Fuer die
//! weiteren buergt hier das gesiegelte Verzeichnis ihres Kontos: Jedes Geraet
//! hat unterschrieben „ich bin im Nahbereich Person P“ (`personenbindung`),
//! und gezaehlt wird nur, was ein gesiegeltes Geraet des Kontos so
//! unterschrieben hat (`openany_konto::verzeichnis_vertraut`).
//!
//! **Das Konto kommt aus der Mitgliederliste**, nie vom Server. Gemerkt wird
//! je Konto, welche Person seine Geraete nennen und welche Geraete das sind;
//! gebuergt wird nur, wenn die Liste dem Mitglied genau dieses Konto UND genau
//! diese Personen-Id zuschreibt. Die Personen-Id allein traegt nichts: Die
//! nennt jedes Konto in seinen Bindungen selbst, auch die eines anderen.
//!
//! **Und er sperrt** (openany docs/plan-zurueckziehen-siegel.md, Schritt 3):
//! Nennt das bekannte Verzeichnis eines Kontos die Person, ein Geraet aber
//! nicht, ist es kein aktives Geraet des Kontos (zurueckgezogen oder nie
//! gemeldet) -- dann gilt es vor Ort nicht, auch nicht als Beitrittsgeraet
//! oder ueber die Personenkette. Hat ein Konto einmal ein Verzeichnis mit
//! Person geliefert und spaeter keines mehr, sind alle seine Geraete
//! gesperrt, nicht unbekannt.
//!
//! Eingehaengt in `openany_nahbereich::freigaben` -- damit gilt es fuer
//! Mitgliederliste, Chat, Board und Freigaben zugleich. Aufgefrischt beim
//! Hub-Abgleich; ohne Netz gilt der zuletzt gemerkte Stand.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use openany_client::{OpenanyClient, OpenanyError};
use openany_nahbereich::freigaben::Buergschaft;
use openany_nahbereich::Mitgliederliste;
use serde::{Deserialize, Serialize};

use openany_konto::personenbindung::{self, FernePerson};

use crate::Hubgeraet;

/// Wie lange ein Konto als frisch gilt -- danach fragt der naechste Abgleich
/// das Verzeichnis neu.
const FRISCH: u64 = 10 * 60;

/// Was das gesiegelte Verzeichnis eines Kontos sagt.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Konto {
    /// Der Kontoname, wie er geschrieben wird.
    name: String,
    /// Die Person, die seine Geraete nennen; leer, wenn keines eine gueltige
    /// Bindung hat.
    personen_id: String,
    /// Die Fingerabdruecke dieser Geraete.
    geraete: Vec<String>,
    /// Wann zuletzt gefragt (Unix-Sekunden).
    gefragt: u64,
    /// Alle Personen-Ids, die gueltige Bindungen des Kontos nennen. Bleibt
    /// stehen, wenn das Konto spaeter keine mehr liefert.
    #[serde(default)]
    alle_ids: Vec<String>,
    /// Alle Fingerabdruecke mit gueltiger Bindung -- was fehlt, ist gesperrt.
    #[serde(default)]
    alle_geraete: Vec<String>,
    /// Die Personen-Ids, unter denen unterschriebene Mitgliederlisten dieses
    /// Konto fuehren. Daran haengt die Sperre fuer Nachrichten vor Ort, bei
    /// denen keine Liste das Konto nennt.
    #[serde(default)]
    in_listen: Vec<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Stand {
    /// Konto (klein geschrieben) → sein Verzeichnis.
    verzeichnisse: HashMap<String, Konto>,
}

impl Stand {
    /// Was das Verzeichnis von `konto` ueber `fp` als Geraet der Person
    /// `personen_id` sagt. Gebuergt wird nur, wenn Konto und Person stimmen;
    /// gesperrt nur, wenn das Verzeichnis diese Person nennt, das Geraet aber
    /// nicht.
    fn buergt(&self, konto: &str, personen_id: &str, fp: &str) -> Buergschaft {
        let Some(k) = self.verzeichnisse.get(&schluessel(konto)) else {
            return Buergschaft::Unbekannt;
        };
        if personen_id.is_empty() {
            return Buergschaft::Unbekannt;
        }
        if k.personen_id == personen_id && enthaelt(&k.geraete, fp) {
            Buergschaft::Buergt
        } else if k.alle_ids.iter().any(|i| i == personen_id) && !enthaelt(&k.alle_geraete, fp) {
            Buergschaft::Fehlt
        } else {
            Buergschaft::Unbekannt
        }
    }

    /// Ist `fp` als Geraet einer dieser Personen-Ids gesperrt? Gefragt werden
    /// die Konten, die eine unterschriebene Liste unter einer dieser Ids
    /// fuehrt und deren Verzeichnis sie nennt. Gesperrt, wenn es solche gibt
    /// und keines das Geraet nennt -- ein fremdes Konto, das dieselbe Id
    /// nennt, sperrt so niemanden aus.
    fn gesperrt_person(&self, ids: &[&str], fp: &str) -> bool {
        let trifft = |liste: &[String]| liste.iter().any(|i| ids.contains(&i.as_str()));
        let mut passende = self
            .verzeichnisse
            .values()
            .filter(|k| trifft(&k.in_listen) && trifft(&k.alle_ids))
            .peekable();
        passende.peek().is_some() && !passende.any(|k| enthaelt(&k.alle_geraete, fp))
    }

    /// Das Verzeichnis eines Kontos neu eintragen -- was es vorher buergte,
    /// gilt nicht mehr; ein zurueckgezogenes Geraet faellt so heraus. Liefert
    /// ein Konto keine Person mehr, bleiben seine Ids stehen und alle seine
    /// Geraete sind gesperrt.
    fn merken(&mut self, konto: String, person: Option<FernePerson>, jetzt: u64) {
        let alt = self.verzeichnisse.remove(&schluessel(&konto));
        let in_listen = alt
            .as_ref()
            .map(|k| k.in_listen.clone())
            .unwrap_or_default();
        let neu = match person {
            Some(p) => Konto {
                name: konto.clone(),
                personen_id: p.personen_id,
                geraete: p.anker,
                gefragt: jetzt,
                alle_ids: p.alle_ids,
                alle_geraete: p.alle_geraete,
                in_listen,
            },
            None => Konto {
                name: konto.clone(),
                gefragt: jetzt,
                alle_ids: alt.map(|k| k.alle_ids).unwrap_or_default(),
                in_listen,
                ..Default::default()
            },
        };
        self.verzeichnisse.insert(schluessel(&konto), neu);
    }

    /// Unter welchen Personen-Ids die Liste ihre Konten fuehrt, merken.
    /// `true`, wenn sich etwas geaendert hat.
    fn listen_merken(&mut self, liste: &Mitgliederliste) -> bool {
        let mut geaendert = false;
        for e in liste
            .eintraege
            .iter()
            .filter(|e| e.art == "gruendung" || e.art == "beitritt")
        {
            if e.personen_id.is_empty() {
                continue;
            }
            if let Some(k) = self.verzeichnisse.get_mut(&schluessel(&e.name)) {
                if !k.in_listen.contains(&e.personen_id) {
                    k.in_listen.push(e.personen_id.clone());
                    geaendert = true;
                }
            }
        }
        geaendert
    }
}

fn enthaelt(liste: &[String], fp: &str) -> bool {
    liste.iter().any(|x| x.eq_ignore_ascii_case(fp))
}

fn schluessel(konto: &str) -> String {
    konto.trim().to_lowercase()
}

static STAND: RwLock<Option<Stand>> = RwLock::new(None);
static PFAD: RwLock<Option<PathBuf>> = RwLock::new(None);

fn jetzt() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Beim Oeffnen des Zustands: den gemerkten Stand laden und den Buergen
/// einhaengen.
pub fn laden(ordner: &Path) {
    let pfad = ordner.join("buergen.json");
    let stand: Stand = std::fs::read(&pfad)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    *STAND.write().unwrap_or_else(|e| e.into_inner()) = Some(stand);
    *PFAD.write().unwrap_or_else(|e| e.into_inner()) = Some(pfad);
    openany_nahbereich::freigaben::buergen_einhaengen(Box::new(buergt));
}

fn buergt(konto: &str, personen_id: &str, fp: &str) -> Buergschaft {
    STAND
        .read()
        .ok()
        .and_then(|s| Some(s.as_ref()?.buergt(konto, personen_id, fp)))
        .unwrap_or(Buergschaft::Unbekannt)
}

/// Ist `fp` als Geraet der Person mit diesen Ids (der jetzigen und
/// frueheren) gesperrt? Fuer Nachrichten vor Ort, bei denen keine
/// Mitgliederliste das Konto nennt.
pub fn gesperrt_person(ids: &[&str], fp: &str) -> bool {
    STAND
        .read()
        .ok()
        .and_then(|s| Some(s.as_ref()?.gesperrt_person(ids, fp)))
        .unwrap_or(false)
}

fn schreiben(stand: &Stand) {
    if let Some(p) = PFAD.read().ok().and_then(|p| p.clone()) {
        let _ = std::fs::write(p, serde_json::to_vec(stand).unwrap_or_default());
    }
}

/// Die Konten einer Liste: die Namen aus Gruendung und Beitritt. Bei Hubs auf
/// openany.de sind das Kontonamen.
fn konten(liste: &Mitgliederliste) -> Vec<String> {
    let mut k: Vec<String> = liste
        .eintraege
        .iter()
        .filter(|e| (e.art == "gruendung" || e.art == "beitritt") && !e.name.trim().is_empty())
        .map(|e| e.name.trim().to_string())
        .collect();
    k.sort();
    k.dedup();
    k
}

/// Das Konto zu einer Person -- NUR FUER DIE ANZEIGE, wenn ein Eintrag
/// keinen Namen traegt. Nennen mehrere Konten dieselbe Person, bleibt die
/// Antwort aus: Dann behauptet mindestens eines etwas Falsches.
pub fn konto_von(personen_id: &str) -> Option<String> {
    let stand = STAND.read().ok()?;
    let mut treffer = stand
        .as_ref()?
        .verzeichnisse
        .values()
        .filter(|k| !personen_id.is_empty() && k.personen_id == personen_id);
    let erstes = treffer.next()?;
    treffer.next().is_none().then(|| erstes.name.clone())
}

/// Fuer die Konten einer Liste nachfragen, was ihr Verzeichnis buergt --
/// nur fuer die, die nicht frisch sind (`immer`: auch fuer die). Ein Fehler
/// (kein Netz) laesst den gemerkten Stand stehen.
///
/// Ein Fehler: Ein Konto liess sich gerade nicht fragen (die anderen schon).
/// Was dieser Stand nicht traegt, kann dann trotzdem gelten.
pub async fn auffrischen(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    liste: &Mitgliederliste,
    immer: bool,
) -> Result<(), OpenanyError> {
    {
        let mut stand = STAND.write().unwrap_or_else(|e| e.into_inner());
        let s = stand.get_or_insert_with(Stand::default);
        if s.listen_merken(liste) {
            schreiben(s);
        }
    }
    let alt = STAND
        .read()
        .ok()
        .and_then(|s| s.clone())
        .unwrap_or_default();
    // Nur die Konten der Liste. Was der Server als Mitglied nennt, zaehlt
    // hier nicht: Gebuergt wird fuer ein Mitglied allein aus dem Konto, das
    // die unterschriebene Liste ihm zuschreibt.
    let mut alle = konten(liste);
    alle.sort_by_key(|k| schluessel(k));
    alle.dedup_by_key(|k| schluessel(k));
    let faellig: Vec<String> = alle
        .into_iter()
        .filter(|k| {
            immer
                || alt
                    .verzeichnisse
                    .get(&schluessel(k))
                    .is_none_or(|v| jetzt().saturating_sub(v.gefragt) > FRISCH)
        })
        .collect();
    if faellig.is_empty() {
        return Ok(());
    }
    let mut alle_gefragt = Ok(());
    let mut neu: Vec<(String, Option<FernePerson>)> = Vec::new();
    for konto in faellig {
        match personenbindung::pruefen(g, client, &konto).await {
            Ok(p) => neu.push((konto, p)),
            Err(e) => {
                eprintln!("Buerge: Verzeichnis von {konto} nicht lesbar: {e}");
                if e.voruebergehend() {
                    alle_gefragt = Err(e);
                }
            }
        }
    }
    let mut stand = STAND.write().unwrap_or_else(|e| e.into_inner());
    let s = stand.get_or_insert_with(Stand::default);
    for (konto, person) in neu {
        s.merken(konto, person, jetzt());
    }
    s.listen_merken(liste);
    schreiben(s);
    alle_gefragt
}

/// Vor dem Aufnehmen: Gehoeren Eintraege zu Personen, fuer deren Geraet hier
/// noch niemand buergt, die Konten dieser Liste neu fragen. `false`: Eines
/// liess sich gerade nicht fragen.
pub async fn nachfragen(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    liste: &Mitgliederliste,
) -> bool {
    auffrischen(g, client, liste, true).await.is_ok()
}

#[cfg(test)]
mod tests {
    use super::Stand;
    use openany_konto::personenbindung::FernePerson;
    use openany_nahbereich::freigaben::Buergschaft::{Buergt, Fehlt, Unbekannt};
    use openany_nahbereich::Mitgliederliste;

    fn person(id: &str, geraete: &[&str]) -> Option<FernePerson> {
        let geraete: Vec<String> = geraete.iter().map(|g| (*g).to_string()).collect();
        Some(FernePerson {
            personen_id: id.into(),
            anker: geraete.clone(),
            alle_ids: vec![id.into()],
            alle_geraete: geraete,
        })
    }

    #[test]
    fn das_konto_buergt_fuer_seine_geraete_und_seine_person() {
        let mut s = Stand::default();
        s.merken("Anna".into(), person("p-anna", &["FP-TEL", "fp-mac"]), 1);
        assert_eq!(s.buergt("anna", "p-anna", "fp-tel"), Buergt);
        assert_eq!(s.buergt(" Anna ", "p-anna", "fp-mac"), Buergt);
        // Ein Geraet, das das Verzeichnis nicht nennt: gesperrt.
        assert_eq!(s.buergt("anna", "p-anna", "fp-fremd"), Fehlt);
        // Eine andere Person unter diesem Konto: nichts bekannt.
        assert_eq!(s.buergt("anna", "p-andere", "fp-mac"), Unbekannt);
        // Ein Konto, das nie gefragt wurde: nichts bekannt.
        assert_eq!(s.buergt("ben", "p-ben", "fp-ben"), Unbekannt);
    }

    /// Ein Konto, dessen Geraete die Personen-Id eines ANDEREN Mitglieds
    /// nennen, bekommt nichts -- und nimmt dem anderen nichts weg.
    #[test]
    fn eine_fremde_personen_id_buergt_nicht() {
        let mut s = Stand::default();
        s.merken("anna".into(), person("p-anna", &["fp-anna-mac"]), 1);
        s.merken("mallory".into(), person("p-anna", &["fp-mallory"]), 2);
        // Die Liste fuehrt Anna unter dem Konto anna: Mallorys Geraet ist dort
        // gesperrt.
        assert_eq!(s.buergt("anna", "p-anna", "fp-mallory"), Fehlt);
        // Annas eigenes weiteres Geraet zaehlt weiter.
        assert_eq!(s.buergt("anna", "p-anna", "fp-anna-mac"), Buergt);
        // Und fuer Mallory selbst (in der Liste mit ihrer Id) buergt es nicht.
        assert_eq!(s.buergt("mallory", "p-mallory", "fp-mallory"), Unbekannt);
    }

    #[test]
    fn ein_zurueckgezogenes_geraet_ist_gesperrt() {
        let mut s = Stand::default();
        s.merken("anna".into(), person("p-anna", &["fp-alt", "fp-neu"]), 1);
        s.merken("anna".into(), person("p-anna", &["fp-neu"]), 2);
        assert_eq!(s.buergt("anna", "p-anna", "fp-alt"), Fehlt);
        assert_eq!(s.buergt("anna", "p-anna", "fp-neu"), Buergt);
        assert_eq!(s.buergt("anna", "", "fp-neu"), Unbekannt);
    }

    /// Liefert ein Konto keine Person mehr (alle Geraete zurueckgezogen),
    /// heisst das „alle fehlen“, nicht „unbekannt“.
    #[test]
    fn bekannt_bleibt_bekannt() {
        let mut s = Stand::default();
        s.merken("anna".into(), person("p-anna", &["fp-neu"]), 1);
        s.merken("anna".into(), None, 2);
        assert_eq!(s.buergt("anna", "p-anna", "fp-neu"), Fehlt);
        // Nie bekannt gewesen: bleibt unbekannt.
        s.merken("ben".into(), None, 3);
        assert_eq!(s.buergt("ben", "p-ben", "fp-ben"), Unbekannt);
    }

    /// Geraete, die noch unter einer anderen Id des Kontos gebunden sind,
    /// sind nicht gesperrt -- der Buerge buergt nur nicht fuer sie.
    #[test]
    fn geraete_unter_einer_zweiten_id_sind_nicht_gesperrt() {
        let mut s = Stand::default();
        s.merken(
            "anna".into(),
            Some(FernePerson {
                personen_id: "p-1".into(),
                anker: vec!["fp-a".into()],
                alle_ids: vec!["p-1".into(), "p-2".into()],
                alle_geraete: vec!["fp-a".into(), "fp-b".into()],
            }),
            1,
        );
        assert_eq!(s.buergt("anna", "p-2", "fp-b"), Unbekannt);
        assert_eq!(s.buergt("anna", "p-2", "fp-alt"), Fehlt);
    }

    #[test]
    fn nachrichten_vor_ort_folgen_den_listen() {
        let tel = openany_nahbereich::Identitaet::erzeugen().unwrap();
        let mut anna = openany_nahbereich::Person::neu(&tel, "Telefon").unwrap();
        anna.name = "anna".into();
        let liste = Mitgliederliste::gruenden(&tel, &anna, "p1").unwrap();
        assert_eq!(liste.eintraege[0].name, "anna");
        let id = anna.personen_id.as_str();

        let mut s = Stand::default();
        s.merken("anna".into(), person(id, &["fp-neu"]), 1);
        // Ohne Liste, die das Konto unter dieser Id fuehrt: keine Sperre.
        assert!(!s.gesperrt_person(&[id], "fp-alt"));
        assert!(s.listen_merken(&liste));
        assert!(!s.listen_merken(&liste));
        assert!(s.gesperrt_person(&[id], "fp-alt"));
        assert!(!s.gesperrt_person(&[id], "fp-neu"));
        // Ein fremdes Konto, das dieselbe Id nennt, sperrt niemanden aus.
        s.merken("mallory".into(), person(id, &["fp-mallory"]), 2);
        assert!(!s.gesperrt_person(&[id], "fp-neu"));
        // Fruehere Ids zaehlen mit.
        assert!(s.gesperrt_person(&["p-anders", id], "fp-alt"));
        assert!(!s.gesperrt_person(&["p-anders"], "fp-alt"));
    }
}
