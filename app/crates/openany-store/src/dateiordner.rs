//! Einen Ordner auf diesem Computer mit Dateien bzw. Dokumenten abgleichen,
//! wie Nextcloud (docs/plan-viele-dateien.md, D4). Nur in der Desktop-App.
//!
//! **Ein Paar** ist ein Ordner auf diesem Computer und ein Bereich in openany:
//! eine Zone (`documents`, `files`) ab einem Ordner oder ihrer obersten Ebene.
//! Unterordner werden Ordner bzw. Akten. Die Paare gelten je Gerät und gehen
//! nicht in den Abgleich.
//!
//! **Zwei Schritte je Durchlauf.** [`scannen`] liest den Ordner, ohne den
//! Speicher zu sperren -- neue und geänderte Dateien kommen dabei schon in
//! den Inhaltsspeicher, als Klon, wo das Dateisystem es kann (APFS, btrfs,
//! XFS: kein zweiter Platz), sonst als Kopie. Danach entscheidet
//! [`Speicher::dateiordner_abgleichen`] unter der Sperre, was geschieht.
//!
//! Je Datei merkt sich das Paar, wie sie beim letzten Mal aussah (Pfad,
//! Abdruck, Größe, Änderungszeit). Daraus folgt, wer sich bewegt hat:
//!
//! | Ordner       | openany            | was geschieht                         |
//! |--------------|--------------------|---------------------------------------|
//! | gleich       | gleich             | nichts                                |
//! | geändert     | gleich             | neuer Inhalt in openany               |
//! | gleich       | geändert/verschoben| Datei neu schreiben bzw. umbenennen   |
//! | geändert     | geändert           | beide bleiben, die aus dem Ordner als „Name (Konflikt, Gerät, Datum)“ |
//! | gelöscht     | gleich             | openany: Papierkorb                   |
//! | gleich       | gelöscht           | Ordner: Papierkorb des Systems        |
//! | neu          | --                 | neu in openany (umbenannt: verschoben)|
//! | --           | neu                | neu im Ordner                         |
//!
//! Geschrieben wird nie halb: erst in eine Zwischendatei daneben, dann
//! umbenannt. Vorher sieht jeder Schritt nach, ob die Datei im Ordner noch so
//! aussieht wie beim Lesen; hat inzwischen jemand gespeichert, wartet sie auf
//! den naechsten Durchlauf.
//!
//! **Ein fehlender Ordner ist kein leerer** -- ist er nicht da (Stick ab,
//! umbenannt) oder nicht lesbar, wird nichts abgeglichen. Dasselbe gilt fuer
//! einen leeren ohne die Merkdatei [`MERKDATEI`]: So sieht die Stelle aus, an
//! der sonst ein Laufwerk haengt.
//!
//! **Ein Hindernis bei einer Datei haelt die anderen nicht auf.** Sie behaelt
//! ihren bisherigen Stand und kommt beim naechsten Durchlauf wieder dran.

use crate::{Datei, Ergebnis, Inhalte, Protokoll, Speicher, SpeicherFehler};
use rusqlite::params;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use unicode_normalization::UnicodeNormalization;

/// Liegt versteckt in jedem verbundenen Ordner und sagt: Das ist er wirklich.
const MERKDATEI: &str = ".openany-ordner";

/// Ein Ordner auf diesem Computer, verbunden mit einem Bereich.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ordnerpaar {
    pub id: i64,
    pub zone: String,
    /// Der Ordner in openany; `None` = oberste Ebene der Zone.
    pub wurzel: Option<String>,
    pub ordner: PathBuf,
}

/// Wie eine Datei oder ein Ordner beim letzten Mal aussah.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    pub relpfad: String,
    pub uuid: String,
    pub ist_ordner: bool,
    /// Leer bei Ordnern.
    pub abdruck: String,
    pub groesse: u64,
    pub mtime: i64,
}

/// Etwas im Ordner, wie es jetzt ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fund {
    pub relpfad: String,
    pub ist_ordner: bool,
    /// Bei Dateien: liegt im Inhaltsspeicher.
    pub abdruck: String,
    pub groesse: u64,
    pub mtime: i64,
}

/// Was [`scannen`] fand.
#[derive(Debug, Default)]
pub struct Scan {
    pub funde: Vec<Fund>,
    /// Gerade in Arbeit (eben geändert) oder nicht lesbar: in diesem
    /// Durchlauf unberührt, auch ihr Stand.
    pub beschaeftigt: BTreeSet<String>,
}

/// Was ein Durchlauf getan hat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bericht {
    /// In openany neu, geändert, verschoben oder in den Papierkorb.
    pub herein: usize,
    /// Im Ordner geschrieben, umbenannt oder weggeworfen.
    pub hinaus: usize,
    pub konflikte: usize,
    /// Neu angelegte Ordner in openany (für „auf diesem Gerät gewählt“).
    pub neue_ordner: Vec<(String, Option<String>)>,
    /// Inhalte, die hier fehlen und erst geholt werden müssen: (Abdruck, Größe).
    pub fehlt: Vec<(String, u64)>,
    /// Was sich im Ordner nicht schreiben, umbenennen oder lesen liess.
    pub fehler: Vec<String>,
}

impl Bericht {
    pub fn etwas_getan(&self) -> bool {
        self.herein + self.hinaus + self.konflikte > 0
    }
}

/// Was nie abgeglichen wird: Systemkram, halbe Downloads, Sperrdateien von
/// Office -- und alles Versteckte. Dazu `.openanyignore` im Ordner, ein Muster
/// je Zeile (`*` und `?`, mit `/` am Ende nur Ordner).
#[derive(Debug, Clone)]
pub struct Ausnahmen {
    muster: Vec<(regex::Regex, bool)>,
}

const IMMER: &[&str] = &[
    ".*",
    "~$*",
    "*.tmp",
    "*.part",
    "*.crdownload",
    "Thumbs.db",
    "desktop.ini",
    "*.openany-tmp",
];

impl Ausnahmen {
    pub fn lesen(ordner: &Path) -> Self {
        let eigene = std::fs::read_to_string(ordner.join(".openanyignore")).unwrap_or_default();
        Self::aus(eigene.lines())
    }

    fn aus<'a>(eigene: impl Iterator<Item = &'a str>) -> Self {
        let muster = IMMER
            .iter()
            .copied()
            .chain(eigene)
            .map(str::trim)
            .filter(|z| !z.is_empty() && !z.starts_with('#'))
            .filter_map(|z| {
                let nur_ordner = z.ends_with('/');
                let z = z.trim_end_matches('/');
                let mut r = String::from("(?i)^");
                for c in z.chars() {
                    match c {
                        '*' => r.push_str("[^/]*"),
                        '?' => r.push_str("[^/]"),
                        c => r.push_str(&regex::escape(&c.to_string())),
                    }
                }
                r.push('$');
                regex::Regex::new(&r).ok().map(|r| (r, nur_ordner))
            })
            .collect();
        Self { muster }
    }

    /// Fällt der Pfad (oder ein Ordner darüber) unter eine Ausnahme? Muster
    /// mit `/` gelten für den Pfad vom Ordner an, andere für jeden Namen.
    pub fn trifft(&self, relpfad: &str, ist_ordner: bool) -> bool {
        let teile: Vec<&str> = relpfad.split('/').collect();
        teile.iter().enumerate().any(|(i, name)| {
            let ordner_hier = i + 1 < teile.len() || ist_ordner;
            let bis_hier = teile[..=i].join("/");
            self.muster.iter().any(|(r, nur_ordner)| {
                (!nur_ordner || ordner_hier)
                    && (r.is_match(name) || (r.as_str().contains('/') && r.is_match(&bis_hier)))
            })
        })
    }
}

fn mtime_ms(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64)
}

/// Eine Datei aus dem Ordner in den Inhaltsspeicher -- als Klon, wo es geht.
fn einlesen(pfad: &Path, inhalte: &Inhalte) -> std::io::Result<(String, u64)> {
    let zwischen = inhalte.zwischenpfad()?;
    if let Err(e) = reflink_copy::reflink_or_copy(pfad, &zwischen) {
        let _ = std::fs::remove_file(&zwischen);
        return Err(e);
    }
    inhalte.uebernehmen(&zwischen)
}

