//! Was geschehen kann, wie es ausgefuehrt und woran es gemessen wird.

use crate::gemeinsam::{gegenueber, Geraet};
use crate::server::Server;
use async_trait::async_trait;
use openany_client::{Art, Delta, Eintrag, Ergebnis, OpenanyError, Terminfelder};
use openany_store::Protokoll;
use openany_sync::{Bericht, Gegenstelle, Laeufer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Mutex;

const NAMEN: [&str; 3] = ["A", "B", "C"];
/// So viele Runden duerfen es bis zur Ruhe hoechstens sein.
const RUNDEN: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sorte {
    Notiz,
    Board,
    Termin,
    Kontakt,
    Kalender,
    Datei,
}
use Sorte::*;

/// Was ein Mensch auf einem Geraet tut. Die Zahl waehlt, woran -- unter dem,
/// was es dort gerade gibt.
#[derive(Debug, Clone, Copy)]
pub enum Tat {
    Neu(Sorte),
    /// Der Text einer Notiz, die Felder eines Termins, der Name eines Kontakts.
    Schreiben(Sorte, usize),
    /// Titel oder Mappe, Kalender eines Termins, Foto, Dateiname.
    Umhaengen(Sorte, usize),
    Weglegen(Sorte, usize),
    Zurueckholen(Sorte, usize),
    /// Endgueltig, aus dem Papierkorb.
    Loeschen(Sorte, usize),
}

/// Was einem Lauf bei seiner n-ten Anfrage dazwischenkommt.
#[derive(Debug, Clone, Copy)]
pub enum Stoerung {
    /// Die Anfrage kommt nicht an.
    AbrissDavor,
    /// Sie kommt an, die Antwort nicht.
    AbrissDanach,
    /// Hier oder drueben wird weitergeschrieben.
    Hier(Tat),
    Drueben(Tat),
}

#[derive(Debug, Clone, Copy)]
pub enum Schritt {
    Tun(usize, Tat),
    Abgleichen {
        wer: usize,
        /// `None` ist der Server.
        mit: Option<usize>,
        stoerung: Option<(usize, Stoerung)>,
    },
}

#[derive(Clone)]
pub struct Folge {
    pub geraete: usize,
    pub server: bool,
    /// Nur A schreibt, die anderen gleichen bloss ab: Dann darf es keine
    /// Konfliktkopie geben.
    pub nur_einer: bool,
    /// Treffen sich die Geraete auch unmittelbar?
    pub nah: bool,
    pub schritte: Vec<Schritt>,
}

impl fmt::Display for Folge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let server = if self.server { " + Server" } else { "" };
        let einer = if self.nur_einer {
            ", nur A schreibt"
        } else {
            ""
        };
        let fern = if self.nah {
            ""
        } else {
            ", nur ueber den Server"
        };
        writeln!(f, "{} Geraete{server}{einer}{fern}", self.geraete)?;
        for (i, s) in self.schritte.iter().enumerate() {
            match s {
                Schritt::Tun(wer, tat) => writeln!(f, "{i:3}  {}: {tat:?}", NAMEN[*wer])?,
                Schritt::Abgleichen { wer, mit, stoerung } => {
                    let mit = mit.map_or("Server", |m| NAMEN[m]);
                    write!(f, "{i:3}  {} gleicht mit {mit} ab", NAMEN[*wer])?;
                    match stoerung {
                        Some((n, s)) => writeln!(f, ", bei Anfrage {n}: {s:?}")?,
                        None => writeln!(f)?,
                    }
                }
            }
        }
        Ok(())
    }
}

// --- Wuerfeln ------------------------------------------------------------

/// Eigene Zahlenfolge statt einer Kiste: Dieselbe Zahl ergibt fuer immer
/// dieselbe Folge.
struct Wuerfel(u64);

