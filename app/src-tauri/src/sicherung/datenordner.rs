//! Was im Datenordner liegt und was die Sicherung damit tut
//! (docs/plan-sichern-und-leeren.md, Bestandsaufnahme).
//!
//! **Die Regel:** Alles wird gesichert, außer was neu geholt wird,
//! Zwischenspeicher ist oder verwaist. Wer eine neue Datei in den
//! Datenordner schreibt, ordnet sie hier ein -- der Test unten hält jede
//! Stelle der Schale, die `ordner.join("…")` schreibt, gegen diese Listen.
//! Dateien, die die Crates aus anyx-hub anlegen (`buergen.json`,
//! `kontosiegel.json`, `personenbindung.json`, die Identität unter `nah/`),
//! sieht der Test nicht; sie stehen trotzdem hier.

use std::path::{Path, PathBuf};

/// Das Postfach im Archiv -- im Klartext, die Datei selbst ist verschlüsselt.
pub(crate) const POSTFACH: &str = "geheim/postfach.json";
/// Der Geräteschlüssel (direktpost.rs). Mit ihm liest ein eingespieltes
/// Gerät den bisherigen verschlüsselten Verlauf.
pub(crate) const NACHRICHTENSCHLUESSEL: &str = "geheim/nachrichten-schluessel.json";
/// Der Kontoschlüssel samt früheren Fassungen (Konto-Modell).
pub(crate) const NACHRICHTENKONTO: &str = "geheim/nachrichten-konto.json";
/// Die Matrix-Sitzungen samt Passphrase ihres Speichers.
pub(crate) const MATRIX_SITZUNG: &str = "geheim/matrix-sitzung.json";
/// Mitgereiste Matrix-Zugänge, die sich hier noch nicht angemeldet haben
/// (geheimnisse.rs) -- mit Passwort.
pub(crate) const MATRIX_WARTET: &str = "geheim/matrix-wartet.json";
/// Die Identität dieses Geräts für Geräte in der Nähe.
pub(crate) const NAH_IDENTITAET: &str = "geheim/nah-identitaet.json";

/// Tresor-Einträge: wo sie relativ zum Datenordner liegen, und unter welchem
/// Namen sie im Archiv stehen. Der anyid-Ausweis fehlt hier: Er kommt samt
/// den Adressen als `Anmeldung` mit (sicherungsbefehle.rs).
pub(crate) const TRESOR: &[(&str, &str)] = &[
    ("ausweise/postfach", POSTFACH),
    ("ausweise/nachrichten-schluessel", NACHRICHTENSCHLUESSEL),
    ("ausweise/nachrichten-konto", NACHRICHTENKONTO),
    ("ausweise/matrix-sitzung", MATRIX_SITZUNG),
    ("ausweise/matrix-wartet", MATRIX_WARTET),
    ("nah/identitaet.json", NAH_IDENTITAET),
];

/// Dateien, die so in die Sicherung kommen, wie sie liegen.
pub(crate) const DATEIEN: &[&str] = &[
    "postausgang-openany.json",
    "einstellungen.json",
    "direktpost.json",
    "kontosiegel.json",
    "personenbindung.json",
    "buergen.json",
    "projektkalender.json",
    "freischalten.json",
    "geheimnisstand.json",
    "hinweise.json",
    "nah/absender.json",
    "nah/blockiert.json",
    "nah/postausgang.json",
    "nah/angenommen.json",
    "nah/anfragen.json",
    "nah/abgelehnt.json",
    "nah/eigene-geraete.json",
    "nah/einstellungen.json",
    "nah/gepaart.json",
    "nah/gepaart-seit.json",
    "nah/matrix-sitzungen.json",
    "nah/person.json",
    "nah/personen.json",
    "webspeicher-gemeldet.json",
    "webspeicher-mitgebracht.json",
];

/// Was eigene Wege in die Sicherung geht: die Datenbank als Abbild, die
/// Inhalte als Baum, die Matrix-Ordner als Abbild ([`matrix_dateien`]), der
/// Tresor über [`TRESOR`].
const EIGENE_WEGE: &[&str] = &[
    "openany.sqlite",
    "openany.sqlite-wal",
    "openany.sqlite-shm",
    "openany.sqlite-journal",
    "inhalte",
    "ausweise",
    "nah",
    "matrix",
];

