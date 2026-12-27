//! Die Sicherungsdatei -- der Weg von der Kachel zur Crate
//! `openany-sicherung` und zurueck.
//!
//! ## Was mitkommt und was nicht
//!
//! **Mit:** alles, was [`crate::sicherung::datenordner`] zum Sichern einordnet -- die
//! Datenbank (Notizen, Kalender, Kontakte, Dateien, Galerie, Projekte,
//! Nachrichten, Mails, PGP-Schluessel der Kontakte), die Inhalte, die hier
//! liegen, der Tresor (Postfach samt Passwort und eigenem PGP-Schluessel,
//! Geraete- und Kontoschluessel, Matrix-Sitzungen, Identitaet fuer Geraete
//! in der Naehe), die Matrix-Speicher, die Einstellungen und die
//! Zustandsdateien (docs/plan-sichern-und-leeren.md). Dazu der Webspeicher
//! der Oberflaeche (Aussehen, Sprache, Brief-Absender, ausgeblendete
//! Kalender): Ihn reicht die Oberflaeche beim Anlegen herein, und nach dem
//! Einspielen holt sie ihn einmal ab ([`webspeicher_abholen`]).
//!
//! **Der anyid-Ausweis kommt mit** (docs/plan-registrierung-app.md, A2),
//! samt den Adressen von openany und anyid: Ohne Passwort ist die Datei der
//! Weg zurueck, wenn das einzige Geraet verloren geht. Beim Einspielen
//! tauscht das neue Geraet ihn sofort gegen einen neuen
//! ([`crate::konto::kontoanlage::tauschen_falls_faellig`]); der alte gilt dann
//! nicht mehr, und dieselbe Datei verbindet kein zweites Mal. Die Datei ist
//! damit ein Generalschluessel -- die Oberflaeche sagt das.
//!
//! **Nicht mit:** der openany-Schluessel (er wird nach dem Tausch neu
//! geholt), Zwischenspeicher und verwaiste Dateien.
//!
//! **Einspielen stellt dasselbe Geraet wieder her:** Eine vollstaendige
//! Sicherung (Marke [`VOLLSTAENDIG`]) ersetzt alles, auch Identitaet, Paare,
//! Matrix und Einstellungen. Eine aeltere ersetzt nur, was damals mitkam
//! ([`ALTE_DATEIEN`]); das Uebrige behaelt das Geraet von sich.
//!
//! ## Einspielen heisst ersetzen
//!
//! Fassung 1 fuehrt nicht zusammen. Geoeffnet wird in einen Ordner neben
//! den Daten; erst nach der Rueckfrage wird er als bereit markiert, und beim
//! naechsten Start -- bevor die Datenbank offen ist -- tritt er an die Stelle
//! des Bisherigen ([`einspielen_falls_bereit`]). Bringt die Datei einen
//! Ausweis mit, gehoert das Geraet danach zu dessen Konto; sonst ist es von
//! openany.de getrennt, denn die Daten koennen von einem anderen stammen.

use crate::konto::tresor;
use crate::sicherung::datenordner::{MATRIX_SITZUNG, POSTFACH};
use crate::system::einstellungen::Einstellungen;
use crate::{fehler, Zustand};
use anyid_client::Tokenspeicher;
use openany_sicherung::Kopf;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Wo die neue Fassung wartet, bis sie eingespielt wird.
const NEU: &str = ".sicherung-neu";
/// Steht diese Datei im Ordner, ist er bestaetigt.
const BEREIT: &str = "BEREIT";
/// Und diese: Das Bisherige ist fort, das Neue zieht gerade ein.
const BEGONNEN: &str = "BEGONNEN";
/// Der anyid-Ausweis und wohin er gehoert ([`Anmeldung`]).
const ANMELDUNG: &str = "geheim/anmeldung.json";
/// Der Webspeicher der Oberflaeche, Schluessel und Wert.
const WEBSPEICHER: &str = "webspeicher.json";

type Webspeicher = std::collections::BTreeMap<String, String>;

/// Was die Datei braucht, um das Konto wieder zu verbinden.
#[derive(serde::Serialize, serde::Deserialize)]
struct Anmeldung {
    ausweis: String,
    openany_basis: String,
    anyid_basis: String,
    kontoname: String,
}

/// Steht in jeder Sicherung, die alles aus [`crate::sicherung::datenordner`] enthaelt.
/// Ohne sie ist die Datei aelter, und Einspielen ersetzt nur, was damals
/// mitkam ([`ALTE_DATEIEN`]).
const VOLLSTAENDIG: &str = "vollstaendig";

/// Was eine aeltere Sicherung an Dateien mitbrachte.
const ALTE_DATEIEN: &[&str] = &[
    "nah/absender.json",
    "nah/blockiert.json",
    "nah/postausgang.json",
    "nah/angenommen.json",
    "nah/anfragen.json",
    "nah/abgelehnt.json",
    "nah/einstellungen.json",
    "postausgang-openany.json",
];

fn ablage(ordner: &Path, name: &str) -> Box<dyn Tokenspeicher + Send + Sync> {
    tresor::ablage(ordner.join("ausweise").join(name))
}

/// Der Arbeitsordner im Zwischenspeicher. Auf Android darf `MainActivity`
/// nur aus ihm weitergeben (`Ablage.sicherungAblegen`).
fn arbeitsordner(zustand: &Zustand) -> PathBuf {
    zustand.zwischenspeicher.join("sicherung")
}

#[tauri::command]
pub async fn sicherung_vorschlag() -> String {
    openany_sicherung::passphrase_vorschlagen()
}

#[derive(Serialize)]
pub struct Angelegt {
    pfad: String,
    name: String,
    groesse: u64,
    /// Steckt der Zugang zum Konto darin? Dann sagt die Rueckfrage vor dem
    /// Leeren, dass bei openany.de alles bleibt.
    mit_anmeldung: bool,
}

