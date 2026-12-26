//! Die Schale.
//!
//! **Hier steht nur die Verdrahtung.** Abgleich, Speicher, Konfliktentscheidung
//! und Kopplung liegen in `crates/` -- ohne Webview und ohne Emulator pruefbar,
//! mit 99 Tests. Was in dieser Datei steht, ist der Weg von einem Klick zu
//! einem Aufruf und zurueck.
//!
//! ## Die Kernregel dieses Programms
//!
//! **Es funktioniert ohne Anmeldung.** Notizen, Kalender und Kontakte liegen
//! in der lokalen SQLite; wer nie eine Instanz eintraegt, hat trotzdem ein
//! vollstaendiges Programm. Der Abgleich ist ein Zusatz, kein Fundament.
//!
//! Das ist der Unterschied zu `anytail-app`, dessen Schale ohne Kopplung
//! nichts zeigt -- dort sagt der Server, welche Apps es gibt. Die beiden
//! Saetze passen nicht in ein Programm; deshalb sind es zwei Programme, und
//! deshalb faengt hier keine Ansicht mit einer Anmeldung an.
//!
//! ## Wo die Dateien liegen
//!
//! Alles im App-Datenordner, den Tauri je Plattform kennt:
//!
//! ```text
//!   openany.sqlite          Notizen, Kalender, Termine, Kontakte, Marken
//!   einstellungen.json      Adressen der Instanz
//!   ausweise/anyid-ausweis      unter Android verschlossen (Keystore)
//!   ausweise/openany-schluessel unter Android verschlossen (Keystore)
//!   ausweise/matrix-sitzung     unter Android verschlossen (Keystore)
//! ```
//!
//! Die Ausweise liegen hinter `anyid_client::Tokenspeicher`, verschlossen
//! mit einem Schluessel aus dem Keystore bzw. Schluesselbund (`tresor.rs`).

// Die Futures von matrix-sdk sind so tief verschachtelt, dass die Pruefung
// auf `Send` beim Spawnen die Vorgabe (128) sprengt.
#![recursion_limit = "256"]

mod ablagebefehle;
mod ablegen;
mod adressbuch;
mod aktualisierung;
mod anhangbefehle;
mod aufserver;
mod bereichswechsel;
mod buergen;
mod caldav;
mod carddav;
mod chateinheit;
mod dateibefehle;
mod dateihinueber;
mod dateiordnerbefehle;
mod dateischloss;
mod dateiteilen;
mod datenordner;
mod direktbefehle;
mod direktpost;
mod einstellungen;
mod fotowaechter;
mod freigabenspiegel;
mod freischalten;
mod galeriebefehle;
mod geheimnisse;
mod geheimnisstand;
mod geraetebestaetigung;
mod kalenderschloss;
mod kontoanlage;
mod kontonah;
mod mappenteilen;
mod medien;
mod medienserver;
mod meldungsbefehle;
mod nahtakt;
mod notizordnerbefehle;
mod notizschloss;
mod personenbindung;
mod pgpkontakt;
mod planungseinheit;
mod projektkalender;
mod projektmerker;
mod projektschalter;
mod projektwhiteboard;
mod serverkette;
mod serverpruefer;
#[cfg(test)]
mod serververtrauen;
// Auf dem Schreibtisch ruft den Auffrischer niemand -- der Weg ist Android.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod hintergrund;
mod hintergrunddienste;
mod kalenderbefehle;
mod kontaktbefehle;
mod mailbefehle;
mod nachrichtenbefehle;
mod nahbefehle;
mod neue_version;
mod notizbefehle;
mod papierkorbbefehle;
mod postausgang;
mod projektbefehle;
mod projektchat;
mod quellenbefehle;
mod servergegenstelle;
mod sicherschreiben;
mod sicherungsbefehle;
mod sitzungsbefehle;
mod standbild;
mod startuebersicht;
mod systemkalender;
mod systemkontakte;
mod systemname;
mod teilen;
mod tresor;
mod uebernahme;
mod verlinkungen;
mod wachdienst;
mod webspeicher;

use anyid_client::{AnyidClient, Tokenspeicher};
use einstellungen::Einstellungen;
use nahbefehle::{geraet_identitaet, nah_neu_starten, nah_starten, NahGastgeber};
use openany_anmeldung::{Anmeldung, Kopplung, Kopplungsstand, OpenanySchalter};
use openany_client::OpenanyClient;
use openany_store::Speicher;
use openany_sync::Laeufer;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::Manager;
use tokio::sync::Mutex;

/* ── Kleine Helfer für alle Module ────────────────────────────────────── */

/// Ein Fehler als Text, wie ihn die Oberflaeche bekommt: `.map_err(fehler)`.
pub(crate) fn fehler(e: impl ToString) -> String {
    e.to_string()
}