/// Wird nach dem Einspielen neu geholt oder entsteht von selbst wieder.
const NEU_GEHOLT: &[&str] = &[
    "ausweise/openany-schluessel",
    "adressbuch-wartet",
    "freigaben-nachgelesen",
];

/// Merker und Kopien, die nach dem Einspielen keiner braucht.
const ZWISCHEN: &[&str] = &[
    "sicherung-anbieten",
    crate::konto::kontoanlage::TAUSCH_FAELLIG,
    crate::konto::kontoanlage::ABSCHIED,
    // Bleibt beim Einspielen liegen: Dieselbe Sicherung noch einmal, nachdem
    // der Tausch abgerissen ist, kommt nur mit ihm zurueck ins Konto. Zu
    // einem anderen Ausweis passt er nicht und wird uebergangen.
    "ausweise/ausweis-vorgemerkt",
    "ansicht",
    ".sicherung-neu",
    LEEREN,
    WEBSPEICHER,
];

/// Was die App im Zwischenspeicher anlegt.
const ZWISCHENSPEICHER: &[&str] = &[
    "aufnahme",
    "fertig.m4a",
    "kontaktfotos",
    "oeffnen",
    "sicherung",
    "teilen",
    "teilen-laeuft",
];

/// Merker: beim nächsten Start alles leeren.
pub(crate) const LEEREN: &str = "leeren-vorgemerkt";
/// Der Webspeicher der Oberfläche aus einer eingespielten Sicherung, bis die
/// Oberfläche ihn abholt (sicherungsbefehle.rs, `webspeicher_abholen`).
pub(crate) const WEBSPEICHER: &str = "webspeicher-einspielen.json";

/// Das Gerät leeren lassen (docs/plan-sichern-und-leeren.md, S3). Was nur im
/// laufenden Programm geht, geschieht gleich: das Konto „openany“ im
/// Telefon fort -- Android nimmt die gespiegelten Kalender, Termine und
/// Kontakte mit. Alles andere beim nächsten Start
/// ([`leeren_falls_vorgemerkt`]): Jetzt hält das Programm die Datenbank,
/// Matrix und den Dienst für Geräte in der Nähe offen.
pub(crate) fn leeren_vormerken(ordner: &Path) -> std::io::Result<()> {
    crate::kalender::systemkalender::konto_fort();
    std::fs::write(ordner.join(LEEREN), b"")
}

/// Alles, was openany im Datenordner anlegt, mit seinem obersten Namen.
fn eigenes(ordner: &Path) -> Vec<String> {
    let oben = |p: &str| p.split('/').next().unwrap_or(p).to_string();
    let mut namen: Vec<String> = EIGENE_WEGE
        .iter()
        .chain(DATEIEN)
        .chain(NEU_GEHOLT)
        .chain(ZWISCHEN)
        .chain(VERWAIST)
        .map(|p| oben(p))
        .chain(TRESOR.iter().map(|(p, _)| oben(p)))
        .chain(matrix_ordner(ordner))
        .collect();
    namen.sort();
    namen.dedup();
    namen
}

/// Eine Datei oder einen Ordner fort; ein Link geht, sein Ziel bleibt.
fn fort(p: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p),
        Ok(_) => std::fs::remove_file(p),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Beim Start, als Allererstes: Ist das Leeren vorgemerkt, geht alles, was