/// Die Datei im Zwischenspeicher anlegen. Wohin sie dann geht, entscheidet
/// die Oberflaeche: auf Android die Auswahl des Systems (auch ein Stick), auf
/// dem Schreibtisch der Speichern-Dialog.
#[tauri::command]
pub async fn sicherung_anlegen(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    passphrase: String,
    webspeicher: Option<Webspeicher>,
) -> Result<Angelegt, String> {
    // Die Nummer dieser Plattform (tauri.android.conf.json usw.), nicht die
    // aus Cargo.toml -- jede Plattform zaehlt fuer sich.
    let programm = format!("openany-app {}", app.package_info().version);
    let arbeit = arbeitsordner(&zustand);
    let _ = std::fs::remove_dir_all(&arbeit);
    std::fs::create_dir_all(&arbeit).map_err(fehler)?;

    let abbild = arbeit.join("openany.sqlite");
    zustand
        .speicher
        .lock()
        .await
        .abbild_schreiben(&abbild)
        .map_err(fehler)?;

    let einstellungen = zustand.einstellungen.lock().await.clone();
    let geraet = einstellungen.name();
    let anmeldung = match ablage(&zustand.ordner, "anyid-ausweis")
        .lesen()
        .map_err(fehler)?
    {
        Some(ausweis) if einstellungen.verbunden() => Some(
            serde_json::to_vec(&Anmeldung {
                ausweis,
                openany_basis: einstellungen.openany_basis.clone(),
                anyid_basis: einstellungen.anyid_basis.clone(),
                kontoname: einstellungen.kontoname.clone(),
            })
            .map_err(fehler)?,
        ),
        _ => None,
    };
    let mit_anmeldung = anmeldung.is_some();
    let webspeicher = match webspeicher {
        Some(w) => Some(serde_json::to_vec(&w).map_err(fehler)?),
        None => None,
    };
    let ordner = zustand.ordner.clone();
    let name = format!(
        "openany-backup-{}.age",
        chrono::Local::now().format("%Y-%m-%d")
    );
    let ziel = arbeit.join(&name);

    let ergebnis = tauri::async_runtime::spawn_blocking({
        let ziel = ziel.clone();
        let abbild = abbild.clone();
        let arbeit_hier = arbeit.clone();
        move || -> Result<u64, String> {
            let (mut beilagen, mehr) = sammeln(&ordner, &arbeit_hier)?;
            let mut dateien = vec![("openany.sqlite".to_string(), abbild)];
            dateien.extend(mehr);
            if let Some(a) = anmeldung {
                beilagen.push((ANMELDUNG.to_string(), a));
            }
            if let Some(w) = webspeicher {
                beilagen.push((WEBSPEICHER.to_string(), w));
            }

            let datei = std::io::BufWriter::new(std::fs::File::create(&ziel).map_err(fehler)?);
            let kopf = Kopf::jetzt(&programm, &geraet);
            let mut datei =
                openany_sicherung::schreiben(datei, &passphrase, &kopf, &beilagen, &dateien)
                    .map_err(fehler)?;
            std::io::Write::flush(&mut datei).map_err(fehler)?;
            Ok(std::fs::metadata(&ziel).map_err(fehler)?.len())
        }
    })
    .await
    .map_err(fehler)?;

    let _ = std::fs::remove_file(&abbild);
    let groesse = match ergebnis {
        Ok(g) => g,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&arbeit);
            return Err(e);
        }
    };

    crate::konto::kontoanlage::sicherung_anbieten_setzen(&zustand, false);

    Ok(Angelegt {
        pfad: ziel.to_string_lossy().to_string(),
        name,
        groesse,
        mit_anmeldung,
    })
}

/// Was neben der Datenbank und der Anmeldung in die Datei kommt: der
/// Tresor als Beilagen (im Archiv im Klartext, die Datei selbst ist
/// verschluesselt), die Marke [`VOLLSTAENDIG`], die Inhalte, die Dateien
/// aus [`crate::sicherung::datenordner::DATEIEN`] und die Matrix-Speicher als Abbild.
type Beilagen = Vec<(String, Vec<u8>)>;
type Dateien = Vec<(String, PathBuf)>;

fn sammeln(ordner: &Path, arbeit: &Path) -> Result<(Beilagen, Dateien), String> {
    let mut beilagen = Vec::new();
    for (pfad, archiv) in crate::sicherung::datenordner::TRESOR {
        if let Some(t) = tresor::ablage(ordner.join(pfad)).lesen().map_err(fehler)? {
            beilagen.push((archiv.to_string(), t.into_bytes()));
        }
    }
    beilagen.push((VOLLSTAENDIG.to_string(), Vec::new()));

    let mut dateien = inhalte(&ordner.join("inhalte"));
    for n in crate::sicherung::datenordner::DATEIEN {
        let p = ordner.join(n);
        if p.is_file() {
            dateien.push((n.to_string(), p));
        }
    }
    dateien.extend(crate::sicherung::datenordner::matrix_dateien(
        ordner, arbeit,
    )?);
    Ok((beilagen, dateien))
}

/// Alles unter `inhalte/`, ohne halbe Ladungen (`.laden`).
fn inhalte(wurzel: &Path) -> Vec<(String, PathBuf)> {
    let mut aus = Vec::new();
    let mut offen = vec![wurzel.to_path_buf()];
    while let Some(o) = offen.pop() {
        let Ok(liste) = std::fs::read_dir(&o) else {
            continue;
        };
        for e in liste.flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(art) = e.file_type() else { continue };
            if art.is_dir() {
                offen.push(p);
            } else if art.is_file() {
                if let Ok(rest) = p.strip_prefix(wurzel) {
                    let teile: Vec<String> = rest
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().to_string())
                        .collect();
                    aus.push((format!("inhalte/{}", teile.join("/")), p));
                }
            }
        }
    }
    aus
}

