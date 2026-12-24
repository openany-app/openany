//! Freigaben in ein lokales Projekt (docs/konzept-lokale-mitgliedschaften.md,
//! §2 und §5).
//!
//! **Jedes Mitglied gibt Eigenes frei**, wie auf dem Server. Eine Freigabe ist
//! ein unterschriebener Eintrag ("ich gebe Mappe X in Projekt P frei" oder
//! "... nicht mehr"), und gilt nur, wenn ein Geraet DIESER Person ihn
//! unterschrieben hat und die Person Mitglied ist. Je Person und Mappe gilt
//! der juengste Eintrag.
//!
//! **Keine Kette wie bei den Mitgliedern:** Freigaben verschiedener Personen
//! haengen nicht voneinander ab, und eine Person entscheidet nur ueber ihre
//! eigenen. Eine Menge unterschriebener Eintraege reicht.

use crate::mitglieder::{Mitglied, Mitgliederliste};
use crate::person::{der, pruefen, unterschreiben, PersonFehler};
use crate::tls::fingerabdruck;
use crate::{Identitaet, Person};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const NOTIZ_MAPPE: &str = "note_folder";
/// Ein Ordner aus Dateien, Medien oder Dokumenten (Schluessel: seine uuid).
/// Ein Album ist seit „Medien als Dateien“ ein Ordner der Zone `galerie`.
pub const ORDNER: &str = "file_folder";
/// Ein eigener Kalender (Schluessel: seine uuid), nur zum Lesen (E7,
/// docs/plan-projekte-eine-art.md).
pub const KALENDER: &str = "calendar";
pub const LESEN: &str = "read";
/// Notiz-Mappen: lesen UND bearbeiten (mit Sperre beim fuehrenden Geraet).
pub const BEARBEITEN: &str = "edit";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Freigabe {
    pub projekt: String,
    /// `note_folder` (spaeter auch Ordner und Alben).
    pub art: String,
    /// Bei Notiz-Mappen: der Mappenpfad.
    pub schluessel: String,
    /// Wie die Freigabe heisst (der Mappenname).
    pub name: String,
    /// Wer freigibt.
    pub personen_id: String,
    /// `read`; leer, wenn die Freigabe zurueckgenommen ist.
    pub stufe: String,
    pub at: String,
    pub unterzeichner: String,
    pub zertifikat_pem: String,
    pub signatur: String,
}

fn nachricht(f: &Freigabe) -> Vec<u8> {
    let mut n = b"openany-freigabe-v1".to_vec();
    for teil in [
        &f.projekt,
        &f.art,
        &f.schluessel,
        &f.name,
        &f.personen_id,
        &f.stufe,
        &f.at,
        &f.unterzeichner,
    ] {
        n.push(0x1f);
        n.extend_from_slice(teil.as_bytes());
    }
    n
}

impl Freigabe {
    /// Freigeben (`stufe` = `read`) oder zuruecknehmen (`stufe` leer).
    pub fn unterschreiben(
        ident: &Identitaet,
        projekt: &str,
        personen_id: &str,
        art: &str,
        schluessel: &str,
        name: &str,
        stufe: &str,
    ) -> Result<Self, PersonFehler> {
        let mut f = Self {
            projekt: projekt.to_string(),
            art: art.to_string(),
            schluessel: schluessel.to_string(),
            name: name.to_string(),
            personen_id: personen_id.to_string(),
            stufe: stufe.to_string(),
            at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            unterzeichner: ident.fingerabdruck.clone(),
            zertifikat_pem: ident.zertifikat_pem.clone(),
            signatur: String::new(),
        };
        f.signatur = unterschreiben(ident, &nachricht(&f))?;
        Ok(f)
    }

    /// Echt, fuer dieses Projekt, von einem Geraet der genannten Person, und
    /// die Person ist Mitglied.
    pub fn gilt(
        &self,
        projekt: &str,
        mitglieder: &[Mitglied],
        person: &dyn Fn(&str) -> Option<Person>,
    ) -> bool {
        if self.projekt != projekt {
            return false;
        }
        let echt = der(&self.zertifikat_pem)
            .is_some_and(|d| fingerabdruck(&d) == self.unterzeichner)
            && pruefen(&self.zertifikat_pem, &nachricht(self), &self.signatur);
        echt && mitglieder.iter().any(|m| {
            m.personen_id == self.personen_id && geraet_von(m, &self.unterzeichner, person)
        })
    }
}