/// openany im Datenordner und im Zwischenspeicher anlegt, fort, am
/// Schreibtisch dazu der Schlüssel des Tresors im Schlüsselbund. Danach
/// startet die App wie frisch installiert. Der Merker geht zuletzt: Bricht
/// es mittendrin ab, macht der nächste Start weiter.
///
/// NUR DAS EIGENE, nicht der ganze Ordner: Auf Android ist der Datenordner
/// das ganze Verzeichnis der App, mit `databases/` (WorkManager),
/// `shared_prefs/` und `lib`. Was openany neu anlegt, ordnet der Test unten
/// ein -- und damit geht es auch beim Leeren mit.
///
/// Auf Android bleibt der Schlüssel im Keystore: Er lässt sich nicht
/// auslesen, und ohne die Dateien schließt er nichts mehr auf; der nächste
/// Gebrauch nimmt ihn wieder.
pub(crate) fn leeren_falls_vorgemerkt(
    ordner: &Path,
    zwischenspeicher: &Path,
) -> std::io::Result<bool> {
    let merker = ordner.join(LEEREN);
    if !merker.is_file() {
        return Ok(false);
    }
    for n in eigenes(ordner) {
        if n != LEEREN {
            let p = ordner.join(n);
            fort(&crate::system::sicherschreiben::nebendatei(&p))?;
            fort(&p)?;
        }
    }
    for n in ZWISCHENSPEICHER {
        fort(&zwischenspeicher.join(n))?;
    }
    #[cfg(not(target_os = "android"))]
    if !cfg!(test) {
        crate::konto::tresor::schreibtisch::schluessel_vergessen();
    }
    std::fs::remove_file(&merker)?;
    Ok(true)
}

/// Schreibt kein Code mehr; auf älteren Geräten liegen sie noch.
const VERWAIST: &[&str] = &[
    "projektabstimmungen.json",
    "projektwhiteboards.json",
    "geheimnisplaetze-gelesen.json",
];

/// Beim Start: was kein Code mehr liest, fort.
pub(crate) fn verwaistes_wegraeumen(ordner: &Path) {
    for n in VERWAIST {
        let _ = std::fs::remove_file(ordner.join(n));
    }
}

/// Die Ordner der Matrix-Konten: `matrix` für das erste, `matrix-<id>` für
/// jedes weitere (nachrichtenbefehle.rs).
pub(crate) fn matrix_ordner(ordner: &Path) -> Vec<String> {
    let Ok(liste) = std::fs::read_dir(ordner) else {
        return Vec::new();
    };
    let mut namen: Vec<String> = liste
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n == "matrix" || n.starts_with("matrix-"))
        .collect();
    namen.sort();
    namen
}

/// Alles aus den Matrix-Ordnern für die Sicherung, als (Name im Archiv,
/// Datei). Datenbanken hält matrix-sdk offen, solange die App läuft; von
/// ihnen kommt deshalb ein Abbild (`VACUUM INTO`, wie bei der eigenen
/// Datenbank) nach `arbeit`, und ihre `-wal`/`-shm`-Dateien bleiben weg.
pub(crate) fn matrix_dateien(
    ordner: &Path,
    arbeit: &Path,
) -> Result<Vec<(String, PathBuf)>, String> {
    let mut aus = Vec::new();
    for name in matrix_ordner(ordner) {
        let wurzel = ordner.join(&name);
        let mut offen = vec![wurzel.clone()];
        while let Some(o) = offen.pop() {
            let liste = std::fs::read_dir(&o).map_err(crate::fehler)?;
            for e in liste.flatten() {
                let p = e.path();
                if p.is_dir() {
                    offen.push(p);
                    continue;
                }
                let datei = e.file_name().to_string_lossy().to_string();
                if datei.ends_with("-wal") || datei.ends_with("-shm") || datei.ends_with("-journal")
                {
                    continue;
                }
                let rest = p.strip_prefix(ordner).map_err(crate::fehler)?;
                let archiv = rest
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().to_string())
                    .collect::<Vec<_>>()
                    .join("/");
                if ist_sqlite(&p) {
                    let abbild = arbeit.join("matrix-abbild").join(rest);
                    std::fs::create_dir_all(abbild.parent().unwrap_or(arbeit))
                        .map_err(crate::fehler)?;
                    sqlite_abbild(&p, &abbild)?;
                    aus.push((archiv, abbild));
                } else {
                    aus.push((archiv, p));
                }
            }
        }
    }
    Ok(aus)
}

fn ist_sqlite(p: &Path) -> bool {
    use std::io::Read;
    let mut kopf = [0u8; 16];
    std::fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut kopf))
        .is_ok()
        && &kopf == b"SQLite format 3\0"
}

