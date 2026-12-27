//! Die Ausweise im Tresor -- unter Android verschlossen mit einem Schluessel
//! aus dem Keystore.
//!
//! Drei Dinge machen aus diesem Geraet einen Zugang: das anyid-Geraetetoken,
//! der openany-Geraeteschluessel und die Matrix-Sitzung (samt der Passphrase,
//! mit der das SDK seinen eigenen Speicher verschliesst). Als Klartext in
//! `ausweise/` reisten sie mit jeder Sicherung des Geraets.
//!
//! **Unter Android** verschliesst `Tresor.kt` jeden Ausweis mit
//! AES-256-GCM; der Schluessel liegt im Keystore und verlaesst ihn nie. In der
//! Datei steht die Kennung [`KENNUNG`] und dahinter `IV ‖ Geheimtext ‖ Tag`.
//! Eine Sicherung des Geraets nimmt die Datei mit, aber nicht den Schluessel:
//! Auf einem anderen Geraet ist sie Datenmuell, und das Programm verlangt eine
//! neue Kopplung.
//!
//! **Auf dem Schreibtisch** (docs/plan-desktop.md) **und unter iOS** dasselbe
//! Verfahren: Ein zufaelliger Schluessel liegt im Schluesselbund des Systems
//! (Keychain -- unter iOS der des Geraets, ohne iCloud-Abgleich --,
//! Windows-Anmeldeinformationen, Secret Service), die Datei ist
//! AES-256-GCM-verschlossen. Gibt es keinen Schluesselbund -- ein Linux ohne
//! Secret Service --, bleibt es bei der offenen Datei, und das steht im
//! Protokoll.
//!
//! **Alte Ausweise gehen nicht verloren.** Findet [`Tresorablage::lesen`] eine
//! Datei ohne Kennung, ist das ein offener Ausweis: Er wird gelesen
//! und sofort verschlossen zurueckgeschrieben. Eine Aktualisierung des
//! Programms kostet so keine Kopplung.

use anyid_client::Tokenspeicher;
use std::fs;
use std::io;
use std::path::PathBuf;

/// Woran eine verschlossene Datei zu erkennen ist. Ein Token beginnt nie so --
/// sie sind druckbar und einzeilig.
pub const KENNUNG: &[u8] = b"OATRESOR1\n";

/// Was verschliesst und oeffnet. Unter Android der Keystore, in den Tests
/// eine Attrappe.
pub trait Schloss: Send + Sync {
    fn zu(&self, klar: &[u8]) -> io::Result<Vec<u8>>;

    /// `None`: Das laesst sich nicht mehr oeffnen (Schluessel fort, fremdes
    /// Geraet). Das ist kein Fehler, sondern "not paired".
    fn auf(&self, zu: &[u8]) -> io::Result<Option<Vec<u8>>>;
}

/// Ein Ausweis in einer Datei, verschlossen mit einem [`Schloss`].
pub struct Tresorablage<S: Schloss> {
    pfad: PathBuf,
    schloss: S,
}

impl<S: Schloss> Tresorablage<S> {
    pub fn neu(pfad: impl Into<PathBuf>, schloss: S) -> Self {
        Self {
            pfad: pfad.into(),
            schloss,
        }
    }
}

fn nicht_leer(text: String) -> Option<String> {
    let t = text.trim();

    (!t.is_empty()).then(|| t.to_string())
}

impl<S: Schloss> Tokenspeicher for Tresorablage<S> {
    fn lesen(&self) -> io::Result<Option<String>> {
        let roh = match fs::read(&self.pfad) {
            Ok(roh) => roh,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };

        if let Some(zu) = roh.strip_prefix(KENNUNG) {
            return match self.schloss.auf(zu)? {
                Some(klar) => Ok(nicht_leer(
                    String::from_utf8(klar).map_err(io::Error::other)?,
                )),
                None => Ok(None),
            };
        }

        // Klartext aus der Zeit vor dem Tresor: einmal lesen, gleich
        // verschlossen zurueck. Scheitert das Verschliessen, bleibt der
        // Ausweis trotzdem nutzbar -- lieber einmal Klartext weiter als ein
        // Mensch, der ohne Not neu koppeln muss.
        let Some(token) = nicht_leer(String::from_utf8(roh).map_err(io::Error::other)?) else {
            return Ok(None);
        };

        if let Err(e) = self.schreiben(&token) {
            eprintln!("Vault: old credentials stay unlocked ({e})");
        }

        Ok(Some(token))
    }