/// Was das Verzeichnis eines Kontos ueber ein Geraet sagt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Buergschaft {
    /// Es steht darin, unter genau dieser Personen-Id.
    Buergt,
    /// Das Verzeichnis ist bekannt und nennt diese Person, das Geraet aber
    /// nicht: zurueckgezogen oder nie gemeldet. Es ist **gesperrt**.
    Fehlt,
    /// Nichts bekannt -- es zaehlt, was vor Ort bekannt ist.
    Unbekannt,
}

/// Gehoert das Geraet `fp` zu diesem Mitglied? Fehlt es im bekannten
/// Verzeichnis seines Kontos, nein -- auch als Beitrittsgeraet und ueber die
/// Personenkette (openany docs/plan-zurueckziehen-siegel.md, Schritt 3).
/// Sonst der Anker sicher; weitere Geraete, wenn die Person bekannt ist und
/// ihre Kette vom Anker aus traegt -- oder wenn der Buerge fuer sie buergt
/// ([`buergen_einhaengen`]).
///
/// Fuer alles, was jetzt geschieht oder hereinkommt. Die Mitgliederliste
/// rechnet ihre Geschichte mit [`geraet_von_gewesen`] nach.
pub fn geraet_von(m: &Mitglied, fp: &str, person: &dyn Fn(&str) -> Option<Person>) -> bool {
    geraet_von_mit(m, fp, person, &buergt)
}

/// Was der eingehaengte Buerge fuer `fp` als Geraet der Person
/// `personen_id` im Konto `konto` sagt.
pub fn buergt(konto: &str, personen_id: &str, fp: &str) -> Buergschaft {
    BUERGE
        .get()
        .map_or(Buergschaft::Unbekannt, |b| b(konto, personen_id, fp))
}

/// [`geraet_von`] mit ausdruecklichem Buergen -- ohne den eingehaengten.
pub fn geraet_von_mit(
    m: &Mitglied,
    fp: &str,
    person: &dyn Fn(&str) -> Option<Person>,
    buergt: &dyn Fn(&str, &str, &str) -> Buergschaft,
) -> bool {
    match buergt(&m.name, &m.personen_id, fp) {
        Buergschaft::Buergt => true,
        Buergschaft::Fehlt => false,
        Buergschaft::Unbekannt => vor_ort(m, fp, person),
    }
}

/// Wie [`geraet_von_mit`], aber ohne Sperre: Gehoerte `fp` zu diesem
/// Mitglied, als es unterschrieb? Nur fuer die Geschichte der
/// Mitgliederliste -- die wird bei jeder Pruefung von vorn nachgerechnet,
/// und strich man die Unterschriften eines zurueckgezogenen Geraets der
/// Eigentuemerin, waere der ganze Hub ungueltig. Was ein gesperrtes Geraet
/// NEU an die Liste haengt, haelt [`gesperrt`] ab.
pub fn geraet_von_gewesen(
    m: &Mitglied,
    fp: &str,
    person: &dyn Fn(&str) -> Option<Person>,
    buergt: &dyn Fn(&str, &str, &str) -> Buergschaft,
) -> bool {
    buergt(&m.name, &m.personen_id, fp) == Buergschaft::Buergt || vor_ort(m, fp, person)
}

/// Gilt `fp` als gesperrt -- gehoert es nach dem, was vor Ort bekannt ist,
/// zu einem dieser Mitglieder, das Verzeichnis dessen Kontos nennt es aber
/// nicht mehr?
pub fn gesperrt(
    mitglieder: &[Mitglied],
    fp: &str,
    person: &dyn Fn(&str) -> Option<Person>,
) -> bool {
    gesperrt_mit(mitglieder, fp, person, &buergt)
}

/// [`gesperrt`] mit ausdruecklichem Buergen.
pub fn gesperrt_mit(
    mitglieder: &[Mitglied],
    fp: &str,
    person: &dyn Fn(&str) -> Option<Person>,
    buergt: &dyn Fn(&str, &str, &str) -> Buergschaft,
) -> bool {
    mitglieder.iter().any(|m| {
        buergt(&m.name, &m.personen_id, fp) == Buergschaft::Fehlt && vor_ort(m, fp, person)
    })
}

