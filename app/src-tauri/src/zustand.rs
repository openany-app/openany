//! Der Zustand des Programms: Speicher, Einstellungen, laufende Vorgaenge --
//! einer je Prozess, geteilt von Fenster, Auffrischer und Wachdienst.

use crate::nah::nahbefehle::NahGastgeber;
use crate::system::einstellungen::Einstellungen;
use anyid_client::{AnyidClient, Tokenspeicher};
use openany_anmeldung::{Anmeldung, Kopplung, OpenanySchalter};
use openany_store::Speicher;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct Zustand {
    pub(crate) ordner: PathBuf,
    /// Die SQLite-Verbindung ist `Send`, aber nicht `Sync` -- deshalb ein
    /// Mutex, und zwar der von tokio: Der Abgleich haelt ihn ueber ein
    /// `await` hinweg, und ein `std::sync::Mutex` waere dabei genau die Falle,
    /// die den ganzen Laufzeitkern blockiert.
    ///
    /// Geteilt (`Arc`), weil auch der Dienst fuer gepaarte Geraete daran muss
    /// -- und zwar derselbe Mutex, sonst schriebe er am Laeufer vorbei.
    pub(crate) speicher: openany_nahbereich::GemeinsamerSpeicher,
    pub(crate) einstellungen: Mutex<Einstellungen>,
    /// Eine laufende Kopplung -- zwischen "Code anzeigen" und "abgeholt".
    pub(crate) kopplung: Mutex<Option<Kopplung>>,
    /// Eine laufende Freischaltung durch ein anderes Geraet (Z4) -- zwischen
    /// "Ziffern anzeigen" und "angemeldet".
    pub(crate) freischaltung: Mutex<Option<crate::konto::freischalten::NeuLauf>>,
    /// Geraete in der Naehe (APK 0.1). `None`, solange er startet oder wenn
    /// er nicht starten konnte -- dann steht der Grund in `nah_fehler`.
    pub(crate) nah: Mutex<Option<openany_nahbereich::Nahbereich>>,
    pub(crate) nah_fehler: Mutex<Option<String>>,
    /// Der eigene Dienst fuer Paaren und Abgleich (Port 53318) und was er
    /// ueber gepaarte Geraete weiss.
    pub(crate) nah_dienst: Mutex<Option<openany_nahbereich::Dienst>>,
    /// Die Identitaet dieses Geraets, einmal aus dem Tresor gelesen
    /// (`geraet_identitaet`).
    pub(crate) identitaet: std::sync::OnceLock<openany_nahbereich::Identitaet>,
    pub(crate) kopplungen: openany_nahbereich::GemeinsameKopplungen,
    pub(crate) gastgeber: Arc<NahGastgeber>,
    /// Die Bytes der Dateien, nach Abdruck (`inhalte/` im App-Ordner).
    /// Geteilt, weil der Dienst sie an gepaarte Geraete ausliefert.
    pub(crate) inhalte: Arc<openany_store::Inhalte>,
    /// Hochladen, die gerade Stück für Stück ankommen.
    pub(crate) hochladungen: crate::dateien::dateibefehle::Hochladungen,
    /// Viele Dateien auf einmal übernehmen: ob der Lauf geht oder pausiert.
    pub(crate) uebernahme: crate::dateien::uebernahme::Steuerung,
    /// Zuletzt ins Fenster gezogene Pfade, bis die Oberfläche das Ziel nennt.
    pub(crate) abgelegt: crate::dateien::ablegen::Abgelegt,
    /// Der Zwischenspeicher des Systems -- dort entstehen Dateien zum Öffnen.
    pub(crate) zwischenspeicher: PathBuf,
    /// Nachrichten: die laufenden Abgleiche mit den Homeservern, je
    /// Matrix-Konto (Kennung), solange das Fenster offen ist.
    pub(crate) matrix:
        Mutex<std::collections::HashMap<String, crate::nachrichten::nachrichtenbefehle::Lauf>>,
    /// Warum ein Matrix-Abgleich zuletzt abbrach, je Konto.
    pub(crate) matrix_fehler: Mutex<std::collections::HashMap<String, String>>,
    /// E-Mail: der laufende Abholer und sein letzter Fehler.
    pub(crate) post: Mutex<crate::nachrichten::mailbefehle::PostLage>,
    /// Gehalten, solange ein Abgleich mit openany.de laeuft -- sonst koennten
    /// der Knopf und der Auffrischer gleichzeitig laufen und dieselben
    /// Originale doppelt hochladen.
    pub(crate) abgleich: Mutex<()>,
    /// Hat dieser Start das Geraet geleert? Die Oberflaeche holt es einmal ab
    /// (`webspeicher_abholen`) und leert dann ihren Webspeicher.
    pub(crate) geleert: std::sync::atomic::AtomicBool,
}