    fn schreiben(&self, token: &str) -> io::Result<()> {
        let zu = self.schloss.zu(token.as_bytes())?;

        if let Some(ordner) = self.pfad.parent() {
            fs::create_dir_all(ordner)?;
        }

        // Erst daneben, dann an die Stelle: Ein Absturz mitten im Schreiben
        // hinterlaesst keinen halben Ausweis, der sich nie mehr oeffnet.
        let neu = self.pfad.with_extension("neu");
        fs::write(&neu, [KENNUNG, &zu].concat())?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            fs::set_permissions(&neu, fs::Permissions::from_mode(0o600))?;
        }

        fs::rename(&neu, &self.pfad)
    }

    fn vergessen(&self) -> io::Result<()> {
        match fs::remove_file(&self.pfad) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            anders => anders,
        }
    }
}

/// Liegen die Ausweise hier offen, weil es keinen Schluesselbund gibt (etwa
/// Linux ohne Secret Service)? Fuer den Hinweis in „Meine Geraete" (B22).
pub fn ohne_schluesselbund() -> bool {
    #[cfg(target_os = "android")]
    {
        false
    }

    #[cfg(not(target_os = "android"))]
    {
        !cfg!(test) && schreibtisch::Schluesselbund::holen().is_err()
    }
}

/// Womit die Ausweise hier verschlossen sind -- fuer die Anzeige unter
/// „Abgleich".
pub fn womit() -> &'static str {
    if cfg!(target_os = "android") {
        "keystore"
    } else if ohne_schluesselbund() {
        "offen"
    } else {
        "schluesselbund"
    }
}

/// Die Ablage fuer einen Ausweis -- je nach Plattform.
pub fn ablage(pfad: PathBuf) -> Box<dyn Tokenspeicher + Send + Sync> {
    #[cfg(target_os = "android")]
    {
        Box::new(Tresorablage::neu(pfad, android::Keystore))
    }

    #[cfg(not(target_os = "android"))]
    {
        // Die Tests der Schale fassen den echten Schluesselbund nicht an.
        if cfg!(test) {
            return Box::new(anyid_client::Dateispeicher::neu(pfad));
        }
        match schreibtisch::Schluesselbund::holen() {
            Ok(schloss) => Box::new(Tresorablage::neu(pfad, schloss)),
            Err(e) => {
                eprintln!("Vault: no system keyring, credentials stay in plain files ({e})");
                Box::new(anyid_client::Dateispeicher::neu(pfad))
            }
        }
    }
}

/// Das Schloss auf dem Schreibtisch.
///
/// **Ein Schluessel fuer alle Ausweise**, beim ersten Gebrauch zufaellig
/// erzeugt und im Schluesselbund abgelegt; danach nur noch gelesen und im
/// Prozess gehalten. Je Ausweis ein eigener Eintrag waere ein Dialog des
/// Systems je Ausweis gewesen -- und die Dateien waeren keine anderen.
///
/// In der Datei: `Nonce (12) ‖ Geheimtext ‖ Tag`, dieselbe Form wie unter
/// Android. Laesst sie sich nicht oeffnen (Schluessel fort, andere
/// Installation), ist das wie dort kein Fehler, sondern "nicht gekoppelt".
#[cfg(not(target_os = "android"))]
pub(crate) mod schreibtisch {
    use super::Schloss;
    use aes_gcm::aead::{Aead, AeadCore, KeyInit, OsRng};
    use aes_gcm::{Aes256Gcm, Key, Nonce};
    use std::io;
    use std::sync::OnceLock;

    const DIENST: &str = "de.openany.app";
    const KONTO: &str = "tresor";

    static SCHLUESSEL: OnceLock<Result<[u8; 32], String>> = OnceLock::new();