/// Gehoert `fp` zu einem Menschen, der (je) in der Liste stand -- auch zu
/// einem, der ausgetreten ist? `personen_id`: nur zu diesem.
///
/// Es zaehlt jeder Eintrag der Person, denn frueher kann sie mit einem
/// anderen Geraet beigetreten sein. **Ob das Geraet gesperrt ist, sagt aber
/// allein ihr juengster:** Wer vor Ort beitrat, steht in aelteren Eintraegen
/// unter dem Namen seiner Person statt dem seines Kontos, und unter dem kennt
/// der Buerge kein Verzeichnis -- ein gesperrtes Geraet kaeme sonst ueber den
/// alten Eintrag wieder herein.
pub fn je_mitglied(
    liste: &Mitgliederliste,
    personen_id: Option<&str>,
    fp: &str,
    person: &dyn Fn(&str) -> Option<Person>,
) -> bool {
    je_mitglied_mit(liste, personen_id, fp, person, &buergt)
}

/// [`je_mitglied`] mit ausdruecklichem Buergen.
pub fn je_mitglied_mit(
    liste: &Mitgliederliste,
    personen_id: Option<&str>,
    fp: &str,
    person: &dyn Fn(&str) -> Option<Person>,
    buergt: &dyn Fn(&str, &str, &str) -> Buergschaft,
) -> bool {
    let eintraege: Vec<Mitglied> = liste
        .eintraege
        .iter()
        .filter(|e| e.art == "gruendung" || e.art == "beitritt")
        .filter(|e| personen_id.is_none_or(|id| e.personen_id == id))
        .map(|e| Mitglied {
            personen_id: e.personen_id.clone(),
            name: e.name.clone(),
            rolle: e.rolle.clone(),
            geraet: e.geraet.clone(),
        })
        .collect();
    eintraege.iter().any(|m| {
        geraet_von_gewesen(m, fp, person, buergt)
            && eintraege
                .iter()
                .rfind(|j| j.personen_id == m.personen_id)
                .is_none_or(|j| buergt(&j.name, &j.personen_id, fp) != Buergschaft::Fehlt)
    })
}

/// Was vor Ort bekannt ist: der Anker, oder die Kette der Person vom Anker
/// aus.
fn vor_ort(m: &Mitglied, fp: &str, person: &dyn Fn(&str) -> Option<Person>) -> bool {
    fp == m.geraet
        || person(&m.personen_id).is_some_and(|p| p.gueltige(&[&m.geraet]).contains_key(fp))
}

/// Wer ausser Anker und bekannter Person fuer ein Geraet buergt -- und wer
/// ein Geraet sperrt: `(konto, personen_id, fingerabdruck) -> Buergschaft`.
/// Das Konto ist der Name, unter dem die unterschriebene Liste das Mitglied
/// fuehrt -- gebuergt und gesperrt wird nur aus dem Verzeichnis genau dieses
/// Kontos und nur fuer genau diese Personen-Id. Die Liste nennt je Person
/// nur ein Geraet; bei Hubs auf openany.de kennt die App die weiteren aus dem
/// gesiegelten Verzeichnis ihres Kontos (`buergen.rs` in openany-hub,
/// docs/plan-buergen.md). Ohne Buergen zaehlt nur, was vor Ort bekannt ist.
pub type Buerge = dyn Fn(&str, &str, &str) -> Buergschaft + Send + Sync;

static BUERGE: std::sync::OnceLock<Box<Buerge>> = std::sync::OnceLock::new();

/// Einmal je Prozess: den Buergen einhaengen. Ein zweiter Aufruf aendert
/// nichts.
pub fn buergen_einhaengen(b: Box<Buerge>) {
    let _ = BUERGE.set(b);
}

/// Zu welchem Mitglied gehoert das Geraet `fp`? `None`: zu keinem.
pub fn mitglied_von<'a>(
    mitglieder: &'a [Mitglied],
    fp: &str,
    person: &dyn Fn(&str) -> Option<Person>,
) -> Option<&'a Mitglied> {
    mitglieder.iter().find(|m| geraet_von(m, fp, person))
}

/// Die geltenden Freigaben: je Person und Mappe der juengste gueltige
/// Eintrag, und nur, wenn er nicht zuruecknimmt.
pub fn geltende<'a>(
    eintraege: &'a [Freigabe],
    projekt: &str,
    mitglieder: &[Mitglied],
    person: &dyn Fn(&str) -> Option<Person>,
) -> Vec<&'a Freigabe> {
    let mut juengste: BTreeMap<(&str, &str, &str), &Freigabe> = BTreeMap::new();
    for f in eintraege
        .iter()
        .filter(|f| f.gilt(projekt, mitglieder, person))
    {
        let k = (
            f.personen_id.as_str(),
            f.art.as_str(),
            f.schluessel.as_str(),
        );
        if juengste.get(&k).is_none_or(|v| f.at > v.at) {
            juengste.insert(k, f);
        }
    }
    juengste
        .into_values()
        .filter(|f| !f.stufe.is_empty())
        .collect()
}