impl Wuerfel {
    fn bis(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn sorte(&mut self) -> Sorte {
        [
            Notiz, Notiz, Notiz, Board, Termin, Termin, Kontakt, Kalender, Datei, Datei,
        ][self.bis(10)]
    }

    fn tat(&mut self) -> Tat {
        let (s, k) = (self.sorte(), self.bis(6));
        match self.bis(20) {
            0..=3 => Tat::Neu(s),
            4..=9 => Tat::Schreiben(s, k),
            10..=12 => Tat::Umhaengen(s, k),
            13..=15 => Tat::Weglegen(s, k),
            16..=17 => Tat::Zurueckholen(s, k),
            _ => Tat::Loeschen(s, k),
        }
    }

    fn stoerung(&mut self, nur_einer: bool) -> Option<(usize, Stoerung)> {
        let wann = self.bis(8);
        let was = match self.bis(12) {
            0 => Stoerung::AbrissDavor,
            1 => Stoerung::AbrissDanach,
            2 if !nur_einer => Stoerung::Hier(self.tat()),
            3 if !nur_einer => Stoerung::Drueben(self.tat()),
            _ => return None,
        };
        Some((wann, was))
    }
}

pub fn folge(zahl: u64) -> Folge {
    let mut w = Wuerfel(zahl.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let geraete = 2 + w.bis(2);
    let server = w.bis(2) == 0;
    let nur_einer = w.bis(4) == 0;
    let laenge = 5 + w.bis(40);
    let schritte = (0..laenge)
        .map(|_| {
            let wer = w.bis(geraete);
            if w.bis(5) < 3 {
                return Schritt::Tun(if nur_einer { 0 } else { wer }, w.tat());
            }
            let andere = (wer + 1 + w.bis(geraete - 1)) % geraete;
            Schritt::Abgleichen {
                wer,
                mit: (!server || w.bis(3) == 0).then_some(andere),
                stoerung: w.stoerung(nur_einer),
            }
        })
        .collect();
    Folge {
        geraete,
        server,
        nur_einer,
        nah: true,
        schritte,
    }
}

/// Dieselbe Folge, aber nur A schreibt, und alles geht ueber den Server: Dann
/// reicht niemand etwas Ueberholtes weiter, und was A zuletzt zeigte, gilt.
pub fn folge_ueber_server(zahl: u64) -> Folge {
    let mut f = folge(zahl);
    (f.server, f.nur_einer, f.nah) = (true, true, false);
    for s in &mut f.schritte {
        match s {
            Schritt::Tun(wer, _) => *wer = 0,
            Schritt::Abgleichen { mit, stoerung, .. } => {
                *mit = None;
                if let Some((_, Stoerung::Hier(_) | Stoerung::Drueben(_))) = stoerung {
                    *stoerung = None;
                }
            }
        }
    }
    f
}

/// Laesst Schritt um Schritt weg, solange es noch scheitert.
pub fn kuerzen(mut f: Folge) -> (Folge, String) {
    let mut grund = ausfuehren(&f).expect_err("scheitert beim Kuerzen nicht mehr");
    loop {
        let vorher = f.schritte.len();
        let mut i = f.schritte.len();
        while i > 0 {
            i -= 1;
            let mut ohne = f.clone();
            ohne.schritte.remove(i);
            if let Err(g) = ausfuehren(&ohne) {
                (f, grund) = (ohne, g);
                continue;
            }
            if let Schritt::Abgleichen {
                stoerung: s @ Some(_),
                ..
            } = &mut { &mut f }.schritte[i]
            {
                let gestoert = s.take();
                match ausfuehren(&f) {
                    Err(g) => grund = g,
                    Ok(()) => {
                        if let Schritt::Abgleichen { stoerung, .. } = &mut f.schritte[i] {
                            *stoerung = gestoert;
                        }
                    }
                }
            }
        }
        if f.schritte.len() == vorher {
            return (f, grund);
        }
    }
}

// --- Taten ---------------------------------------------------------------

/// Was die Menschen geschrieben, ueberschrieben und geloescht haben.
#[derive(Default)]
struct Buch {
    /// Text -> die Sache, in der er entstand, und bei einem Termin der
    /// Kalender.
    geschrieben: BTreeMap<String, BTreeSet<String>>,
    /// Wissentlich ueberschrieben oder geloescht: Der Mensch sah diesen Text.
    erledigt: BTreeSet<String>,
    /// Endgueltig geloeschte Sachen. Eine Loeschung gilt auch fuer Texte, die
    /// auf einem anderen Geraet dazukamen und schon verteilt sind; was noch
    /// niemand sonst hat, ueberlebt sie (`verliert_nichts.rs`).
    geloescht: BTreeSet<String>,
}

fn art(s: Sorte) -> Art {
    match s {
        Notiz | Board => Art::Notiz,
        Termin => Art::Termin,
        Kontakt => Art::Kontakt,
        Kalender => Art::Kalender,
        Datei => Art::Datei,
    }
}

const BOARD: &str = "---\nopenany: board\n---\n";

fn board(elemente: &[serde_json::Value]) -> String {
    let e = serde_json::to_string(elemente).unwrap();
    format!("{BOARD}\n%% openany-board\n```json\n{{\"elements\":{e}}}\n```\n")
}

fn elemente(text: &str) -> Vec<serde_json::Value> {
    let roh = text.split("```json\n").nth(1).unwrap_or_default();
    let roh = roh.split("\n```").next().unwrap_or_default();
    let daten: serde_json::Value = serde_json::from_str(roh).unwrap_or_default();
    daten["elements"].as_array().cloned().unwrap_or_default()
}

/// Die Texte, um die es in einem Notiztext geht: er selbst, oder die Elemente
/// eines Boards.
fn einzelne(text: &str) -> Vec<String> {
    if !text.starts_with(BOARD) {
        return vec![text.to_string()];
    }
    elemente(text)
        .iter()
        .map(|e| e["id"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// Schluessel dieser Sorte, nach Inhalt geordnet -- Konfliktkopien haben
/// zufaellige.
fn vorhanden(g: &Geraet, s: Sorte, im_papierkorb: bool) -> Vec<String> {
    let (tabelle, spalte, nach, wo) = match s {
        Notiz => (
            "notizen",
            "zk_id",
            "inhalt, titel",
            "inhalt NOT LIKE '---%'",
        ),
        Board => ("notizen", "zk_id", "inhalt, titel", "inhalt LIKE '---%'"),
        Termin => ("termine", "uuid", "beschreibung, titel", "1"),
        Kontakt => ("kontakte", "uuid", "uuid", "1"),
        Kalender => ("kalender", "uuid", "uuid", "1"),
        Datei => ("dateien", "uuid", "abdruck, name", "ist_ordner = 0"),
    };
    let nicht = if im_papierkorb { "NOT" } else { "" };
    g.speicher.mit_verbindung(|db| {
        db.prepare(&format!(
            "SELECT {spalte} FROM {tabelle}
             WHERE papierkorb_at IS {nicht} NULL AND {wo} ORDER BY {nach}"
        ))
        .unwrap()
        .query_map([], |z| z.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
    })
}

/// Die Texte einer Sache; ein Kontakt und ein Kalender haben keine, die
/// bleiben muessten: Dort gilt das letzte Schreiben.
fn texte(g: &Geraet, a: &Art, key: &str) -> Vec<String> {
    match a {
        Art::Notiz => einzelne(&g.speicher.notiz(key).unwrap().unwrap().inhalt),
        Art::Termin => {
            let t = g.speicher.termin(key).unwrap().unwrap();
            vec![t.felder.beschreibung]
        }
        Art::Datei => {
            let d = g.speicher.datei(key).unwrap().unwrap();
            d.abdruck.into_iter().collect()
        }
        _ => vec![],
    }
}

impl Buch {
    /// Wo ein Text stand -- bei einem Termin auch die Kalender, in die ihn
    /// jemand umhaengte, der einen anderen Text darin sah: Wird einer davon
    /// geloescht, darf der Termin mitgehen.
    fn orte(&self, wo: &BTreeSet<String>) -> BTreeSet<String> {
        let sachen: BTreeSet<_> = wo.iter().filter(|k| !k.starts_with("k-")).collect();
        self.geschrieben
            .values()
            .filter(|x| x.iter().any(|k| sachen.contains(k)))
            .flatten()
            .chain(wo)
            .cloned()
            .collect()
    }

    fn entstand(&mut self, wort: &str, wo: &str) {
        self.geschrieben
            .entry(wort.into())
            .or_default()
            .insert(wo.into());
    }

    /// `wort` ist je Folge einmalig: Daran wird ein Text wiedererkannt.
    fn tun(&mut self, g: &Geraet, tat: Tat, wort: &str) {
        match tat {
            Tat::Neu(s) => self.neu(g, s, wort),
            Tat::Schreiben(s, k) => waehlen(g, s, false, k, |key| self.schreiben(g, s, key, wort)),
            Tat::Umhaengen(s, k) => waehlen(g, s, false, k, |key| {
                umhaengen(g, s, key, wort);
                if s == Termin {
                    let t = g.speicher.termin(key).unwrap().unwrap();
                    self.entstand(&t.felder.beschreibung, &t.kalender_uuid);
                }
            }),
            Tat::Weglegen(s, k) => waehlen(g, s, false, k, |key| {
                match s {
                    Datei => g.speicher.datei_papierkorb(key, Protokoll::Merken),
                    _ => g.speicher.papierkorb(&art(s), key, Protokoll::Merken),
                }
                .unwrap();
            }),
            Tat::Zurueckholen(s, k) => waehlen(g, s, true, k, |key| {
                match s {
                    Datei => g.speicher.datei_wiederherstellen(key, Protokoll::Merken),
                    _ => g.speicher.wiederherstellen(&art(s), key, Protokoll::Merken),
                }
                .unwrap();
            }),
            Tat::Loeschen(s, k) => waehlen(g, s, true, k, |key| {
                self.erledigt.extend(texte(g, &art(s), key));
                self.geloescht.insert(key.into());
                match s {
                    Datei => drop(g.speicher.datei_loeschen(key, Protokoll::Merken).unwrap()),
                    _ => drop(
                        g.speicher
                            .loeschen(&art(s), key, Protokoll::Merken)
                            .unwrap(),
                    ),
                }
            }),
        }
    }

    fn neu(&mut self, g: &Geraet, s: Sorte, wort: &str) {
        let sp = &g.speicher;
        // 14 Ziffern, wie der Server sie verlangt -- und weit weg von denen,
        // die eine Konfliktkopie nach der Uhr bekommt.
        let nummer: String = wort.chars().filter(char::is_ascii_digit).collect();
        let zk = format!("2001{nummer:0>10}");
        match s {
            Notiz | Board => {
                let inhalt = match s {
                    Board => board(&[serde_json::json!({"id": wort, "version": 1})]),
                    _ => wort.to_string(),
                };
                self.entstand(wort, &zk);
                sp.notiz_schreiben(
                    &openany_store::Notiz {
                        zk_id: zk,
                        titel: format!("Titel {wort}"),
                        inhalt,
                        ..Default::default()
                    },
                    Protokoll::Merken,
                )
            }
            Termin => {
                let Some(k) = vorhanden(g, Kalender, false).into_iter().next() else {
                    return;
                };
                let uuid = format!("t-{wort}");
                self.entstand(wort, &uuid);
                self.entstand(wort, &k);
                sp.termin_schreiben(
                    &openany_store::Termin {
                        uuid,
                        kalender_uuid: k,
                        felder: Terminfelder {
                            titel: "Termin".into(),
                            beschreibung: wort.into(),
                            beginn: "2026-12-26T10:00:00".into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    Protokoll::Merken,
                )
            }
            Kontakt => sp.kontakt_schreiben(
                &openany_store::Kontakt {
                    uuid: format!("c-{wort}"),
                    anzeigename: wort.into(),
                    ..Default::default()
                },
                Protokoll::Merken,
            ),
            Kalender => sp.kalender_schreiben(
                &openany_store::Kalender {
                    uuid: format!("k-{wort}"),
                    name: wort.into(),
                    ..Default::default()
                },
                Protokoll::Merken,
            ),
            Datei => {
                let uuid = format!("d-{wort}");
                self.entstand(wort, &uuid);
                sp.datei_schreiben(
                    &openany_store::Datei {
                        uuid,
                        zone: "files".into(),
                        eltern: Some("ordner".into()),
                        name: format!("{wort}.pdf"),
                        abdruck: Some(wort.into()),
                        groesse: 1,
                        ..Default::default()
                    },
                    Protokoll::Merken,
                )
            }
        }
        .unwrap();
    }

    fn schreiben(&mut self, g: &Geraet, s: Sorte, key: &str, wort: &str) {
        let sp = &g.speicher;
        if !matches!(s, Kontakt | Kalender) {
            self.entstand(wort, key);
            if s != Board {
                self.erledigt.extend(texte(g, &art(s), key));
            }
        }
        match s {
            Notiz | Board => {
                let mut n = sp.notiz(key).unwrap().unwrap();
                n.inhalt = match s {
                    // Ein Element dazu, und das erste verschoben.
                    Board => {
                        let mut e = elemente(&n.inhalt);
                        if let Some(erstes) = e.first_mut() {
                            erstes["version"] = (erstes["version"].as_i64().unwrap() + 1).into();
                            erstes["x"] = wort.into();
                        }
                        e.push(serde_json::json!({"id": wort, "version": 1}));
                        board(&e)
                    }
                    _ => wort.to_string(),
                };
                n.geaendert_at = String::new();
                sp.notiz_schreiben(&n, Protokoll::Merken)
            }
            Termin => {
                let mut t = sp.termin(key).unwrap().unwrap();
                t.felder.beschreibung = wort.into();
                self.entstand(wort, &t.kalender_uuid);
                t.geaendert_at = String::new();
                sp.termin_schreiben(&t, Protokoll::Merken)
            }
            Kontakt => {
                let mut k = sp.kontakt(key).unwrap().unwrap();
                k.anzeigename = wort.into();
                k.geaendert_at = String::new();
                sp.kontakt_schreiben(&k, Protokoll::Merken)
            }
            Kalender => {
                let mut k = sp.kalender(key).unwrap().unwrap();
                k.name = wort.into();
                k.geaendert_at = String::new();
                sp.kalender_schreiben(&k, Protokoll::Merken)
            }
            Datei => {
                let mut d = sp.datei(key).unwrap().unwrap();
                d.abdruck = Some(wort.into());
                d.geaendert_at = String::new();
                sp.datei_schreiben(&d, Protokoll::Merken)
            }
        }
        .unwrap();
    }
}

fn umhaengen(g: &Geraet, s: Sorte, key: &str, wort: &str) {
    let sp = &g.speicher;
    match s {
        Notiz | Board => {
            let mut n = sp.notiz(key).unwrap().unwrap();
            if wort.ends_with(['0', '2', '4', '6', '8']) {
                n.mappe = Some(format!("Mappe {wort}"));
            } else {
                n.titel = format!("Titel {wort}");
            }
            n.geaendert_at = String::new();
            sp.notiz_schreiben(&n, Protokoll::Merken)
        }
        Termin => {
            let mut t = sp.termin(key).unwrap().unwrap();
            let Some(k) = vorhanden(g, Kalender, false).into_iter().last() else {
                return;
            };
            t.kalender_uuid = k;
            t.geaendert_at = String::new();
            sp.termin_schreiben(&t, Protokoll::Merken)
        }
        Kontakt if wort.ends_with(['0', '3', '6', '9']) => sp.kontaktfoto_entfernen(key),
        Kontakt => sp.kontaktfoto_setzen(key, wort.as_bytes()),
        Kalender => return,
        Datei => {
            let mut d = sp.datei(key).unwrap().unwrap();
            d.name = format!("{wort}.pdf");
            d.geaendert_at = String::new();
            sp.datei_schreiben(&d, Protokoll::Merken)
        }
    }
    .unwrap();
}

fn waehlen(g: &Geraet, s: Sorte, im_papierkorb: bool, k: usize, tun: impl FnOnce(&str)) {
    let da = vorhanden(g, s, im_papierkorb);
    if !da.is_empty() {
        tun(&da[k % da.len()]);
    }
}

// --- Abgleichen ----------------------------------------------------------

/// Eine Gegenstelle, bei deren n-ter Anfrage etwas dazwischenkommt.
struct Gestoert<'a, G> {
    g: G,
    hier: &'a Geraet,
    dort: Option<&'a Geraet>,
    stoerung: Mutex<(usize, Option<(usize, Stoerung)>)>,
    buch: Mutex<&'a mut Buch>,
    wort: String,
}

impl<G> Gestoert<'_, G> {
    /// `true`: Nach dieser Anfrage reisst die Leitung.
    fn davor(&self) -> Result<bool, OpenanyError> {
        let mut s = self.stoerung.lock().unwrap();
        let jetzt = s.0;
        s.0 += 1;
        let Some((_, was)) = s.1.filter(|(wann, _)| *wann == jetzt) else {
            return Ok(false);
        };
        let mut buch = self.buch.lock().unwrap();
        match was {
            Stoerung::AbrissDavor => return Err(OpenanyError::SchluesselUngueltig),
            Stoerung::AbrissDanach => return Ok(true),
            Stoerung::Hier(tat) => buch.tun(self.hier, tat, &self.wort),
            Stoerung::Drueben(tat) => {
                if let Some(d) = self.dort {
                    buch.tun(d, tat, &self.wort);
                }
            }
        }
        Ok(false)
    }
}

fn danach<T>(abriss: bool, antwort: Result<T, OpenanyError>) -> Result<T, OpenanyError> {
    if abriss {
        return Err(OpenanyError::SchluesselUngueltig);
    }
    antwort
}

#[async_trait]
impl<G: Gegenstelle> Gegenstelle for Gestoert<'_, G> {
    fn basis(&self) -> &str {
        self.g.basis()
    }
    fn name(&self) -> String {
        self.g.name()
    }
    fn traegt_dateien(&self) -> bool {
        self.g.traegt_dateien()
    }
    fn fotos_mitschicken(&self) -> bool {
        self.g.fotos_mitschicken()
    }
    async fn delta(&self, seit: i64) -> Result<Delta, OpenanyError> {
        let abriss = self.davor()?;
        danach(abriss, self.g.delta(seit).await)
    }
    async fn notiztext(&self, zk_id: &str) -> Result<String, OpenanyError> {
        let abriss = self.davor()?;
        danach(abriss, self.g.notiztext(zk_id).await)
    }
    async fn anwenden(&self, e: &[Eintrag]) -> Result<Vec<Ergebnis>, OpenanyError> {
        let abriss = self.davor()?;
        danach(abriss, self.g.anwenden(e).await)
    }
    async fn kontaktfoto(&self, uuid: &str) -> Result<Vec<u8>, OpenanyError> {
        let abriss = self.davor()?;
        danach(abriss, self.g.kontaktfoto(uuid).await)
    }
    async fn marken_melden(&self, eigene: i64, fremde: i64) -> Result<(), OpenanyError> {
        let abriss = self.davor()?;
        danach(abriss, self.g.marken_melden(eigene, fremde).await)
    }
}

struct Welt {
    geraete: Vec<Geraet>,
    server: Option<Server>,
    nah: bool,
    buch: Buch,
}

impl Welt {
    async fn abgleichen(
        &mut self,
        wer: usize,
        mit: Option<usize>,
        stoerung: Option<(usize, Stoerung)>,
        wort: String,
    ) -> Bericht {
        let hier = &self.geraete[wer];
        let stoerung = Mutex::new((0, stoerung));
        let buch = Mutex::new(&mut self.buch);
        match mit {
            Some(m) => {
                let dort = &self.geraete[m];
                let g = Gestoert {
                    g: gegenueber(hier, dort),
                    hier,
                    dort: Some(dort),
                    stoerung,
                    buch,
                    wort,
                };
                Laeufer::neu(&hier.speicher, &g, hier.name).lauf().await
            }
            None => {
                let g = Gestoert {
                    g: self.server.as_ref().unwrap(),
                    hier,
                    dort: None,
                    stoerung,
                    buch,
                    wort,
                };
                Laeufer::neu(&hier.speicher, &g, hier.name).lauf().await
            }
        }
    }

    /// Alle mit allen, bis eine ganze Runde nichts mehr tut.
    async fn bis_zur_ruhe(&mut self) -> Result<(), String> {
        let n = self.geraete.len();
        let mut zuletzt = Vec::new();
        for _ in 0..RUNDEN {
            zuletzt.clear();
            for (wer, name) in NAMEN[..n].iter().enumerate() {
                let mut ziele: Vec<_> =
                    (0..n).filter(|m| self.nah && *m != wer).map(Some).collect();
                if self.server.is_some() {
                    ziele.push(None);
                }
                for mit in ziele {
                    let b = self.abgleichen(wer, mit, None, String::new()).await;
                    if !b.durchgelaufen() {
                        return Err(format!("Lauf gescheitert: {:?}", b.fehler));
                    }
                    if b.gezogen + b.geschoben + b.konflikte > 0 {
                        zuletzt.push(format!(
                            "{name}->{}: gezogen {}, geschoben {}, Konflikte {}",
                            mit.map_or("Server", |m| NAMEN[m]),
                            b.gezogen,
                            b.geschoben,
                            b.konflikte
                        ));
                    }
                }
            }
            if zuletzt.is_empty() {
                return Ok(());
            }
        }
        Err(format!("nach {RUNDEN} Runden keine Ruhe: {zuletzt:?}"))
    }

    fn einig(&self) -> Result<(), String> {
        let alle: Vec<_> = self.geraete.iter().map(|g| lebendig(g, self.nah)).collect();
        for (g, da) in self.geraete.iter().zip(&alle).skip(1) {
            if let Some(u) = unterschied(&alle[0], da) {
                return Err(format!("A und {} sind uneins: {u}", g.name));
            }
        }
        if let Some(s) = &self.server {
            let hier = lebendig(&self.geraete[0], false);
            if let Some(u) = unterschied(&hier, &beim_server(s)) {
                return Err(format!("A und der Server sind uneins: {u}"));
            }
        }
        Ok(())
    }

    fn ohne_kopie(&self) -> Result<(), String> {
        let da = lebendig(&self.geraete[0], true);
        match da.iter().find(|(_, was)| was.contains("Konflikt")) {
            Some((key, was)) => Err(format!("unnoetige Kopie: {key}: {was}")),
            None => Ok(()),
        }
    }

    fn nichts_verloren(&self) -> Result<(), String> {
        let mut da: BTreeSet<String> = BTreeSet::new();
        for g in &self.geraete {
            for s in [Notiz, Board, Termin, Datei] {
                for im_papierkorb in [false, true] {
                    for key in vorhanden(g, s, im_papierkorb) {
                        da.extend(texte(g, &art(s), &key));
                    }
                }
            }
        }
        let fehlt: Vec<_> = self
            .buch
            .geschrieben
            .iter()
            .filter(|(w, wo)| {
                !self.buch.erledigt.contains(*w)
                    && !da.contains(*w)
                    && self.buch.geloescht.is_disjoint(&self.buch.orte(wo))
            })
            .map(|(w, _)| w)
            .collect();
        if fehlt.is_empty() {
            return Ok(());
        }
        Err(format!("verloren: {fehlt:?}"))
    }
}

type Bild = BTreeMap<String, String>;

fn unterschied(a: &Bild, b: &Bild) -> Option<String> {
    let schluessel: BTreeSet<_> = a.keys().chain(b.keys()).collect();
    let anders: Vec<String> = schluessel
        .into_iter()
        .filter(|k| a.get(*k) != b.get(*k))
        .map(|k| format!("{k}: {:?} / {:?}", a.get(k), b.get(k)))
        .collect();
    (!anders.is_empty()).then(|| anders.join("; "))
}

/// Was ein Mensch auf diesem Geraet sieht -- Termine nur aus Kalendern, die
/// nicht im Papierkorb liegen.
fn lebendig(g: &Geraet, mit_dateien: bool) -> Bild {
    let sp = &g.speicher;
    let mut aus = Bild::new();
    for n in sp.notizen().unwrap() {
        aus.insert(
            format!("note {}", n.zk_id),
            format!("{} | {:?} | {}", n.titel, n.mappe, n.inhalt),
        );
    }
    let kalender = vorhanden(g, Kalender, false);
    let termine = sp.termine_alle().unwrap();
    for t in termine
        .iter()
        .filter(|t| kalender.contains(&t.kalender_uuid))
    {
        aus.insert(
            format!("event {}", t.uuid),
            format!(
                "{} | {} | {}",
                t.felder.titel, t.felder.beschreibung, t.kalender_uuid
            ),
        );
    }
    for k in sp.kontakte().unwrap() {
        aus.insert(
            format!("contact {}", k.uuid),
            format!("{} | {:?}", k.anzeigename, k.foto),
        );
    }
    for k in sp.kalender_alle().unwrap() {
        aus.insert(format!("calendar {}", k.uuid), k.name);
    }
    if mit_dateien {
        for d in sp.lebendige_dateien().unwrap() {
            aus.insert(
                format!("file {}", d.uuid),
                format!("{} | {:?} | {:?}", d.name, d.eltern, d.abdruck),
            );
        }
    }
    aus
}

fn beim_server(s: &Server) -> Bild {
    let mut aus = Bild::new();
    let alle = s.lebendig();
    let hat_kalender = |e: &Eintrag| {
        e.text("calendar")
            .is_none_or(|k| alle.iter().any(|((_, key), ..)| key == k))
    };
    for ((art, key), e, text) in alle.iter().filter(|(_, e, _)| hat_kalender(e)) {
        let f = |name: &str| e.text(name).unwrap_or_default().to_string();
        let foto = |name: &str| e.text(name).map(str::to_string);
        aus.insert(
            format!("{art} {key}"),
            match art.as_str() {
                "note" => format!("{} | {:?} | {text}", f("title"), foto("folder")),
                "event" => format!("{} | {} | {}", f("title"), f("description"), f("calendar")),
                "contact" => format!("{} | {:?}", f("display_name"), foto("photo")),
                _ => f("name"),
            },
        );
    }
    aus
}

pub fn ausfuehren(f: &Folge) -> Result<(), String> {
    let laufzeit = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    laufzeit.block_on(async {
        let mut w = Welt {
            geraete: NAMEN[..f.geraete].iter().map(|n| Geraet::neu(n)).collect(),
            server: f.server.then(Server::default),
            nah: f.nah,
            buch: Buch::default(),
        };
        // Zwei Kalender gibt es von Anfang an, sonst haette kein Termin Platz.
        for i in 0..2 {
            w.buch
                .tun(&w.geraete[0], Tat::Neu(Kalender), &format!("start{i}"));
        }
        for (i, s) in f.schritte.iter().enumerate() {
            let wort = format!("w{i}");
            match *s {
                Schritt::Tun(wer, tat) => w.buch.tun(&w.geraete[wer], tat, &wort),
                Schritt::Abgleichen { wer, mit, stoerung } => {
                    let b = w.abgleichen(wer, mit, stoerung, wort).await;
                    if stoerung.is_none() && !b.durchgelaufen() {
                        return Err(format!("Schritt {i} gescheitert: {:?}", b.fehler));
                    }
                }
            }
        }
        let zuletzt = lebendig(&w.geraete[0], true);
        w.bis_zur_ruhe().await?;
        w.einig()?;
        if f.nur_einer {
            w.ohne_kopie()?;
        }
        if f.nur_einer && !f.nah {
            if let Some(u) = unterschied(&zuletzt, &lebendig(&w.geraete[0], true)) {
                return Err(format!("A gilt nicht: {u}"));
            }
        }
        w.nichts_verloren()
    })
}