    pub struct Schluesselbund {
        schluessel: [u8; 32],
    }

    impl Schluesselbund {
        pub fn holen() -> io::Result<Self> {
            let schluessel = SCHLUESSEL
                .get_or_init(|| laden().map_err(|e| e.to_string()))
                .clone()
                .map_err(io::Error::other)?;
            Ok(Self::mit(schluessel))
        }

        pub(super) fn mit(schluessel: [u8; 32]) -> Self {
            Self { schluessel }
        }

        fn chiffre(&self) -> Aes256Gcm {
            Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.schluessel))
        }
    }

    /// Den Schluessel aus dem Schluesselbund nehmen (Leeren,
    /// datenordner.rs). Nur beim Start, bevor ihn jemand geholt hat: Der
    /// naechste Gebrauch legt einen neuen an.
    pub(crate) fn schluessel_vergessen() {
        if let Ok(e) = keyring::Entry::new(DIENST, KONTO) {
            let _ = e.delete_credential();
        }
    }

    fn laden() -> io::Result<[u8; 32]> {
        let eintrag = keyring::Entry::new(DIENST, KONTO).map_err(io::Error::other)?;
        match eintrag.get_secret() {
            Ok(roh) => roh
                .try_into()
                .map_err(|_| io::Error::other("vault key in the keyring has the wrong length")),
            Err(keyring::Error::NoEntry) => {
                let neu: [u8; 32] = Aes256Gcm::generate_key(&mut OsRng).into();
                eintrag.set_secret(&neu).map_err(io::Error::other)?;
                Ok(neu)
            }
            Err(e) => Err(io::Error::other(e)),
        }
    }

    impl Schloss for Schluesselbund {
        fn zu(&self, klar: &[u8]) -> io::Result<Vec<u8>> {
            let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
            let geheim = self
                .chiffre()
                .encrypt(&nonce, klar)
                .map_err(|_| io::Error::other("Vault: encryption failed"))?;
            Ok([nonce.as_slice(), &geheim].concat())
        }

        fn auf(&self, zu: &[u8]) -> io::Result<Option<Vec<u8>>> {
            if zu.len() < 12 + 16 {
                return Ok(None);
            }
            let (nonce, geheim) = zu.split_at(12);
            Ok(self
                .chiffre()
                .decrypt(Nonce::from_slice(nonce), geheim)
                .ok())
        }
    }
}