/// Zwei Mengen zusammenlegen (ohne Doppelte).
pub fn zusammenlegen(eigene: &mut Vec<Freigabe>, andere: &[Freigabe]) {
    for f in andere {
        if !eigene.contains(f) {
            eigene.push(f.clone());
        }
    }
}

/// Liegt eine Notiz mit diesem Mappenpfad in der freigegebenen Mappe (oder
/// darunter)?
pub fn in_mappe(notiz_mappe: Option<&str>, freigegeben: &str) -> bool {
    notiz_mappe.is_some_and(|m| m == freigegeben || m.starts_with(&format!("{freigegeben}/")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mitglieder::MITGLIED;

    #[test]
    fn nur_eigenes_von_mitgliedern_und_der_juengste_eintrag_gilt() {
        let anna_tel = Identitaet::erzeugen().unwrap();
        let ben_tel = Identitaet::erzeugen().unwrap();
        let fremd = Identitaet::erzeugen().unwrap();
        let anna = Person::neu(&anna_tel, "Telefon").unwrap();
        let ben = Person::neu(&ben_tel, "Telefon").unwrap();
        let mut liste = Mitgliederliste::gruenden(&anna_tel, &anna, "p1").unwrap();
        liste
            .eintragen(
                &anna_tel,
                "beitritt",
                &ben.personen_id,
                "Ben",
                MITGLIED,
                &ben_tel.fingerabdruck,
            )
            .unwrap();
        let m = liste.mitglieder(&|_| None).unwrap();
        let keiner = |_: &str| None;

        let annas = Freigabe::unterschreiben(
            &anna_tel,
            "p1",
            &anna.personen_id,
            NOTIZ_MAPPE,
            "Garten",
            "Garten",
            LESEN,
        )
        .unwrap();
        // Ben gibt im Namen von Anna frei: gilt nicht.
        let untergeschoben = Freigabe::unterschreiben(
            &ben_tel,
            "p1",
            &anna.personen_id,
            NOTIZ_MAPPE,
            "Privat",
            "Privat",
            LESEN,
        )
        .unwrap();
        // Jemand, der kein Mitglied ist: gilt nicht.
        let von_fremd =
            Freigabe::unterschreiben(&fremd, "p1", "x", NOTIZ_MAPPE, "Spam", "Spam", LESEN)
                .unwrap();
        let alle = vec![annas.clone(), untergeschoben, von_fremd];
        let g = geltende(&alle, "p1", &m, &keiner);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].schluessel, "Garten");

        // Anna nimmt zurueck: der juengere Eintrag gilt.
        std::thread::sleep(std::time::Duration::from_millis(5));
        let zurueck = Freigabe::unterschreiben(
            &anna_tel,
            "p1",
            &anna.personen_id,
            NOTIZ_MAPPE,
            "Garten",
            "Garten",
            "",
        )
        .unwrap();
        let mut alle = alle;
        zusammenlegen(&mut alle, &[zurueck, annas]);
        assert!(geltende(&alle, "p1", &m, &keiner).is_empty());

        // Fuer ein anderes Projekt unterschrieben: gilt hier nicht.
        let anderes = Freigabe::unterschreiben(
            &anna_tel,
            "p2",
            &anna.personen_id,
            NOTIZ_MAPPE,
            "A",
            "A",
            LESEN,
        )
        .unwrap();
        assert!(!anderes.gilt("p1", &m, &keiner));
    }

    /// Annas Konto kennt das Telefon nicht mehr (zurueckgezogen), sein
    /// Verzeichnis nennt nur noch den Mac. Vor Ort gilt das Telefon dann
    /// weder ueber die Personenkette noch als Beitrittsgeraet
    /// (openany docs/plan-zurueckziehen-siegel.md, Befund 4).
    #[test]
    fn ein_geraet_das_im_verzeichnis_fehlt_ist_gesperrt() {
        let tel = Identitaet::erzeugen().unwrap();
        let mac = Identitaet::erzeugen().unwrap();
        // Beigetreten mit dem Mac, das Telefon spaeter dazugekoppelt.
        let mut anna = Person::neu(&mac, "Mac").unwrap();
        anna.eintraege.push(
            crate::person::Geraeteeintrag::buergen(&mac, &tel.zertifikat_pem, "Telefon").unwrap(),
        );
        let m = Mitglied {
            personen_id: anna.personen_id.clone(),
            name: "anna".into(),
            rolle: MITGLIED.into(),
            geraet: mac.fingerabdruck.clone(),
        };
        let p = anna.clone();
        let person = move |id: &str| (id == p.personen_id).then(|| p.clone());
        let mac_fp = mac.fingerabdruck.clone();
        let nur_mac = move |_: &str, _: &str, fp: &str| {
            if fp == mac_fp {
                Buergschaft::Buergt
            } else {
                Buergschaft::Fehlt
            }
        };
        let unbekannt = |_: &str, _: &str, _: &str| Buergschaft::Unbekannt;

        // Ohne Verzeichnis traegt die Kette wie bisher.
        assert!(geraet_von_mit(&m, &tel.fingerabdruck, &person, &unbekannt));
        // Mit Verzeichnis, das das Telefon nicht nennt: gesperrt.
        assert!(!geraet_von_mit(&m, &tel.fingerabdruck, &person, &nur_mac));
        assert!(geraet_von_mit(&m, &mac.fingerabdruck, &person, &nur_mac));
        assert!(gesperrt_mit(
            std::slice::from_ref(&m),
            &tel.fingerabdruck,
            &person,
            &nur_mac
        ));
        assert!(!gesperrt_mit(
            std::slice::from_ref(&m),
            &mac.fingerabdruck,
            &person,
            &nur_mac
        ));
        // Was es frueher unterschrieben hat, rechnet die Liste weiter an.
        assert!(geraet_von_gewesen(
            &m,
            &tel.fingerabdruck,
            &person,
            &nur_mac
        ));

        // Ebenso als Beitrittsgeraet.
        let m_tel = Mitglied {
            geraet: tel.fingerabdruck.clone(),
            ..m
        };
        assert!(geraet_von_mit(
            &m_tel,
            &tel.fingerabdruck,
            &|_| None,
            &unbekannt
        ));
        assert!(!geraet_von_mit(
            &m_tel,
            &tel.fingerabdruck,
            &|_| None,
            &nur_mac
        ));
        // Ein fremdes Geraet ist nicht „gesperrt“, sondern gar keines von Anna.
        let fremd = Identitaet::erzeugen().unwrap();
        assert!(!gesperrt_mit(
            std::slice::from_ref(&m_tel),
            &fremd.fingerabdruck,
            &|_| None,
            &nur_mac
        ));
    }

    /// Ben trat vor Ort als „Ben“ bei und steht seither unter seinem Konto
    /// „ben-konto“ in der Liste. Sein zurueckgezogenes Telefon kommt nicht
    /// ueber den alten Eintrag wieder herein.
    #[test]
    fn ein_alter_eintrag_hebt_die_sperre_nicht_auf() {
        let anna_tel = Identitaet::erzeugen().unwrap();
        let ben_tel = Identitaet::erzeugen().unwrap();
        let anna = Person::neu(&anna_tel, "Telefon").unwrap();
        let ben = Person::neu(&ben_tel, "Telefon").unwrap();
        let mut liste = Mitgliederliste::gruenden(&anna_tel, &anna, "p1").unwrap();
        for name in ["Ben", "ben-konto"] {
            liste
                .eintragen(
                    &anna_tel,
                    "beitritt",
                    &ben.personen_id,
                    name,
                    MITGLIED,
                    &ben_tel.fingerabdruck,
                )
                .unwrap();
        }
        let konto_ohne_telefon = |k: &str, _: &str, _: &str| {
            if k == "ben-konto" {
                Buergschaft::Fehlt
            } else {
                Buergschaft::Unbekannt
            }
        };
        let unbekannt = |_: &str, _: &str, _: &str| Buergschaft::Unbekannt;
        for id in [None, Some(ben.personen_id.as_str())] {
            let gilt = |b: &dyn Fn(&str, &str, &str) -> Buergschaft| {
                je_mitglied_mit(&liste, id, &ben_tel.fingerabdruck, &|_| None, b)
            };
            assert!(gilt(&unbekannt));
            assert!(!gilt(&konto_ohne_telefon));
        }
        // Nur Annas Eintraege gefragt: Bens Geraet gehoert nicht dazu.
        assert!(!je_mitglied_mit(
            &liste,
            Some(&anna.personen_id),
            &ben_tel.fingerabdruck,
            &|_| None,
            &unbekannt
        ));
    }

    #[test]
    fn unter_mappen_gehoeren_dazu() {
        assert!(in_mappe(Some("Garten"), "Garten"));
        assert!(in_mappe(Some("Garten/Beete"), "Garten"));
        assert!(!in_mappe(Some("Gartenzaun"), "Garten"));
        assert!(!in_mappe(None, "Garten"));
    }
}