/// Jetzt, als RFC-3339-Zeit.
pub(crate) fn jetzt() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// Jetzt, in Sekunden seit 1970.
pub(crate) fn jetzt_sekunden() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Bytes als Hex, klein geschrieben.
pub(crate) fn hex(d: impl AsRef<[u8]>) -> String {
    d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

pub struct Zustand {
    ordner: PathBuf,
    /// Die SQLite-Verbindung ist `Send`, aber nicht `Sync` -- deshalb ein
    /// Mutex, und zwar der von tokio: Der Abgleich haelt ihn ueber ein
    /// `await` hinweg, und ein `std::sync::Mutex` waere dabei genau die Falle,
    /// die den ganzen Laufzeitkern blockiert.
    ///
    /// Geteilt (`Arc`), weil auch der Dienst fuer gepaarte Geraete daran muss
    /// -- und zwar derselbe Mutex, sonst schriebe er am Laeufer vorbei.
    speicher: openany_nahbereich::GemeinsamerSpeicher,
    einstellungen: Mutex<Einstellungen>,
    /// Eine laufende Kopplung -- zwischen "Code anzeigen" und "abgeholt".
    kopplung: Mutex<Option<Kopplung>>,
    /// Eine laufende Freischaltung durch ein anderes Geraet (Z4) -- zwischen
    /// "Ziffern anzeigen" und "angemeldet".
    freischaltung: Mutex<Option<freischalten::NeuLauf>>,
    /// Geraete in der Naehe (APK 0.1). `None`, solange er startet oder wenn
    /// er nicht starten konnte -- dann steht der Grund in `nah_fehler`.
    nah: Mutex<Option<openany_nahbereich::Nahbereich>>,
    nah_fehler: Mutex<Option<String>>,
    /// Der eigene Dienst fuer Paaren und Abgleich (Port 53318) und was er
    /// ueber gepaarte Geraete weiss.
    nah_dienst: Mutex<Option<openany_nahbereich::Dienst>>,
    /// Die Identitaet dieses Geraets, einmal aus dem Tresor gelesen
    /// (`geraet_identitaet`).
    identitaet: std::sync::OnceLock<openany_nahbereich::Identitaet>,
    kopplungen: openany_nahbereich::GemeinsameKopplungen,
    gastgeber: Arc<NahGastgeber>,
    /// Die Bytes der Dateien, nach Abdruck (`inhalte/` im App-Ordner).
    /// Geteilt, weil der Dienst sie an gepaarte Geraete ausliefert.
    inhalte: Arc<openany_store::Inhalte>,
    /// Hochladen, die gerade Stück für Stück ankommen.
    hochladungen: dateibefehle::Hochladungen,
    /// Viele Dateien auf einmal übernehmen: ob der Lauf geht oder pausiert.
    uebernahme: uebernahme::Steuerung,
    /// Zuletzt ins Fenster gezogene Pfade, bis die Oberfläche das Ziel nennt.
    abgelegt: ablegen::Abgelegt,
    /// Der Zwischenspeicher des Systems -- dort entstehen Dateien zum Öffnen.
    zwischenspeicher: PathBuf,
    /// Nachrichten: die laufenden Abgleiche mit den Homeservern, je
    /// Matrix-Konto (Kennung), solange das Fenster offen ist.
    matrix: Mutex<std::collections::HashMap<String, nachrichtenbefehle::Lauf>>,
    /// Warum ein Matrix-Abgleich zuletzt abbrach, je Konto.
    matrix_fehler: Mutex<std::collections::HashMap<String, String>>,
    /// E-Mail: der laufende Abholer und sein letzter Fehler.
    post: Mutex<mailbefehle::PostLage>,
    /// Gehalten, solange ein Abgleich mit openany.de laeuft -- sonst koennten
    /// der Knopf und der Auffrischer gleichzeitig laufen und dieselben
    /// Originale doppelt hochladen.
    abgleich: Mutex<()>,
    /// Hat dieser Start das Geraet geleert? Die Oberflaeche holt es einmal ab
    /// (`webspeicher_abholen`) und leert dann ihren Webspeicher.
    geleert: std::sync::atomic::AtomicBool,
}

/// Der EINE Zustand dieses Prozesses.
///
/// Auf Android laeuft der Auffrischer (WorkManager) im selben Prozess wie
/// das Fenster -- wenn es eines gibt. Beide muessen an DENSELBEN Speicher,
/// hinter demselben Mutex: Zwei SQLite-Verbindungen in einem Prozess
/// schrieben aneinander vorbei, und der Laeufer hielte seinen Stand fuer den
/// einzigen. Wer zuerst kommt, oeffnet; der andere bekommt denselben.
static GETEILT: std::sync::OnceLock<Arc<Zustand>> = std::sync::OnceLock::new();

/// Nur EINER oeffnet. Ohne diese Sperre oeffneten Fenster und Auffrischer beim
/// allerersten Start beide und zogen beide das Schema nach -- der zweite brach
/// mit „table notizen already exists“ ab, und das Programm stuerzte ab. Auf
/// einem langsamen Telefon (Galaxy S7, Android 8) jedes Mal.
static OEFFNEN: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Zustand {
    /// Den Zustand oeffnen -- oder den schon offenen bekommen.
    ///
    /// Alles, was beim Start einmal aufzuraeumen ist, passiert hier: Der
    /// Papierkorb, halbe Ladungen, zum Oeffnen Verknuepftes. Es passiert
    /// also auch dann, wenn zuerst der Auffrischer den Prozess weckt.
    pub(crate) fn holen(
        ordner: PathBuf,
        zwischenspeicher: PathBuf,
    ) -> Result<Arc<Zustand>, String> {
        // Jede Anfrage an openany.de nennt die App-Version (B37) -- hier, weil
        // auch Auffrischer und Wachdienst diesen Weg nehmen.
        let version = env!("OPENANY_APP_VERSION");
        if !version.is_empty() {
            openany_client::app_version_setzen(version);
        }
        if let Some(z) = GETEILT.get() {
            return Ok(z.clone());
        }
        // Wer hier wartet, findet danach den Zustand des anderen vor.
        let _sperre = OEFFNEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(z) = GETEILT.get() {
            return Ok(z.clone());
        }
        let z = Self::oeffnen(ordner, zwischenspeicher)?;
        let _ = GETEILT.set(z.clone());
        Ok(GETEILT.get().cloned().unwrap_or(z))
    }

    fn oeffnen(ordner: PathBuf, zwischenspeicher: PathBuf) -> Result<Arc<Zustand>, String> {
        std::fs::create_dir_all(&ordner).map_err(|e| e.to_string())?;

        // Ein vorgemerktes Leeren zuerst, dann eine bestaetigte Sicherung an
        // die Stelle des Bisherigen -- beides, bevor irgendetwas aus dem
        // Datenordner liest. Scheitert es, startet das Programm mit dem, was
        // da ist.
        let geleert =
            datenordner::leeren_falls_vorgemerkt(&ordner, &zwischenspeicher).unwrap_or(false);
        let _ = sicherungsbefehle::einspielen_falls_bereit(&ordner);
        datenordner::verwaistes_wegraeumen(&ordner);

        // Der Buerge fuer weitere Geraete der Mitglieder (docs/plan-buergen.md).
        buergen::laden(&ordner);

        // EIN Krypto-Anbieter fuer den ganzen Prozess. Im Baum sind ring und
        // aws-lc-rs beide aktiv, und `ClientConfig::builder()` ohne Anbieter
        // bricht dann ab -- matrix-sdk ruft genau das auf Android. Scheitert
        // es, hat ihn schon jemand gesetzt; das ist ebenso gut.
        let _ = rustls::crypto::ring::default_provider().install_default();

        // **Der Speicher wird beim Start geoeffnet, nicht beim ersten
        // Abgleich.** Ohne Netz und ohne Kopplung ist er das ganze
        // Programm; ein Fenster, das erst nach einer Antwort etwas zeigen
        // kann, ist in der U-Bahn kein Programm.
        let speicher =
            Speicher::oeffnen(ordner.join("openany.sqlite")).map_err(|e| e.to_string())?;
        // Die 30 Tage, die der Papierkorb ansagt. Scheitert das, startet
        // das Programm trotzdem: Aufraeumen ist Beiwerk, die Notizen nicht.
        let _ = speicher.papierkorb_aufraeumen();
        let einstellungen = Einstellungen::lesen(&ordner.join("einstellungen.json"));
        let gepaart_pfad = ordner.join("nah").join("gepaart.json");
        let einstellungen_name = einstellungen.name();

        let inhalte = Arc::new(
            openany_store::Inhalte::oeffnen(ordner.join("inhalte")).map_err(|e| e.to_string())?,
        );
        // Zum Öffnen Verknüpftes vom letzten Mal: fort.
        let _ = std::fs::remove_dir_all(zwischenspeicher.join("oeffnen"));
        // Was keine Zeile mehr nennt, und halbe Ladungen vom letzten Mal.
        if let Ok(benutzt) = speicher.benutzte_abdruecke() {
            let _ = inhalte.aufraeumen(&benutzt);
        }
        let speicher = Arc::new(Mutex::new(speicher));

        Ok(Arc::new(Zustand {
            ordner,
            speicher: speicher.clone(),
            einstellungen: Mutex::new(einstellungen),
            kopplung: Mutex::new(None),
            freischaltung: Mutex::new(None),
            nah: Mutex::new(None),
            nah_fehler: Mutex::new(None),
            nah_dienst: Mutex::new(None),
            identitaet: Default::default(),
            kopplungen: Default::default(),
            gastgeber: Arc::new(NahGastgeber::laden(
                &gepaart_pfad,
                einstellungen_name,
                speicher,
                inhalte.clone(),
            )),
            inhalte,
            hochladungen: Default::default(),
            uebernahme: Default::default(),
            abgelegt: Default::default(),
            zwischenspeicher,
            matrix: Mutex::new(Default::default()),
            matrix_fehler: Mutex::new(Default::default()),
            post: Mutex::new(Default::default()),
            abgleich: Mutex::new(()),
            geleert: geleert.into(),
        }))
    }

    fn einstellungspfad(&self) -> PathBuf {
        self.ordner.join("einstellungen.json")
    }

    /// Unter Android im Tresor (Keystore), sonst als Datei -- siehe `tresor`.
    fn ausweis(&self) -> Box<dyn Tokenspeicher + Send + Sync> {
        tresor::ablage(self.ordner.join("ausweise").join("anyid-ausweis"))
    }

    fn inhalte_wurzel(&self) -> PathBuf {
        self.ordner.join("inhalte")
    }

    fn schluesselablage(&self) -> Box<dyn Tokenspeicher + Send + Sync> {
        tresor::ablage(self.ordner.join("ausweise").join("openany-schluessel"))
    }

    /// Ein Ausweis, dessen Zusage von anyid noch aussteht (openany-anmeldung,
    /// `mit_vormerkung`).
    fn vormerkung(&self) -> Box<dyn Tokenspeicher + Send + Sync> {
        tresor::ablage(self.ordner.join("ausweise").join("ausweis-vorgemerkt"))
    }

    /// Eine Anmeldung aus dem aktuellen Stand der Einstellungen.
    ///
    /// **Bei jedem Aufruf neu und nicht einmal im Zustand.** Die Adressen
    /// koennen sich zwischen zwei Klicks aendern -- ein Client, der beim Start
    /// gebaut wurde, spraeche danach mit der alten Instanz weiter, ohne dass
    /// irgendetwas fehlschluege.
    async fn anmeldung(&self) -> Result<Anmeldung<AnyidClient, OpenanySchalter>, String> {
        let e = self.einstellungen.lock().await.clone();

        if e.anyid_basis.trim().is_empty() || !e.verbunden() {
            return Err("The addresses of anyid and openany are missing.".into());
        }

        let ca = e.ca();
        let anyid = AnyidClient::neu_mit_ca(e.anyid_basis.trim(), ca.as_deref())
            .map_err(|err| err.to_string())?;

        let mut openany = OpenanySchalter::neu(e.openany_basis.trim());

        if let Some(pem) = ca {
            openany = openany.mit_ca(pem);
        }

        Ok(Anmeldung::neu(
            anyid,
            openany,
            e.name(),
            format!(
                "{}/einstellungen/geraete",
                e.anyid_basis.trim().trim_end_matches('/')
            ),
            self.ausweis(),
            self.schluesselablage(),
        )
        .mit_vormerkung(self.vormerkung()))
    }
}

/* ── Was die Oberflaeche zu sehen bekommt ─────────────────────────────── */

#[derive(Serialize)]
pub struct Lage {
    /// Mit openany.de verbunden (die Adresse steht)? Sagt nichts ueber die
    /// Ausweise -- das ist `gekoppelt`.
    verbunden: bool,
    /// Liegen beide Ausweise? **Beide** -- mit dem einen allein laesst sich
    /// nichts abgleichen, mit dem anderen nichts erneuern.
    gekoppelt: bool,
    geraetename: String,
    /// Wie das Geraet heisst, solange `geraetename` leer ist -- grau im Feld.
    geraetename_vorgabe: String,
    /// Der Name des verbundenen Kontos; leer, solange er nicht bekannt ist.
    kontoname: String,
    ordner: String,
    /// Womit Ausweise und Geraeteschluessel verschlossen sind (tresor.rs):
    /// `keystore`, `schluesselbund` oder `offen`.
    tresor: &'static str,
    /// Was der letzte Lauf gemeldet hat -- `None`, wenn er durchlief.
    ///
    /// **Damit bekommt das pulsierende Logo eine Bedeutung.** In der Webapp
    /// ist es Zierde; hier heisst es "die Verbindung steht". Ein Programm,
    /// das offline arbeiten kann, muss den Unterschied zeigen koennen --
    /// sonst sieht ein drei Stunden alter Stand aus wie ein frischer.
    letzter_fehler: Option<String>,
    letzter_lauf: Option<String>,
    /// Laeuft gerade ein Abgleich mit openany.de -- vom Knopf oder vom
    /// Auffrischer im Hintergrund? Dann ist ein fehlender letzter Lauf kein
    /// „offline", sondern „noch nicht fertig" (ein langer Erstlauf mit grossen
    /// Videos stuende sonst stundenlang als offline da).
    abgleich_laeuft: bool,
    kontingent_voll: bool,
    /// openany.de hat den Geraeteschluessel abgewiesen, und dieses Geraet hat
    /// daraufhin seine Ausweise vergessen (`zurueckgezogen_vergessen`). Statt
    /// „offline" heisst es dann: neu koppeln -- Warten hilft nicht.
    zurueckgezogen: bool,
}

/// Was ein Lauf meldet, wenn openany.de den Geraeteschluessel nicht mehr
/// annimmt (`OpenanyError::SchluesselUngueltig`).
fn schluessel_abgewiesen(fehler: &str) -> bool {
    fehler.contains(&openany_client::OpenanyError::SchluesselUngueltig.to_string())
}

/// Hat openany.de den Schluessel abgewiesen, ist dieses Geraet zurueckgezogen
/// worden (oder ein neuerer Zugang desselben Geraets hat ihn abgeloest).
/// Wiederholen macht ihn nicht wieder gueltig. Also beide Ausweise
/// vergessen -- wie nach dem Abmelden: Dann bietet die Abgleich-Kachel das
/// Koppeln ueber ein anderes Geraet an, und ein Koppeln in der Naehe holt
/// das Konto (kontonah.rs), statt an der toten Datei zu scheitern. Die
/// Inhalte auf dem Geraet bleiben.
///
/// Vorher fragen, ob der Server einen Abschied dazu hat: Er gibt ihn nur
/// gegen diesen Schluessel heraus. Kommt keine Antwort, bleibt der
/// Schluessel bis zum naechsten Lauf.
async fn zurueckgezogen_vergessen(zustand: &Arc<Zustand>, bericht: &openany_sync::Bericht) {
    if !bericht.fehler.iter().any(|f| schluessel_abgewiesen(f)) {
        return;
    }
    if let Some(client) = server_client(zustand).await {
        let gemerkt = match client.konto_abschied().await {
            Ok(abschied) => kontoanlage::abschied_merken(&zustand.ordner, abschied.as_ref()),
            Err(e) => Err(std::io::Error::other(e.to_string())),
        };
        if let Err(e) = gemerkt {
            eprintln!("Abgleich: Abschied nicht gelesen: {e}");
            return;
        }
    }
    if let Ok(anmeldung) = zustand.anmeldung().await {
        if let Err(e) = anmeldung.abmelden() {
            eprintln!("Abgleich: Ausweise nicht vergessen: {e}");
        }
    }
}

#[derive(Serialize)]
pub struct Kopplungsanzeige {
    /// Anzeigen, nicht verschicken -- abgeholt wird nie mit ihm.
    code: String,
    bestaetigen_url: String,
    intervall: u64,
    ablauf_in: u64,
}

impl Kopplungsanzeige {
    /// Was die Oberflaeche von einer Kopplung sehen darf.
    ///
    /// Der Verifier bleibt drin: Er ist das Geheimnis, mit dem abgeholt wird,
    /// und er hat in keiner Ansicht etwas zu suchen.
    fn aus(kopplung: &Kopplung) -> Self {
        Self {
            code: kopplung.code.clone(),
            bestaetigen_url: kopplung.browserziel.clone(),
            intervall: kopplung.intervall,
            ablauf_in: kopplung.ablauf_in,
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "stand", rename_all = "snake_case")]
pub enum Abholanzeige {
    Wartet {
        intervall: u64,
    },
    Gekoppelt {
        name: String,
    },
    /// Abgelaufen, erfunden, falscher Verifier oder schon abgeholt. Die vier
    /// sind nicht zu unterscheiden, und das ist Absicht.
    Ungueltig,
}

#[derive(Serialize)]
pub struct Abgleichanzeige {
    gezogen: usize,
    geschoben: usize,
    uebersprungen: usize,
    /// Je Grund, wie oft -- damit "uebersprungen 7" eine Auskunft ist und
    /// keine Zahl, die jemand deuten muss (siehe `openany_sync::Bericht`).
    uebersprungen_weil: std::collections::BTreeMap<String, usize>,
    konflikte: usize,
    /// Abgelehnt, weil das Kontingent voll ist; wieder vorgemerkt.
    ohne_platz: usize,
    fehler: Vec<String>,
    belegt: Option<u64>,
    grenze: Option<u64>,
    /// Dateiinhalte, die dieses Geraet nach seiner Regel geholt hat.
    inhalte: Option<openany_sync::InhalteBericht>,
}

/* ── Einstellungen und Lage ───────────────────────────────────────────── */

#[tauri::command]
async fn lage(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<Lage, String> {
    let e = zustand.einstellungen.lock().await.clone();

    // Die Ausweise werden GELESEN und nicht gemerkt: Wer von Hand abmeldet
    // oder die Datei loescht, soll das beim naechsten Blick sehen.
    let gekoppelt = match zustand.anmeldung().await {
        Ok(a) => a.einsatzbereit().unwrap_or(false),
        Err(_) => false,
    };

    // Der Stand gegenueber DIESER Instanz. Ohne eingetragene Adresse gibt es
    // keine Gegenstelle und damit auch nichts zu melden -- das ist kein
    // Fehler, sondern der gewaehlte Zustand "nur auf diesem Geraet".
    let marke = if e.verbunden() {
        zustand.speicher.lock().await.marke(&e.openany_basis).ok()
    } else {
        None
    };

    Ok(Lage {
        verbunden: e.verbunden(),
        gekoppelt,
        geraetename: e.geraetename.clone(),
        geraetename_vorgabe: einstellungen::Einstellungen::vorgabe_name(),
        kontoname: e.kontoname.clone(),
        ordner: zustand.ordner.display().to_string(),
        tresor: tresor::womit(),
        zurueckgezogen: !gekoppelt
            && marke
                .as_ref()
                .and_then(|m| m.letzter_fehler.as_deref())
                .is_some_and(schluessel_abgewiesen),
        letzter_fehler: marke.as_ref().and_then(|m| m.letzter_fehler.clone()),
        letzter_lauf: marke.and_then(|m| m.letzter_lauf),
        abgleich_laeuft: zustand.abgleich.try_lock().is_err(),
        kontingent_voll: e.verbunden() && e.kontingent_voll,
    })
}

/// Den Namen dieses Geraets speichern (Kachel „Geraete in der Naehe").
/// Die Adressen setzt nur `openany_verbinden`.
#[tauri::command]
async fn einstellungen_speichern(
    zustand: tauri::State<'_, Arc<Zustand>>,
    geraetename: String,
) -> Result<(), String> {
    // EINMAL SPERREN: zwei `lock().await` im selben Ausdruck verklemmen sich
    // -- das Speichern hinge, ohne Fehler.
    let neu = zustand.einstellungen.lock().await.mit_namen(&geraetename);

    neu.schreiben(&zustand.einstellungspfad())
        .map_err(|e| e.to_string())?;

    let name_neu = {
        let mut e = zustand.einstellungen.lock().await;
        let anders = e.name() != neu.name();
        *e = neu;
        anders
    };

    // Ein neuer Name gilt SOFORT in der Naehe: Er steht in jeder Ankuendigung,
    // und die wird beim Start des Nahbereichs festgelegt -- Android beendet die
    // App beim Schliessen oft nicht.
    if name_neu {
        let name = zustand.einstellungen.lock().await.name();
        zustand.gastgeber.name_setzen(name.clone());
        if let Ok(ident) = geraet_identitaet(&zustand) {
            zustand.gastgeber.person_anlegen(&ident, &name);
        }
        nah_neu_starten(zustand.inner().clone()).await;
    }

    Ok(())
}

/* ── Kopplung ─────────────────────────────────────────────────────────── */

/// Impressum, Datenschutz oder AGB von openany.de, fuer die Seite „Ueber". Auch
/// ohne Kopplung: Diese Texte muss jeder lesen koennen.
/// `sprache`: die der Oberflaeche. Gibt es eine Uebersetzung, kommt sie,
/// sonst der deutsche Text -- maßgeblich ist der deutsche.
#[tauri::command]
async fn rechtstext_holen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    art: String,
    sprache: Option<String>,
) -> Result<String, String> {
    if !["impressum", "datenschutz", "agb"].contains(&art.as_str()) {
        return Err("Unknown text.".into());
    }
    let ca = zustand.einstellungen.lock().await.ca();
    openany_client::rechtstext_der_instanz(
        einstellungen::OPENANY,
        &art,
        sprache.as_deref(),
        ca.as_deref(),
    )
    .await
    .ok_or_else(|| "openany.de is not reachable right now.".into())
}

/// „Mit openany.de verbinden": die feste Adresse setzen, bei
/// der Instanz erfragen, wo ihr anyid liegt, und die Kopplung beginnen. Gibt
/// den Code fuer den Browser zurueck.
///
/// Zu einer Instanz gehoert genau ein anyid; das ist keine Wahl, sondern eine
/// Auskunft. Ist openany.de nicht erreichbar, bleibt alles, wie es war.
#[tauri::command]
async fn openany_verbinden(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Kopplungsanzeige, String> {
    openany_vorbereiten(&zustand).await?;
    kopplung_beginnen(zustand).await
}

/// Ist diese App zu alt fuer openany.de (B37)? Dann die Mindestversion, die
/// neben der Versionsnummer als „Bitte aktualisieren“ erscheint -- sonst
/// nichts, auch wenn die Instanz gerade nicht antwortet.
#[tauri::command]
async fn app_mindestversion(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Option<String>, String> {
    Ok(zu_alt_fuer_openany(&zustand).await)
}

pub(crate) async fn zu_alt_fuer_openany(zustand: &Zustand) -> Option<String> {
    let ca = zustand.einstellungen.lock().await.ca();
    openany_client::mindestversion_der_instanz(einstellungen::OPENANY, ca.as_deref())
        .await
        .filter(|min| openany_client::zu_alt(env!("OPENANY_APP_VERSION"), min))
}

/// Die feste Adresse setzen und bei der Instanz erfragen, wo ihr anyid liegt
/// -- vor jeder Kopplung, ob ueber den Browser oder ueber ein anderes Geraet.
pub(crate) async fn openany_vorbereiten(zustand: &Zustand) -> Result<(), String> {
    let ca = zustand.einstellungen.lock().await.ca();
    let anyid = openany_client::anyid_der_instanz(einstellungen::OPENANY, ca.as_deref())
        .await
        .ok_or("openany.de is not reachable right now. Check the connection and try again.")?;
    let neu = zustand.einstellungen.lock().await.mit_openany(&anyid);
    neu.schreiben(&zustand.einstellungspfad())
        .map_err(|e| e.to_string())?;
    *zustand.einstellungen.lock().await = neu;
    Ok(())
}

async fn kopplung_beginnen(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Kopplungsanzeige, String> {
    let anmeldung = zustand.anmeldung().await?;
    let kopplung = anmeldung
        .koppeln_beginnen()
        .await
        .map_err(|e| e.to_string())?;

    let anzeige = Kopplungsanzeige::aus(&kopplung);

    *zustand.kopplung.lock().await = Some(kopplung);

    Ok(anzeige)
}

/// Laeuft hier noch eine Kopplung? -- gefragt beim Aufbau der Oberflaeche.
///
/// **WARUM ES DAS BRAUCHT.** Die Kopplung geht ueber zwei Programme: Hier
/// steht der Code, bestaetigt wird im Browser. Wer dorthin wechselt, laesst
/// dieses Fenster los -- und Android baut die Webansicht beim Zurueckkommen
/// neu auf. Die Oberflaeche haette den Code dann vergessen, obwohl er im
/// Zustand des Programms unveraendert weiterliegt, und mit ihm den Takt, der
/// nachfragt, ob schon bestaetigt wurde -- die Bestaetigung im Browser kaeme
/// bei niemandem an.
#[tauri::command]
async fn kopplung_laeuft(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Option<Kopplungsanzeige>, String> {
    Ok(zustand
        .kopplung
        .lock()
        .await
        .as_ref()
        .map(Kopplungsanzeige::aus))
}

#[tauri::command]
async fn kopplung_abholen(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<Abholanzeige, String> {
    let laufend = zustand.kopplung.lock().await.clone();

    let Some(kopplung) = laufend else {
        return Ok(Abholanzeige::Ungueltig);
    };

    let anmeldung = zustand.anmeldung().await?;

    match anmeldung
        .koppeln_abholen(&kopplung)
        .await
        .map_err(|e| e.to_string())?
    {
        Kopplungsstand::Wartet { intervall } => Ok(Abholanzeige::Wartet { intervall }),
        Kopplungsstand::Gekoppelt { name } => {
            *zustand.kopplung.lock().await = None;
            kontoname_merken(&zustand, &name).await;

            Ok(Abholanzeige::Gekoppelt { name })
        }
        Kopplungsstand::Ungueltig => {
            *zustand.kopplung.lock().await = None;

            Ok(Abholanzeige::Ungueltig)
        }
    }
}

/// Den Kontonamen fuer die Anzeige ablegen. Die Kopplung haengt nicht daran:
/// Scheitert das Schreiben, fehlt nur die Anzeige.
pub(crate) async fn kontoname_merken(zustand: &Zustand, name: &str) {
    let neu = zustand.einstellungen.lock().await.mit_kontoname(name);
    if neu.schreiben(&zustand.einstellungspfad()).is_ok() {
        *zustand.einstellungen.lock().await = neu;
    }
}

/// Beide Ausweise vergessen.
///
/// **Das ist kein Widerruf.** Drueben leben beide weiter, bis sie dort
/// widerrufen werden. Die Oberflaeche sagt das dazu; ein Programm, das
/// "abgemeldet" mit "widerrufen" verwechselt, laesst nach einem
/// Geraeteverlust einen Zugang offen, von dem der Mensch glaubt, er sei zu.
#[tauri::command]
async fn abmelden(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<(), String> {
    verbindung_vergessen(&zustand).await
}

/// Ausweise, laufende Kopplung und Adresse vergessen -- fuer „Verbindung
/// trennen" und nach dem Loeschen des Kontos (direktpost::konto_loeschen).
pub(crate) async fn verbindung_vergessen(zustand: &Zustand) -> Result<(), String> {
    zustand.ausweis().vergessen().map_err(|e| e.to_string())?;
    zustand
        .schluesselablage()
        .vergessen()
        .map_err(|e| e.to_string())?;
    zustand
        .vormerkung()
        .vergessen()
        .map_err(|e| e.to_string())?;
    kontoanlage::abschied_merken(&zustand.ordner, None).map_err(|e| e.to_string())?;
    *zustand.kopplung.lock().await = None;
    // „Verbindung trennen": auch die Adresse fort -- danach ist
    // die App wieder nur auf diesem Geraet. Die Daten hier bleiben.
    let neu = zustand.einstellungen.lock().await.ohne_openany();
    neu.schreiben(&zustand.einstellungspfad())
        .map_err(|e| e.to_string())?;
    *zustand.einstellungen.lock().await = neu;

    Ok(())
}

/* ── Abgleich ─────────────────────────────────────────────────────────── */

/// Beim naechsten Lauf wieder bei null anfangen -- also den BESTAND holen.
///
/// **Wozu.** Die Marke sagt „so weit kenne ich die Gegenstelle". Steht sie auf
/// 0, fragt der Laeufer nicht nach Aenderungen, sondern nach dem Bestand
/// (serverseitig `ChangeLog::bestand`). Das ist der Weg fuer ein Geraet, das
/// nachweislich etwas verpasst hat.
///
/// Ohne diesen Knopf hiesse der einzige Ausweg „loeschen und neu
/// einrichten".
///
/// **Es loescht nichts.** Was hier liegt, bleibt liegen; es kommt nur alles
/// noch einmal herueber und wird dabei zusammengefuehrt. Ein zweiter Abgleich
/// derselben Sache ist kein Streitfall, sondern ein Upsert auf denselben
/// Stand.
#[tauri::command]
async fn bestand_neu_holen(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<(), String> {
    let basis = zustand.einstellungen.lock().await.openany_basis.clone();

    if basis.trim().is_empty() {
        return Err("No instance entered.".into());
    }

    let speicher = zustand.speicher.lock().await;

    speicher
        .fremde_marke_setzen(basis.trim(), 0)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn abgleichen(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<Abgleichanzeige, String> {
    server_abgleich(&zustand, true).await
}

/// Der Abgleich mit openany.de -- fuer den Knopf UND fuer den Auffrischer im
/// Hintergrund (`hintergrund.rs`). Eine Fassung, damit beide dasselbe tun.
///
/// `inhalte_auch`: nach dem Lauf die Bytes holen und hinaufbringen. Im
/// Hintergrund auf einer Mobilfunkleitung lieber nicht -- die Liste ist
/// klein, ein Original nicht.
/// Die Antwort, wenn schon ein Abgleich laeuft -- die Oberflaeche erkennt
/// sie und meldet das freundlich statt als Fehler (App.vue).
pub(crate) const LAEUFT_SCHON: &str = "A sync with openany.de is already running.";

/// Nach einem Lauf: Was an Schluesseln verschluesselter Inhalte aus Koepfen
/// kam, in den Speicher (docs/plan-dateien-e2e.md, 7b) -- und den Bericht
/// unveraendert weiterreichen.
fn schluessel_nachtragen(
    speicher: &Speicher,
    gegenstelle: &servergegenstelle::ServerGegenstelle,
    bericht: openany_sync::Bericht,
) -> openany_sync::Bericht {
    for k in gegenstelle.gezogene_schluessel() {
        let _ = speicher.inhaltsschluessel_merken(&k);
    }
    for (uuid, abdruck) in gegenstelle.gezogene_dort() {
        let _ = speicher.sache_dort_merken(gegenstelle.basis_adresse(), &uuid, &abdruck);
    }
    bericht
}

pub(crate) async fn server_abgleich(
    zustand: &Arc<Zustand>,
    inhalte_auch: bool,
) -> Result<Abgleichanzeige, String> {
    // Nur EIN Abgleich zugleich. Wer zu spaet kommt, wartet nicht, sondern
    // erfaehrt es: Der laufende tut ohnehin, was der zweite wollte.
    let Ok(_sperre) = zustand.abgleich.try_lock() else {
        return Err(LAEUFT_SCHON.into());
    };

    let e = zustand.einstellungen.lock().await.clone();

    if !e.verbunden() {
        return Err("No instance entered.".into());
    }

    let Some(schluessel) = zustand
        .schluesselablage()
        .lesen()
        .map_err(|err| err.to_string())?
    else {
        return Err("This device is not paired.".into());
    };

    let client = OpenanyClient::neu_mit_ca(&e.openany_basis, &schluessel, e.ca().as_deref())
        .map_err(|err| err.to_string())?;

    // Die Nachrichtenschluessel melden, falls noch nicht geschehen
    // (direktpost.rs) -- damit andere an dieses Geraet verschluesseln koennen,
    // bevor es selbst etwas schreibt -- und mit dem Konto-Schluessel das
    // Adressbuch ver- und entschluesseln (adressbuch.rs). Ohne ihn (wartet
    // auf Freigabe) laeuft der Abgleich trotzdem, nur ohne verschluesselte
    // Kontakte.
    let adressbuch = direktpost::adressbuch(zustand, &client).await;
    let mit_schluessel = adressbuch.is_some();

    // Frisch freigegeben: Was vorher verschluesselt vorbeikam, ging hier
    // nicht auf -- alles noch einmal holen (loescht nichts, s. `bestand_neu_holen`).
    let wartet = adressbuch_wartet_marke(zustand);
    if mit_schluessel && wartet.exists() {
        let speicher = zustand.speicher.lock().await;
        speicher
            .fremde_marke_setzen(OpenanyClient::basis(&client), 0)
            .map_err(|err| err.to_string())?;
        let _ = std::fs::remove_file(&wartet);
    }

    // Seit Stand 27 merkt sich das Geraet je Datei und Bild, welcher Inhalt
    // drueben daran haengt (`sache_dort`). Ist das noch leer, obwohl schon
    // verschluesselt wurde: einmal alles neu holen -- die Koepfe fuellen es,
    // statt dass jeder Inhalt noch einmal hinaufginge.
    if mit_schluessel {
        let speicher = zustand.speicher.lock().await;
        let basis = OpenanyClient::basis(&client);
        let leer = speicher
            .sachen_dort(basis)
            .map(|d| d.is_empty())
            .unwrap_or(false);
        let schon_verschluesselt = speicher
            .alle_inhaltsschluessel()
            .map(|k| !k.is_empty())
            .unwrap_or(false);
        if leer && schon_verschluesselt {
            speicher
                .fremde_marke_setzen(basis, 0)
                .map_err(|err| err.to_string())?;
        }
    }

    // Eigene geteilte Mappen (6c) -- ihre Notizen reisen mit deren Schluessel.
    let freigaben = if mit_schluessel {
        mappenteilen::eigene(zustand, &client).await?
    } else {
        Vec::new()
    };

    // Einmal alles neu holen, wenn hier etwas geteilt ist: Was ein Mitglied
    // hineinschrieb, waehrend sich seine Unterschrift nicht pruefen liess, kann
    // fehlen, obwohl die Marke schon dahinter steht.
    let nachgelesen = zustand.ordner.join("freigaben-nachgelesen");
    if mit_schluessel && !nachgelesen.exists() {
        if !freigaben.is_empty() {
            zustand
                .speicher
                .lock()
                .await
                .fremde_marke_setzen(OpenanyClient::basis(&client), 0)
                .map_err(|err| err.to_string())?;
        }
        let _ = std::fs::write(&nachgelesen, b"");
    }

    // Schluessel verschluesselter Inhalte (docs/plan-dateien-e2e.md, 7b):
    // VOR dem Lauf, der Speicher ist waehrenddessen gesperrt.
    // Dazu, was in welcher eigenen Freigabe liegt (7c) -- ebenso vorher.
    let (inhaltsschluessel, dateifreigaben) = {
        let speicher = zustand.speicher.lock().await;
        (
            speicher.alle_inhaltsschluessel().unwrap_or_default(),
            mappenteilen::dateifreigaben(&speicher, &freigaben),
        )
    };

    let gegenstelle = servergegenstelle::ServerGegenstelle::neu(client)
        .mit_adressbuch(adressbuch)
        .mit_zustand(zustand.clone())
        .mit_freigaben(freigaben)
        .mit_dateifreigaben(dateifreigaben)
        .mit_inhaltsschluesseln(inhaltsschluessel);

    // Der Lauf sperrt den Speicher nur je Schritt (openany_sync::Speicherzugang):
    // Die Gegenstelle darf waehrend des Laufs selbst hinein, etwa um einen
    // Projektschluessel zu pruefen, und die Oberflaeche bleibt bedienbar.
    let lauf = Laeufer::neu(&*zustand.speicher, &gegenstelle, e.name())
        .lauf()
        .await;
    let mut bericht = schluessel_nachtragen(&*zustand.speicher.lock().await, &gegenstelle, lauf);

    if gegenstelle.verpasst() > 0 {
        let _ = std::fs::write(&wartet, b"");
    }

    // Was schiefging, steht in der Anzeige -- und hier, damit es auch ohne
    // Oberflaeche zu sehen ist.
    for f in &bericht.fehler {
        eprintln!("Abgleich: {f}");
    }
    zurueckgezogen_vergessen(zustand, &bericht).await;

    // Projektnamen eigener Projekte verschluesseln, die noch im Klartext
    // liegen (docs/plan-projektchat-e2e.md, 3c) -- nur nach einem Lauf ohne
    // Fehler.
    if mit_schluessel && bericht.durchgelaufen() {
        projektchat::namen_umstellen(zustand, gegenstelle.client()).await;
    }
    // Das Folgende braucht nur den Konto-Schluessel, keinen fehlerfreien
    // Lauf: Ein einzelner Fehler irgendwo hielte sonst Personenbindung und
    // geteilte Kalender ganz auf.
    if mit_schluessel {
        // Welche Person dieses Geraet im Nahbereich ist -- fuer das Einladen
        // aus der Ferne (docs/plan-projekte-eine-art.md, E1).
        personenbindung::melden(zustand, gegenstelle.client()).await;
        // Geteilte Kalender lesen (docs/plan-kalender-bearbeiten.md) --
        // die eigenen gehen mit dem Abgleich selbst hinaus.
        projektkalender::auffrischen(zustand, gegenstelle.client()).await;
    }

    // Erst NACH dem Lauf und ohne gesperrten Speicher: Inhalte koennen
    // Minuten dauern, und die Oberflaeche soll bedienbar bleiben.
    //
    // Beide Richtungen, anders als bei einem Geraet in der Naehe: Der Server
    // holt sich nichts, er wartet. Was hier liegt und dort fehlt, muss diese
    // Seite hinbringen.
    let inhalte = if bericht.durchgelaufen() && inhalte_auch {
        let gegenstelle = wegweiser_bauen(zustand, gegenstelle).await?;
        let mut zusammen = dateibefehle::fehlende_vom_server_holen(zustand, &gegenstelle).await;
        let hinauf = dateibefehle::fehlende_hinauf(zustand, &gegenstelle).await;

        zusammen.geholt += hinauf.geholt;
        zusammen.fehler.extend(hinauf.fehler);

        // NACHREICHEN. Ein hier angelegter Anhang zeigt auf ein Bild, dessen
        // Bytes eben erst hinuebergingen -- der Server legt das Bild erst
        // damit an und hat den Anhang deshalb im Lauf davor uebergangen. Er
        // ist wieder vorgemerkt (`Bericht::offen`); ein zweiter Lauf bringt
        // ihn jetzt, wo das Ziel drueben steht. Nur dann: Ohne Bytes und
        // ohne Offenes waere es ein Lauf, der nichts zu tun hat.
        if bericht.offen > 0 && hinauf.geholt > 0 {
            let lauf = Laeufer::neu(&*zustand.speicher, &gegenstelle, e.name())
                .lauf()
                .await;
            let zweiter =
                schluessel_nachtragen(&*zustand.speicher.lock().await, &gegenstelle, lauf);
            bericht.dazu(zweiter);
        }

        Some(zusammen)
    } else {
        None
    };

    // Videos und Fotos, deren Inhalt jetzt hier liegt, aber noch ohne
    // Vorschau: machen und zum Server schicken (galeriebefehle.rs) -- der
    // Server rechnet keine Vorschau. Auch im
    // Hintergrund -- der Auffrischer ruft genau diese Funktion.
    galeriebefehle::standbilder_nachziehen(zustand).await;

    if let Some(stand) = bericht.speicher {
        let voll = bericht.ohne_platz > 0
            || stand.grenze.is_some_and(|g| stand.belegt >= g)
            || inhalte
                .as_ref()
                .map_or(e.kontingent_voll, |i| i.kontingent_voll);
        let mut jetzt = zustand.einstellungen.lock().await;
        if jetzt.kontingent_voll != voll {
            jetzt.kontingent_voll = voll;
            let _ = jetzt.schreiben(&zustand.einstellungspfad());
        }
    }

    Ok(Abgleichanzeige {
        gezogen: bericht.gezogen,
        geschoben: bericht.geschoben,
        uebersprungen: bericht.uebersprungen,
        uebersprungen_weil: bericht.gruende,
        konflikte: bericht.konflikte,
        ohne_platz: bericht.ohne_platz,
        fehler: bericht.fehler,
        belegt: bericht.speicher.map(|s| s.belegt),
        grenze: bericht.speicher.and_then(|s| s.grenze),
        inhalte,
    })
}

/// Liegt, solange beim Server verschluesselte Kontakte liegen, die dieses
/// Geraet noch nicht lesen kann -- fuer den Hinweis im Adressbuch und das
/// Nachholen nach der Freigabe.
fn adressbuch_wartet_marke(zustand: &Zustand) -> std::path::PathBuf {
    zustand.ordner.join("adressbuch-wartet")
}

/// Ein Client fuer die eingetragene Instanz -- oder `None`, wenn dieses
/// Geraet keine hat oder nicht gekoppelt ist.
///
/// Fuer die Projektstroeme: Sie sprechen mit derselben Instanz und demselben
/// Schluessel wie der persoenliche Lauf, nur unter anderen Adressen.
pub(crate) async fn server_client(zustand: &Arc<Zustand>) -> Option<OpenanyClient> {
    let e = zustand.einstellungen.lock().await.clone();

    if !e.verbunden() {
        return None;
    }

    let schluessel = zustand.schluesselablage().lesen().ok()??;

    OpenanyClient::neu_mit_ca(&e.openany_basis, &schluessel, e.ca().as_deref()).ok()
}

pub(crate) async fn server_gegenstelle(
    zustand: &Arc<Zustand>,
) -> Option<servergegenstelle::ServerGegenstelle> {
    let e = zustand.einstellungen.lock().await.clone();

    if !e.verbunden() {
        return None;
    }

    let schluessel = zustand.schluesselablage().lesen().ok()??;
    let client =
        OpenanyClient::neu_mit_ca(&e.openany_basis, &schluessel, e.ca().as_deref()).ok()?;

    wegweiser_bauen(zustand, servergegenstelle::ServerGegenstelle::neu(client))
        .await
        .ok()
}

/// Die beiden Tabellen bauen, mit denen die Gegenstelle uebersetzen kann.
///
/// Erst jetzt, nach dem Lauf: Was drueben neu ist, steht hier auch erst seit
/// eben, und ein Wegweiser von vorher kennte es nicht.
async fn wegweiser_bauen(
    zustand: &Arc<Zustand>,
    gegenstelle: servergegenstelle::ServerGegenstelle,
) -> Result<servergegenstelle::ServerGegenstelle, String> {
    let speicher = zustand.speicher.lock().await;

    let mut wegweiser = std::collections::BTreeMap::new();

    for d in speicher.lebendige_dateien().map_err(|e| e.to_string())? {
        /*
         * ZWEI STROEME, ZWEI ADRESSEN. Ein Bild hat ein Original und eine
         * Vorschau; ein Abdruck zeigt auf genau einen von beiden.
         *
         * Beide brauchen eine Adresse: `dateibefehle::fehlend` meldet die
         * Vorschauen IMMER zum Holen an, auch bei "bei Bedarf".
         *
         * Die Vorschau zuerst, und das ist nicht Geschmack: Traegt ein Bild
         * denselben Abdruck fuer beides -- bei einem Bild, das kleiner ist
         * als seine Vorschau, faellt die Verkleinerung auf das Original
         * zurueck -- dann soll das ORIGINAL gewinnen. Es ist die
         * vollstaendige Antwort; die Vorschau waere nur zufaellig dieselbe.
         */
        if let Some(v) = d.vorschau {
            wegweiser.insert(v, ("file_node_vorschau".to_string(), d.uuid.clone()));
        }
        if let Some(a) = d.abdruck {
            wegweiser.insert(a, ("file_node".to_string(), d.uuid));
        }
    }

    /*
     * ANHAENGE BRAUCHEN EINE EIGENE ZEILE IM WEGWEISER.
     *
     * Ein Bild an einer Notiz kommt drueben nicht als eigene Datei (Regel 1),
     * also steht es nicht in `lebendige_dateien` und faende hier keine
     * Adresse. Sein Ziel ist aber eine gewoehnliche Datei -- geholt wird es
     * also als `file_node_vorschau` beziehungsweise `file_node`.
     */
    for a in speicher.anhaenge_alle().map_err(|e| e.to_string())? {
        if let Some(v) = a.vorschau {
            wegweiser.insert(v, ("file_node_vorschau".to_string(), a.ziel_uuid.clone()));
        }
        if let Some(d) = a.abdruck {
            wegweiser.insert(d, ("file_node".to_string(), a.ziel_uuid));
        }
    }

    Ok(gegenstelle.mit_wegweiser(wegweiser))
}

/* ── Start ────────────────────────────────────────────────────────────── */

/// Der Einstiegspunkt.
///
/// **Die Anmerkung ist auf Android keine Zierde, sondern der Einstieg
/// selbst.** Dort startet kein Binaerprogramm, sondern das System laedt
/// `libopenany_app_lib.so` und ruft eine Funktion darin. Ohne
/// `mobile_entry_point` entsteht sie nicht -- der Bau laeuft durch, und erst
/// das Zusammensetzen des APK bricht ab mit "does not include required
/// runtime symbols". Auf dem Schreibtisch faellt das nie auf, weil dort
/// `main()` ruft.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn starten() {
    let bau = tauri::Builder::default();
    // Muss als erstes Plugin stehen: Ein zweiter Start zeigt nur das Fenster
    // des ersten, das vielleicht versteckt im Hintergrund laeuft.
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    let bau = bau.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        hintergrunddienste::schreibtisch::fenster_zeigen(app);
    }));
    let bau = bau.plugin(tauri_plugin_opener::init());
    // Fingerabdruck, Gesicht oder Gerätecode (geraetebestaetigung.rs).
    #[cfg(any(target_os = "android", target_os = "ios", target_os = "macos"))]
    let bau = bau.plugin(tauri_plugin_biometric::init());
    // Die Dialoge des Systems -- nur auf dem Schreibtisch (ablagebefehle.rs).
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let bau = bau
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![hintergrunddienste::schreibtisch::STILLER_START]),
        ))
        .on_window_event(|fenster, ereignis| match ereignis {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                hintergrunddienste::schreibtisch::beim_schliessen(fenster, api);
            }
            tauri::WindowEvent::DragDrop(e) => ablegen::beim_ziehen(fenster, e),
            _ => {}
        });
    bau.setup(|app| {
        // Derselbe Ordner, den auf Android auch der Auffrischer nennt
        // (`Auffrischer.kt`: dataDir und cacheDir): `app_data_dir` ist
        // dort `getDataDir` ohne Zusatz. Weicht das je ab, oeffnet der
        // Hintergrund eine ZWEITE Datenbank -- und niemand merkt es.
        let ordner = app.path().app_data_dir()?;
        let zwischenspeicher = app.path().app_cache_dir()?;
        let zustand = Zustand::holen(ordner, zwischenspeicher)?;
        app.manage(zustand.clone());

        // Geraete in der Naehe: im Hintergrund, damit das Fenster nicht auf
        // Netz und Zertifikat wartet. Scheitert es (Port belegt, kein
        // Netz), laeuft das Programm ohne -- und sagt, warum.
        tauri::async_runtime::spawn(nah_starten(zustand.clone()));
        // Eine eben eingespielte Sicherung mit Ausweis: tauschen
        // (docs/plan-registrierung-app.md, A2). Oder ein Konto, dessen
        // Anlegen unterbrochen wurde: zu Ende bringen.
        tauri::async_runtime::spawn({
            let zustand = zustand.clone();
            async move {
                kontoanlage::tauschen_falls_faellig(zustand.clone()).await;
                if let Err(e) = kontoanlage::fortsetzen(&zustand).await {
                    eprintln!("Konto anlegen: noch offen: {e}");
                }
            }
        });
        // Zugaenge reisen nur noch in der Naehe (docs/plan-geheimnisse-laufend.md,
        // K6-5): der Schluessel des Geheimnis-Platzes auf openany.de geht;
        // seine Merkliste raeumt datenordner::verwaistes_wegraeumen weg.
        let _ = tresor::ablage(zustand.ordner.join("ausweise").join("geheimnisplatz")).vergessen();
        tauri::async_runtime::block_on(dateibefehle::regel_festlegen(&zustand));
        nahtakt::starten(zustand.clone());

        // Auffrischen und Wachdienst auf dem Schreibtisch, solange das
        // Programm laeuft (hintergrunddienste.rs). Unter Android plant das
        // System beides.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        hintergrunddienste::schreibtisch::starten(app.handle(), &zustand);
        // Mappen, die mit einem Ordner verbunden sind (notizordnerbefehle.rs).
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        notizordnerbefehle::schreibtisch::starten(app.handle(), &zustand);
        // Ordner, die mit Dateien oder Dokumenten verbunden sind (D4).
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        dateiordnerbefehle::schreibtisch::starten(app.handle(), &zustand);
        // Neue Version? Dann ein Hinweis in den Nachrichten (neue_version.rs).
        neue_version::beim_start(app.handle().clone(), zustand.clone());

        // Nachrichten: Ist ein Matrix-Konto verbunden, gleich abgleichen
        // -- im Hintergrund, ein Homeserver darf das Fenster nicht aufhalten.
        tauri::async_runtime::spawn(nachrichtenbefehle::starten(
            app.handle().clone(),
            zustand.clone(),
        ));
        // Eine Übernahme vom letzten Mal fortsetzen.
        uebernahme::beim_start(app.handle(), &zustand);
        // Neue Fotos automatisch (D5): Wächter einplanen, Verschlucktes nachholen.
        fotowaechter::beim_start(app.handle(), &zustand);
        // Der Kalenderdienst für andere Programme (K5, nur Desktop).
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        caldav::beim_start(&zustand);
        // Kalender im Kalender des Telefons (K1).
        #[cfg(target_os = "android")]
        systemkalender::beim_start(&zustand);
        // Kontakte im Adressbuch des Telefons (K4).
        #[cfg(target_os = "android")]
        systemkontakte::beim_start(&zustand);
        // E-Mail: ist ein Postfach verbunden, im Hintergrund abholen.
        tauri::async_runtime::spawn(mailbefehle::starten(app.handle().clone(), zustand));

        Ok(())
    })
    .invoke_handler(tauri::generate_handler![
        wachdienst::fenster_sichtbar,
        uebernahme::uebernahme_waehlen,
        uebernahme::uebernahme_stand,
        uebernahme::uebernahme_pausieren,
        uebernahme::uebernahme_nicht_uebernommen,
        uebernahme::uebernahme_abschliessen,
        uebernahme::uebernahme_abbrechen,
        uebernahme::uebernahme_vergessen,
        ablegen::uebernahme_ablegen,
        medien::medien_uebersicht,
        medien::medien_uebernehmen,
        teilen::geteilt_stand,
        teilen::geteilt_uebernehmen,
        teilen::geteilt_verwerfen,
        fotowaechter::fotos_automatisch_stand,
        fotowaechter::fotos_automatisch_setzen,
        systemkalender::systemkalender_stand,
        systemkalender::systemkalender_setzen,
        systemkontakte::systemkontakte_stand,
        systemkontakte::systemkontakte_setzen,
        caldav::kalenderdienst_stand,
        caldav::kalenderdienst_setzen,
        caldav::kalenderdienst_neues_kennwort,
        lage,
        einstellungen_speichern,
        openany_verbinden,
        sicherungsbefehle::sicherung_vorschlag,
        kontoanlage::konto_anlegen_beginnen,
        kontoanlage::konto_anlegen_stand,
        kontoanlage::konto_anlegen_abbrechen,
        kontoanlage::konto_fristen,
        kontoanlage::konto_abschied,
        kontoanlage::konto_bestaetigen,
        kontoanlage::konto_aktiv,
        kontoanlage::sicherung_anbieten,
        meldungsbefehle::meldungen_lesen,
        meldungsbefehle::meldung_antworten,
        meldungsbefehle::meldung_stand_setzen,
        sicherungsbefehle::sicherung_anlegen,
        sicherungsbefehle::sicherung_ablegen,
        ablagebefehle::sicherung_waehlen,
        ablagebefehle::aufs_geraet,
        aktualisierung::aktualisierung_version,
        aktualisierung::aktualisierung_lage,
        aktualisierung::aktualisierung_installieren,
        hintergrunddienste::hintergrund_lage,
        notizordnerbefehle::notizordner_liste,
        notizordnerbefehle::notizordner_verbinden,
        notizordnerbefehle::notizordner_trennen,
        notizordnerbefehle::notizordner_zeigen,
        dateiordnerbefehle::dateiordner_liste,
        dateiordnerbefehle::dateiordner_verbinden,
        dateiordnerbefehle::dateiordner_trennen,
        dateiordnerbefehle::dateiordner_zeigen,
        hintergrunddienste::hintergrund_setzen,
        sicherungsbefehle::sicherung_oeffnen,
        sicherungsbefehle::sicherung_verwerfen,
        sicherungsbefehle::sicherung_einspielen,
        sicherungsbefehle::sicherung_pruefen,
        sicherungsbefehle::geraet_leeren,
        sicherungsbefehle::webspeicher_abholen,
        kopplung_laeuft,
        kopplung_abholen,
        abmelden,
        abgleichen,
        bestand_neu_holen,
        notizbefehle::notizbuch_liste,
        notizbefehle::notizbuch_notiz,
        notizbefehle::notizbuch_anlegen,
        notizbefehle::notizbuch_aendern,
        notizbefehle::notizbuch_mappen,
        notizbefehle::notizbuch_anhaenge,
        verlinkungen::notizbuch_verlinkungen,
        verlinkungen::notizbuch_verlinkung_entfernen,
        notizbefehle::notizbuch_mappe_anlegen,
        notizbefehle::notizbuch_mappe_umbenennen,
        notizbefehle::notizbuch_druckfassung_setzen,
        quellenbefehle::notizbuch_quellen_lesen,
        app_mindestversion,
        neue_version::neue_version,
        neue_version::app_hinweise,
        neue_version::app_hinweis_gelesen,
        neue_version::app_hinweis_loeschen,
        direktpost::nachrichtenschluessel_lage,
        freischalten::freischaltung_beginnen,
        freischalten::freischaltung_laeuft,
        freischalten::freischaltung_schritt,
        freischalten::freischaltung_abbrechen,
        freischalten::freischaltanfragen,
        freischalten::anfrage_freischalten,
        freischalten::fremde_anmeldung_bestaetigen,
        freischalten::anfrage_ablehnen,
        direktpost::nachrichtenschluessel_ablehnen,
        direktpost::nachrichtenschluessel_zurueckziehen,
        direktpost::nachrichtenschluessel_wechseln,
        direktpost::konto_loeschen,
        direktpost::support_senden,
        direktpost::sicherheitsnummer,
        direktpost::sicherheitsnummer_bestaetigen,
        direktpost::sicherheitsnummer_aufheben,
        direktpost::sicherheitsnummer_stand,
        direktpost::sicherheitsnummern_geaendert,
        projektschalter::projekt_anlegen,
        projektschalter::projekte_gruendungen,
        projektschalter::projekt_einschalten,
        projektschalter::projekt_ausschalten,
        projektchat::projekt_server_umbenennen,
        quellenbefehle::notizbuch_quellen_speichern,
        notizbefehle::notizbuch_mappe_loeschen,
        notizbefehle::notizbuch_titel,
        notizbefehle::notizbuch_aufloesen,
        notizbefehle::notizbuch_tags,
        notizbefehle::notizbuch_rueckverweise,
        notizbefehle::notizbuch_graph,
        notizbefehle::notiz_papierkorb,
        kalenderbefehle::kalenderbuch_kalender,
        kalenderbefehle::kalenderbuch_kalender_anlegen,
        kalenderbefehle::kalenderbuch_kalender_aendern,
        kalenderbefehle::kalenderbuch_kalender_loeschen,
        kalenderbefehle::kalenderbuch_abo_auffrischen,
        kalenderbefehle::kalenderbuch_ics_einlesen,
        kalenderbefehle::kalenderbuch_ics,
        projektwhiteboard::projekt_board,
        projektwhiteboard::projekt_board_speichern,
        mappenteilen::projekt_mappen,
        mappenteilen::projekt_mappe_teilen,
        dateiteilen::projekt_sache_teilen,
        dateiteilen::projekt_freigabe_sachen,
        dateiteilen::projekt_freigabe_holen,
        dateiteilen::projekt_freigabe_bytes,
        dateiteilen::projekt_mappe_anhaenge,
        mappenteilen::projekt_mappe_beenden,
        mappenteilen::projekt_mappe_notizen,
        mappenteilen::projekt_mappe_notiz_speichern,
        mappenteilen::projekt_mappe_notiz_loeschen,
        projektkalender::projekt_kalender,
        projektkalender::projekt_kalender_teilen,
        projektkalender::projekt_kalender_beenden,
        kalenderbefehle::kalenderbuch_termine,
        kalenderbefehle::kalenderbuch_termin_speichern,
        kalenderbefehle::termin_papierkorb,
        kontaktbefehle::adressbuch_kontakte,
        kontaktbefehle::adressbuch_speichern,
        kontaktbefehle::adressbuch_loeschen,
        kontaktbefehle::adressbuch_wartet,
        kontaktbefehle::adressbuch_foto_setzen,
        kontaktbefehle::adressbuch_foto_entfernen,
        papierkorbbefehle::papierkorb_liste,
        papierkorbbefehle::papierkorb_zurueck,
        papierkorbbefehle::papierkorb_endgueltig,
        startuebersicht::start_uebersicht,
        nahbefehle::nah_lage,
        nahbefehle::nah_suchen,
        nahbefehle::nah_koppeln,
        nahbefehle::nah_koppeln_eintippen,
        nahbefehle::nah_koppeln_schliessen,
        nahbefehle::nah_vergessen,
        nahbefehle::nah_person_name,
        nahbefehle::nah_einladen,
        nahbefehle::nah_einladung_bestaetigen,
        nahbefehle::nah_einladung_abbrechen,
        nahbefehle::nah_abgleichen,
        dateibefehle::dateien_liste,
        dateibefehle::dateien_baum,
        dateibefehle::speicher_suchen,
        dateibefehle::dateien_text_offen,
        dateibefehle::datei_text_setzen,
        dateibefehle::datei_ordner_anlegen,
        dateibefehle::datei_umbenennen,
        dateibefehle::datei_verschieben,
        dateibefehle::datei_papierkorb,
        dateibefehle::datei_hochladen_beginnen,
        dateibefehle::datei_hochladen_stueck,
        dateibefehle::datei_hochladen_fertig,
        dateibefehle::datei_ersetzen_fertig,
        rechtstext_holen,
        galeriebefehle::galerie_oeffnen,
        galeriebefehle::galerie_abspieladresse,
        galeriebefehle::galerie_ton_dauer,
        galeriebefehle::galerie_inhalt,
        galeriebefehle::galerie_aufnahme_ablegen,
        galeriebefehle::galerie_standbild_setzen,
        dateibefehle::datei_hochladen_abbrechen,
        dateibefehle::datei_inhalt,
        dateibefehle::datei_oeffnen,
        dateibefehle::datei_aufs_geraet,
        dateibefehle::datei_holen,
        dateibefehle::dokument_ablegen,
        dateibefehle::speicher_lage,
        dateibefehle::speicher_regel_setzen,
        dateibefehle::platz_freigeben,
        dateibefehle::behalten_setzen,
        galeriebefehle::galerie_alben,
        galeriebefehle::galerie_album,
        galeriebefehle::galerie_album_anlegen,
        galeriebefehle::galerie_kamera_album,
        aufserver::auf_server_setzen,
        aufserver::server_belegung,
        aufserver::server_reste,
        aufserver::server_reste_nehmen,
        galeriebefehle::galerie_bilder,
        galeriebefehle::galerie_bild_fertig,
        galeriebefehle::galerie_bild_holen,
        galeriebefehle::galerie_bild_aufs_geraet,
        anhangbefehle::notizbuch_anhang_beginnen,
        anhangbefehle::notizbuch_anhang_fertig,
        anhangbefehle::notizbuch_anhang_oeffnen,
        nachrichtenbefehle::nachrichten_lage,
        nachrichtenbefehle::nachrichten_anmelden,
        nachrichtenbefehle::nachrichten_wartend_anmelden,
        nachrichtenbefehle::nachrichten_wartend_verwerfen,
        webspeicher::webspeicher_stand_melden,
        webspeicher::webspeicher_mitgebracht,
        nachrichtenbefehle::nachrichten_abmelden,
        nachrichtenbefehle::matrix_sitzungen_von,
        nachrichtenbefehle::matrix_sitzungen_abmelden,
        nachrichtenbefehle::matrix_bestaetigung,
        nachrichtenbefehle::matrix_bestaetigen,
        nachrichtenbefehle::matrix_sicherung_anlegen,
        nachrichtenbefehle::nachrichten_standard,
        nachrichtenbefehle::nachrichten_liste,
        nachrichtenbefehle::nachrichten_unterhaltungen,
        nachrichtenbefehle::nachricht_senden,
        nachrichtenbefehle::nachricht_anhang_senden,
        mailbefehle::mail_lage,
        mailbefehle::mail_server_finden,
        mailbefehle::mail_verbinden,
        mailbefehle::mail_trennen,
        mailbefehle::mail_abholen,
        mailbefehle::mail_standard,
        mailbefehle::mail_spam,
        mailbefehle::mail_kein_spam,
        mailbefehle::mail_spam_loeschen,
        mailbefehle::mail_pgp_erzeugen,
        mailbefehle::mail_pgp_einlesen,
        mailbefehle::mail_pgp_entfernen,
        bereichswechsel::speicher_wechsel_vorschlaege,
        bereichswechsel::ordner_bereich_wechseln,
        pgpkontakt::kontakt_pgp_suchen,
        pgpkontakt::kontakt_pgp_datei,
        pgpkontakt::kontakt_pgp_handeln,
        pgpkontakt::mail_als_kontakt,
        mailbefehle::mail_pgp_status,
        mailbefehle::mail_pgp_ausfuhr,
        mailbefehle::mail_pgp_oeffentlich,
        mailbefehle::mail_senden,
        nachrichtenbefehle::nachricht_anhang,
        nachrichtenbefehle::nachrichten_anhang_grenze,
        nachrichtenbefehle::nachricht_gelesen,
        nachrichtenbefehle::nachricht_loeschen,
        projektbefehle::projekte_liste,
        projektbefehle::projekt_mitglieder_server,
        projektbefehle::projekt_mitglieder,
        projektbefehle::projekt_lokal_loeschen,
        projektbefehle::projekt_server_loeschen,
        projektbefehle::projekt_mitglied_entfernen,
        projektbefehle::projekt_austreten,
        chateinheit::projekt_chat,
        chateinheit::projekt_chat_senden,
        chateinheit::projekt_chat_aktion,
        projektbefehle::projekt_chat_ungelesen,
        projektbefehle::projekt_chat_gelesen,
        direktbefehle::nah_nachricht_ziele,
        direktbefehle::nah_blockieren,
        direktbefehle::nah_anfragen,
        direktbefehle::nah_anfragen_erlauben,
        direktbefehle::nah_kontakt_bestaetigen,
        sitzungsbefehle::sitzung_beitreten,
        sitzungsbefehle::sitzung_senden,
        sitzungsbefehle::sitzung_warten,
        sitzungsbefehle::sitzung_zusammenfassen,
        sitzungsbefehle::sitzung_speichern,
        sitzungsbefehle::sitzung_verlassen,
        projektbefehle::projekt_notiz_sperren,
        projektbefehle::projekt_notiz_speichern,
        projektbefehle::projekt_notiz_entsperren,
        projektbefehle::projekt_lokale_freigaben,
        projektbefehle::projekt_lokal_freigeben,
        projektbefehle::projekt_geteilte_notiz,
        projektbefehle::projekt_geteilter_inhalt,
        projektbefehle::projekte_nah_abgleichen,
        projektbefehle::projekte_abgleichen,
        projektbefehle::projekt_abgleichen,
    ])
    .build(tauri::generate_context!())
    .expect("The window could not be opened.")
    .run(|_app, _ereignis| {
        // Klick aufs Dock-Symbol, wenn das Fenster versteckt ist.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _ereignis {
            hintergrunddienste::schreibtisch::fenster_zeigen(_app);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_der_abgewiesene_schluessel_zaehlt_als_zurueckgezogen() {
        assert!(schluessel_abgewiesen("This device key is no longer valid."));
        assert!(schluessel_abgewiesen(
            "delta: This device key is no longer valid."
        ));
        assert!(!schluessel_abgewiesen(
            "Network error: error sending request for url (https://openany.de/api/delta)"
        ));
        assert!(!schluessel_abgewiesen(
            "This device key may not do that (missing permission)."
        ));
    }
}