/// Die Bruecke zu `Tresor.kt`.
///
/// **Warum sich die Klasse selbst anmeldet.** JNI findet die Klassen dieser
/// App nur auf einem Java-Faden (`FindClass` fragt sonst den Klassenlader des
/// Systems). Die Befehle laufen aber auf Faeden von tokio. Deshalb ruft
/// `Tresor.kt` beim Laden `anmelden()` -- auf einem Java-Faden --, und hier
/// wird die Klasse als globale Referenz gehalten. Von ihr aus geht ein Aufruf
/// von jedem Faden.
#[cfg(target_os = "android")]
mod android {
    use super::Schloss;
    use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JValue};
    use jni::{JNIEnv, JavaVM};
    use std::io;
    use std::sync::OnceLock;

    static TRESOR: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

    #[no_mangle]
    pub extern "system" fn Java_de_openany_app_Tresor_anmelden(env: JNIEnv, klasse: JClass) {
        if TRESOR.get().is_some() {
            return;
        }

        if let (Ok(vm), Ok(global)) = (env.get_java_vm(), env.new_global_ref(&klasse)) {
            let _ = TRESOR.set((vm, global));
        }
    }

    pub struct Keystore;

    impl Schloss for Keystore {
        fn zu(&self, klar: &[u8]) -> io::Result<Vec<u8>> {
            rufen("verschliessen", klar)?
                .ok_or_else(|| io::Error::other("The vault returned nothing."))
        }

        fn auf(&self, zu: &[u8]) -> io::Result<Option<Vec<u8>>> {
            rufen("oeffnen", zu)
        }
    }

    fn fehler(e: impl std::fmt::Display) -> io::Error {
        io::Error::other(format!("Vault: {e}"))
    }

    fn rufen(methode: &str, daten: &[u8]) -> io::Result<Option<Vec<u8>>> {
        let (vm, klasse) = TRESOR
            .get()
            .ok_or_else(|| fehler("not registered (Tresor.bereit() was never called)"))?;

        // Dauerhaft angehaengt: Ein tokio-Faden kommt wieder, und jedes Mal
        // an- und abzuhaengen kostet mehr als der Aufruf selbst. Die lokalen
        // Referenzen raeumt der Rahmen darunter ab -- ein angehaengter
        // Faden ohne Java-Rahmen gaebe sie sonst nie frei.
        let mut env = vm.attach_current_thread_permanently().map_err(fehler)?;

        let ergebnis = env.with_local_frame(8, |env| -> jni::errors::Result<Option<Vec<u8>>> {
            let eingabe = env.byte_array_from_slice(daten)?;
            let klasse: &JClass = klasse.as_obj().into();
            let antwort = env
                .call_static_method(
                    klasse,
                    methode,
                    "([B)[B",
                    &[JValue::Object(&JObject::from(eingabe))],
                )?
                .l()?;

            if antwort.is_null() {
                return Ok(None);
            }

            Ok(Some(env.convert_byte_array(JByteArray::from(antwort))?))
        });

        ergebnis.map_err(|e| {
            // Eine Java-Ausnahme bleibt sonst haengen und bricht den
            // naechsten JNI-Aufruf auf diesem Faden.
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }

            fehler(e)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gegen den ECHTEN Schluesselbund -- nur von Hand:
    /// `cargo test -p openany-app echter_schluesselbund -- --ignored`.
    #[cfg(not(target_os = "android"))]
    #[test]
    #[ignore]
    fn echter_schluesselbund_gibt_zweimal_denselben_schluessel() {
        let ordner = tempfile::tempdir().unwrap();
        let pfad = ordner.path().join("ausweis");
        let schloss = schreibtisch::Schluesselbund::holen().expect("keyring");
        Tresorablage::neu(&pfad, schloss)
            .schreiben("probe")
            .unwrap();
        let wieder = schreibtisch::Schluesselbund::holen().unwrap();
        assert_eq!(
            Tresorablage::neu(&pfad, wieder).lesen().unwrap().as_deref(),
            Some("probe")
        );
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn das_schreibtisch_schloss_verschliesst_wirklich() {
        let ordner = tempfile::tempdir().unwrap();
        let pfad = ordner.path().join("ausweis");
        let schloss = || schreibtisch::Schluesselbund::mit([7u8; 32]);

        Tresorablage::neu(&pfad, schloss())
            .schreiben("geheimes-token")
            .unwrap();

        let roh = std::fs::read(&pfad).unwrap();
        assert!(roh.starts_with(KENNUNG));
        assert!(!String::from_utf8_lossy(&roh).contains("geheimes-token"));
        assert_eq!(
            Tresorablage::neu(&pfad, schloss())
                .lesen()
                .unwrap()
                .as_deref(),
            Some("geheimes-token")
        );
        // Ein anderer Schluessel oeffnet nicht -- das heisst "nicht gekoppelt".
        assert_eq!(
            Tresorablage::neu(&pfad, schreibtisch::Schluesselbund::mit([8u8; 32]))
                .lesen()
                .unwrap(),
            None
        );
    }
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Ein Schloss aus Pappe: kehrt die Bytes um und setzt ein Zeichen davor.
    /// Kryptographisch wertlos, aber es zeigt, ob wirklich verschlossen wurde.
    #[derive(Default)]
    struct Pappschloss {
        verloren: AtomicBool,
        kaputt: AtomicBool,
    }

    impl Schloss for Pappschloss {
        fn zu(&self, klar: &[u8]) -> io::Result<Vec<u8>> {
            if self.kaputt.load(Ordering::SeqCst) {
                return Err(io::Error::other("Keystore gone"));
            }

            Ok([
                b"#".as_slice(),
                &klar.iter().rev().copied().collect::<Vec<_>>(),
            ]
            .concat())
        }

        fn auf(&self, zu: &[u8]) -> io::Result<Option<Vec<u8>>> {
            if self.verloren.load(Ordering::SeqCst) {
                return Ok(None);
            }

            Ok(zu
                .strip_prefix(b"#")
                .map(|r| r.iter().rev().copied().collect()))
        }
    }

    fn ablage(ordner: &tempfile::TempDir) -> Tresorablage<Pappschloss> {
        Tresorablage::neu(
            ordner.path().join("ausweise").join("anyid-ausweis"),
            Pappschloss::default(),
        )
    }

    #[test]
    fn hin_und_zurueck() {
        let o = tempfile::tempdir().unwrap();
        let a = ablage(&o);

        a.schreiben("geheim-123").unwrap();

        assert_eq!(a.lesen().unwrap().as_deref(), Some("geheim-123"));
    }

    /// DER KERN: In der Datei steht der Ausweis nicht mehr lesbar.
    #[test]
    fn in_der_datei_steht_kein_klartext() {
        let o = tempfile::tempdir().unwrap();
        let a = ablage(&o);

        a.schreiben("geheim-123").unwrap();

        let roh = fs::read(&a.pfad).unwrap();
        assert!(roh.starts_with(KENNUNG));
        assert!(!String::from_utf8_lossy(&roh).contains("geheim-123"));
    }

    /// Ein Ausweis von vor dem Tresor wird gelesen UND gleich verschlossen.
    #[test]
    fn ein_alter_ausweis_wird_verschlossen() {
        let o = tempfile::tempdir().unwrap();
        let a = ablage(&o);
        fs::create_dir_all(a.pfad.parent().unwrap()).unwrap();
        fs::write(&a.pfad, "alt-456\n").unwrap();

        assert_eq!(a.lesen().unwrap().as_deref(), Some("alt-456"));
        assert!(
            fs::read(&a.pfad).unwrap().starts_with(KENNUNG),
            "danach verschlossen"
        );
        assert_eq!(
            a.lesen().unwrap().as_deref(),
            Some("alt-456"),
            "und weiter lesbar"
        );
    }

    /// Kann der Tresor nicht verschliessen, bleibt der alte Ausweis nutzbar.
    #[test]
    fn ohne_tresor_bleibt_der_alte_ausweis_nutzbar() {
        let o = tempfile::tempdir().unwrap();
        let a = ablage(&o);
        fs::create_dir_all(a.pfad.parent().unwrap()).unwrap();
        fs::write(&a.pfad, "alt-456").unwrap();
        a.schloss.kaputt.store(true, Ordering::SeqCst);

        assert_eq!(a.lesen().unwrap().as_deref(), Some("alt-456"));
    }

    /// Schluessel fort (Sicherung auf einem anderen Geraet): nicht gekoppelt,
    /// kein Fehler.
    #[test]
    fn ohne_schluessel_ist_das_geraet_nicht_gekoppelt() {
        let o = tempfile::tempdir().unwrap();
        let a = ablage(&o);
        a.schreiben("geheim-123").unwrap();
        a.schloss.verloren.store(true, Ordering::SeqCst);

        assert_eq!(a.lesen().unwrap(), None);
    }

    #[test]
    fn nichts_da_ist_nichts_da() {
        let o = tempfile::tempdir().unwrap();

        assert_eq!(ablage(&o).lesen().unwrap(), None);
    }

    #[test]
    fn vergessen_raeumt_weg_auch_zweimal() {
        let o = tempfile::tempdir().unwrap();
        let a = ablage(&o);
        a.schreiben("geheim-123").unwrap();

        a.vergessen().unwrap();
        a.vergessen().unwrap();

        assert_eq!(a.lesen().unwrap(), None);
    }

    /// Kein halber Ausweis: Die Zwischendatei ist nach dem Schreiben fort.
    #[test]
    fn es_bleibt_keine_zwischendatei() {
        let o = tempfile::tempdir().unwrap();
        let a = ablage(&o);

        a.schreiben("geheim-123").unwrap();

        assert!(!a.pfad.with_extension("neu").exists());
    }
}