/// Der EINE Zustand dieses Prozesses.
///
/// Auf Android laeuft der Auffrischer (WorkManager) im selben Prozess wie
/// das Fenster -- wenn es eines gibt. Beide muessen an DENSELBEN Speicher,
/// hinter demselben Mutex: Zwei SQLite-Verbindungen in einem Prozess
/// schrieben aneinander vorbei, und der Laeufer hielte seinen Stand fuer den
/// einzigen. Wer zuerst kommt, oeffnet; der andere bekommt denselben.
pub(crate) static GETEILT: std::sync::OnceLock<Arc<Zustand>> = std::sync::OnceLock::new();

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

    pub(crate) fn oeffnen(
        ordner: PathBuf,
        zwischenspeicher: PathBuf,
    ) -> Result<Arc<Zustand>, String> {
        std::fs::create_dir_all(&ordner).map_err(|e| e.to_string())?;

        // Ein vorgemerktes Leeren zuerst, dann eine bestaetigte Sicherung an
        // die Stelle des Bisherigen -- beides, bevor irgendetwas aus dem
        // Datenordner liest. Scheitert es, startet das Programm mit dem, was
        // da ist.
        let geleert =
            crate::sicherung::datenordner::leeren_falls_vorgemerkt(&ordner, &zwischenspeicher)
                .unwrap_or(false);
        let _ = crate::sicherung::sicherungsbefehle::einspielen_falls_bereit(&ordner);
        crate::sicherung::datenordner::verwaistes_wegraeumen(&ordner);

        // Der Buerge fuer weitere Geraete der Mitglieder (docs/plan-buergen.md).
        crate::projekte::buergen::laden(&ordner);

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

    pub(crate) fn einstellungspfad(&self) -> PathBuf {
        self.ordner.join("einstellungen.json")
    }

    /// Unter Android im Tresor (Keystore), sonst als Datei -- siehe `tresor`.
    pub(crate) fn ausweis(&self) -> Box<dyn Tokenspeicher + Send + Sync> {
        crate::konto::tresor::ablage(self.ordner.join("ausweise").join("anyid-ausweis"))
    }

    pub(crate) fn inhalte_wurzel(&self) -> PathBuf {
        self.ordner.join("inhalte")
    }

    pub(crate) fn schluesselablage(&self) -> Box<dyn Tokenspeicher + Send + Sync> {
        crate::konto::tresor::ablage(self.ordner.join("ausweise").join("openany-schluessel"))
    }

    /// Ein Ausweis, dessen Zusage von anyid noch aussteht (openany-anmeldung,
    /// `mit_vormerkung`).
    pub(crate) fn vormerkung(&self) -> Box<dyn Tokenspeicher + Send + Sync> {
        crate::konto::tresor::ablage(self.ordner.join("ausweise").join("ausweis-vorgemerkt"))
    }

    /// Eine Anmeldung aus dem aktuellen Stand der Einstellungen.
    ///
    /// **Bei jedem Aufruf neu und nicht einmal im Zustand.** Die Adressen
    /// koennen sich zwischen zwei Klicks aendern -- ein Client, der beim Start
    /// gebaut wurde, spraeche danach mit der alten Instanz weiter, ohne dass
    /// irgendetwas fehlschluege.
    pub(crate) async fn anmeldung(
        &self,
    ) -> Result<Anmeldung<AnyidClient, OpenanySchalter>, String> {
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