fn sqlite_abbild(quelle: &Path, ziel: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(ziel);
    let db = rusqlite::Connection::open_with_flags(
        quelle,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(crate::fehler)?;
    db.busy_timeout(std::time::Duration::from_secs(10))
        .map_err(crate::fehler)?;
    db.execute("VACUUM INTO ?1", [ziel.to_string_lossy().to_string()])
        .map_err(crate::fehler)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Alles, was eingeordnet ist, mit seinem ersten Pfadteil.
    fn eingeordnet() -> std::collections::BTreeSet<String> {
        eigenes(Path::new("/gibt-es-nicht")).into_iter().collect()
    }

    /// Die Stellen `<vor>.join("…")` im Code der Schale, ohne Tests und
    /// Kommentare: (Datei, Name).
    fn stellen(vor: &str) -> Vec<(String, String)> {
        stellen_mit(&format!("{vor}.join(\""))
    }

    fn stellen_mit(muster: &str) -> Vec<(String, String)> {
        stellen_bis(muster, '"')
    }

    /// Alle Quelldateien der Schale, auch die in Unterordnern.
    fn quelldateien(ordner: &Path) -> Vec<PathBuf> {
        let mut aus = Vec::new();
        for e in std::fs::read_dir(ordner).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                aus.extend(quelldateien(&p));
            } else if p.extension().is_some_and(|x| x == "rs") {
                aus.push(p);
            }
        }
        aus
    }

    fn stellen_bis(muster: &str, ende: char) -> Vec<(String, String)> {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut aus = Vec::new();
        for p in quelldateien(&src) {
            let text = std::fs::read_to_string(&p).unwrap();
            let code: String = text
                .split("#[cfg(test)]")
                .next()
                .unwrap_or("")
                .lines()
                .filter(|z| !z.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            let mut rest = code.as_str();
            while let Some(i) = rest.find(muster) {
                rest = &rest[i + muster.len()..];
                let name = &rest[..rest.find(ende).unwrap()];
                aus.push((
                    p.strip_prefix(&src).unwrap().to_string_lossy().to_string(),
                    name.to_string(),
                ));
            }
        }
        aus
    }

    /// Was die App im Zwischenspeicher anlegt, geht beim Leeren mit.
    #[test]
    fn jeder_zwischenstand_ist_eingeordnet() {
        let fehlt: Vec<_> = stellen("zwischenspeicher")
            .into_iter()
            .filter(|(_, n)| !ZWISCHENSPEICHER.contains(&n.split('/').next().unwrap()))
            .collect();
        assert!(
            fehlt.is_empty(),
            "Nicht eingeordnet (ZWISCHENSPEICHER): {fehlt:?}"
        );
    }

    /// Jede Stelle der Schale, die `ordner.join("…")` in den Datenordner
    /// schreibt, ist eingeordnet. Tests und Kommentare sind ausgenommen.
    /// `direktbefehle.rs` nennt den Ordner `nah/` ebenfalls `ordner`; seine
    /// Namen gelten, wenn sie unter `nah/` eingeordnet sind.
    #[test]
    fn jede_datei_im_datenordner_ist_eingeordnet() {
        let alle = eingeordnet();
        let fehlt: Vec<_> = stellen("ordner")
            .into_iter()
            .filter(|(_, name)| {
                let erster = name.split('/').next().unwrap();
                let unter_nah = DATEIEN.contains(&format!("nah/{name}").as_str());
                !alle.contains(erster) && !unter_nah
            })
            .collect();
        assert!(
            fehlt.is_empty(),
            "Nicht eingeordnet (datenordner.rs): {fehlt:?}"
        );
    }

    /// Dasselbe für Namen, die als Konstante dastehen
    /// (`ordner.join(DATEI)`): der Wert aus derselben Datei, sonst aus
    /// diesem Modul oder dem genannten Pfad.
    #[test]
    fn jede_datei_mit_konstantem_namen_ist_eingeordnet() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        // `datei.rs`, in welchem Ordner auch immer.
        let quelle = |n: &str| {
            let p = quelldateien(&src)
                .into_iter()
                .find(|p| p.ends_with(n))
                .unwrap_or_else(|| panic!("{n} nicht gefunden"));
            std::fs::read_to_string(p).unwrap()
        };
        let konstante = |text: &str, name: &str| {
            let rest = text.split(&format!("const {name}: &str = \"")).nth(1)?;
            rest.split('"').next().map(str::to_string)
        };
        let alle = eingeordnet();
        let mut gefunden = 0;
        let mut fehlt = Vec::new();
        for (datei, pfad) in stellen_bis("ordner.join(", ')') {
            let letzter = pfad.rsplit("::").next().unwrap();
            let ist_name = !letzter.is_empty()
                && letzter
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            if !ist_name {
                continue;
            }
            let modul = match pfad.rsplit("::").nth(1) {
                Some(m) => format!("{m}.rs"),
                None => datei.clone(),
            };
            let Some(wert) = konstante(&quelle(&modul), letzter) else {
                fehlt.push((datei, pfad));
                continue;
            };
            gefunden += 1;
            if !alle.contains(wert.split('/').next().unwrap()) {
                fehlt.push((datei, wert));
            }
        }
        assert!(gefunden >= 5, "Die Suche findet nichts mehr: {gefunden}");
        assert!(
            fehlt.is_empty(),
            "Nicht eingeordnet (datenordner.rs): {fehlt:?}"
        );
    }

    /// Neben `nah/gepaart.json` legt nahbefehle.rs weitere Dateien mit
    /// `with_file_name` an -- auch die gehören in die Sicherung.
    #[test]
    fn jede_datei_neben_den_paaren_ist_eingeordnet() {
        let fehlt: Vec<_> = stellen_mit(".with_file_name(\"")
            .into_iter()
            .filter(|(_, name)| !DATEIEN.contains(&format!("nah/{name}").as_str()))
            .collect();
        assert!(
            fehlt.is_empty(),
            "Nicht eingeordnet (DATEIEN, nah/…): {fehlt:?}"
        );
    }

    /// Die Tresor-Namen sind dieselben, unter denen direktpost.rs schreibt.
    #[test]
    fn tresor_namen_stimmen() {
        let namen: Vec<&str> = TRESOR.iter().map(|(p, _)| *p).collect();
        assert!(namen.contains(&format!("ausweise/{}", openany_konto::TRESOR).as_str()));
        assert!(namen.contains(&format!("ausweise/{}", openany_konto::TRESOR_KONTO).as_str()));
    }

    #[test]
    fn verwaistes_geht_anderes_bleibt() {
        let o = tempfile::tempdir().unwrap();
        let o = o.path();
        for n in [
            "projektabstimmungen.json",
            "projektwhiteboards.json",
            "hinweise.json",
        ] {
            std::fs::write(o.join(n), "{}").unwrap();
        }

        verwaistes_wegraeumen(o);

        assert!(!o.join("projektabstimmungen.json").exists());
        assert!(!o.join("projektwhiteboards.json").exists());
        assert!(o.join("hinweise.json").exists());
    }

    #[test]
    fn ohne_merker_wird_nichts_geleert() {
        let o = tempfile::tempdir().unwrap();
        let z = tempfile::tempdir().unwrap();
        std::fs::write(o.path().join("openany.sqlite"), "daten").unwrap();
        std::fs::write(z.path().join("vorschau"), "x").unwrap();

        assert!(!leeren_falls_vorgemerkt(o.path(), z.path()).unwrap());

        assert!(o.path().join("openany.sqlite").exists());
        assert!(z.path().join("vorschau").exists());
    }

    /// Vorgemerkt geht alles, was openany anlegt -- und nur das: Was Android
    /// selbst im Verzeichnis der App hat, bleibt, ebenso das Ziel eines Links.
    #[test]
    fn vorgemerkt_geht_alles_eigene() {
        let o = tempfile::tempdir().unwrap();
        let z = tempfile::tempdir().unwrap();
        let draussen = tempfile::tempdir().unwrap();
        let o_ = o.path();
        let schreib = |p: &Path| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        };
        let eigen = [
            "openany.sqlite",
            "openany.sqlite-wal",
            "inhalte/ab/cdef",
            "ausweise/postfach",
            "nah/identitaet.json",
            "matrix/state.sqlite3",
            "matrix-ab12/state.sqlite3",
            "einstellungen.json",
            "kontosiegel.json",
            "geheimnisstand.json",
            "geheimnisstand.json.neu",
            "webspeicher-gemeldet.json",
            "webspeicher-mitgebracht.json",
            "projektwhiteboards.json",
            ".sicherung-neu/openany.sqlite",
        ];
        for p in eigen {
            schreib(&o_.join(p));
        }
        let fremd = ["databases/androidx.work.workdb", "shared_prefs/x.xml"];
        for p in fremd {
            schreib(&o_.join(p));
        }
        schreib(&z.path().join("aufnahme/fertig.m4a"));
        schreib(&z.path().join("WebView/cache"));
        schreib(&draussen.path().join("notizen.md"));
        #[cfg(unix)]
        std::os::unix::fs::symlink(draussen.path(), o_.join("inhalte-link")).unwrap();
        #[cfg(unix)]
        std::fs::remove_dir_all(o_.join("ansicht")).ok();
        #[cfg(unix)]
        std::os::unix::fs::symlink(draussen.path(), o_.join("ansicht")).unwrap();

        leeren_vormerken(o_).unwrap();
        assert!(leeren_falls_vorgemerkt(o_, z.path()).unwrap());

        for p in eigen {
            assert!(!o_.join(p).exists(), "{p} ist fort");
        }
        assert!(!o_.join("matrix-ab12").exists());
        for p in fremd {
            assert!(o_.join(p).exists(), "{p} bleibt");
        }
        assert!(!z.path().join("aufnahme").exists());
        assert!(
            z.path().join("WebView/cache").exists(),
            "fremder Zwischenstand bleibt"
        );
        assert!(!o_.join(LEEREN).exists());
        #[cfg(unix)]
        {
            assert!(!o_.join("ansicht").exists(), "der Link geht");
            assert!(
                draussen.path().join("notizen.md").exists(),
                "sein Ziel bleibt"
            );
            assert!(
                o_.join("inhalte-link").exists(),
                "nicht eingeordnet, bleibt"
            );
        }
        assert!(
            !leeren_falls_vorgemerkt(o_, z.path()).unwrap(),
            "nur einmal"
        );
    }

    /// Eine Matrix-Datenbank, die gerade offen ist und ihre Änderungen noch
    /// im WAL hat, kommt vollständig ins Abbild; WAL und SHM bleiben weg,
    /// andere Dateien kommen, wie sie sind.
    #[test]
    fn matrix_kommt_als_abbild() {
        let o = tempfile::tempdir().unwrap();
        let a = tempfile::tempdir().unwrap();
        let m = o.path().join("matrix");
        std::fs::create_dir_all(&m).unwrap();
        std::fs::create_dir_all(o.path().join("matrix-ab12")).unwrap();
        std::fs::write(o.path().join("matrix-ab12/notiz.txt"), "x").unwrap();
        std::fs::create_dir_all(o.path().join("inhalte")).unwrap();

        let offen = rusqlite::Connection::open(m.join("matrix-sdk-state.sqlite3")).unwrap();
        offen
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE t (x TEXT);
                 INSERT INTO t VALUES ('im wal');",
            )
            .unwrap();

        let liste = matrix_dateien(o.path(), a.path()).unwrap();
        let namen: Vec<&str> = liste.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            namen
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>(),
            ["matrix/matrix-sdk-state.sqlite3", "matrix-ab12/notiz.txt"]
                .into_iter()
                .collect()
        );

        let (_, abbild) = liste.iter().find(|(n, _)| n.ends_with(".sqlite3")).unwrap();
        assert!(
            abbild.starts_with(a.path()),
            "ein Abbild, nicht die offene Datei"
        );
        let x: String = rusqlite::Connection::open(abbild)
            .unwrap()
            .query_row("SELECT x FROM t", [], |z| z.get(0))
            .unwrap();
        assert_eq!(x, "im wal");
        drop(offen);
    }
}