/// Den Ordner lesen. Dateien, die seit dem letzten Mal gleich groß und gleich
/// alt sind, werden nicht neu gelesen. Was jünger als `ruhe` ist, schreibt
/// womöglich gerade jemand -- es wartet bis zum nächsten Durchlauf.
pub fn scannen(
    paar: &Ordnerpaar,
    stand: &[Stand],
    inhalte: &Inhalte,
    ruhe: Duration,
) -> Ergebnis<Scan> {
    if !paar.ordner.is_dir() {
        return Err(SpeicherFehler::OrdnerFehlt(
            paar.ordner.to_string_lossy().to_string(),
        ));
    }
    let ausnahmen = Ausnahmen::lesen(&paar.ordner);
    let bekannt: HashMap<&str, &Stand> = stand.iter().map(|s| (s.relpfad.as_str(), s)).collect();
    let grenze = SystemTime::now()
        .checked_sub(ruhe)
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(i64::MAX, |d| d.as_millis() as i64);

    let mut scan = Scan::default();
    let mut offen = vec![(paar.ordner.clone(), String::new())];
    let fehlt = || SpeicherFehler::OrdnerFehlt(paar.ordner.to_string_lossy().to_string());
    while let Some((dir, rel)) = offen.pop() {
        // Nicht lesbar heisst nicht leer: Sonst gaelte alles darin als
        // geloescht.
        let Ok(eintraege) =
            std::fs::read_dir(&dir).and_then(|e| e.collect::<std::io::Result<Vec<_>>>())
        else {
            if rel.is_empty() {
                return Err(fehlt());
            }
            scan.beschaeftigt.insert(rel);
            continue;
        };
        for e in eintraege {
            let name = e.file_name().to_string_lossy().to_string();
            // iCloud hat den Inhalt ausgelagert; die Datei selbst gibt es noch.
            if let Some(n) = name
                .strip_prefix('.')
                .and_then(|n| n.strip_suffix(".icloud"))
            {
                scan.beschaeftigt.insert(if rel.is_empty() {
                    n.to_string()
                } else {
                    format!("{rel}/{n}")
                });
                continue;
            }
            let relpfad = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            // Verknüpfungen nicht folgen: eine auf einen Elternordner liefe
            // im Kreis.
            let meta = match std::fs::symlink_metadata(e.path()) {
                Ok(m) => m,
                Err(f) => {
                    if f.kind() != std::io::ErrorKind::NotFound {
                        scan.beschaeftigt.insert(relpfad);
                    }
                    continue;
                }
            };
            if meta.is_dir() {
                if ausnahmen.trifft(&relpfad, true) {
                    continue;
                }
                scan.funde.push(Fund {
                    relpfad: relpfad.clone(),
                    ist_ordner: true,
                    abdruck: String::new(),
                    groesse: 0,
                    mtime: 0,
                });
                offen.push((e.path(), relpfad));
            } else if meta.is_file() {
                if ausnahmen.trifft(&relpfad, false) {
                    continue;
                }
                let (groesse, mtime) = (meta.len(), mtime_ms(&meta));
                if mtime > grenze {
                    scan.beschaeftigt.insert(relpfad);
                    continue;
                }
                let abdruck = match bekannt.get(relpfad.as_str()) {
                    Some(s) if !s.ist_ordner && s.groesse == groesse && s.mtime == mtime => {
                        s.abdruck.clone()
                    }
                    _ => match einlesen(&e.path(), inhalte) {
                        Ok((a, _)) => a,
                        Err(_) => {
                            scan.beschaeftigt.insert(relpfad);
                            continue;
                        }
                    },
                };
                scan.funde.push(Fund {
                    relpfad,
                    ist_ordner: false,
                    abdruck,
                    groesse,
                    mtime,
                });
            } else if bekannt.contains_key(relpfad.as_str()) {
                scan.beschaeftigt.insert(relpfad);
            }
        }
    }
    if !stand.is_empty()
        && scan.funde.is_empty()
        && scan.beschaeftigt.is_empty()
        && !paar.ordner.join(MERKDATEI).exists()
    {
        return Err(fehlt());
    }
    Ok(scan)
}

/// Ist der Ordner gerade nicht zu gebrauchen: fort, nicht lesbar, oder leer,
/// obwohl er es nicht sein sollte (siehe [`MERKDATEI`])?
pub fn ordner_fehlt(paar: &Ordnerpaar, stand: &[Stand]) -> bool {
    match std::fs::read_dir(&paar.ordner) {
        Ok(mut e) => !stand.is_empty() && e.next().is_none(),
        Err(_) => true,
    }
}

/// Unter welchem Schluessel zwei Pfade derselbe sind.
///
/// Ein „ü“ gibt es in Unicode als ein Zeichen und als „u“ mit Punkten; der
/// Mac schreibt oft das zweite, Android und Windows das erste. Fuer Menschen
/// (und fuer das Dateisystem des Macs) ist es derselbe Name. Unter macOS und
/// Windows zaehlt auch Gross/klein nicht.
fn schluessel(relpfad: &str) -> String {
    let n: String = relpfad.nfc().collect();
    if cfg!(any(target_os = "macos", windows)) {
        n.to_lowercase()
    } else {
        n
    }
}

fn mit_nummer(name: &str, n: usize) -> String {
    match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => format!("{s} ({n}).{e}"),
        _ => format!("{name} ({n})"),
    }
}

/// `Rechnung.pdf` → `Rechnung (Konflikt, Mac, 2026-11-10 21-30).pdf`
pub fn konfliktname(name: &str, geraet: &str, jetzt: chrono::DateTime<chrono::Local>) -> String {
    let zusatz = format!("(Konflikt, {geraet}, {})", jetzt.format("%Y-%m-%d %H-%M"));
    match name.rsplit_once('.') {
        Some((stamm, endung)) if !stamm.is_empty() => format!("{stamm} {zusatz}.{endung}"),
        _ => format!("{name} {zusatz}"),
    }
}

fn eltern_von(relpfad: &str) -> &str {
    relpfad.rsplit_once('/').map_or("", |(e, _)| e)
}

fn name_von(relpfad: &str) -> &str {
    relpfad.rsplit_once('/').map_or(relpfad, |(_, n)| n)
}

/// Der Name einer Datei oder eines Ordners aus openany als EIN Stück eines
/// Pfads im Ordner.
///
/// Namen kommen auch über den Abgleich, von einem anderen Gerät -- geprüft
/// hat sie dort niemand für dieses Dateisystem. Ein Name mit Pfadtrenner,
/// `..` oder (unter Windows) einem Laufwerk schriebe sonst außerhalb des
/// verbundenen Ordners. Trenner werden zu `_`, `.` und `..` bekommen einen
/// Strich davor; alles andere bleibt, wie es ist.
fn pfadteil(name: &str) -> String {
    pfadteil_fuer(name, cfg!(windows))
}

fn pfadteil_fuer(name: &str, windows: bool) -> String {
    let teil: String = name
        .chars()
        .map(|c| match c {
            '/' | '\0' => '_',
            '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*' if windows => '_',
            c if windows && c.is_control() => '_',
            c => c,
        })
        .collect();
    // Windows schneidet Punkte und Leerzeichen am Ende ab und haelt ein paar
    // Namen fuer Geraete.
    let teil = if windows && !matches!(teil.as_str(), "" | "." | "..") {
        let kurz = teil.trim_end_matches(['.', ' ']);
        let stamm = kurz.split('.').next().unwrap_or("").to_ascii_uppercase();
        let geraet = matches!(stamm.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stamm.len() == 4
                && (stamm.starts_with("COM") || stamm.starts_with("LPT"))
                && stamm.ends_with(|c: char| c.is_ascii_digit()));
        if geraet {
            format!("_{kurz}")
        } else {
            kurz.to_string()
        }
    } else {
        teil
    };
    match teil.as_str() {
        "" => "_".into(),
        "." | ".." => format!("_{teil}"),
        _ => teil,
    }
}

/// Ein Durchlauf unter der Sperre: hält Ordner und openany gleich.
struct Lauf<'a> {
    speicher: &'a Speicher,
    paar: &'a Ordnerpaar,
    inhalte: &'a Inhalte,
    wegwerfen: &'a dyn Fn(&Path) -> std::io::Result<()>,
    mime: &'a dyn Fn(&str) -> String,
    geraet: &'a str,
    bericht: Bericht,
    /// relpfad → uuid der Ordner in openany.
    ordner: HashMap<String, Option<String>>,
    neu_stand: BTreeMap<String, Stand>,
    /// Die Dateien im Ordner, wie sie beim Lesen waren -- und wie dieser
    /// Durchlauf sie seither selbst veraendert hat: Groesse und Zeit.
    platte: HashMap<String, (u64, i64)>,
    /// Umbenennungen, deren Ziel noch belegt war.
    nachholen: Vec<(String, String)>,
}