/// Auf dem Schreibtisch: die fertige Datei an einen Ort nach Wahl
/// (Speichern-Dialog, ablagebefehle.rs). `None`: abgebrochen.
#[tauri::command]
pub async fn sicherung_ablegen(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    pfad: String,
) -> Result<Option<String>, String> {
    let quelle = im_arbeitsordner(&zustand, &pfad)?;
    crate::dateien::ablagebefehle::sicherung_ablegen_mit_dialog(app, quelle).await
}

fn im_arbeitsordner(zustand: &Zustand, pfad: &str) -> Result<PathBuf, String> {
    let erlaubt = arbeitsordner(zustand).canonicalize().map_err(fehler)?;
    let p = PathBuf::from(pfad).canonicalize().map_err(fehler)?;
    if !p.starts_with(&erlaubt) || !p.is_file() {
        return Err("Not a backup of this app.".into());
    }
    Ok(p)
}

/// Eine Sicherung oeffnen und neben die Daten legen -- noch nicht
/// einspielen. Zurueck kommt der Kopf, damit die Rueckfrage sagen kann,
/// von wann und von welchem Geraet sie ist.
/// Eine geoeffnete Sicherung, wie die Oberflaeche sie vor dem Einspielen zeigt.
#[derive(Serialize)]
pub struct Geoeffnet {
    #[serde(flatten)]
    kopf: Kopf,
    /// Bringt sie einen Ausweis mit? Dann warnt die Oberflaeche, dass das
    /// Geraet, von dem sie stammt, die Verbindung verliert.
    mit_anmeldung: bool,
}

#[tauri::command]
pub async fn sicherung_oeffnen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    pfad: String,
    passphrase: String,
) -> Result<Geoeffnet, String> {
    let neu = zustand.ordner.join(NEU);
    let _ = std::fs::remove_dir_all(&neu);
    std::fs::create_dir_all(&neu).map_err(fehler)?;

    let ergebnis = tauri::async_runtime::spawn_blocking({
        let neu = neu.clone();
        let pfad = PathBuf::from(&pfad);
        move || -> Result<Kopf, String> {
            let datei = std::io::BufReader::new(std::fs::File::open(&pfad).map_err(fehler)?);
            let kopf = openany_sicherung::lesen(datei, &passphrase, &neu).map_err(fehler)?;
            let db = neu.join("openany.sqlite");
            if !db.is_file() {
                return Err(openany_sicherung::SicherungFehler::KeineSicherung.to_string());
            }
            // Oeffnen prueft den Stand (eine neuere Datei wird abgewiesen)
            // und zieht eine aeltere nach -- jetzt, nicht erst beim Start.
            let s = openany_store::Speicher::oeffnen(&db).map_err(fehler)?;
            s.eingespielt().map_err(fehler)?;
            Ok(kopf)
        }
    })
    .await
    .map_err(fehler)?;

    // Was Android in den Zwischenspeicher kopiert hat, braucht es nach dem
    // Oeffnen nicht mehr. Bei einem Tippfehler in der Passphrase bleibt es,
    // damit man nicht noch einmal waehlen muss (fort mit `verwerfen`).
    match &ergebnis {
        Ok(_) => {
            if let Ok(p) = im_arbeitsordner(&zustand, &pfad) {
                let _ = std::fs::remove_file(p);
            }
        }
        Err(_) => {
            let _ = std::fs::remove_dir_all(&neu);
        }
    }
    ergebnis.map(|kopf| Geoeffnet {
        kopf,
        mit_anmeldung: neu.join(ANMELDUNG).is_file(),
    })
}

/// Die geoeffnete Sicherung doch nicht einspielen.
#[tauri::command]
pub async fn sicherung_verwerfen(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(zustand.ordner.join(NEU));
    let _ = std::fs::remove_dir_all(arbeitsordner(&zustand));
    Ok(())
}

/// Eine Sicherung ganz lesen, bevor das Geraet geleert wird
/// (docs/plan-sichern-und-leeren.md, S4): Passphrase, jedes Stueck, und dass
/// sie vollstaendig ist und die Datenbank traegt. Ausgepackt wird nichts.
/// Die Oberflaeche prueft die eigene Kopie vor dem Weitergeben und am
/// Schreibtisch dazu die Datei, wo sie gespeichert wurde.
#[tauri::command]
pub async fn sicherung_pruefen(pfad: String, passphrase: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let datei = std::io::BufReader::new(std::fs::File::open(&pfad).map_err(fehler)?);
        let (_, namen) = openany_sicherung::pruefen(datei, &passphrase).map_err(fehler)?;
        let hat = |n: &str| namen.iter().any(|x| x == n);
        if !hat("openany.sqlite") || !hat(VOLLSTAENDIG) {
            return Err(openany_sicherung::SicherungFehler::KeineSicherung.to_string());
        }
        Ok(())
    })
    .await
    .map_err(fehler)?
}

