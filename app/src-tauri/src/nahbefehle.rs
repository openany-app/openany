//! Geraete in der Naehe: finden, paaren, abgleichen, und die Einladung vor Ort.

use crate::{
    dateibefehle, direktbefehle, geraetebestaetigung, serverpruefer, tresor, Abgleichanzeige,
    Zustand, GETEILT,
};
use openany_sync::Laeufer;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;

/// Den laufenden Nahbereich beenden und mit dem aktuellen Namen neu starten.
///
/// Der alte gibt seinen Port erst frei, wenn sein Server wirklich steht --
/// deshalb ein paar Versuche statt eines "Adresse belegt".
pub(crate) async fn nah_neu_starten(zustand: Arc<Zustand>) {
    zustand.nah.lock().await.take();
    *zustand.nah_fehler.lock().await = None;

    for _ in 0..10 {
        nah_starten(zustand.clone()).await;
        if zustand.nah.lock().await.is_some() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
}

/// Den Nahbereich und den Dienst starten, soweit sie nicht schon laufen --
/// beim Programmstart und, solange etwas fehlt, aus dem Takt (nahtakt.rs):
/// Ist der Anschluss belegt (laeuft openany ein zweites Mal?), kommt die
/// Naehe von selbst, sobald er frei ist (docs/plan-geheimnisse-laufend.md,
/// K6-6).
pub(crate) async fn nah_starten(zustand: Arc<Zustand>) {
    let name = zustand.einstellungen.lock().await.name();

    // Die Person hinter diesem Geraet: beim ersten Start angelegt, danach
    // mit dem Geraetenamen nachgefuehrt (person.rs).
    if let Ok(ident) = geraet_identitaet(&zustand) {
        zustand.gastgeber.person_anlegen(&ident, &name);
    }

    let mut fehler = None;

    if zustand.nah.lock().await.is_none() {
        let ergebnis = match geraet_identitaet(&zustand) {
            Ok(ident) => openany_nahbereich::Nahbereich::starten(&ident, &name)
                .await
                .map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        match ergebnis {
            Ok(nah) => *zustand.nah.lock().await = Some(nah),
            Err(f) => fehler = Some(f),
        }
    }

    // Der Dienst haengt nicht am Namen; einmal gestartet, laeuft er weiter.
    if zustand.nah_dienst.lock().await.is_none() {
        match geraet_identitaet(&zustand) {
            Ok(ident) => match openany_nahbereich::Dienst::starten(
                &ident,
                openany_nahbereich::DIENST_PORT,
                zustand.kopplungen.clone(),
                zustand.gastgeber.clone(),
            )
            .await
            {
                Ok(dienst) => *zustand.nah_dienst.lock().await = Some(dienst),
                Err(f) => fehler = fehler.or(Some(f)),
            },
            Err(e) => fehler = fehler.or(Some(e.to_string())),
        }
    }

    *zustand.nah_fehler.lock().await = fehler.map(|f| startfehler_einordnen(&f));
}

/// Belegter Anschluss als Kennung, die die Oberflaeche uebersetzt; alles
/// andere bleibt, wie es kam.
pub(crate) const PORT_BELEGT: &str = "grund:port_belegt";
/// Ein Abgleich in der Naehe, waehrend sie auf diesem Geraet aus ist.
pub(crate) const NAH_AUS: &str = "grund:nah_aus";

fn startfehler_einordnen(fehler: &str) -> String {
    let belegt = [
        "Address already in use",
        "address already in use",
        "AddrInUse",
        "os error 48",
        "os error 98",
        "os error 10048",
    ];
    if belegt.iter().any(|b| fehler.contains(b)) {
        PORT_BELEGT.into()
    } else {
        fehler.into()
    }
}

/*
 * Wer gepaart ist -- eine kleine Datei im App-Ordner, nicht die SQLite.
 *
 * Paarungen reisen nicht mit dem Abgleich (jedes Geraet kennt seine eigenen),
 * und der Dienst fragt sie mitten im TLS-Gespraech ab, ohne auf die Sperre der
 * Datenbank warten zu duerfen.
 */
pub struct NahGastgeber {
    pfad: PathBuf,
    name: std::sync::Mutex<String>,
    gepaart: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
    /// Das oeffentliche Kontosiegel dieses Geraets -- Koppeln geht nur
    /// zwischen Geraeten desselben Kontos. Frisch gehalten von `nah_lage`.
    konto: std::sync::Mutex<Option<String>>,
    /// Der eigene Fingerabdruck -- von ihm aus traegt die Kette der Person.
    /// Gesetzt von `person_anlegen`.
    ich: std::sync::Mutex<Option<String>>,
    speicher: openany_nahbereich::GemeinsamerSpeicher,
    inhalte: Arc<openany_store::Inhalte>,
    /// Wie oft ein anderes Geraet hier etwas geaendert hat. Die Oberflaeche
    /// vergleicht nur, ob die Zahl gewachsen ist.
    pub(crate) angenommen: std::sync::atomic::AtomicU64,
    /// Die Person hinter diesem Geraet (`nah/person.json`). Darin steht
    /// nichts Geheimes -- Zertifikate und Unterschriften sind zum Zeigen da.
    person: std::sync::Mutex<Option<openany_nahbereich::Person>>,
    /// Offene Einladungen in lokale Projekte, in beide Richtungen.
    pub(crate) einladungen: openany_nahbereich::einladen::GemeinsameEinladungen,
    /// Zaehler: Sind Chat-Nachrichten angekommen? Die Oberflaeche vergleicht
    /// nur, ob er gewachsen ist (eigener Zaehler: ein Chat soll die offene
    /// Ansicht nicht neu aufbauen, nur nachlesen).
    pub(crate) chat: std::sync::atomic::AtomicU64,
    /// Wer gerade eine Notiz bearbeitet, die dieses Geraet zum Bearbeiten
    /// freigibt (sperren.rs) -- ein Mitglied vor Ort, oder diese Person
    /// selbst.
    pub(crate) sperren: openany_nahbereich::sperren::GemeinsameSperren,
    /// Gemeinsam schreiben (openany-nahbereich/src/sitzungen.rs): die
    /// Sitzungen, deren Knoten dieses Geraet ist.
    pub(crate) sitzungen: openany_nahbereich::sitzungen::GemeinsameSitzungen,
    /// Die Personen ANDERER Menschen, die mit diesem Geraet ein Projekt
    /// teilen (`nah/personen.json`, nach Personen-Id).
    fremde: std::sync::Mutex<std::collections::BTreeMap<String, openany_nahbereich::Person>>,
    /// Direktnachrichten vor Ort: Absender, Blockierte, Postausgang
    /// (direktbefehle.rs).
    pub(crate) direkt: direktbefehle::DirektStand,
    /// Seit wann ein Geraet gepaart ist (`nah/gepaart-seit.json`, nach
    /// Fingerabdruck) -- fuer „seit …" in „Meine Geraete". Geraete, die vor
    /// diesem Vermerk gepaart wurden, stehen nicht darin.
    seit: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
    /// Was nach einer Kopplung vom anderen Geraet dazukam (geheimnisse.rs),
    /// nach Fingerabdruck -- fuer die Zeile „Uebernommen: …“. Steht ein
    /// Geraet hier, ist sein Stand geholt.
    pub(crate) uebernommen:
        std::sync::Mutex<std::collections::BTreeMap<String, crate::geheimnisse::Uebernommen>>,
}

impl NahGastgeber {
    pub(crate) fn laden(
        pfad: &std::path::Path,
        name: String,
        speicher: openany_nahbereich::GemeinsamerSpeicher,
        inhalte: Arc<openany_store::Inhalte>,
    ) -> Self {
        let gepaart = std::fs::read_to_string(pfad)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let person = std::fs::read_to_string(pfad.with_file_name("person.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        let fremde = std::fs::read_to_string(pfad.with_file_name("personen.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let seit = std::fs::read_to_string(pfad.with_file_name("gepaart-seit.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let g = Self {
            person: std::sync::Mutex::new(person),
            einladungen: Default::default(),
            chat: Default::default(),
            sperren: Default::default(),
            sitzungen: Default::default(),
            fremde: std::sync::Mutex::new(fremde),
            seit: std::sync::Mutex::new(seit),
            uebernommen: Default::default(),
            direkt: direktbefehle::DirektStand::laden(
                pfad.parent().unwrap_or(std::path::Path::new(".")),
            ),
            pfad: pfad.to_path_buf(),
            name: std::sync::Mutex::new(name),
            gepaart: std::sync::Mutex::new(gepaart),
            konto: std::sync::Mutex::new(None),
            ich: std::sync::Mutex::new(None),
            speicher,
            inhalte,
            angenommen: Default::default(),
        };
        g.sich_nicht_selbst_kennen();
        g
    }

    /// Die eigene Person -- Id und fruehere Ids.
    /// Der Fingerabdruck dieses Geräts, sobald es eine Person hat.
    pub(crate) fn mein_fingerabdruck(&self) -> Option<String> {
        self.ich.lock().ok().and_then(|i| i.clone())
    }

    pub(crate) fn eigene_ids(&self) -> std::collections::BTreeSet<String> {
        use openany_nahbereich::Gastgeber;
        self.person()
            .map(|p| std::iter::once(p.personen_id).chain(p.frueher).collect())
            .unwrap_or_default()
    }

    /// Die eigene Person ist weder eine fremde noch ein bestaetigter oder
    /// blockierter Kontakt.
    /// Teilten sich zwei Geraete versehentlich eine Personen-Id, blieben
    /// solche Eintraege liegen -- beim Laden fallen sie weg.
    fn sich_nicht_selbst_kennen(&self) {
        let eigene = self.eigene_ids();
        if eigene.is_empty() {
            return;
        }
        if let Ok(mut f) = self.fremde.lock() {
            let vorher = f.len();
            f.retain(|id, _| !eigene.contains(id));
            if f.len() != vorher {
                let _ = std::fs::write(
                    self.pfad.with_file_name("personen.json"),
                    serde_json::to_string_pretty(&*f).unwrap_or_default(),
                );
            }
        }
        self.direkt.nicht_als_kontakt(&eigene);
    }

    pub(crate) fn name_setzen(&self, name: String) {
        if let Ok(mut n) = self.name.lock() {
            *n = name;
        }
    }

    /// Beim ersten Start die Person anlegen; danach den Geraetenamen in ihr
    /// nachfuehren (ein neuer Eintrag nur, wenn er sich geaendert hat).
    pub(crate) fn person_anlegen(&self, ident: &openany_nahbereich::Identitaet, geraetename: &str) {
        use openany_nahbereich::Gastgeber;
        if let Ok(mut ich) = self.ich.lock() {
            *ich = Some(ident.fingerabdruck.clone());
        }
        let neu = match self.person() {
            Some(mut p) => {
                let vorher = p.eintraege.len();
                if p.umbenennen(ident, geraetename).is_err() || p.eintraege.len() == vorher {
                    return;
                }
                p
            }
            None => match openany_nahbereich::Person::neu(ident, geraetename) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("Keine Person angelegt: {e}");
                    return;
                }
            },
        };
        self.person_merken(neu);
    }

    /// Eine bekannte Person: die eigene oder eine fremde, auch unter einer
    /// frueheren Id.
    /// Die Personen anderer Menschen, die dieses Geraet kennt: Id -> Name.
    pub(crate) fn fremde_personen(&self) -> std::collections::BTreeMap<String, String> {
        self.fremde
            .lock()
            .map(|f| {
                f.iter()
                    .map(|(id, p)| (id.clone(), direktbefehle::anzeigename(p)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Die Person eines ANDEREN Menschen, so dieses Geraet sie kennt.
    pub(crate) fn fremde_person(&self, id: &str) -> Option<openany_nahbereich::Person> {
        self.fremde.lock().ok()?.get(id).cloned()
    }

    pub(crate) fn bekannte_person(&self, id: &str) -> Option<openany_nahbereich::Person> {
        use openany_nahbereich::Gastgeber;
        let passt = |p: &openany_nahbereich::Person| {
            p.personen_id == id || p.frueher.iter().any(|f| f == id)
        };
        if let Some(p) = self.person().filter(passt) {
            return Some(p);
        }
        self.fremde
            .lock()
            .ok()?
            .values()
            .find(|p| passt(p))
            .cloned()
    }

    fn person_name(&self, name: &str) {
        use openany_nahbereich::Gastgeber;
        if let Some(mut p) = self.person() {
            p.name = name.to_string();
            self.person_merken(p);
        }
    }

    fn schreiben(&self, liste: &std::collections::BTreeMap<String, String>) {
        if let Some(ordner) = self.pfad.parent() {
            let _ = std::fs::create_dir_all(ordner);
        }
        let _ = std::fs::write(
            &self.pfad,
            serde_json::to_string_pretty(liste).unwrap_or_default(),
        );
    }

    /// Seit wann mit `fp` gepaart ist -- `None` bei Paaren von vor dem Vermerk.
    pub(crate) fn gepaart_seit(&self, fp: &str) -> Option<String> {
        self.seit.lock().ok()?.get(fp).cloned()
    }

    fn seit_setzen(&self, fp: &str, an: bool) {
        if let Ok(mut s) = self.seit.lock() {
            if an {
                s.entry(fp.to_string()).or_insert_with(crate::jetzt);
            } else {
                s.remove(fp);
            }
            let _ = std::fs::write(
                self.pfad.with_file_name("gepaart-seit.json"),
                serde_json::to_string_pretty(&*s).unwrap_or_default(),
            );
        }
    }

    pub(crate) fn gepaarte(&self) -> Vec<(String, String)> {
        self.gepaart
            .lock()
            .map(|l| l.iter().map(|(f, n)| (f.clone(), n.clone())).collect())
            .unwrap_or_default()
    }

    fn vergessen(&self, fp: &str) {
        if let Ok(mut l) = self.gepaart.lock() {
            l.remove(fp);
            self.schreiben(&l);
        }
        self.seit_setzen(fp, false);
        self.aus_person_nehmen(fp);
    }

    /// `fp` gehoert nicht (mehr) zur eigenen Person: zurueckgezogen, oder es
    /// hat sich beim Koppeln als Geraet eines anderen Kontos gezeigt.
    fn aus_person_nehmen(&self, fp: &str) {
        use openany_nahbereich::Gastgeber;
        let Some(ich) = self.ich.lock().ok().and_then(|i| i.clone()) else {
            return;
        };
        if fp == ich {
            return;
        }
        if let Some(p) = self.person() {
            if p.eintraege
                .iter()
                .any(|e| e.fingerabdruck == fp || e.buerge == fp)
            {
                self.person_merken(p.ohne_geraet(fp, &ich));
            }
        }
    }
}

impl openany_nahbereich::Gastgeber for NahGastgeber {
    fn mein_name(&self) -> String {
        self.name.lock().map(|n| n.clone()).unwrap_or_default()
    }
    fn gepaart(&self, fingerabdruck: &str, name: &str) {
        if let Ok(mut l) = self.gepaart.lock() {
            l.insert(fingerabdruck.to_string(), name.to_string());
            self.schreiben(&l);
        }
        self.seit_setzen(fingerabdruck, true);
    }
    fn ist_gepaart(&self, fingerabdruck: &str) -> bool {
        self.gepaart
            .lock()
            .map(|l| l.contains_key(fingerabdruck))
            .unwrap_or(false)
    }
    fn konto(&self) -> Option<String> {
        self.konto.lock().ok().and_then(|k| k.clone())
    }
    fn fremdes_geraet(&self, fingerabdruck: &str) {
        self.aus_person_nehmen(fingerabdruck);
    }
    fn geheimnisse(&self) -> Option<serde_json::Value> {
        let zustand = GETEILT.get()?;
        serde_json::to_value(crate::geheimnisse::bilden(zustand)).ok()
    }
    fn kontoname(&self) -> Option<String> {
        crate::kontonah::kontoname(GETEILT.get()?)
    }
    fn freischalten(
        &self,
        anrufer: &str,
        wunsch: openany_nahbereich::dienst::Freischaltwunsch,
    ) -> bool {
        match GETEILT.get() {
            Some(z) => crate::kontonah::freischalten(z.clone(), anrufer, wunsch),
            None => false,
        }
    }
    fn speicher(&self) -> Option<openany_nahbereich::GemeinsamerSpeicher> {
        Some(self.speicher.clone())
    }
    fn inhalte(&self) -> Option<Arc<openany_store::Inhalte>> {
        Some(self.inhalte.clone())
    }
    fn person(&self) -> Option<openany_nahbereich::Person> {
        self.person.lock().ok().and_then(|p| p.clone())
    }
    fn person_merken(&self, person: openany_nahbereich::Person) {
        let _ = std::fs::write(
            self.pfad.with_file_name("person.json"),
            serde_json::to_string_pretty(&person).unwrap_or_default(),
        );
        if let Ok(mut p) = self.person.lock() {
            *p = Some(person);
        }
    }
    fn einladungen(&self) -> Option<openany_nahbereich::einladen::GemeinsameEinladungen> {
        Some(self.einladungen.clone())
    }
    fn person_fremd_merken(&self, person: openany_nahbereich::Person) {
        if let Ok(mut f) = self.fremde.lock() {
            match f.get_mut(&person.personen_id) {
                Some(da) => da.zusammenlegen(&person),
                None => {
                    f.insert(person.personen_id.clone(), person);
                }
            }
            let _ = std::fs::write(
                self.pfad.with_file_name("personen.json"),
                serde_json::to_string_pretty(&*f).unwrap_or_default(),
            );
        }
    }
    fn projekt_aufgenommen(&self) {
        self.angenommen();
    }
    fn sperren(&self) -> Option<openany_nahbereich::sperren::GemeinsameSperren> {
        Some(self.sperren.clone())
    }
    fn sitzungen(&self) -> Option<openany_nahbereich::sitzungen::GemeinsameSitzungen> {
        Some(self.sitzungen.clone())
    }
    fn chat_angekommen(&self) {
        self.chat.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    fn direkt_annehmen(
        &self,
        n: &openany_nahbereich::direkt::DirektNachricht,
        anrufer: &str,
    ) -> Result<(), String> {
        direktbefehle::annehmen(self, n, anrufer)
    }
    fn kontakt_bestaetigt(&self, person: openany_nahbereich::Person, geraet: &str) {
        direktbefehle::kontakt_merken(self, &person, geraet);
    }
    fn direkt_angekommen(&self) {
        self.direkt
            .zaehler
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    fn person_von(&self, id: &str) -> Option<openany_nahbereich::Person> {
        self.bekannte_person(id)
    }
    fn besorger(&self) -> Option<Arc<dyn openany_nahbereich::dienst::Besorger>> {
        Some(Arc::new(Besorgen))
    }
    fn server_pruefer(&self) -> Option<Arc<dyn openany_nahbereich::sitzungen::ServerPruefer>> {
        Some(Arc::new(serverpruefer::ServerPruefen))
    }
    fn angenommen(&self) {
        self.angenommen
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

#[derive(Serialize)]
pub struct GeraetAnzeige {
    #[serde(flatten)]
    geraet: openany_nahbereich::GeraetInDerNaehe,
    gepaart: bool,
}

#[derive(Serialize)]
pub struct GepaartAnzeige {
    fingerabdruck: String,
    name: String,
    /// Gerade in der Naehe?
    da: bool,
    /// Wann zuletzt abgeglichen, und ob es scheiterte. `None`, solange noch
    /// nie -- oder solange gerade ein Lauf den Speicher haelt.
    letzter_lauf: Option<String>,
    letzter_fehler: Option<String>,
    /// Seit wann gepaart -- `None` bei Paaren von vor dem Vermerk.
    seit: Option<String>,
}

#[derive(Serialize)]
pub struct NahLage {
    laeuft: bool,
    fehler: Option<String>,
    name: String,
    fingerabdruck: Option<String>,
    geraete: Vec<GeraetAnzeige>,
    gepaarte: Vec<GepaartAnzeige>,
    /// Offene Kopplungen, in beide Richtungen (docs/plan-koppeln.md, K4).
    kopplungen: Vec<openany_nahbereich::koppeln::KopplungAnzeige>,
    /// Nimmt dieses Geraet nach drei Fehlschlaegen gerade keine an?
    koppeln_gesperrt: bool,
    /// Was nach einer Kopplung dazukam, nach Fingerabdruck (geheimnisse.rs).
    uebernommen: std::collections::BTreeMap<String, crate::geheimnisse::Uebernommen>,
    /// Das Konto über die Nähe, je gekoppeltem Gerät (kontonah.rs).
    konto: std::collections::BTreeMap<String, crate::kontonah::KontoNah>,
    /// Zaehler: Hat ein anderes Geraet hier etwas geaendert?
    angenommen: u64,
    /// Die Person hinter diesem Geraet und ihre Geraete.
    person: Option<PersonAnzeige>,
    /// Offene Einladungen in lokale Projekte, in beide Richtungen.
    einladungen: Vec<openany_nahbereich::einladen::OffeneEinladung>,
    /// Zaehler: neue Chat-Nachrichten.
    chat: u64,
    /// Zaehler: Direktnachrichten angekommen oder aus dem Postausgang hinaus.
    direkt: u64,
}

pub(crate) async fn ident_laden(
    zustand: &Zustand,
) -> Result<openany_nahbereich::Identitaet, String> {
    geraet_identitaet(zustand)
}

/*
 * DIE IDENTITAET DIESES GERAETS IM TRESOR. Ihr Schluessel macht
 * aus dem Geraet ein gepaartes Geraet und unterschreibt fuer die Person
 * (person.rs) -- er gehoert also genauso verschlossen wie die drei Ausweise
 * (tresor.rs). Eine alte Klartext-Datei liest die Tresorablage einmal und
 * verschliesst sie gleich: Paarungen bleiben erhalten.
 *
 * Laesst sich der Tresor nicht mehr oeffnen (Schluessel fort), entsteht eine
 * neue Identitaet -- fuer andere Geraete ein neues Geraet, das sich neu paart.
 * Ein FEHLER beim Lesen dagegen erzeugt nichts: Er ueberschriebe sonst eine
 * Identitaet, die beim naechsten Versuch wieder lesbar waere.
 */
pub(crate) fn geraet_identitaet(
    zustand: &Zustand,
) -> Result<openany_nahbereich::Identitaet, String> {
    if let Some(i) = zustand.identitaet.get() {
        return Ok(i.clone());
    }
    let ablage = tresor::ablage(zustand.ordner.join("nah").join("identitaet.json"));
    let ident = match ablage.lesen().map_err(|e| e.to_string())? {
        Some(json) => serde_json::from_str(&json).map_err(|e| e.to_string())?,
        None => {
            let neu = openany_nahbereich::Identitaet::erzeugen().map_err(|e| e.to_string())?;
            ablage
                .schreiben(&serde_json::to_string(&neu).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            neu
        }
    };
    Ok(zustand.identitaet.get_or_init(|| ident).clone())
}

/// Wer dieses Geraet ist -- als Person (person.rs).
#[derive(Serialize)]
pub struct PersonAnzeige {
    /// Die ersten acht Zeichen, zum Wiedererkennen.
    personen_id: String,
    name: String,
    geraete: Vec<openany_nahbereich::Geraet>,
}

/// Mit einem gepaarten eigenen Geraet die Person austauschen. Fehler sind
/// hier kein Grund, etwas anderes scheitern zu lassen: Beim naechsten
/// Abgleich wird es wieder versucht.
async fn person_tauschen(zustand: &Zustand, adresse: &str, fp: &str) {
    let Ok(ident) = geraet_identitaet(zustand) else {
        return;
    };
    if let Err(e) = openany_nahbereich::anruf::person_tauschen(
        &ident,
        zustand.gastgeber.as_ref(),
        adresse,
        openany_nahbereich::DIENST_PORT,
        fp,
    )
    .await
    {
        eprintln!("Person not exchanged with {fp}: {e}");
    }
}

/*
 * ORIGINALE FUER MITGLIEDER BESORGEN. Fragt ein Mitglied eines
 * lokalen Projekts nach einem Original, das hier nur „bei Bedarf" liegt,
 * holt dieses Geraet es auf demselben Weg wie beim eigenen Oeffnen -- vom
 * Server oder einem gepaarten Geraet (`dateibefehle::von_geraeten_holen`).
 * Je Abdruck nur einmal gleichzeitig: Das Mitglied fragt alle drei Sekunden
 * nach, bis es da ist.
 */
struct Besorgen;

static BESORGT_GERADE: std::sync::Mutex<std::collections::BTreeSet<String>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

#[async_trait::async_trait]
impl openany_nahbereich::dienst::Besorger for Besorgen {
    async fn besorgen(&self, abdruck: String, groesse: u64) -> Result<(), String> {
        // Vorschaubilder (Groesse unbekannt) reisen ohnehin immer mit.
        if groesse == u64::MAX {
            return Err("Unknown size.".into());
        }
        let zustand = GETEILT.get().cloned().ok_or("Not started yet.")?;
        if !BESORGT_GERADE
            .lock()
            .map_err(|_| "gesperrt".to_string())?
            .insert(abdruck.clone())
        {
            return Ok(());
        }
        let ergebnis = dateibefehle::von_geraeten_holen(&zustand, &abdruck, groesse).await;
        if let Ok(mut l) = BESORGT_GERADE.lock() {
            l.remove(&abdruck);
        }
        ergebnis
    }
}

/* ── Einladung vor Ort (lokale Mitgliedschaften, Schritt 3) ─────────────── */

/// Die Mitgliederliste eines LOKALEN Projekts aus dem Speicher.
async fn lokale_liste(
    zustand: &Zustand,
    projekt: &str,
) -> Result<(openany_store::Projekt, openany_nahbereich::Mitgliederliste), String> {
    let p = zustand
        .speicher
        .lock()
        .await
        .projekt(projekt)
        .map_err(|e| e.to_string())?
        .ok_or("This project does not exist here.")?;
    // Vor Ort einladen geht (noch) nur in Projekte ohne openany.de -- dort
    // laedt man ueber das Konto ein (E2/E3, docs/plan-projekte-eine-art.md).
    let json = p
        .mitgliederliste
        .clone()
        .filter(|_| !p.auf_server)
        .ok_or("Only projects that are not on openany.de take invitations nearby.")?;
    let liste = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    Ok((p, liste))
}

/// Nach einer Kopplung den Geheimnis-Stand des anderen Geraets holen und
/// hier ergaenzen (geheimnisse.rs) -- auf beiden Seiten, einmal je Kopplung.
///
/// Kennt das andere Geraet dieses noch nicht als gekoppelt (gleich nach dem
/// Koppeln moeglich), beim naechsten Blick noch einmal, solange die Kopplung
/// offen steht. Jeder andere Fehler -- etwa eine aeltere Fassung drueben ohne
/// diese Route -- zaehlt als „nichts uebernommen“: Die Kopplung selbst steht.
async fn geheimnisse_tauschen(
    zustand: &Zustand,
    gefunden: &[openany_nahbereich::GeraetInDerNaehe],
) {
    let g = &zustand.gastgeber;
    for fp in frische_kopplungen(zustand) {
        let schon = g
            .uebernommen
            .lock()
            .map(|u| u.contains_key(&fp))
            .unwrap_or(true);
        let Some(ziel) = gefunden.iter().find(|x| x.fingerabdruck == fp) else {
            continue;
        };
        if schon {
            continue;
        }
        let Ok(ident) = ident_laden(zustand).await else {
            return;
        };
        let ergebnis =
            match geheimnisse_holen_und_aufnehmen(zustand, &ident, &ziel.adresse, &fp).await {
                Err(e) if e == openany_nahbereich::dienst::NICHT_GEKOPPELT => continue,
                e => e,
            };
        let uebernommen = ergebnis.unwrap_or_else(|e| {
            eprintln!("Geheimnisse von {fp}: {e}");
            Default::default()
        });
        if let Ok(mut u) = g.uebernommen.lock() {
            u.insert(fp, uebernommen);
        }
    }
}

/// Den Geheimnis-Stand eines gekoppelten Geräts holen und aufnehmen -- beim
/// Koppeln (K5) und bei jedem Abgleich danach (K6).
async fn geheimnisse_holen_und_aufnehmen(
    zustand: &Zustand,
    ident: &openany_nahbereich::Identitaet,
    adresse: &str,
    fp: &str,
) -> Result<crate::geheimnisse::Uebernommen, String> {
    let wert = openany_nahbereich::anruf::geheimnisse_holen(
        ident,
        adresse,
        openany_nahbereich::DIENST_PORT,
        fp,
    )
    .await?;
    let stand =
        serde_json::from_value::<crate::geheimnisse::Stand>(wert).map_err(|e| e.to_string())?;
    crate::nachrichtenbefehle::fremde_merken(&zustand.ordner, fp, stand.sitzungen.clone());
    crate::geheimnisse::aufnehmen(zustand, &stand).await
}

/// Wie lange nach dem Koppeln Übernahme und Konto noch versucht werden --
/// auch wenn der Dialog längst zu ist.
const FRISCH_FUER: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Frische Kopplungen: wann sie fertig wurden und ob ihr Dialog schon zu ist.
/// Getrennt vom Dialog, damit ein schnelles „Schließen“ nichts verhindert.
static FRISCH: std::sync::Mutex<std::collections::BTreeMap<String, (std::time::Instant, bool)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Der Dialog einer fertigen Kopplung geht zu: Die Frist läuft weiter.
fn frisch_geschlossen(fp: &str) {
    if let Ok(mut f) = FRISCH.lock() {
        f.entry(fp.to_string())
            .or_insert((std::time::Instant::now(), false))
            .1 = true;
    }
}

/// Die Geräte, mit denen dieses gerade frisch gekoppelt ist: jede fertige
/// Kopplung, solange ihr Dialog offen ist, und danach bis `FRISCH_FUER` um.
/// Eine neue Kopplung mit demselben Gerät holt alles noch einmal.
fn frische_kopplungen(zustand: &Zustand) -> Vec<String> {
    let offen: Vec<String> = zustand
        .kopplungen
        .lock()
        .map(|mut k| k.alle())
        .unwrap_or_default()
        .into_iter()
        .filter(|a| a.schritt == openany_nahbereich::koppeln::Schritt::Fertig)
        .map(|a| a.fingerabdruck)
        .collect();
    let Ok(mut f) = FRISCH.lock() else {
        return offen;
    };
    let mut neu = Vec::new();
    for fp in &offen {
        let schon = f.get(fp).is_some_and(|(_, zu)| !zu);
        if !schon {
            f.insert(fp.clone(), (std::time::Instant::now(), false));
            neu.push(fp.clone());
        }
    }
    let mut alt = Vec::new();
    f.retain(|fp, (seit, zu)| {
        let bleibt = !*zu || seit.elapsed() < FRISCH_FUER;
        if !bleibt {
            alt.push(fp.clone());
        }
        bleibt
    });
    let frische: Vec<String> = f.keys().cloned().collect();
    drop(f);
    // Neu gekoppelt oder abgelaufen: Der Vermerk vom letzten Mal fällt weg.
    for fp in neu.iter().chain(&alt) {
        if let Ok(mut u) = zustand.gastgeber.uebernommen.lock() {
            u.remove(fp);
        }
        crate::kontonah::vergessen(fp);
    }
    frische
}

/// Nach dem Koppeln: Hat dieses Gerät kein Konto und das andere eins, das
/// Konto über die Nähe holen (kontonah.rs, K5-6).
async fn konto_versuchen(zustand: &Zustand, gefunden: &[openany_nahbereich::GeraetInDerNaehe]) {
    let Some(geteilt) = GETEILT.get().cloned() else {
        return;
    };
    let fertige = frische_kopplungen(zustand);
    if fertige.is_empty() {
        return;
    }
    let Ok(ident) = ident_laden(zustand).await else {
        return;
    };
    for fp in fertige {
        if let Some(ziel) = gefunden.iter().find(|x| x.fingerabdruck == fp) {
            crate::kontonah::versuchen(&geteilt, &ident, &ziel.adresse, &fp).await;
        }
    }
}

/// Ein Geraet in der Naehe in ein lokales Projekt einladen. Gibt den Code
/// zurueck; das Geraet drueben zeigt dieselben Ziffern.
#[tauri::command]
pub async fn nah_einladen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    fingerabdruck: String,
) -> Result<String, String> {
    use openany_nahbereich::Gastgeber;
    let g = &zustand.gastgeber;
    let ich = g.person().ok_or("This device has no person yet.")?;
    let (p, liste) = lokale_liste(&zustand, &projekt).await?;
    let mitglieder = liste
        .mitglieder(&|id| g.bekannte_person(id))
        .map_err(|e| e.to_string())?;
    let bin_eigentuemer = mitglieder.iter().any(|m| {
        m.rolle == openany_nahbereich::mitglieder::EIGENTUEMER
            && (m.personen_id == ich.personen_id || ich.frueher.contains(&m.personen_id))
    });
    if !bin_eigentuemer {
        return Err("Only the owner can invite.".into());
    }
    let ident = ident_laden(&zustand).await?;
    let adresse = adresse_von(&zustand, &fingerabdruck).await?;
    let anfrage = openany_nahbereich::einladen::Anfrage {
        projekt: p.uuid,
        projekt_name: p.name,
        von: if ich.name.trim().is_empty() {
            g.mein_name()
        } else {
            ich.name
        },
        geraet: g.mein_name(),
        zufall: uuid::Uuid::new_v4().simple().to_string(),
    };
    openany_nahbereich::anruf::einladen(
        &ident,
        &g.einladungen,
        &adresse,
        openany_nahbereich::DIENST_PORT,
        &fingerabdruck,
        &anfrage,
    )
    .await
}

/// "Der Code passt" bei einer Einladung -- auf welcher Seite auch immer.
/// `true`: fertig (nur auf der einladenden Seite moeglich).
#[tauri::command]
pub async fn nah_einladung_bestaetigen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<bool, String> {
    let rolle = zustand
        .gastgeber
        .einladungen
        .lock()
        .map_err(|_| "Invitation not possible.".to_string())?
        .hier_bestaetigen(&fingerabdruck)
        .map(|e| e.rolle)
        .ok_or("This invitation has expired.")?;
    match rolle {
        openany_nahbereich::paaren::Rolle::Gefragt => Ok(false),
        openany_nahbereich::paaren::Rolle::Anfragend => {
            einladung_abschliessen(&zustand, &fingerabdruck).await
        }
    }
}

#[tauri::command]
pub async fn nah_einladung_abbrechen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<(), String> {
    let g = &zustand.gastgeber;
    if let (Ok(ident), Ok(adresse)) = (
        ident_laden(&zustand).await,
        adresse_von(&zustand, &fingerabdruck).await,
    ) {
        openany_nahbereich::anruf::einladung_abbrechen(
            &ident,
            &g.einladungen,
            &adresse,
            openany_nahbereich::DIENST_PORT,
            &fingerabdruck,
        )
        .await;
    }
    if let Ok(mut e) = g.einladungen.lock() {
        e.entfernen(&fingerabdruck);
    }
    Ok(())
}

/// Die einladende Seite: Hat drueben jemand bestaetigt? Dann den Beitritt
/// unterschreiben, hier speichern und hinueber schicken. `true`: fertig.
async fn einladung_abschliessen(zustand: &Zustand, fp: &str) -> Result<bool, String> {
    use openany_nahbereich::Gastgeber;
    let g = &zustand.gastgeber;
    let Some(offen) = g
        .einladungen
        .lock()
        .ok()
        .and_then(|mut e| e.get(fp).cloned())
    else {
        return Ok(false);
    };
    if !offen.hier_bestaetigt {
        return Ok(false);
    }
    // Ein Kontakt statt eines Projekts (direktbefehle.rs).
    if offen.projekt == openany_nahbereich::einladen::KONTAKT {
        return direktbefehle::kontakt_abschliessen(zustand, fp, &offen).await;
    }
    let ident = ident_laden(zustand).await?;
    let adresse = adresse_von(zustand, fp).await?;
    if !offen.dort_bestaetigt
        && !openany_nahbereich::anruf::einladung_nachsehen(
            &ident,
            &g.einladungen,
            &adresse,
            openany_nahbereich::DIENST_PORT,
            fp,
        )
        .await?
    {
        return Ok(false);
    }
    let Some(person_b) = g
        .einladungen
        .lock()
        .ok()
        .and_then(|mut e| e.get(fp)?.person.clone())
    else {
        return Ok(false);
    };
    let ich = g.person().ok_or("This device has no person yet.")?;
    let (p, mut liste) = lokale_liste(zustand, &offen.projekt).await?;
    let name_b = if person_b.name.trim().is_empty() {
        offen.name.clone()
    } else {
        person_b.name.clone()
    };
    liste
        .eintragen(
            &ident,
            "beitritt",
            &person_b.personen_id,
            &name_b,
            openany_nahbereich::mitglieder::MITGLIED,
            fp,
        )
        .map_err(|e| e.to_string())?;
    // Gilt die Liste mit dem neuen Eintrag? Sonst nichts speichern, nichts senden.
    g.person_fremd_merken(person_b);
    liste
        .mitglieder(&|id| g.bekannte_person(id))
        .map_err(|e| e.to_string())?;
    openany_nahbereich::anruf::aufnahme_senden(
        &ident,
        &adresse,
        openany_nahbereich::DIENST_PORT,
        fp,
        &openany_nahbereich::einladen::Aufnahme {
            projekt_name: p.name.clone(),
            mitgliederliste: liste.clone(),
            eigentuemer: ich,
        },
    )
    .await?;
    zustand
        .speicher
        .lock()
        .await
        .projekt_lokal_schreiben(
            &p,
            &serde_json::to_string(&liste).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    if let Ok(mut e) = g.einladungen.lock() {
        e.entfernen(fp);
    }
    Ok(true)
}

/// Wie diese Person heisst -- fuer spaetere Einladungen (gilt auf allen
/// eigenen Geraeten, sobald sie sich abgleichen).
#[tauri::command]
pub async fn nah_person_name(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
) -> Result<(), String> {
    zustand.gastgeber.person_name(name.trim());
    Ok(())
}

/// Fuer die Projektbefehle: wo ist dieses Geraet gerade (auch die letzte
/// bekannte Adresse)?
pub(crate) async fn adresse_von_geraet(zustand: &Zustand, fp: &str) -> Result<String, String> {
    match adresse_von(zustand, fp).await {
        Ok(a) => Ok(a),
        Err(_) => adresse_zum_abgleichen(zustand, fp).await,
    }
}

/// Wo ist dieses Geraet gerade? Aus der Liste der Gefundenen.
pub(crate) async fn adresse_von(zustand: &Zustand, fp: &str) -> Result<String, String> {
    zustand
        .nah
        .lock()
        .await
        .as_ref()
        .and_then(|n| n.geraete().into_iter().find(|g| g.fingerabdruck == fp))
        .map(|g| g.adresse)
        .ok_or_else(|| "This device is not nearby right now.".to_string())
}

/// Fuer den Abgleich: auch die letzte bekannte Adresse, wenn das Geraet aus
/// der Liste gefallen ist. Ist gar keine bekannt, wird gesucht und kurz
/// gewartet.
pub(crate) async fn adresse_zum_abgleichen(zustand: &Zustand, fp: &str) -> Result<String, String> {
    if let Some(a) = zustand
        .nah
        .lock()
        .await
        .as_ref()
        .and_then(|n| n.letzte_adresse(fp))
    {
        return Ok(a);
    }
    if let Some(n) = zustand.nah.lock().await.as_ref() {
        n.suchen();
    }
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    zustand
        .nah
        .lock()
        .await
        .as_ref()
        .and_then(|n| n.letzte_adresse(fp))
        .ok_or_else(|| "Not found. Is openany open there and the device unlocked?".to_string())
}

#[tauri::command]
pub async fn nah_lage(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<NahLage, String> {
    let name = zustand.einstellungen.lock().await.name();
    konto_auffrischen(&zustand);
    let nah = zustand.nah.lock().await;
    let ident = geraet_identitaet(&zustand).ok();
    let fingerabdruck = ident.as_ref().map(|i| i.kurz());

    let mut gefunden = nah.as_ref().map(|n| n.geraete()).unwrap_or_default();
    // Feste Reihenfolge: Die Suche liefert die Geraete mal so, mal so herum,
    // und die Liste sprang alle drei Sekunden -- ein Tipp auf „Koppeln“
    // traf dann leicht das falsche Geraet.
    gefunden.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.fingerabdruck.cmp(&b.fingerabdruck))
    });
    drop(nah);
    // Wartende Direktnachrichten, deren Geraet jetzt da ist (direktbefehle.rs).
    direktbefehle::postausgang_leeren(
        zustand.inner().clone(),
        gefunden.iter().filter(|d| d.openany).cloned().collect(),
    );
    let g = &zustand.gastgeber;

    // Wer die Ziffern zeigt, schaut nach, ob drueben getippt ist -- bei
    // jedem Blick der Oberflaeche, also alle paar Sekunden.
    let wartend = zustand
        .kopplungen
        .lock()
        .map(|mut k| k.wartet_auf_drueben())
        .unwrap_or_default();
    if let Ok(ident) = ident_laden(&zustand).await {
        for fp in wartend {
            if let Some(ziel) = gefunden.iter().find(|x| x.fingerabdruck == fp) {
                let fertig = openany_nahbereich::anruf::koppeln_nachsehen(
                    &ident,
                    &zustand.kopplungen,
                    g.as_ref(),
                    &ziel.adresse,
                    openany_nahbereich::DIENST_PORT,
                    &fp,
                )
                .await;
                if fertig == Ok(true) {
                    person_tauschen(&zustand, &ziel.adresse, &fp).await;
                }
            }
        }
    }

    geheimnisse_tauschen(&zustand, &gefunden).await;
    konto_versuchen(&zustand, &gefunden).await;

    // Einladungen, die hier bestaetigt sind und auf das andere Geraet warten:
    // nachsehen und, wenn es soweit ist, abschliessen (einladen.rs).
    let wartende: Vec<String> = g
        .einladungen
        .lock()
        .map(|mut e| {
            e.alle()
                .into_iter()
                .filter(|o| {
                    o.rolle == openany_nahbereich::paaren::Rolle::Anfragend && o.hier_bestaetigt
                })
                .map(|o| o.fingerabdruck)
                .collect()
        })
        .unwrap_or_default();
    for fp in wartende {
        if let Err(e) = einladung_abschliessen(&zustand, &fp).await {
            eprintln!("Einladung an {fp}: {e}");
        }
    }

    use openany_nahbereich::Gastgeber;
    // `try_lock` und nicht warten: Diese Frage kommt alle drei Sekunden, und
    // ein laufender Abgleich haelt den Speicher womoeglich eine Minute.
    let marken: std::collections::BTreeMap<String, openany_store::Marke> =
        match zustand.speicher.try_lock() {
            Ok(speicher) => g
                .gepaarte()
                .into_iter()
                .filter_map(|(fp, _)| {
                    speicher
                        .marke(&openany_nahbereich::basis_fuer(&fp))
                        .ok()
                        .map(|m| (fp, m))
                })
                .collect(),
            Err(_) => Default::default(),
        };
    Ok(NahLage {
        laeuft: zustand.nah.lock().await.is_some(),
        fehler: zustand.nah_fehler.lock().await.clone(),
        name,
        fingerabdruck,
        gepaarte: g
            .gepaarte()
            .into_iter()
            .map(|(fp, n)| GepaartAnzeige {
                da: gefunden.iter().any(|x| x.fingerabdruck == fp),
                letzter_lauf: marken.get(&fp).and_then(|m| m.letzter_lauf.clone()),
                letzter_fehler: marken.get(&fp).and_then(|m| m.letzter_fehler.clone()),
                seit: g.gepaart_seit(&fp),
                fingerabdruck: fp,
                name: n,
            })
            .collect(),
        geraete: gefunden
            .into_iter()
            .map(|geraet| GeraetAnzeige {
                gepaart: g.ist_gepaart(&geraet.fingerabdruck),
                geraet,
            })
            .collect(),
        kopplungen: zustand
            .kopplungen
            .lock()
            .map(|mut k| k.alle())
            .unwrap_or_default(),
        koppeln_gesperrt: zustand
            .kopplungen
            .lock()
            .map(|mut k| k.gesperrt())
            .unwrap_or(false),
        uebernommen: g.uebernommen.lock().map(|u| u.clone()).unwrap_or_default(),
        konto: crate::kontonah::lage(),
        angenommen: g.angenommen.load(std::sync::atomic::Ordering::Relaxed),
        einladungen: g
            .einladungen
            .lock()
            .map(|mut e| e.alle())
            .unwrap_or_default(),
        chat: g.chat.load(std::sync::atomic::Ordering::Relaxed),
        direkt: g.direkt.zaehler.load(std::sync::atomic::Ordering::Relaxed),
        person: g.person().map(|p| PersonAnzeige {
            personen_id: p.personen_id.chars().take(8).collect(),
            name: p.name.clone(),
            geraete: ident
                .as_ref()
                .map(|i| p.geraete(&[&i.fingerabdruck]))
                .unwrap_or_default(),
        }),
    })
}

/// Mit einem gefundenen Geraet koppeln (docs/plan-koppeln.md, K4): Dieses
/// Geraet zeigt die Ziffern, das andere tippt sie ein. Fehler sind
/// Kennungen aus `koppeln::grund`, `NICHT_BESTAETIGT` oder Netzfehler.
///
/// VORHER BESTÄTIGEN (K3), auf beiden Seiten: Sonst koppelte, wer sich ein
/// entsperrtes Telefon leiht, es hier mit seinem eigenen Gerät.
#[tauri::command]
pub async fn nah_koppeln(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
    abfrage: geraetebestaetigung::Abfrage,
) -> Result<geraetebestaetigung::Ergebnis, String> {
    use openany_nahbereich::Gastgeber;
    let ident = ident_laden(&zustand).await?;
    let adresse = adresse_von(&zustand, &fingerabdruck).await?;
    let ergebnis = geraetebestaetigung::bestaetigen(&app, &abfrage).await?;
    openany_nahbereich::anruf::koppeln_anfragen(
        &ident,
        &zustand.kopplungen,
        &adresse,
        openany_nahbereich::DIENST_PORT,
        &fingerabdruck,
        &zustand.gastgeber.mein_name(),
    )
    .await?;
    Ok(ergebnis)
}

/// Das eigene Kontosiegel fuer den Dienst bereitlegen (`Gastgeber::konto`).
/// Bei jedem Blick der Oberflaeche: Nach dem Freischalten oder Abmelden
/// stimmt es so nach drei Sekunden.
fn konto_auffrischen(zustand: &Zustand) {
    let siegel = crate::direktpost::eigenes_siegel(zustand);
    if let Ok(mut k) = zustand.gastgeber.konto.lock() {
        *k = siegel;
    }
}

/// Die Ziffern, die das andere Geraet zeigt, hier eingetippt. Ob sie
/// passen, zeigt sich, wenn das andere Geraet nachsieht -- die Kopplung
/// steht dann auf `fertig` oder `falsch`.
///
/// Vorher bestätigen (K3) -- aber erst, wenn es etwas zu bestätigen gibt:
/// nicht bei verschriebenen Ziffern und nicht für eine Kopplung, die
/// schon abgelaufen ist.
#[tauri::command]
pub async fn nah_koppeln_eintippen(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
    ziffern: String,
    abfrage: geraetebestaetigung::Abfrage,
) -> Result<geraetebestaetigung::Ergebnis, String> {
    use openany_nahbereich::koppeln::{grund, Rolle, Schritt};
    use openany_nahbereich::Gastgeber;
    if !sechs_ziffern(&ziffern) {
        return Err(grund::ZIFFERN.into());
    }
    let wartet = zustand.kopplungen.lock().is_ok_and(|mut k| {
        k.alle().into_iter().any(|o| {
            o.fingerabdruck == fingerabdruck
                && o.rolle == Rolle::Tippt
                && o.schritt == Schritt::Wartet
        })
    });
    if !wartet {
        return Err(grund::ABGELAUFEN.into());
    }
    let ergebnis = geraetebestaetigung::bestaetigen(&app, &abfrage).await?;
    let ident = ident_laden(&zustand).await?;
    konto_auffrischen(&zustand);
    let konto = zustand.gastgeber.konto();
    zustand
        .kopplungen
        .lock()
        .map_err(|_| openany_nahbereich::koppeln::grund::ABGELAUFEN.to_string())?
        .eintippen(
            &ident.fingerabdruck,
            &fingerabdruck,
            &ziffern,
            konto.as_deref(),
        )
        .map_err(str::to_string)?;
    Ok(ergebnis)
}

/// Grob wie `koppeln::ziffern_lesen`: sechs Ziffern, Leerzeichen und
/// Striche dazwischen. Genau prüft danach die Kopplung selbst.
fn sechs_ziffern(eingabe: &str) -> bool {
    eingabe
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '\u{a0}'))
        && eingabe.chars().filter(char::is_ascii_digit).count() == 6
}

/// Abbrechen, ablehnen oder ein Ergebnis schliessen. Wartet die zeigende
/// Seite noch, erfaehrt das andere Geraet davon.
#[tauri::command]
pub async fn nah_koppeln_schliessen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<(), String> {
    use openany_nahbereich::koppeln::{Rolle, Schritt};
    let offen = zustand.kopplungen.lock().ok().and_then(|mut k| {
        k.alle()
            .into_iter()
            .find(|o| o.fingerabdruck == fingerabdruck)
    });
    if offen.as_ref().is_some_and(|o| o.schritt == Schritt::Fertig) {
        frisch_geschlossen(&fingerabdruck);
    }
    if let Some(o) = offen.filter(|o| o.rolle == Rolle::Zeigt && o.schritt == Schritt::Wartet) {
        if let (Ok(ident), Ok(adresse)) = (
            ident_laden(&zustand).await,
            adresse_von(&zustand, &o.fingerabdruck).await,
        ) {
            openany_nahbereich::anruf::koppeln_abbrechen(
                &ident,
                &zustand.kopplungen,
                &adresse,
                openany_nahbereich::DIENST_PORT,
                &fingerabdruck,
            )
            .await;
            return Ok(());
        }
    }
    if let Ok(mut k) = zustand.kopplungen.lock() {
        k.entfernen(&fingerabdruck);
    }
    Ok(())
}

/// Mit einem gepaarten Geraet abgleichen -- APK 0.1, Schritt 5.
///
/// Derselbe Laeufer wie gegen openany; die Gegenstelle ist das andere Geraet.
/// Es muss gerade in der Naehe sein und die App offen haben.
#[tauri::command]
pub async fn nah_abgleichen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<Abgleichanzeige, String> {
    nah_lauf(zustand.inner(), &fingerabdruck).await
}

/// Ein Abgleich mit einem gepaarten Gerät -- von Hand oder aus `nahtakt.rs`.
pub(crate) async fn nah_lauf(
    zustand: &Arc<Zustand>,
    fingerabdruck: &str,
) -> Result<Abgleichanzeige, String> {
    use openany_nahbereich::Gastgeber;
    let g = &zustand.gastgeber;
    let Some((_, name)) = g.gepaarte().into_iter().find(|(fp, _)| fp == fingerabdruck) else {
        return Err("This device is not paired.".into());
    };
    // Ohne Naehe hier fände die Suche nichts -- das sagen, statt nach vier
    // Sekunden „nicht gefunden“ zu melden.
    if zustand.nah.lock().await.is_none() {
        return Err(NAH_AUS.into());
    }

    let ident = ident_laden(zustand).await?;
    let adresse = adresse_zum_abgleichen(zustand, fingerabdruck).await?;
    // Die Person gleich mit: neue Geraete, ein neuer Name.
    person_tauschen(zustand, &adresse, fingerabdruck).await;
    let gegenstelle = openany_nahbereich::NahGegenstelle::neu(
        &ident,
        &adresse,
        openany_nahbereich::DIENST_PORT,
        fingerabdruck,
        &name,
    )?;

    let bericht = Laeufer::neu(&*zustand.speicher, &gegenstelle, g.mein_name())
        .lauf()
        .await;

    // Erst NACH dem Lauf, ohne gesperrten Speicher: Inhalte koennen dauern.
    let inhalte = if bericht.durchgelaufen() {
        Some(dateibefehle::fehlende_holen(zustand, &gegenstelle).await)
    } else {
        None
    };

    // Zugänge und Einstellungen gleich mit (K6). Still: Ein Fehler hier hält
    // den Abgleich nicht auf, und ein Gerät ohne diese Route ist kein Fehler.
    if let Err(e) = geheimnisse_holen_und_aufnehmen(zustand, &ident, &adresse, fingerabdruck).await
    {
        eprintln!("Geheimnisse von {fingerabdruck}: {e}");
    }

    Ok(Abgleichanzeige {
        gezogen: bericht.gezogen,
        geschoben: bericht.geschoben,
        uebersprungen: bericht.uebersprungen,
        uebersprungen_weil: bericht.gruende,
        konflikte: bericht.konflikte,
        ohne_platz: bericht.ohne_platz,
        fehler: bericht.fehler,
        belegt: None,
        grenze: None,
        inhalte,
    })
}

/// Eine Paarung vergessen -- nur hier. Das andere Geraet merkt es erst, wenn
/// es beim naechsten Abgleich abgewiesen wird.
#[tauri::command]
pub async fn nah_vergessen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<(), String> {
    zustand.gastgeber.vergessen(&fingerabdruck);
    crate::nachrichtenbefehle::fremde_vergessen(&zustand.ordner, &fingerabdruck);
    Ok(())
}

#[tauri::command]
pub async fn nah_suchen(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<(), String> {
    if let Some(nah) = zustand.nah.lock().await.as_ref() {
        nah.suchen();
    }
    Ok(())
}

#[cfg(test)]
mod startfehler_tests {
    use super::*;

    #[test]
    fn belegter_anschluss_wird_zur_kennung() {
        assert_eq!(
            startfehler_einordnen("Address already in use (os error 48)"),
            PORT_BELEGT
        );
        assert_eq!(
            startfehler_einordnen("Only one usage of each socket address (os error 10048)"),
            PORT_BELEGT
        );
        assert_eq!(startfehler_einordnen("kein Netz"), "kein Netz");
    }
}

#[cfg(test)]
mod ziffern_tests {
    use super::sechs_ziffern;

    #[test]
    fn vor_der_abfrage_nur_sechs_ziffern() {
        assert!(sechs_ziffern("123456"));
        assert!(sechs_ziffern("123 456"));
        assert!(sechs_ziffern("123-456"));
        assert!(!sechs_ziffern("12345"));
        assert!(!sechs_ziffern("1234567"));
        assert!(!sechs_ziffern("12345a"));
        assert!(!sechs_ziffern(""));
    }
}