/// Was unter diesem Pfad liegt; `None`: nichts. Was keine Datei ist, gleicht
/// nie einer gelesenen.
fn jetzt_dort(pfad: &Path) -> std::io::Result<Option<(u64, i64)>> {
    match std::fs::symlink_metadata(pfad) {
        Ok(m) if m.is_file() => Ok(Some((m.len(), mtime_ms(&m)))),
        Ok(_) => Ok(Some((0, i64::MIN))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl Lauf<'_> {
    /// Liegt im Ordner noch, was beim Lesen dort lag (oder nichts)?
    fn wie_gelesen(&self, relpfad: &str) -> std::io::Result<bool> {
        Ok(jetzt_dort(&self.ziel(relpfad))? == self.platte.get(relpfad).copied())
    }

    /// Geschrieben oder umbenannt: So liegt es jetzt dort.
    fn platte_neu(&mut self, relpfad: &str) -> (u64, i64) {
        let da = jetzt_dort(&self.ziel(relpfad))
            .ok()
            .flatten()
            .unwrap_or((0, 0));
        self.platte.insert(relpfad.to_string(), da);
        da
    }

    /// Ein Hindernis im Dateisystem vermerken statt abzubrechen. `false`: Der
    /// Schritt gelang nicht.
    fn nachsichtig(&mut self, relpfad: &str, e: Ergebnis<bool>) -> Ergebnis<bool> {
        match e {
            Err(SpeicherFehler::Datei(f)) => {
                self.bericht.fehler.push(format!("{relpfad}: {f}"));
                Ok(false)
            }
            e => e,
        }
    }

    fn ziel(&self, relpfad: &str) -> PathBuf {
        relpfad
            .split('/')
            .fold(self.paar.ordner.clone(), |p, t| p.join(t))
    }

    /// Den Ordner in openany für diesen Pfad -- angelegt, wo er fehlt.
    fn app_ordner(&mut self, relpfad: &str) -> Ergebnis<Option<String>> {
        if let Some(u) = self.ordner.get(relpfad) {
            return Ok(u.clone());
        }
        let eltern = self.app_ordner(eltern_von(relpfad))?;
        let name = name_von(relpfad);
        let vorhanden = self
            .speicher
            .dateien_im_ordner(&self.paar.zone, eltern.as_deref())?
            .into_iter()
            .find(|d| d.ist_ordner && schluessel(&d.name) == schluessel(name));
        let uuid = match vorhanden {
            Some(d) => d.uuid,
            None => {
                let uuid = uuid::Uuid::new_v4().to_string();
                self.speicher.datei_schreiben(
                    &Datei {
                        uuid: uuid.clone(),
                        zone: self.paar.zone.clone(),
                        ist_ordner: true,
                        eltern: eltern.clone(),
                        name: name.to_string(),
                        ..Default::default()
                    },
                    Protokoll::Merken,
                )?;
                self.bericht.herein += 1;
                self.bericht.neue_ordner.push((uuid.clone(), eltern));
                uuid
            }
        };
        self.ordner.insert(relpfad.to_string(), Some(uuid.clone()));
        self.neu_stand.insert(
            relpfad.to_string(),
            Stand {
                relpfad: relpfad.to_string(),
                uuid: uuid.clone(),
                ist_ordner: true,
                abdruck: String::new(),
                groesse: 0,
                mtime: 0,
            },
        );
        Ok(Some(uuid))
    }

    /// Ein freier Name in openany neben `relpfad`; `ausser` darf ihn haben.
    fn freier_name(
        &self,
        eltern: Option<&str>,
        name: &str,
        ausser: Option<&str>,
    ) -> Ergebnis<String> {
        let mut kandidat = name.to_string();
        let mut n = 2;
        while self
            .speicher
            .dateiname_vergeben(&self.paar.zone, eltern, &kandidat, ausser)?
        {
            kandidat = mit_nummer(name, n);
            n += 1;
        }
        Ok(kandidat)
    }

    /// Eine Datei aus dem Ordner neu in openany.
    fn neu_herein(&mut self, f: &Fund) -> Ergebnis<String> {
        let eltern = self.app_ordner(eltern_von(&f.relpfad))?;
        let name = name_von(&f.relpfad);
        let uuid = uuid::Uuid::new_v4().to_string();
        self.speicher.datei_schreiben(
            &Datei {
                uuid: uuid.clone(),
                zone: self.paar.zone.clone(),
                eltern,
                name: name.to_string(),
                groesse: f.groesse,
                mime: (self.mime)(name),
                abdruck: Some(f.abdruck.clone()),
                ..Default::default()
            },
            Protokoll::Merken,
        )?;
        self.bericht.herein += 1;
        self.merken(f, &uuid);
        Ok(uuid)
    }

    fn merken(&mut self, f: &Fund, uuid: &str) {
        self.neu_stand.insert(
            f.relpfad.clone(),
            Stand {
                relpfad: f.relpfad.clone(),
                uuid: uuid.to_string(),
                ist_ordner: false,
                abdruck: f.abdruck.clone(),
                groesse: f.groesse,
                mtime: f.mtime,
            },
        );
    }

    /// Den Inhalt einer Datei aus openany in den Ordner schreiben -- erst
    /// daneben, dann umbenannt. `false`: noch nicht -- der Inhalt fehlt hier
    /// (dann steht er im Bericht), oder am Ziel liegt etwas anderes. Nur mit
    /// `ersetzen` darf dort die gelesene Fassung derselben Datei liegen.
    fn hinaus(&mut self, d: &Datei, relpfad: &str, ersetzen: bool) -> Ergebnis<bool> {
        if !ersetzen && self.platte.contains_key(relpfad) {
            return Ok(false);
        }
        let abdruck = d.abdruck.clone().unwrap_or_default();
        let quelle = self.inhalte.pfad(&abdruck).filter(|p| p.is_file());
        let Some(quelle) = quelle else {
            self.bericht.fehlt.push((abdruck, d.groesse));
            return Ok(false);
        };
        let ziel = self.ziel(relpfad);
        let dir = ziel.parent().expect("below the folder").to_path_buf();
        std::fs::create_dir_all(&dir)?;
        // Kurz und ohne den Namen der Datei: Der darf so lang sein, wie das
        // Dateisystem es erlaubt.
        let zwischen = dir.join(format!(".{}.openany-tmp", uuid::Uuid::new_v4().simple()));
        let geschrieben = reflink_copy::reflink_or_copy(&quelle, &zwischen)
            .map(|_| ())
            .and_then(|()| {
                // Unmittelbar vor dem Umbenennen: Das Schreiben kann gedauert haben.
                if !self.wie_gelesen(relpfad)? {
                    std::fs::remove_file(&zwischen)?;
                    return Ok(false);
                }
                std::fs::rename(&zwischen, &ziel).map(|()| true)
            });
        match geschrieben {
            Ok(true) => {}
            Ok(false) => return Ok(false),
            Err(e) => {
                let _ = std::fs::remove_file(&zwischen);
                return Err(e.into());
            }
        }
        let (groesse, mtime) = self.platte_neu(relpfad);
        self.bericht.hinaus += 1;
        self.neu_stand.insert(
            relpfad.to_string(),
            Stand {
                relpfad: relpfad.to_string(),
                uuid: d.uuid.clone(),
                ist_ordner: false,
                abdruck,
                groesse,
                mtime,
            },
        );
        Ok(true)
    }

    /// Im Ordner umbenennen. `false`: noch nicht -- am Ziel liegt etwas, oder
    /// die Datei hat sich eben veraendert.
    fn umbenennen(&mut self, von: &str, nach: &str) -> Ergebnis<bool> {
        let ziel = self.ziel(nach);
        let selbst = schluessel(von) == schluessel(nach);
        if !self.wie_gelesen(von)? || (!selbst && jetzt_dort(&ziel)?.is_some()) {
            return Ok(false);
        }
        std::fs::create_dir_all(ziel.parent().expect("below the folder"))?;
        std::fs::rename(self.ziel(von), &ziel)?;
        self.platte.remove(von);
        self.platte_neu(nach);
        self.bericht.hinaus += 1;
        Ok(true)
    }

    /// Im Ordner in den Papierkorb des Systems.
    fn weg(&mut self, relpfad: &str) -> Ergebnis<bool> {
        if !self.wie_gelesen(relpfad)? {
            return Ok(false);
        }
        (self.wegwerfen)(&self.ziel(relpfad))?;
        self.platte.remove(relpfad);
        self.bericht.hinaus += 1;
        Ok(true)
    }

    /// Die Fassung aus dem Ordner als Konfliktkopie: im Ordner umbenannt und
    /// als eigene Datei in openany.
    fn konflikt(&mut self, f: &Fund) -> Ergebnis<bool> {
        let name = pfadteil(&konfliktname(
            name_von(&f.relpfad),
            self.geraet,
            chrono::Local::now(),
        ));
        let eltern = eltern_von(&f.relpfad);
        let eltern_uuid = self.app_ordner(eltern)?;
        let name = self.freier_name(eltern_uuid.as_deref(), &name, None)?;
        let neu = if eltern.is_empty() {
            name
        } else {
            format!("{eltern}/{name}")
        };
        if !self.umbenennen(&f.relpfad, &neu)? {
            return Ok(false);
        }
        let mtime = self.platte[&neu].1;
        self.neu_herein(&Fund {
            relpfad: neu,
            mtime,
            ..f.clone()
        })?;
        self.bericht.konflikte += 1;
        Ok(true)
    }

    /// Im Ordner und in openany derselbe Inhalt: merken -- und die Datei im
    /// Ordner nachziehen, wenn sie in openany woanders liegt.
    fn gleichauf(&mut self, d: &Fund, a: &Datei, r: &str) -> Ergebnis<()> {
        if r != d.relpfad {
            let e = self.umbenennen(&d.relpfad, r);
            if self.nachsichtig(r, e)? {
                let mtime = self.platte[r].1;
                self.merken(
                    &Fund {
                        relpfad: r.to_string(),
                        mtime,
                        ..d.clone()
                    },
                    &a.uuid,
                );
                return Ok(());
            }
        }
        self.merken(d, &a.uuid);
        if r != d.relpfad {
            self.nachholen.push((d.relpfad.clone(), r.to_string()));
        }
        Ok(())
    }

    /// Umbenennen, was vorhin nicht ging, weil am Ziel noch die Datei lag, die
    /// selbst erst umziehen musste. Tauschen zwei ihre Namen, bleiben im
    /// Ordner die alten; der Inhalt gleicht sich trotzdem ab.
    fn nachholen(&mut self) -> Ergebnis<()> {
        loop {
            let offen = std::mem::take(&mut self.nachholen);
            let vorher = offen.len();
            for (von, nach) in offen {
                let e = self.umbenennen(&von, &nach);
                if !self.nachsichtig(&nach, e)? {
                    self.nachholen.push((von, nach));
                } else if let Some(mut s) = self.neu_stand.remove(&von) {
                    s.mtime = self.platte[&nach].1;
                    s.relpfad = nach.clone();
                    self.neu_stand.insert(nach, s);
                }
            }
            if self.nachholen.is_empty() || self.nachholen.len() == vorher {
                return Ok(());
            }
        }
    }

    /// Einen leeren Ordner entfernen. Was das System selbst hineinlegt, zaehlt
    /// nicht als Inhalt.
    fn ordner_weg(&self, relpfad: &str) -> bool {
        const NEBENSACHEN: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];
        let dir = self.ziel(relpfad);
        let Ok(Ok(namen)) = std::fs::read_dir(&dir).map(|e| {
            e.map(|e| Ok(e?.file_name()))
                .collect::<std::io::Result<Vec<_>>>()
        }) else {
            return false;
        };
        if !namen.iter().all(|n| NEBENSACHEN.iter().any(|x| n == x)) {
            return false;
        }
        for n in namen {
            let _ = std::fs::remove_file(dir.join(n));
        }
        std::fs::remove_dir(dir).is_ok()
    }

    /// Eine Datei, die beim letzten Mal auf beiden Seiten gleich war und es
    /// im Ordner noch gibt. `false`: Es bleibt beim bisherigen Stand.
    fn bekannte(&mut self, s: &Stand, d: &Fund, a: Option<(&str, &Datei)>) -> Ergebnis<bool> {
        let disk_neu = d.abdruck != s.abdruck;
        let Some((r, a)) = a else {
            if disk_neu {
                self.neu_herein(d)?;
                return Ok(true);
            }
            return self.weg(&s.relpfad);
        };
        if a.abdruck.as_deref() == Some(d.abdruck.as_str()) {
            self.gleichauf(d, a, r)?;
            return Ok(true);
        }
        let app_neu = a.abdruck.as_deref() != Some(s.abdruck.as_str());
        if disk_neu && app_neu {
            return Ok(self.konflikt(d)? && self.hinaus(a, r, false)?);
        }
        if disk_neu {
            let mut neu = a.clone();
            neu.abdruck = Some(d.abdruck.clone());
            neu.groesse = d.groesse;
            neu.geaendert_at = String::new();
            self.speicher.datei_schreiben(&neu, Protokoll::Merken)?;
            self.bericht.herein += 1;
            self.gleichauf(d, a, r)?;
            return Ok(true);
        }
        if !self.hinaus(a, &s.relpfad, true)? {
            return Ok(false);
        }
        let (groesse, mtime) = self.platte[&s.relpfad];
        let jetzt = Fund {
            abdruck: a.abdruck.clone().unwrap_or_default(),
            groesse,
            mtime,
            ..d.clone()
        };
        self.gleichauf(&jetzt, a, r)?;
        Ok(true)
    }
}

impl Speicher {
    pub fn dateiordner(&self) -> Ergebnis<Vec<Ordnerpaar>> {
        let db = self.db();
        let mut abfrage =
            db.prepare("SELECT id, zone, wurzel, ordner FROM dateiordner ORDER BY id")?;
        let liste = abfrage
            .query_map([], |z| {
                Ok(Ordnerpaar {
                    id: z.get(0)?,
                    zone: z.get(1)?,
                    wurzel: z.get(2)?,
                    ordner: PathBuf::from(z.get::<_, String>(3)?),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(liste)
    }

    /// Verbinden. `None`, wenn derselbe Bereich oder ein Ordner darüber oder
    /// darunter schon verbunden ist -- zwei Spiegel über denselben Dateien
    /// schrieben sich gegenseitig um.
    pub fn dateiordner_verbinden(
        &self,
        zone: &str,
        wurzel: Option<&str>,
        ordner: &Path,
    ) -> Ergebnis<Option<i64>> {
        for p in self.dateiordner()? {
            let gleicher_bereich = p.zone == zone && p.wurzel.as_deref() == wurzel;
            if gleicher_bereich || p.ordner.starts_with(ordner) || ordner.starts_with(&p.ordner) {
                return Ok(None);
            }
        }
        self.db().execute(
            "INSERT INTO dateiordner (zone, wurzel, ordner, verbunden_at) VALUES (?1, ?2, ?3, ?4)",
            params![
                zone,
                wurzel,
                ordner.to_string_lossy(),
                chrono::Utc::now().to_rfc3339()
            ],
        )?;
        Ok(Some(self.db().last_insert_rowid()))
    }

    /// Trennen. Dateien bleiben, wo sie sind -- im Ordner und in openany.
    pub fn dateiordner_trennen(&self, id: i64) -> Ergebnis<()> {
        if let Some(p) = self.dateiordner()?.into_iter().find(|p| p.id == id) {
            let _ = std::fs::remove_file(p.ordner.join(MERKDATEI));
        }
        self.db()
            .execute("DELETE FROM dateiordner WHERE id = ?1", params![id])?;
        self.db()
            .execute("DELETE FROM dateiordner_stand WHERE paar = ?1", params![id])?;
        Ok(())
    }

    pub fn dateiordner_stand(&self, paar: i64) -> Ergebnis<Vec<Stand>> {
        let db = self.db();
        let mut abfrage = db.prepare(
            "SELECT relpfad, uuid, ist_ordner, abdruck, groesse, mtime
             FROM dateiordner_stand WHERE paar = ?1",
        )?;
        let liste = abfrage
            .query_map(params![paar], |z| {
                Ok(Stand {
                    relpfad: z.get(0)?,
                    uuid: z.get(1)?,
                    ist_ordner: z.get::<_, i64>(2)? != 0,
                    abdruck: z.get(3)?,
                    groesse: z.get::<_, i64>(4)?.max(0) as u64,
                    mtime: z.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(liste)
    }

    /// Was in openany im Bereich liegt, nach dem Pfad, den es im Ordner hat
    /// -- ohne Papierkorb und ohne, was unter eine Ausnahme fällt.
    ///
    /// Liegt es dort schon in anderer Schreibweise ([`schluessel`]), gilt die
    /// des Ordners. Nur Gross/klein einer bekannten Datei nicht: Das hat
    /// jemand in openany umbenannt, und der Ordner zieht nach. Tragen zwei
    /// Dateien denselben Namen (auf zwei Geraeten angelegt), bekommt die
    /// zweite im Ordner eine Nummer.
    fn bereich(
        &self,
        paar: &Ordnerpaar,
        ausnahmen: &Ausnahmen,
        stand: &[Stand],
        funde: &[Fund],
    ) -> Ergebnis<BTreeMap<String, Datei>> {
        let vorher: HashMap<&str, &str> = stand
            .iter()
            .map(|s| (s.uuid.as_str(), s.relpfad.as_str()))
            .collect();
        let genau: BTreeSet<&str> = funde.iter().map(|f| f.relpfad.as_str()).collect();
        let aehnlich: HashMap<String, &str> = funde
            .iter()
            .map(|f| (schluessel(&f.relpfad), f.relpfad.as_str()))
            .collect();
        let im_ordner = |pfad: String, d: &Datei| -> String {
            if genau.contains(pfad.as_str()) {
                return pfad;
            }
            match aehnlich.get(&schluessel(&pfad)) {
                Some(da)
                    if d.ist_ordner
                        || !vorher.contains_key(d.uuid.as_str())
                        || pfad.nfc().eq(da.nfc()) =>
                {
                    da.to_string()
                }
                _ => pfad,
            }
        };

        let mut alle = BTreeMap::new();
        // Je Pfad alle Ordner, die dort liegen: Zwei gleichen Namens sind im
        // Ordner einer.
        let mut offen = BTreeMap::from([(String::new(), vec![paar.wurzel.clone()])]);
        while let Some((rel, eltern)) = offen.pop_first() {
            let unter = |teil: &str| {
                if rel.is_empty() {
                    teil.to_string()
                } else {
                    format!("{rel}/{teil}")
                }
            };
            let mut inhalt = Vec::new();
            for e in &eltern {
                inhalt.extend(self.dateien_im_ordner(&paar.zone, e.as_deref())?);
            }
            let mut hier: Vec<(String, Datei)> = inhalt
                .into_iter()
                .map(|d| (im_ordner(unter(&pfadteil(&d.name)), &d), d))
                .filter(|(r, d)| !ausnahmen.trifft(r, d.ist_ordner))
                .collect();
            // Den Namen behaelt, wer ihn im Ordner schon hat.
            hier.sort_by_key(|(r, d)| {
                (
                    !d.ist_ordner,
                    vorher.get(d.uuid.as_str()) != Some(&r.as_str()),
                    d.uuid.clone(),
                )
            });
            let namen: BTreeSet<String> = hier.iter().map(|(r, _)| schluessel(r)).collect();
            let mut vergeben: BTreeSet<String> = BTreeSet::new();
            for (mut r, d) in hier {
                if d.ist_ordner {
                    offen
                        .entry(r.clone())
                        .or_default()
                        .push(Some(d.uuid.clone()));
                    vergeben.insert(schluessel(&r));
                    alle.entry(r).or_insert(d);
                    continue;
                }
                if vergeben.contains(&schluessel(&r)) {
                    let name = name_von(&r).to_string();
                    let mut n = 2;
                    r = loop {
                        let k = unter(&mit_nummer(&name, n));
                        let s = schluessel(&k);
                        if !namen.contains(&s) && !vergeben.contains(&s) {
                            break im_ordner(k, &d);
                        }
                        n += 1;
                    };
                }
                vergeben.insert(schluessel(&r));
                alle.insert(r, d);
            }
        }
        Ok(alle)
    }

    /// Ordner und openany gleichziehen, nach dem, was [`scannen`] fand.
    ///
    /// `wegwerfen` legt eine Datei im Ordner in den Papierkorb des Systems,
    /// `mime` nennt den Typ zu einem Dateinamen, `geraet` steht in
    /// Konfliktkopien.
    pub fn dateiordner_abgleichen(
        &self,
        paar: &Ordnerpaar,
        scan: &Scan,
        inhalte: &Inhalte,
        wegwerfen: &dyn Fn(&Path) -> std::io::Result<()>,
        mime: &dyn Fn(&str) -> String,
        geraet: &str,
    ) -> Ergebnis<Bericht> {
        if !paar.ordner.is_dir() {
            return Err(SpeicherFehler::OrdnerFehlt(
                paar.ordner.to_string_lossy().to_string(),
            ));
        }
        if let Some(w) = paar.wurzel.as_deref() {
            if !self
                .datei(w)?
                .is_some_and(|d| d.ist_ordner && d.papierkorb_at.is_none())
            {
                return Err(SpeicherFehler::OrdnerFehlt(w.to_string()));
            }
        }
        let ausnahmen = Ausnahmen::lesen(&paar.ordner);
        let stand = self.dateiordner_stand(paar.id)?;
        let app = self.bereich(paar, &ausnahmen, &stand, &scan.funde)?;
        let app_uuid: HashMap<&str, (&str, &Datei)> = app
            .iter()
            .map(|(r, d)| (d.uuid.as_str(), (r.as_str(), d)))
            .collect();
        let disk: BTreeMap<&str, &Fund> =
            scan.funde.iter().map(|f| (f.relpfad.as_str(), f)).collect();

        let mut lauf = Lauf {
            speicher: self,
            paar,
            inhalte,
            wegwerfen,
            mime,
            geraet,
            bericht: Bericht::default(),
            ordner: HashMap::from([(String::new(), paar.wurzel.clone())]),
            neu_stand: BTreeMap::new(),
            platte: scan
                .funde
                .iter()
                .filter(|f| !f.ist_ordner)
                .map(|f| (f.relpfad.clone(), (f.groesse, f.mtime)))
                .collect(),
            nachholen: Vec::new(),
        };
        for (r, d) in &app {
            if d.ist_ordner {
                lauf.ordner.insert(r.clone(), Some(d.uuid.clone()));
            }
        }
        // Was dieser Durchlauf schon erledigt hat -- auf beiden Seiten.
        let mut disk_erledigt: BTreeSet<String> = BTreeSet::new();
        let mut app_erledigt: BTreeSet<String> = BTreeSet::new();
        let mut schon_dort: BTreeSet<String> = BTreeSet::new();
        // Im Ordner verschwunden, in openany unverändert: vielleicht nur
        // umbenannt (dann taucht der Abdruck anderswo neu auf).
        let mut verschwunden: Vec<&Stand> = Vec::new();

        let beschaeftigt = |r: &str| {
            scan.beschaeftigt
                .iter()
                .any(|b| r == b || r.starts_with(&format!("{b}/")))
        };

        // 0. Neu im Ordner, aber am Pfad liegt in openany eine bekannte Datei,
        // die eben dorthin umbenannt wurde: die neue zuerst als Konfliktkopie
        // beiseite, sonst überschriebe das Umbenennen sie.
        let im_stand: BTreeSet<&str> = stand.iter().map(|s| s.relpfad.as_str()).collect();
        let bekannte: BTreeSet<&str> = stand.iter().map(|s| s.uuid.as_str()).collect();
        for f in scan.funde.iter().filter(|f| !f.ist_ordner) {
            if im_stand.contains(f.relpfad.as_str()) || beschaeftigt(&f.relpfad) {
                continue;
            }
            if let Some(a) = app.get(&f.relpfad) {
                if !a.ist_ordner && bekannte.contains(a.uuid.as_str()) {
                    disk_erledigt.insert(f.relpfad.clone());
                    if a.abdruck.as_deref() == Some(f.abdruck.as_str()) {
                        // Auf beiden Seiten dorthin umbenannt.
                        lauf.merken(f, &a.uuid);
                        schon_dort.insert(a.uuid.clone());
                    } else {
                        let e = lauf.konflikt(f);
                        lauf.nachsichtig(&f.relpfad, e)?;
                    }
                }
            }
        }

        // 1. Dateien, die beim letzten Mal auf beiden Seiten gleich waren.
        for s in stand.iter().filter(|s| !s.ist_ordner) {
            if schon_dort.contains(&s.uuid) {
                app_erledigt.insert(s.uuid.clone());
                // Dort inzwischen veraendert? Dann ist es eine neue Datei.
                if !beschaeftigt(&s.relpfad)
                    && disk
                        .get(s.relpfad.as_str())
                        .is_some_and(|f| f.abdruck == s.abdruck)
                {
                    disk_erledigt.insert(s.relpfad.clone());
                    let e = lauf.weg(&s.relpfad);
                    lauf.nachsichtig(&s.relpfad, e)?;
                }
                continue;
            }
            if beschaeftigt(&s.relpfad) {
                lauf.neu_stand.insert(s.relpfad.clone(), s.clone());
                disk_erledigt.insert(s.relpfad.clone());
                app_erledigt.insert(s.uuid.clone());
                continue;
            }
            let a = app_uuid.get(s.uuid.as_str()).copied();
            if a.is_some() {
                app_erledigt.insert(s.uuid.clone());
            }
            let e = match (disk.get(s.relpfad.as_str()).copied(), a) {
                (None, None) => continue,
                (None, Some((r, a))) => {
                    if a.abdruck.as_deref() == Some(s.abdruck.as_str()) {
                        verschwunden.push(s);
                        continue;
                    }
                    lauf.hinaus(a, r, false)
                }
                (Some(d), a) => {
                    disk_erledigt.insert(s.relpfad.clone());
                    lauf.bekannte(s, d, a)
                }
            };
            if !lauf.nachsichtig(&s.relpfad, e)? {
                lauf.neu_stand
                    .entry(s.relpfad.clone())
                    .or_insert_with(|| s.clone());
            }
        }

        lauf.nachholen()?;

        // 2. Neu im Ordner.
        for f in scan.funde.iter().filter(|f| !f.ist_ordner) {
            if disk_erledigt.contains(&f.relpfad) {
                continue;
            }
            // Am selben Pfad liegt in openany schon eine Datei, die der Spiegel
            // noch nicht kennt (erstes Verbinden).
            if let Some(a) = app.get(&f.relpfad).filter(|a| !a.ist_ordner) {
                if !app_erledigt.contains(&a.uuid) {
                    app_erledigt.insert(a.uuid.clone());
                    if a.abdruck.as_deref() == Some(f.abdruck.as_str()) {
                        lauf.merken(f, &a.uuid);
                    } else {
                        let e = lauf
                            .konflikt(f)
                            .and_then(|ok| Ok(ok && lauf.hinaus(a, &f.relpfad, false)?));
                        lauf.nachsichtig(&f.relpfad, e)?;
                    }
                    continue;
                }
            }
            // Umbenannt oder verschoben: derselbe Inhalt verschwand anderswo.
            if let Some(i) = verschwunden.iter().position(|s| s.abdruck == f.abdruck) {
                let s = verschwunden.remove(i);
                let (_, a) = app_uuid[s.uuid.as_str()];
                let mut neu = a.clone();
                neu.eltern = lauf.app_ordner(eltern_von(&f.relpfad))?;
                neu.name =
                    lauf.freier_name(neu.eltern.as_deref(), name_von(&f.relpfad), Some(&a.uuid))?;
                neu.geaendert_at = String::new();
                self.datei_schreiben(&neu, Protokoll::Merken)?;
                lauf.bericht.herein += 1;
                lauf.merken(f, &a.uuid);
                continue;
            }
            lauf.neu_herein(f)?;
        }

        // 3. Im Ordner gelöscht, in openany unverändert: Papierkorb.
        for s in verschwunden {
            // Seit dem Lesen wieder da: beim nächsten Durchlauf ansehen.
            if !matches!(jetzt_dort(&lauf.ziel(&s.relpfad)), Ok(None)) {
                lauf.neu_stand.insert(s.relpfad.clone(), s.clone());
                continue;
            }
            if self.datei_papierkorb(&s.uuid, Protokoll::Merken)? {
                lauf.bericht.herein += 1;
            }
        }

        // 4. Neu in openany: hinaus.
        for (r, a) in &app {
            if a.ist_ordner || app_erledigt.contains(&a.uuid) || beschaeftigt(r) {
                continue;
            }
            let e = lauf.hinaus(a, r, false);
            lauf.nachsichtig(r, e)?;
        }

        // 5. Ordner, die tiefsten zuerst. In openany geloescht oder umbenannt:
        // Ihr Inhalt ist oben schon weg oder umgezogen, der leere Ordner geht.
        // Im Ordner geloescht: in openany in den Papierkorb, wenn nichts mehr
        // darin liegt. Danach kommen neue herein und hinaus.
        let mut alte_ordner: Vec<&Stand> = stand.iter().filter(|s| s.ist_ordner).collect();
        alte_ordner.sort_by_key(|s| std::cmp::Reverse(s.relpfad.matches('/').count()));
        let mut erledigt: BTreeSet<&str> = BTreeSet::new();
        for s in alte_ordner {
            let rel = s.relpfad.as_str();
            if beschaeftigt(rel) {
                lauf.neu_stand.insert(s.relpfad.clone(), s.clone());
                continue;
            }
            match (disk.contains_key(rel), app.get(rel)) {
                // Kam oben etwas Neues hinein, steht er wieder in `ordner`.
                (true, None) if !lauf.ordner.contains_key(rel) => {
                    erledigt.insert(rel);
                    if lauf.ordner_weg(rel) {
                        lauf.bericht.hinaus += 1;
                    } else {
                        lauf.neu_stand.insert(s.relpfad.clone(), s.clone());
                    }
                }
                (false, Some(a))
                    if a.uuid == s.uuid
                        && self
                            .dateien_im_ordner(&paar.zone, Some(&s.uuid))?
                            .is_empty() =>
                {
                    erledigt.insert(rel);
                    self.datei_papierkorb(&s.uuid, Protokoll::Merken)?;
                    lauf.bericht.herein += 1;
                    lauf.neu_stand.remove(rel);
                }
                _ => {}
            }
        }
        for f in scan.funde.iter().filter(|f| f.ist_ordner) {
            if !erledigt.contains(f.relpfad.as_str()) && !beschaeftigt(&f.relpfad) {
                lauf.app_ordner(&f.relpfad)?;
            }
        }
        for (r, a) in &app {
            if !a.ist_ordner || erledigt.contains(r.as_str()) || beschaeftigt(r) {
                continue;
            }
            let e = std::fs::create_dir_all(lauf.ziel(r))
                .map(|()| true)
                .map_err(Into::into);
            if lauf.nachsichtig(r, e)? {
                lauf.neu_stand.entry(r.clone()).or_insert_with(|| Stand {
                    relpfad: r.clone(),
                    uuid: a.uuid.clone(),
                    ist_ordner: true,
                    abdruck: String::new(),
                    groesse: 0,
                    mtime: 0,
                });
            }
        }

        // Der neue Stand.
        self.db().execute(
            "DELETE FROM dateiordner_stand WHERE paar = ?1",
            params![paar.id],
        )?;
        for s in lauf.neu_stand.values() {
            self.db().execute(
                "INSERT INTO dateiordner_stand (paar, relpfad, uuid, ist_ordner, abdruck, groesse, mtime)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    paar.id,
                    s.relpfad,
                    s.uuid,
                    s.ist_ordner as i64,
                    s.abdruck,
                    s.groesse as i64,
                    s.mtime
                ],
            )?;
        }
        let merkdatei = paar.ordner.join(MERKDATEI);
        if !merkdatei.exists() {
            let _ = std::fs::write(&merkdatei, b"");
        }
        Ok(lauf.bericht)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Probe {
        _dir: tempfile::TempDir,
        ordner: PathBuf,
        papierkorb: PathBuf,
        inhalte: Inhalte,
        speicher: Speicher,
        paar: Ordnerpaar,
    }

    impl Probe {
        fn neu() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let ordner = dir.path().join("Dokumente");
            let papierkorb = dir.path().join("Papierkorb");
            fs::create_dir_all(&ordner).unwrap();
            fs::create_dir_all(&papierkorb).unwrap();
            let inhalte = Inhalte::oeffnen(dir.path().join("inhalte")).unwrap();
            let speicher = Speicher::im_arbeitsspeicher().unwrap();
            let id = speicher
                .dateiordner_verbinden("documents", None, &ordner)
                .unwrap()
                .unwrap();
            let paar = Ordnerpaar {
                id,
                zone: "documents".into(),
                wurzel: None,
                ordner: ordner.clone(),
            };
            Self {
                _dir: dir,
                ordner,
                papierkorb,
                inhalte,
                speicher,
                paar,
            }
        }

        fn lauf(&self) -> Bericht {
            let stand = self.speicher.dateiordner_stand(self.paar.id).unwrap();
            let scan = scannen(&self.paar, &stand, &self.inhalte, Duration::ZERO).unwrap();
            let korb = self.papierkorb.clone();
            let wegwerfen = move |p: &Path| fs::rename(p, korb.join(p.file_name().unwrap()));
            self.speicher
                .dateiordner_abgleichen(
                    &self.paar,
                    &scan,
                    &self.inhalte,
                    &wegwerfen,
                    &|_| "application/pdf".into(),
                    "Mac",
                )
                .unwrap()
        }

        fn schreiben(&self, rel: &str, text: &str) {
            let p = self.ordner.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            // Eine andere Änderungszeit, auch wenn der Test schneller ist als
            // die Uhr des Dateisystems.
            let t = SystemTime::now() - Duration::from_secs(60);
            fs::File::options()
                .write(true)
                .open(&p)
                .unwrap()
                .set_modified(t + Duration::from_millis(text.len() as u64))
                .unwrap();
        }

        /// Pfad → Text, wie openany es sieht.
        fn app(&self) -> BTreeMap<String, String> {
            let a = self
                .speicher
                .bereich(&self.paar, &Ausnahmen::aus(std::iter::empty()), &[], &[])
                .unwrap();
            a.into_iter()
                .filter(|(_, d)| !d.ist_ordner)
                .map(|(r, d)| {
                    let p = self.inhalte.pfad(d.abdruck.as_deref().unwrap()).unwrap();
                    (r, fs::read_to_string(p).unwrap())
                })
                .collect()
        }

        /// Pfad → Text, wie der Ordner es hat (ohne Versteckte).
        fn platte(&self) -> BTreeMap<String, String> {
            fn gang(wurzel: &Path, p: &Path, m: &mut BTreeMap<String, String>) {
                for e in fs::read_dir(p).unwrap().flatten() {
                    if e.file_name().to_string_lossy().starts_with('.') {
                        continue;
                    }
                    if e.path().is_dir() {
                        gang(wurzel, &e.path(), m);
                    } else {
                        let r = e
                            .path()
                            .strip_prefix(wurzel)
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/");
                        m.insert(r, fs::read_to_string(e.path()).unwrap());
                    }
                }
            }
            let mut m = BTreeMap::new();
            gang(&self.ordner, &self.ordner, &mut m);
            m
        }

        fn app_datei(&self, rel: &str) -> Datei {
            self.speicher
                .bereich(&self.paar, &Ausnahmen::aus(std::iter::empty()), &[], &[])
                .unwrap()
                .remove(rel)
                .unwrap()
        }

        fn app_neu(&self, eltern: Option<&str>, name: &str, text: &str) -> String {
            let mut l = self.inhalte.ladung().unwrap();
            l.schreiben(text.as_bytes()).unwrap();
            let (abdruck, groesse) = self.inhalte.ablegen(l).unwrap();
            let uuid = uuid::Uuid::new_v4().to_string();
            self.speicher
                .datei_schreiben(
                    &Datei {
                        uuid: uuid.clone(),
                        zone: "documents".into(),
                        eltern: eltern.map(str::to_string),
                        name: name.into(),
                        groesse,
                        abdruck: Some(abdruck),
                        ..Default::default()
                    },
                    Protokoll::Merken,
                )
                .unwrap();
            uuid
        }

        fn app_inhalt(&self, uuid: &str, text: &str) {
            let mut l = self.inhalte.ladung().unwrap();
            l.schreiben(text.as_bytes()).unwrap();
            let (abdruck, groesse) = self.inhalte.ablegen(l).unwrap();
            let mut d = self.speicher.datei(uuid).unwrap().unwrap();
            d.abdruck = Some(abdruck);
            d.groesse = groesse;
            self.speicher
                .datei_schreiben(&d, Protokoll::Merken)
                .unwrap();
        }
    }

    fn karte(paare: &[(&str, &str)]) -> BTreeMap<String, String> {
        paare
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn beim_ersten_mal_kommt_alles_herein_und_hinaus() {
        let p = Probe::neu();
        p.schreiben("Steuer/2026/Beleg.pdf", "beleg");
        p.schreiben("Brief.pdf", "brief");
        p.app_neu(None, "Vertrag.pdf", "vertrag");

        let b = p.lauf();
        assert!(b.etwas_getan());
        let alles = karte(&[
            ("Brief.pdf", "brief"),
            ("Steuer/2026/Beleg.pdf", "beleg"),
            ("Vertrag.pdf", "vertrag"),
        ]);
        assert_eq!(p.app(), alles);
        assert_eq!(p.platte(), alles);
        // Unterordner sind Akten geworden.
        assert!(p.app_datei("Steuer").ist_ordner);

        // Ein zweiter Lauf tut nichts.
        assert!(!p.lauf().etwas_getan());
    }

    #[test]
    fn aenderungen_gehen_in_beide_richtungen() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        let uuid_b = p.app_neu(None, "b.pdf", "zwei");
        p.lauf();

        p.schreiben("a.pdf", "eins, geändert");
        p.app_inhalt(&uuid_b, "zwei, geändert");
        p.lauf();
        let alles = karte(&[("a.pdf", "eins, geändert"), ("b.pdf", "zwei, geändert")]);
        assert_eq!(p.app(), alles);
        assert_eq!(p.platte(), alles);
    }

    #[test]
    fn beide_seiten_geaendert_gibt_eine_konfliktkopie() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        let uuid = p.app_datei("a.pdf").uuid;

        p.schreiben("a.pdf", "im Ordner");
        p.app_inhalt(&uuid, "in openany");
        let b = p.lauf();
        assert_eq!(b.konflikte, 1);

        let app = p.app();
        assert_eq!(app["a.pdf"], "in openany");
        let kopie = app.keys().find(|k| k.contains("(Konflikt, Mac, ")).unwrap();
        assert_eq!(app[kopie], "im Ordner");
        assert_eq!(p.platte(), app);
        assert!(!p.lauf().etwas_getan());
    }

    #[test]
    fn umbenennen_im_ordner_verschiebt_in_openany() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        let uuid = p.app_datei("a.pdf").uuid;

        fs::create_dir_all(p.ordner.join("Akte")).unwrap();
        fs::rename(p.ordner.join("a.pdf"), p.ordner.join("Akte/b.pdf")).unwrap();
        p.lauf();
        assert_eq!(
            p.app_datei("Akte/b.pdf").uuid,
            uuid,
            "dieselbe Datei, nicht neu"
        );
        assert_eq!(p.app(), karte(&[("Akte/b.pdf", "eins")]));
    }

    #[test]
    fn pfadteil_bleibt_ein_stueck() {
        assert_eq!(pfadteil_fuer("Antrag.pdf", false), "Antrag.pdf");
        assert_eq!(pfadteil_fuer("..", false), "_..");
        assert_eq!(pfadteil_fuer(".", false), "_.");
        assert_eq!(pfadteil_fuer("", false), "_");
        assert_eq!(pfadteil_fuer("../../x.sh", false), ".._.._x.sh");
        assert_eq!(pfadteil_fuer("a\0b", false), "a_b");
        // Nur unter Windows sind `\\` und `:` Teil eines Pfads.
        assert_eq!(pfadteil_fuer(r"..\..\x.bat", false), r"..\..\x.bat");
        assert_eq!(pfadteil_fuer(r"..\..\x.bat", true), ".._.._x.bat");
        assert_eq!(pfadteil_fuer(r"C:\Windows\x", true), "C__Windows_x");
    }

    /// Ein Name aus dem Abgleich, der aus dem Ordner hinauszeigt, bleibt
    /// darin -- als Datei und als Ordner.
    #[test]
    fn ein_name_aus_openany_schreibt_nie_ausserhalb() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.schreiben("Akte/b.pdf", "zwei");
        p.lauf();
        let mut d = p.app_datei("a.pdf");
        d.name = "x/../../raus.pdf".into();
        p.speicher.datei_schreiben(&d, Protokoll::Merken).unwrap();
        let mut o = p.app_datei("Akte");
        o.name = "..".into();
        p.speicher.datei_schreiben(&o, Protokoll::Merken).unwrap();
        p.lauf();

        assert_eq!(
            p.platte(),
            karte(&[("_../b.pdf", "zwei"), ("x_.._.._raus.pdf", "eins")])
        );
        let draussen = p.ordner.parent().unwrap();
        assert!(!draussen.join("raus.pdf").exists());
        assert!(!draussen.join("b.pdf").exists());
        // Und ein zweiter Lauf lässt alles, wie es ist.
        let b = p.lauf();
        assert!(!b.etwas_getan());
    }

    #[test]
    fn umbenennen_in_openany_benennt_im_ordner_um() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        let mut d = p.app_datei("a.pdf");
        d.name = "neu.pdf".into();
        p.speicher.datei_schreiben(&d, Protokoll::Merken).unwrap();
        p.lauf();
        assert_eq!(p.platte(), karte(&[("neu.pdf", "eins")]));
    }

    #[test]
    fn umbenennen_in_openany_ueberschreibt_keine_neue_datei_im_ordner() {
        let p = Probe::neu();
        p.schreiben("alt.pdf", "bekannt");
        p.lauf();
        let mut d = p.app_datei("alt.pdf");
        d.name = "a.pdf".into();
        p.speicher.datei_schreiben(&d, Protokoll::Merken).unwrap();
        p.schreiben("a.pdf", "neu im Ordner");

        let b = p.lauf();
        assert_eq!(b.konflikte, 1);
        let platte = p.platte();
        assert_eq!(platte["a.pdf"], "bekannt");
        assert!(platte.values().any(|t| t == "neu im Ordner"));
        assert_eq!(p.app(), platte);
        assert!(!p.lauf().etwas_getan());
    }

    #[test]
    fn loeschen_geht_auf_beiden_seiten_in_den_papierkorb() {
        let p = Probe::neu();
        p.schreiben("weg-im-ordner.pdf", "eins");
        let uuid = p.app_neu(None, "weg-in-openany.pdf", "zwei");
        p.lauf();
        let im_ordner = p.app_datei("weg-im-ordner.pdf").uuid;

        fs::remove_file(p.ordner.join("weg-im-ordner.pdf")).unwrap();
        p.speicher
            .datei_papierkorb(&uuid, Protokoll::Merken)
            .unwrap();
        p.lauf();

        assert!(p.app().is_empty());
        assert!(p.platte().is_empty());
        // Nicht endgültig: in openany im Papierkorb, im Ordner beim System.
        assert!(p
            .speicher
            .datei(&im_ordner)
            .unwrap()
            .unwrap()
            .papierkorb_at
            .is_some());
        assert!(p.papierkorb.join("weg-in-openany.pdf").is_file());
    }

    #[test]
    fn ein_fehlender_ordner_loescht_nichts() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        fs::rename(&p.ordner, p.ordner.with_file_name("Anderswo")).unwrap();

        let stand = p.speicher.dateiordner_stand(p.paar.id).unwrap();
        assert!(matches!(
            scannen(&p.paar, &stand, &p.inhalte, Duration::ZERO),
            Err(SpeicherFehler::OrdnerFehlt(_))
        ));
        assert_eq!(p.app(), karte(&[("a.pdf", "eins")]));
    }

    #[test]
    fn ausnahmen_bleiben_draussen() {
        let p = Probe::neu();
        fs::write(p.ordner.join(".openanyignore"), "*.bak\nAlt/\n").unwrap();
        p.schreiben("a.pdf", "eins");
        p.schreiben("a.pdf.bak", "alt");
        p.schreiben("~$Brief.docx", "sperre");
        p.schreiben("Alt/x.pdf", "x");
        p.schreiben("Thumbs.db", "x");
        p.lauf();
        assert_eq!(p.app(), karte(&[("a.pdf", "eins")]));
    }

    #[test]
    fn was_gerade_geschrieben_wird_wartet() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        // Frisch geändert: in diesem Lauf unberührt, nicht für gelöscht gehalten.
        fs::write(p.ordner.join("a.pdf"), "halb").unwrap();
        let stand = p.speicher.dateiordner_stand(p.paar.id).unwrap();
        let scan = scannen(&p.paar, &stand, &p.inhalte, Duration::from_secs(30)).unwrap();
        assert!(scan.beschaeftigt.contains("a.pdf"));
        let b = p
            .speicher
            .dateiordner_abgleichen(
                &p.paar,
                &scan,
                &p.inhalte,
                &|_| Ok(()),
                &|_| String::new(),
                "Mac",
            )
            .unwrap();
        assert!(!b.etwas_getan());
        assert_eq!(p.app(), karte(&[("a.pdf", "eins")]));
    }

    #[test]
    fn verbinden_verweigert_ueberlappende_ordner() {
        let p = Probe::neu();
        let s = &p.speicher;
        assert!(s
            .dateiordner_verbinden("documents", None, &p.ordner.join("Unter"))
            .unwrap()
            .is_none());
        assert!(s
            .dateiordner_verbinden("files", None, p.ordner.parent().unwrap())
            .unwrap()
            .is_none());
        assert!(s
            .dateiordner_verbinden("files", None, &p.papierkorb)
            .unwrap()
            .is_some());
    }

    #[test]
    fn konfliktnamen_behalten_die_endung() {
        let t = chrono::Local::now();
        let n = konfliktname("Rechnung.pdf", "Mac", t);
        assert!(n.starts_with("Rechnung (Konflikt, Mac, ") && n.ends_with(").pdf"));
        assert!(konfliktname("LIESMICH", "Mac", t).starts_with("LIESMICH (Konflikt"));
    }

    /// Ein Durchlauf, der mit dem Lesen scheitern darf.
    fn liest(p: &Probe) -> Ergebnis<Scan> {
        let stand = p.speicher.dateiordner_stand(p.paar.id).unwrap();
        scannen(&p.paar, &stand, &p.inhalte, Duration::ZERO)
    }

    fn gleiche_ab(p: &Probe, scan: &Scan) -> Bericht {
        p.speicher
            .dateiordner_abgleichen(
                &p.paar,
                scan,
                &p.inhalte,
                &|x| fs::remove_file(x),
                &|_| "application/pdf".into(),
                "Mac",
            )
            .unwrap()
    }

    fn umbenannt(p: &Probe, uuid: &str, name: &str) {
        let mut d = p.speicher.datei(uuid).unwrap().unwrap();
        d.name = name.into();
        p.speicher.datei_schreiben(&d, Protokoll::Merken).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn ein_unlesbarer_ordner_loescht_nichts() {
        use std::os::unix::fs::PermissionsExt;
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.schreiben("Akte/b.pdf", "zwei");
        p.lauf();
        let vorher = p.app();
        let sperren = |rel: &str, modus: u32| {
            fs::set_permissions(p.ordner.join(rel), fs::Permissions::from_mode(modus)).unwrap()
        };

        sperren("", 0o000);
        let ganz = liest(&p);
        sperren("", 0o755);
        assert!(matches!(ganz, Err(SpeicherFehler::OrdnerFehlt(_))));

        sperren("Akte", 0o000);
        p.lauf();
        sperren("Akte", 0o755);
        assert_eq!(p.app(), vorher);
        assert!(!p.lauf().etwas_getan());
    }

    /// Das Laufwerk ist ab, an seiner Stelle liegt ein leerer Ordner.
    #[test]
    fn ein_leerer_ordner_ohne_merkdatei_loescht_nichts() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        fs::remove_dir_all(&p.ordner).unwrap();
        fs::create_dir(&p.ordner).unwrap();
        assert!(matches!(liest(&p), Err(SpeicherFehler::OrdnerFehlt(_))));
        assert!(ordner_fehlt(
            &p.paar,
            &p.speicher.dateiordner_stand(p.paar.id).unwrap()
        ));
        assert_eq!(p.app().len(), 1);
    }

    /// Selbst geleert: Das ist wirklich geloescht.
    #[test]
    fn die_letzte_datei_laesst_sich_im_ordner_loeschen() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        fs::remove_file(p.ordner.join("a.pdf")).unwrap();
        p.lauf();
        assert!(p.app().is_empty());
    }

    #[test]
    fn was_waehrend_des_abgleichs_gespeichert_wird_bleibt() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.schreiben("b.pdf", "zwei");
        p.lauf();
        p.app_inhalt(&p.app_datei("a.pdf").uuid, "vom Tablet");
        p.speicher
            .datei_papierkorb(&p.app_datei("b.pdf").uuid, Protokoll::Merken)
            .unwrap();
        let scan = liest(&p).unwrap();
        p.schreiben("a.pdf", "eben hier gespeichert");
        p.schreiben("b.pdf", "auch eben gespeichert");
        gleiche_ab(&p, &scan);
        assert_eq!(p.platte()["a.pdf"], "eben hier gespeichert");
        assert_eq!(p.platte()["b.pdf"], "auch eben gespeichert");

        // Beim naechsten Mal: beide Fassungen.
        assert_eq!(p.lauf().konflikte, 1);
        let app = p.app();
        assert_eq!(app["a.pdf"], "vom Tablet");
        assert_eq!(app["b.pdf"], "auch eben gespeichert");
        assert!(app.values().any(|t| t == "eben hier gespeichert"));
        assert_eq!(p.platte(), app);
    }

    #[test]
    fn umlaute_sind_in_jeder_schreibweise_derselbe_name() {
        let p = Probe::neu();
        p.schreiben("U\u{308}bung/A\u{308}pfel.pdf", "vom Mac");
        let ordner = uuid::Uuid::new_v4().to_string();
        p.speicher
            .datei_schreiben(
                &Datei {
                    uuid: ordner.clone(),
                    zone: "documents".into(),
                    ist_ordner: true,
                    name: "\u{dc}bung".into(),
                    ..Default::default()
                },
                Protokoll::Merken,
            )
            .unwrap();
        p.app_neu(Some(&ordner), "\u{c4}pfel.pdf", "vom Tablet");
        assert_eq!(p.lauf().konflikte, 1);
        for _ in 0..3 {
            assert!(!p.lauf().etwas_getan());
        }
        let texte: BTreeSet<String> = p.platte().into_values().collect();
        assert_eq!(
            texte,
            BTreeSet::from(["vom Mac".to_string(), "vom Tablet".to_string()])
        );
        assert_eq!(p.app().len(), 2);
        // Kein zweiter Ordner.
        assert_eq!(
            p.speicher
                .dateien_im_ordner("documents", None)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn gross_und_klein_umbenannt_zieht_im_ordner_nach() {
        let p = Probe::neu();
        p.schreiben("brief.pdf", "eins");
        p.lauf();
        umbenannt(&p, &p.app_datei("brief.pdf").uuid, "Brief.pdf");
        p.lauf();
        assert_eq!(p.platte(), karte(&[("Brief.pdf", "eins")]));
        assert_eq!(p.app(), karte(&[("Brief.pdf", "eins")]));
        assert!(!p.lauf().etwas_getan());
    }

    #[test]
    fn zwei_dateien_gleichen_namens_liegen_beide_im_ordner() {
        let p = Probe::neu();
        p.app_neu(None, "a.pdf", "vom Tablet");
        p.app_neu(None, "a.pdf", "vom Telefon");
        p.lauf();
        let platte = p.platte();
        assert_eq!(
            platte.keys().collect::<Vec<_>>(),
            vec!["a (2).pdf", "a.pdf"]
        );
        assert_ne!(platte["a.pdf"], platte["a (2).pdf"]);
        assert!(!p.lauf().etwas_getan());

        // Auch, wenn schon zwei Ordner gleich heissen.
        for name in ["von A", "von B"] {
            let o = uuid::Uuid::new_v4().to_string();
            p.speicher
                .datei_schreiben(
                    &Datei {
                        uuid: o.clone(),
                        zone: "documents".into(),
                        ist_ordner: true,
                        name: "Akte".into(),
                        ..Default::default()
                    },
                    Protokoll::Merken,
                )
                .unwrap();
            p.app_neu(Some(&o), "b.pdf", name);
        }
        p.lauf();
        assert_eq!(p.platte().len(), 4);
        assert!(!p.lauf().etwas_getan());
        assert_eq!(p.platte().len(), 4);
    }

    /// Ein Name, den das Dateisystem nicht nimmt, haelt die anderen nicht auf.
    #[test]
    fn ein_hindernis_haelt_die_anderen_nicht_auf() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        p.app_neu(None, &"x".repeat(300), "zu langer Name");
        p.app_inhalt(&p.app_datei("a.pdf").uuid, "in openany");
        p.schreiben("a.pdf", "im Ordner");
        let b = p.lauf();
        assert_eq!((b.konflikte, b.fehler.len()), (1, 1));
        for _ in 0..3 {
            let b = p.lauf();
            assert_eq!((b.konflikte, b.fehler.len()), (0, 1));
        }
        assert_eq!(p.platte().len(), 2);
    }

    #[test]
    fn beide_seiten_gleich_geaendert_ist_kein_konflikt() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        p.schreiben("a.pdf", "zwei");
        p.app_inhalt(&p.app_datei("a.pdf").uuid, "zwei");
        assert!(!p.lauf().etwas_getan());
        assert_eq!(p.platte(), karte(&[("a.pdf", "zwei")]));
    }

    /// a → b → c in einem Zug, und a und b getauscht: Nichts ueberschreibt
    /// etwas anderes.
    #[test]
    fn umbenennen_im_kreis_verliert_nichts() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "A");
        p.schreiben("b.pdf", "B");
        p.lauf();
        let (a, b) = (p.app_datei("a.pdf").uuid, p.app_datei("b.pdf").uuid);
        umbenannt(&p, &b, "c.pdf");
        umbenannt(&p, &a, "b.pdf");
        p.lauf();
        assert_eq!(p.platte(), karte(&[("b.pdf", "A"), ("c.pdf", "B")]));

        umbenannt(&p, &a, "c.pdf");
        umbenannt(&p, &b, "b.pdf");
        p.app_inhalt(&a, "A, vom Tablet");
        p.schreiben("c.pdf", "B, im Ordner");
        for _ in 0..3 {
            p.lauf();
        }
        assert_eq!(
            p.app(),
            karte(&[("c.pdf", "A, vom Tablet"), ("b.pdf", "B, im Ordner")])
        );
        assert_eq!(
            p.platte(),
            karte(&[("b.pdf", "A, vom Tablet"), ("c.pdf", "B, im Ordner")])
        );
    }

    #[test]
    fn verschoben_und_am_alten_platz_neu_geschrieben() {
        let p = Probe::neu();
        p.schreiben("a.pdf", "eins");
        p.lauf();
        umbenannt(&p, &p.app_datei("a.pdf").uuid, "b.pdf");
        fs::rename(p.ordner.join("a.pdf"), p.ordner.join("b.pdf")).unwrap();
        p.schreiben("a.pdf", "ganz neu");
        p.lauf();
        let alles = karte(&[("a.pdf", "ganz neu"), ("b.pdf", "eins")]);
        assert_eq!(p.app(), alles);
        assert_eq!(p.platte(), alles);
    }

    #[test]
    fn ordner_umbenennen_und_loeschen_in_beide_richtungen() {
        let p = Probe::neu();
        for o in ["Umbenannt", "In openany weg", "Im Ordner weg"] {
            p.schreiben(&format!("{o}/x.pdf"), o);
        }
        p.lauf();
        fs::write(p.ordner.join("Umbenannt/.DS_Store"), "x").unwrap();
        umbenannt(&p, &p.app_datei("Umbenannt").uuid, "Neu");
        p.speicher
            .datei_papierkorb(&p.app_datei("In openany weg").uuid, Protokoll::Merken)
            .unwrap();
        fs::remove_dir_all(p.ordner.join("Im Ordner weg")).unwrap();
        p.lauf();
        for _ in 0..2 {
            assert_eq!(p.app(), karte(&[("Neu/x.pdf", "Umbenannt")]));
            assert_eq!(p.platte(), p.app());
            let hier = p.speicher.dateien_im_ordner("documents", None).unwrap();
            assert_eq!(hier.len(), 1, "{hier:?}");
            for o in ["Umbenannt", "In openany weg", "Im Ordner weg"] {
                assert!(!p.ordner.join(o).exists(), "{o}");
            }
            assert!(!p.lauf().etwas_getan());
        }
    }

    #[test]
    fn windows_namen() {
        assert_eq!(pfadteil_fuer("a<b>\"c|d?*.pdf", true), "a_b__c_d__.pdf");
        assert_eq!(pfadteil_fuer("Ende. ", true), "Ende");
        assert_eq!(pfadteil_fuer("con.txt", true), "_con.txt");
        assert_eq!(pfadteil_fuer("COM1", true), "_COM1");
        assert_eq!(pfadteil_fuer("Conrad.pdf", true), "Conrad.pdf");
        assert_eq!(pfadteil_fuer("...", true), "_");
    }
}