/// Das Geraet leeren -- erst nach der Rueckfrage, und nur, wenn die
/// Oberflaeche die Sicherung vorher geprueft hat. Vorgemerkt wird hier
/// ([`crate::sicherung::datenordner::leeren_vormerken`], das Konto im Telefon geht
/// sofort), geleert beim Start. Cache und Verlauf der Webansicht gehen
/// jetzt, ihren localStorage leert die Oberflaeche nach dem Neustart
/// ([`webspeicher_abholen`]). Auf dem Schreibtisch startet die Schale gleich neu,
/// auf Android tut das die Oberflaeche (`openanyAblage.neuStarten`).
#[tauri::command]
pub async fn geraet_leeren(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<(), String> {
    use tauri::Manager;
    crate::sicherung::datenordner::leeren_vormerken(&zustand.ordner).map_err(fehler)?;
    for (_, fenster) in app.webview_windows() {
        let _ = fenster.clear_all_browsing_data();
    }

    #[cfg(not(target_os = "android"))]
    app.restart();
    #[cfg(target_os = "android")]
    {
        let _ = app;
        Ok(())
    }
}

/// Was die Oberflaeche nach diesem Start in ihren Webspeicher (localStorage)
/// schreiben soll -- einmal, danach `None`:
///
/// - eingespielt: die Werte aus der Sicherung,
/// - geleert: nichts (eine leere Liste),
/// - sonst `None`, und der Webspeicher bleibt, wie er ist.
///
/// Die Oberflaeche leert ihn dann selbst und laedt neu. Vor dem Neustart
/// ginge es nicht: Android schreibt ihn verzoegert auf die Platte, und das
/// Beenden kaeme dem zuvor.
#[tauri::command]
pub async fn webspeicher_abholen(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Option<Webspeicher>, String> {
    Ok(webspeicher_nehmen(
        &zustand.ordner,
        zustand
            .geleert
            .swap(false, std::sync::atomic::Ordering::Relaxed),
    ))
}

fn webspeicher_nehmen(ordner: &Path, geleert: bool) -> Option<Webspeicher> {
    let p = ordner.join(crate::sicherung::datenordner::WEBSPEICHER);
    let eingespielt = std::fs::read(&p)
        .ok()
        .and_then(|b| serde_json::from_slice::<Webspeicher>(&b).ok());
    let _ = std::fs::remove_file(&p);
    eingespielt.or(geleert.then(Webspeicher::new))
}

/// Bestaetigt: beim naechsten Start ersetzt sie das Bisherige. Auf dem
/// Schreibtisch startet das Programm gleich neu; auf Android tut das die
/// Oberflaeche (`openanyAblage.neuStarten`).
#[tauri::command]
pub async fn sicherung_einspielen(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<(), String> {
    let neu = zustand.ordner.join(NEU);
    if !neu.join("openany.sqlite").is_file() {
        return Err("No backup opened.".into());
    }
    std::fs::write(neu.join(BEREIT), b"").map_err(fehler)?;

    #[cfg(not(target_os = "android"))]
    app.restart();
    #[cfg(target_os = "android")]
    {
        let _ = app;
        Ok(())
    }
}

/// Was hier wartet, an seine Stelle -- und das dortige fort. Fehlt es, ist es
/// schon umgezogen (oder war nie in der Sicherung).
fn ersetzen(quelle: &Path, ziel: &Path) -> std::io::Result<()> {
    if !quelle.exists() {
        return Ok(());
    }
    if ziel.is_dir() {
        std::fs::remove_dir_all(ziel)?;
    }
    if let Some(d) = ziel.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::rename(quelle, ziel)
}

/// Beim Start, bevor die Datenbank offen ist. Ein Ordner ohne `BEREIT` ist
/// eine abgebrochene Rueckfrage und kommt fort.
///
/// **Ein Abbruch mittendrin verliert nichts**: Der naechste Start macht
/// weiter. Zuerst geht nur das Bisherige; erst danach ([`BEGONNEN`]) zieht
/// Neues ein, Stueck fuer Stueck, und was noch wartet, liegt unangetastet in
/// [`NEU`].
pub fn einspielen_falls_bereit(ordner: &Path) -> std::io::Result<()> {
    let neu = ordner.join(NEU);
    if !neu.exists() {
        return Ok(());
    }
    let begonnen = neu.join(BEGONNEN).is_file();
    if !neu.join(BEREIT).is_file() || !(begonnen || neu.join("openany.sqlite").is_file()) {
        return std::fs::remove_dir_all(&neu);
    }

    let vollstaendig = neu.join(VOLLSTAENDIG).is_file();
    let dateien: &[&str] = if vollstaendig {
        crate::sicherung::datenordner::DATEIEN
    } else {
        ALTE_DATEIEN
    };
    if !begonnen {
        bisheriges_fort(ordner, &neu, vollstaendig, dateien)?;
        std::fs::write(neu.join(BEGONNEN), b"")?;
    }

    for (pfad, archiv) in crate::sicherung::datenordner::TRESOR {
        if let Some(t) = klartext(&neu.join(archiv))? {
            tresor::ablage(ordner.join(pfad)).schreiben(&t)?;
        }
    }
    let datenbank = |o: &Path, n: &str| o.join(format!("openany.sqlite{n}"));
    if datenbank(&neu, "").is_file() {
        for n in ["-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(datenbank(ordner, n));
        }
    }
    for n in ["", "-wal", "-shm"] {
        ersetzen(&datenbank(&neu, n), &datenbank(ordner, n))?;
    }
    ersetzen(&neu.join("inhalte"), &ordner.join("inhalte"))?;
    if vollstaendig {
        for n in crate::sicherung::datenordner::matrix_ordner(&neu) {
            ersetzen(&neu.join(&n), &ordner.join(&n))?;
        }
    }
    std::fs::create_dir_all(ordner.join("nah"))?;
    for n in dateien {
        ersetzen(&neu.join(n), &ordner.join(n))?;
    }
    // Der Webspeicher wartet auf die Oberflaeche. Eine Sicherung ohne ihn
    // laesst den bisherigen, wie er ist.
    ersetzen(
        &neu.join(WEBSPEICHER),
        &ordner.join(crate::sicherung::datenordner::WEBSPEICHER),
    )?;

    // Mit Ausweis: zu dessen Konto verbunden, getauscht wird beim Start.
    // Ohne: getrennt von openany.de. Die uebrigen Einstellungen sind die aus
    // der Sicherung (vollstaendig) oder die dieses Geraets (aelter).
    let pfad = ordner.join("einstellungen.json");
    let bisher = Einstellungen::lesen(&pfad);
    let anmeldung: Option<Anmeldung> =
        klartext(&neu.join(ANMELDUNG))?.and_then(|t| serde_json::from_str(&t).ok());
    match anmeldung {
        Some(a) => {
            ablage(ordner, "anyid-ausweis").schreiben(&a.ausweis)?;
            std::fs::write(ordner.join(crate::konto::kontoanlage::TAUSCH_FAELLIG), b"")?;
            Einstellungen {
                openany_basis: a.openany_basis,
                anyid_basis: a.anyid_basis,
                kontoname: a.kontoname,
                ..bisher
            }
            .schreiben(&pfad)?;
        }
        None => bisher.ohne_openany().schreiben(&pfad)?,
    }

    // Zuerst die Bestaetigung: Reisst das Aufraeumen ab, raeumt der naechste
    // Start nur noch auf -- der Ausweis ist dann vielleicht schon getauscht.
    std::fs::remove_file(neu.join(BEREIT))?;
    std::fs::remove_dir_all(&neu)
}

/// Eine Klartextdatei der Sicherung; `None`: nicht dabei.
fn klartext(pfad: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(pfad) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Die Daten dieses Geraets fort. Laesst sich beliebig oft wiederholen; die
/// Sicherung in `neu` bleibt, wie sie ist.
fn bisheriges_fort(
    ordner: &Path,
    neu: &Path,
    vollstaendig: bool,
    dateien: &[&str],
) -> std::io::Result<()> {
    // Fehlt ein Tresor-Eintrag in einer vollstaendigen Sicherung, hatte das
    // Geraet ihn nicht: fort. In einer aelteren fehlt manches nur, weil es
    // damals nicht mitkam: Dann bleibt das Eigene dieses Geraets -- ausser
    // beim Postfach und bei Matrix, die schon immer ersetzt bzw. verworfen
    // wurden.
    for (pfad, archiv) in crate::sicherung::datenordner::TRESOR {
        if klartext(&neu.join(archiv))?.is_none()
            && (vollstaendig || *archiv == POSTFACH || *archiv == MATRIX_SITZUNG)
        {
            let _ = tresor::ablage(ordner.join(pfad)).vergessen();
        }
    }
    // Der Ausweis kommt aus der Anmeldung; der openany-Schluessel wird nach
    // dem Tausch neu geholt.
    for name in ["anyid-ausweis", "openany-schluessel"] {
        let _ = ablage(ordner, name).vergessen();
    }

    for n in ["", "-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(ordner.join(format!("openany.sqlite{n}")));
    }
    let _ = std::fs::remove_dir_all(ordner.join("inhalte"));
    for n in crate::sicherung::datenordner::matrix_ordner(ordner) {
        let _ = std::fs::remove_dir_all(ordner.join(n));
    }
    for n in dateien {
        let _ = std::fs::remove_file(ordner.join(n));
    }
    let _ = std::fs::remove_file(ordner.join(crate::sicherung::datenordner::WEBSPEICHER));
    if !vollstaendig {
        // Was beim Server gemeldet ist, meldet die naechste Kopplung neu.
        // Der Stand der Geheimnisse gehoert zu den bisherigen Daten: Bliebe
        // er, hielte er alles, was die Sicherung nicht kennt, fuer geloescht.
        for n in [
            "direktpost.json",
            "geheimnisstand.json",
            "webspeicher-gemeldet.json",
            "webspeicher-mitgebracht.json",
        ] {
            let _ = std::fs::remove_file(ordner.join(n));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schreib(p: &Path, inhalt: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, inhalt).unwrap();
    }

    #[test]
    fn ohne_bestaetigung_bleibt_alles_wie_es_ist() {
        let o = tempfile::tempdir().unwrap();
        let o = o.path();
        schreib(&o.join("openany.sqlite"), "alt");
        schreib(&o.join(NEU).join("openany.sqlite"), "neu");

        einspielen_falls_bereit(o).unwrap();

        assert_eq!(
            std::fs::read_to_string(o.join("openany.sqlite")).unwrap(),
            "alt"
        );
        assert!(!o.join(NEU).exists());
    }

    #[test]
    fn bestaetigt_ersetzt_die_daten_und_behaelt_das_geraet() {
        let o = tempfile::tempdir().unwrap();
        let o = o.path();
        schreib(&o.join("openany.sqlite"), "alt");
        schreib(&o.join("openany.sqlite-wal"), "alt-wal");
        schreib(&o.join("inhalte/ab/alt"), "alt");
        schreib(&o.join("nah/angenommen.json"), "alt");
        schreib(&o.join("nah/identitaet.json"), "geraet");
        schreib(&o.join("nah/gepaart.json"), "paare");
        schreib(&o.join("ausweise/anyid-ausweis"), "ausweis");
        schreib(&o.join("matrix-abc/x"), "sitzung");
        schreib(&o.join("matrix/x"), "erstes-konto");
        schreib(
            &o.join("einstellungen.json"),
            r#"{"openany_basis":"https://openany.de","geraetename":"Tablet"}"#,
        );

        let n = o.join(NEU);
        schreib(&n.join("openany.sqlite"), "neu");
        schreib(&n.join("inhalte/cd/neu"), "neu");
        schreib(&n.join("nah/angenommen.json"), "neu");
        schreib(&n.join(POSTFACH), "[]");
        schreib(&n.join(BEREIT), "");

        einspielen_falls_bereit(o).unwrap();

        assert_eq!(
            std::fs::read_to_string(o.join("openany.sqlite")).unwrap(),
            "neu"
        );
        assert!(!o.join("openany.sqlite-wal").exists());
        assert!(!o.join("inhalte/ab/alt").exists());
        assert!(o.join("inhalte/cd/neu").exists());
        assert_eq!(
            std::fs::read_to_string(o.join("nah/angenommen.json")).unwrap(),
            "neu"
        );
        assert_eq!(
            std::fs::read_to_string(o.join("nah/identitaet.json")).unwrap(),
            "geraet"
        );
        assert_eq!(
            std::fs::read_to_string(o.join("nah/gepaart.json")).unwrap(),
            "paare"
        );
        assert!(!o.join("ausweise/anyid-ausweis").exists());
        assert!(!o.join("matrix-abc").exists());
        assert!(
            !o.join("matrix").exists(),
            "auch der Ordner des ersten Kontos"
        );
        assert_eq!(
            std::fs::read_to_string(o.join("ausweise/postfach")).unwrap(),
            "[]"
        );

        let e = Einstellungen::lesen(&o.join("einstellungen.json"));
        assert_eq!(e.openany_basis, "");
        assert_eq!(e.geraetename, "Tablet");
        assert!(!n.exists(), "auch der Klartext des Postfachs ist fort");
    }

    /// Bricht das Einspielen ab -- der Akku leer, das Programm beendet --,
    /// macht der naechste Start weiter. Jede Stelle einmal versperrt: Danach
    /// ist alles da, was in der Sicherung stand.
    #[test]
    fn ein_abbruch_beim_einspielen_verliert_nichts() {
        for sperre in [
            "ausweise/postfach",
            "ausweise/nachrichten-konto",
            "openany.sqlite",
            "nah/gepaart.json",
            "webspeicher-einspielen.json",
            "ausweise/anyid-ausweis",
            "einstellungen.json",
        ] {
            let o = tempfile::tempdir().unwrap();
            let o = o.path();
            let n = o.join(NEU);
            for (p, t) in [
                ("openany.sqlite", "neu"),
                ("inhalte/cd/neu", "foto"),
                ("matrix/state.sqlite3", "raum"),
                (POSTFACH, "[postfach]"),
                (crate::sicherung::datenordner::NACHRICHTENKONTO, "konto"),
                ("nah/gepaart.json", "paare"),
                ("einstellungen.json", r#"{"geraetename":"Tablet"}"#),
                (WEBSPEICHER, "{}"),
                (
                    ANMELDUNG,
                    r#"{"ausweis":"a","openany_basis":"https://openany.beispiel.test","anyid_basis":"https://id.beispiel.test","kontoname":"Anna"}"#,
                ),
                (VOLLSTAENDIG, ""),
                (BEREIT, ""),
            ] {
                schreib(&n.join(p), t);
            }
            bisheriges_fort(o, &n, true, crate::sicherung::datenordner::DATEIEN).unwrap();
            schreib(&n.join(BEGONNEN), "");
            // Ein Ordner, wo eine Datei hin soll, mit etwas darin.
            let im_weg = o.join(sperre);
            schreib(&im_weg.join("x/y"), "");
            let halb = einspielen_falls_bereit(o);
            if halb.is_err() {
                assert!(n.join(BEREIT).exists(), "{sperre}");
                std::fs::remove_dir_all(&im_weg).unwrap();
                einspielen_falls_bereit(o).unwrap();
            }

            let lies = |p: &str| std::fs::read_to_string(o.join(p)).unwrap();
            assert_eq!(lies("openany.sqlite"), "neu", "{sperre}");
            assert_eq!(lies("inhalte/cd/neu"), "foto");
            assert_eq!(lies("matrix/state.sqlite3"), "raum");
            assert_eq!(lies("ausweise/postfach"), "[postfach]");
            assert_eq!(lies("ausweise/nachrichten-konto"), "konto");
            assert_eq!(lies("ausweise/anyid-ausweis"), "a");
            assert_eq!(lies("nah/gepaart.json"), "paare");
            let e = Einstellungen::lesen(&o.join("einstellungen.json"));
            assert_eq!(
                (e.kontoname.as_str(), e.geraetename.as_str()),
                ("Anna", "Tablet")
            );
            assert!(!n.exists(), "kein Klartext bleibt liegen");
        }
    }

    /// Abgerissen erst beim Aufraeumen: Der Ausweis ist vielleicht schon
    /// getauscht und wird nicht noch einmal geschrieben.
    #[test]
    fn nach_dem_einspielen_wird_nur_noch_aufgeraeumt() {
        let o = tempfile::tempdir().unwrap();
        let o = o.path();
        schreib(&o.join("openany.sqlite"), "neu");
        schreib(&o.join("ausweise/anyid-ausweis"), "getauscht");
        schreib(&o.join(NEU).join(ANMELDUNG), "{}");
        schreib(&o.join(NEU).join(BEGONNEN), "");
        einspielen_falls_bereit(o).unwrap();
        let lies = |p: &str| std::fs::read_to_string(o.join(p)).unwrap();
        assert_eq!(lies("openany.sqlite"), "neu");
        assert_eq!(lies("ausweise/anyid-ausweis"), "getauscht");
        assert!(!o.join(NEU).exists());
    }

    /// Bringt die Sicherung den Ausweis mit, gehoert das Geraet danach zu
    /// dessen Konto -- und der Tausch ist fuer den Start vorgemerkt.
    #[test]
    fn mit_ausweis_bleibt_das_konto_verbunden() {
        let o = tempfile::tempdir().unwrap();
        let o = o.path();
        schreib(&o.join("openany.sqlite"), "alt");
        schreib(&o.join("ausweise/anyid-ausweis"), "ausweis-dieses-geraets");
        schreib(
            &o.join("ausweise/openany-schluessel"),
            "schluessel-dieses-geraets",
        );
        schreib(
            &o.join("einstellungen.json"),
            r#"{"geraetename":"Ersatztelefon"}"#,
        );

        let n = o.join(NEU);
        schreib(&n.join("openany.sqlite"), "neu");
        schreib(
            &n.join(ANMELDUNG),
            r#"{"ausweis":"ausweis-aus-der-datei","openany_basis":"https://openany.de","anyid_basis":"https://id.openany.de","kontoname":"Beispiel Probe"}"#,
        );
        schreib(&n.join(BEREIT), "");

        einspielen_falls_bereit(o).unwrap();

        assert_eq!(
            std::fs::read_to_string(o.join("ausweise/anyid-ausweis")).unwrap(),
            "ausweis-aus-der-datei"
        );
        assert!(
            !o.join("ausweise/openany-schluessel").exists(),
            "der Schluessel wird neu geholt"
        );
        assert!(o.join(crate::konto::kontoanlage::TAUSCH_FAELLIG).is_file());
        let e = Einstellungen::lesen(&o.join("einstellungen.json"));
        assert_eq!(e.openany_basis, "https://openany.de");
        assert_eq!(e.anyid_basis, "https://id.openany.de");
        assert_eq!(e.kontoname, "Beispiel Probe");
        assert_eq!(e.geraetename, "Ersatztelefon");
        assert!(!n.exists(), "auch der Ausweis im Klartext ist fort");
    }

    /// Eine vollstaendige Sicherung stellt dasselbe Geraet wieder her:
    /// Identitaet, Paare, Matrix, Einstellungen und Zustand kommen aus der
    /// Datei; was dort fehlt, hatte das Geraet nicht und geht.
    #[test]
    fn vollstaendig_stellt_das_geraet_wieder_her() {
        let o = tempfile::tempdir().unwrap();
        let o = o.path();
        schreib(&o.join("openany.sqlite"), "alt");
        schreib(&o.join("nah/identitaet.json"), "identitaet-alt");
        schreib(&o.join("nah/gepaart.json"), "paare-alt");
        schreib(&o.join("nah/person.json"), "person-alt");
        schreib(&o.join("ausweise/matrix-sitzung"), "sitzung-alt");
        schreib(&o.join("ausweise/nachrichten-schluessel"), "geraet-alt");
        schreib(&o.join("matrix/alt.sqlite3"), "alt");
        schreib(&o.join("kontosiegel.json"), "siegel-alt");
        schreib(
            &o.join("einstellungen.json"),
            r#"{"geraetename":"Leer gemacht"}"#,
        );

        let n = o.join(NEU);
        schreib(&n.join("openany.sqlite"), "neu");
        schreib(&n.join(VOLLSTAENDIG), "");
        schreib(
            &n.join(crate::sicherung::datenordner::NAH_IDENTITAET),
            "identitaet-neu",
        );
        schreib(&n.join(MATRIX_SITZUNG), "sitzung-neu");
        schreib(&n.join("nah/gepaart.json"), "paare-neu");
        schreib(&n.join("matrix/neu.sqlite3"), "neu");
        schreib(&n.join("matrix-ab12/x"), "zweites-konto");
        schreib(&n.join("direktpost.json"), "gemeldet");
        schreib(
            &n.join("einstellungen.json"),
            r#"{"geraetename":"Tablet","openany_basis":"https://openany.de"}"#,
        );
        schreib(&n.join(BEREIT), "");

        einspielen_falls_bereit(o).unwrap();

        let lies = |p: &str| std::fs::read_to_string(o.join(p)).unwrap();
        assert_eq!(lies("nah/identitaet.json"), "identitaet-neu");
        assert_eq!(lies("nah/gepaart.json"), "paare-neu");
        assert!(
            !o.join("nah/person.json").exists(),
            "fehlte in der Sicherung"
        );
        assert_eq!(lies("ausweise/matrix-sitzung"), "sitzung-neu");
        assert!(
            !o.join("ausweise/nachrichten-schluessel").exists(),
            "fehlte in der vollstaendigen Sicherung"
        );
        assert!(!o.join("matrix/alt.sqlite3").exists());
        assert_eq!(lies("matrix/neu.sqlite3"), "neu");
        assert_eq!(lies("matrix-ab12/x"), "zweites-konto");
        assert!(!o.join("kontosiegel.json").exists());
        assert_eq!(lies("direktpost.json"), "gemeldet");

        let e = Einstellungen::lesen(&o.join("einstellungen.json"));
        assert_eq!(e.geraetename, "Tablet");
        assert_eq!(e.openany_basis, "", "ohne Ausweis getrennt von openany.de");
        assert!(!n.exists(), "kein Klartext bleibt liegen");
    }

    /// Der ganze Weg ohne Oberflaeche: sammeln, verschluesselt schreiben,
    /// das Geraet leeren, oeffnen, einspielen -- und alles ist wie vorher,
    /// die Matrix-Datenbank samt dem, was noch im WAL stand.
    #[test]
    fn sichern_leeren_einspielen_ergibt_dasselbe_geraet() {
        let o = tempfile::tempdir().unwrap();
        let o = o.path();
        let arbeit = tempfile::tempdir().unwrap();
        let vorher: &[(&str, &str)] = &[
            ("openany.sqlite", "datenbank"),
            ("inhalte/ab/cdef", "foto"),
            ("ausweise/postfach", "[postfach]"),
            ("ausweise/nachrichten-schluessel", "geraet"),
            ("ausweise/nachrichten-konto", "konto"),
            ("ausweise/matrix-sitzung", "[sitzung]"),
            ("nah/identitaet.json", "identitaet"),
            ("nah/gepaart.json", "paare"),
            ("nah/person.json", "person"),
            ("nah/angenommen.json", "angenommen"),
            ("einstellungen.json", r#"{"geraetename":"Tablet"}"#),
            ("kontosiegel.json", "siegel"),
            ("buergen.json", "buergen"),
            ("direktpost.json", "gemeldet"),
            ("geheimnisstand.json", "stand"),
            ("webspeicher-gemeldet.json", "werte"),
            ("matrix/notiz.txt", "x"),
        ];
        for (p, inhalt) in vorher {
            schreib(&o.join(p), inhalt);
        }
        let matrix = rusqlite::Connection::open(o.join("matrix/state.sqlite3")).unwrap();
        matrix
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE t (x TEXT);
                 INSERT INTO t VALUES ('raum');",
            )
            .unwrap();

        let (beilagen, mehr) = sammeln(o, arbeit.path()).unwrap();
        let mut dateien = vec![("openany.sqlite".to_string(), o.join("openany.sqlite"))];
        dateien.extend(mehr);
        let datei = arbeit.path().join("probe.age");
        let passphrase = "probe probe probe";
        openany_sicherung::schreiben(
            std::fs::File::create(&datei).unwrap(),
            passphrase,
            &Kopf::jetzt("probe", "Tablet"),
            &beilagen,
            &dateien,
        )
        .unwrap();
        drop(matrix);

        // Leeren.
        for e in std::fs::read_dir(o).unwrap().flatten() {
            if e.path().is_dir() {
                std::fs::remove_dir_all(e.path()).unwrap();
            } else {
                std::fs::remove_file(e.path()).unwrap();
            }
        }

        let n = o.join(NEU);
        std::fs::create_dir_all(&n).unwrap();
        openany_sicherung::lesen(std::fs::File::open(&datei).unwrap(), passphrase, &n).unwrap();
        schreib(&n.join(BEREIT), "");
        einspielen_falls_bereit(o).unwrap();

        for (p, inhalt) in vorher {
            if *p == "einstellungen.json" {
                continue;
            }
            assert_eq!(std::fs::read_to_string(o.join(p)).unwrap(), *inhalt, "{p}");
        }
        assert_eq!(
            Einstellungen::lesen(&o.join("einstellungen.json")).geraetename,
            "Tablet"
        );
        let x: String = rusqlite::Connection::open(o.join("matrix/state.sqlite3"))
            .unwrap()
            .query_row("SELECT x FROM t", [], |z| z.get(0))
            .unwrap();
        assert_eq!(x, "raum");
        assert!(!n.exists(), "kein Klartext bleibt liegen");
    }

    /// Eine aeltere Sicherung ohne Identitaet laesst dem Geraet seine eigene.
    #[test]
    fn aelter_laesst_dem_geraet_seine_identitaet() {
        let o = tempfile::tempdir().unwrap();
        let o = o.path();
        schreib(&o.join("openany.sqlite"), "alt");
        schreib(&o.join("nah/identitaet.json"), "identitaet-alt");
        schreib(&o.join("ausweise/nachrichten-schluessel"), "geraet-alt");
        schreib(&o.join("kontosiegel.json"), "siegel-alt");
        schreib(&o.join("geheimnisstand.json"), "stand-alt");

        let n = o.join(NEU);
        schreib(&n.join("openany.sqlite"), "neu");
        schreib(&n.join(BEREIT), "");

        einspielen_falls_bereit(o).unwrap();

        let lies = |p: &str| std::fs::read_to_string(o.join(p)).unwrap();
        assert_eq!(lies("nah/identitaet.json"), "identitaet-alt");
        assert_eq!(lies("ausweise/nachrichten-schluessel"), "geraet-alt");
        assert_eq!(lies("kontosiegel.json"), "siegel-alt");
        // Er kennt Postfaecher, die in der Sicherung fehlen.
        assert!(!o.join("geheimnisstand.json").exists());
    }

    #[test]
    fn inhalte_ohne_halbe_ladungen() {
        let o = tempfile::tempdir().unwrap();
        let w = o.path().join("inhalte");
        schreib(&w.join("ab/cdef"), "x");
        schreib(&w.join(".laden/halb"), "x");

        let liste: Vec<String> = inhalte(&w).into_iter().map(|(n, _)| n).collect();
        assert_eq!(liste, vec!["inhalte/ab/cdef".to_string()]);
    }

    /// Der Webspeicher aus der Sicherung wartet, bis die Oberflaeche ihn
    /// einmal abholt; eine Sicherung ohne ihn laesst nichts Altes liegen.
    #[test]
    fn webspeicher_kommt_einmal_zur_oberflaeche() {
        let o = tempfile::tempdir().unwrap();
        let o = o.path();
        schreib(&o.join("openany.sqlite"), "alt");
        let n = o.join(NEU);
        schreib(&n.join("openany.sqlite"), "neu");
        schreib(&n.join(VOLLSTAENDIG), "");
        schreib(&n.join(WEBSPEICHER), r#"{"openany_theme":"dark"}"#);
        schreib(&n.join(BEREIT), "");

        einspielen_falls_bereit(o).unwrap();

        let w = webspeicher_nehmen(o, false).expect("eingespielt");
        assert_eq!(w.get("openany_theme").map(String::as_str), Some("dark"));
        assert_eq!(webspeicher_nehmen(o, false), None, "nur einmal");

        // Geleert: eine leere Liste, damit die Oberflaeche ihren leert.
        assert_eq!(webspeicher_nehmen(o, true), Some(Webspeicher::new()));

        // Eine Sicherung ohne Webspeicher nimmt einen liegengebliebenen mit.
        schreib(&o.join(crate::sicherung::datenordner::WEBSPEICHER), "{}");
        schreib(&n.join("openany.sqlite"), "neu");
        schreib(&n.join(BEREIT), "");
        einspielen_falls_bereit(o).unwrap();
        assert_eq!(webspeicher_nehmen(o, false), None);
    }
}
