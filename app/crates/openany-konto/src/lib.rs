//! Das Konto eines Geraets beim openany-Server: Geraete- und Kontoschluessel,
//! das Verzeichnis der Geraete eines Kontos und das Kontosiegel
//! (openany docs/plan-direktnachrichten-e2e.md, docs/plan-geraete-vertrauen.md).
//!
//! Die Kryptographie steht in `openany-direktpost`; hier die Abfolge, die
//! jedes Geraet mit Konto durchlaeuft -- die openany-App ebenso wie ein
//! Betrieb, der mit eigenem Konto Mitglied in Hubs ist:
//!
//! - **Geraeteschluessel** und **Kontoschluessel** samt frueheren Fassungen
//!   liegen im Tresor des Geraets ([`TRESOR`], [`TRESOR_KONTO`]).
//! - [`bereit`]: Geraeteschluessel melden; gibt es noch keinen
//!   Kontoschluessel, ihn anlegen (erstes Geraet); fehlt er hier, die Kiste
//!   abholen -- oder, solange keine da ist, auf Freigabe warten. Dazu das
//!   Kontosiegel anlegen bzw. das eigene Geraet gesiegelt halten.
//! - [`verzeichnis_vertraut`]: die Geraete eines Kontos, beschnitten auf die,
//!   die das vertraute Kontosiegel tragen. Wer eine Unterschrift prueft,
//!   nimmt dieses.
//!
//! - [`kontoschluessel_vertraut`]: der Kontoschluessel eines anderen Kontos,
//!   nur mit dessen Unterschrift. Wer etwas daran verschliesst, nimmt dieses.
//! - [`personenbindung`]: die Person hinter einem Konto, aus der Ferne
//!   geprueft -- und die eigene Bindung melden.
//!
//! Was das Geraet selbst bereitstellt (Ordner, Tresor, Zugang), beschreibt
//! [`Geraet`].

pub mod personenbindung;
mod sicher;

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use openany_client::{OpenanyClient, OpenanyError};
use openany_direktpost::{Kontoschluessel, Schluessel};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Die Namen im Tresor -- und der Dateien in der Sicherung (`geheim/…`).
pub const TRESOR: &str = "nachrichten-schluessel";
pub const TRESOR_KONTO: &str = "nachrichten-konto";

/// Was ein Geraet bereitstellt, damit es ein Konto fuehren kann.
pub trait Geraet: Send + Sync {
    /// Der Ordner fuer kleine Merkdateien (`direktpost.json`,
    /// `kontosiegel.json`).
    fn ordner(&self) -> PathBuf;
    /// Einen Eintrag aus dem Tresor lesen; `None`, wenn es ihn nicht gibt.
    fn tresor_lesen(&self, name: &str) -> Result<Option<String>, String>;
    fn tresor_schreiben(&self, name: &str, text: &str) -> Result<(), String>;
    /// Der Geraetezugang beim Server. Nur sein Abdruck zaehlt: Wechselt er,
    /// meldet sich das Geraet neu.
    fn zugang(&self) -> Option<String>;
    /// Das Kontosiegel, das dieses Geraet beim Freischalten per Ziffern
    /// bewiesen bekam -- solange es den Kontoschluessel noch nicht hat.
    fn bewiesenes_kontosiegel(&self) -> Option<String> {
        None
    }
    /// Geraete, die ein Mensch hier eben per Ziffern freigeschaltet hat:
    /// (`age1…`, Ed25519). Sie bekommen ihre Kiste, sobald sie mit genau
    /// diesen Schluesseln im Verzeichnis stehen.
    fn erwartete(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Die Kiste fuer diese Schluessel ist gelegt.
    fn erledigt(&self, _age: &str, _ed25519: &str) {}
}

/// Was beim Server gemeldet ist.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gemeldet {
    /// Der eigene Eintrag im Verzeichnis (unterschreibt).
    pub geraet: i64,
    /// Der eigene Konto-Name (Absender im Inhalt).
    pub name: String,
    age: String,
    /// Abdruck des Geraetezugangs, unter dem gemeldet wurde.
    zugang: u64,
}

fn marke(g: &dyn Geraet) -> PathBuf {
    g.ordner().join("direktpost.json")
}

fn unlesbar(e: impl ToString) -> OpenanyError {
    OpenanyError::Unlesbar(e.to_string())
}

/// Die Geraeteschluessel -- erzeugt, wenn es noch keine gibt.
pub fn schluessel(g: &dyn Geraet) -> Result<Schluessel, String> {
    if let Some(text) = g.tresor_lesen(TRESOR)? {
        return Schluessel::aus_text(&text).map_err(|e| e.to_string());
    }
    let neu = Schluessel::erzeugen().map_err(|e| e.to_string())?;
    g.tresor_schreiben(TRESOR, &neu.als_text())?;
    Ok(neu)
}

/// Der Kontoschluessel, falls dieses Geraet ihn hat.
pub fn konto(g: &dyn Geraet) -> Option<Kontoschluessel> {
    let text = g.tresor_lesen(TRESOR_KONTO).ok()??;
    Kontoschluessel::aus_text(&text).ok()
}

pub fn konto_merken(g: &dyn Geraet, k: &Kontoschluessel) -> Result<(), String> {
    g.tresor_schreiben(TRESOR_KONTO, &k.als_text())
}

fn abdruck(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

fn gemeldet(g: &dyn Geraet) -> Option<Gemeldet> {
    let text = std::fs::read_to_string(marke(g)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Der eigene Konto-Name, wie er zuletzt gemeldet wurde.
pub fn mein_name(g: &dyn Geraet) -> Option<String> {
    gemeldet(g).map(|m| m.name)
}

/// Der eigene Eintrag im Verzeichnis.
pub fn mein_geraet(g: &dyn Geraet) -> Option<i64> {
    gemeldet(g).map(|m| m.geraet)
}

/// Die Geraeteschluessel beim Server melden -- nur, wenn noetig.
pub async fn melden(g: &dyn Geraet, client: &OpenanyClient) -> Result<Gemeldet, OpenanyError> {
    let s = schluessel(g).map_err(unlesbar)?;
    let (age, ed25519) = s.oeffentlich();
    let zugang = abdruck(&g.zugang().unwrap_or_default());

    if let Some(m) = gemeldet(g) {
        if m.age == age && m.zugang == zugang {
            return Ok(m);
        }
    }

    let antwort = client.nachrichten_schluessel_setzen(&age, &ed25519).await?;
    let m = Gemeldet {
        geraet: antwort
            .get("geraet")
            .and_then(Value::as_i64)
            .ok_or_else(|| unlesbar("no device id"))?,
        name: antwort
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        age,
        zugang,
    };
    let _ = crate::sicher::json(&marke(g), &m);
    Ok(m)
}

/// Ein Eintrag im Verzeichnis eines Kontos (beim eigenen mit mehr Feldern).
#[derive(Debug, Clone, Deserialize)]
pub struct Eintrag {
    pub geraet: i64,
    pub ed25519: String,
    #[serde(default)]
    pub aktiv: bool,
    #[serde(default)]
    pub age: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub freigegeben: bool,
    #[serde(default)]
    pub abgelehnt: bool,
    /// Das Geraetesiegel, vom Server nur festgehalten -- geprueft wird hier.
    #[serde(default)]
    pub siegel: Option<String>,
    /// Seit wann dieses Geraet zum eigenen Konto gehoert (ISO 8601; beim
    /// fremden Konto leer). Nach dem Einspielen einer Sicherung der erste
    /// Eintrag mit denselben Schluesseln.
    #[serde(default)]
    pub seit: Option<String>,
}

impl Eintrag {
    /// Traegt dieses Geraet ein Siegel des Kontos `kontosiegel`?
    pub fn gesiegelt(&self, kontosiegel: &str) -> bool {
        match (&self.age, &self.siegel) {
            (Some(age), Some(siegel)) => {
                openany_direktpost::geraetesiegel_pruefen(kontosiegel, age, &self.ed25519, siegel)
                    .is_ok()
            }
            _ => false,
        }
    }
}

/// Das Kontosiegel, dem DIESES Geraet fuer sein Konto vertraut: das aus dem
/// eigenen Kontoschluessel, sonst das beim Freischalten per Ziffern
/// bewiesene. Nie das aus dem Verzeichnis -- das sagt der Server.
pub fn vertrautes_siegel(g: &dyn Geraet, hier: Option<&Kontoschluessel>) -> Option<String> {
    hier.and_then(|k| k.siegel())
        .map(|s| s.oeffentlich())
        .or_else(|| g.bewiesenes_kontosiegel())
}

#[derive(Debug, Clone, Default)]
pub struct Verzeichnis {
    /// (Fassung, `age1…`) des gueltigen Konto-Schluessels.
    pub konto: Option<(u32, String)>,
    pub geraete: Vec<Eintrag>,
    /// Das Kontosiegel, wie der SERVER es nennt. Beim eigenen Konto nur Anlass,
    /// die Kiste neu zu holen ([`vertrautes_siegel`]); bei einem fremden das,
    /// was sich ein Geraet beim ersten Sehen merkt ([`verzeichnis_vertraut`]).
    pub kontosiegel: Option<String>,
    /// Die Unterschrift des Kontosiegels unter `konto`, vom Server nur
    /// festgehalten -- geprueft wird hier ([`kontoschluessel_vertraut`]).
    pub unterschrift: Option<String>,
}

impl Verzeichnis {
    /// Der gueltige Kontoschluessel, wenn `kontosiegel` ihn unterschrieben hat.
    fn unterschriebener_schluessel(&self, kontosiegel: &str) -> Option<(u32, &str)> {
        let (fassung, age) = self.konto.as_ref()?;
        openany_direktpost::kontounterschrift_pruefen(
            kontosiegel,
            *fassung,
            age,
            self.unterschrift.as_deref()?,
        )
        .ok()?;
        Some((*fassung, age))
    }
}

/// Das Verzeichnis eines Kontos, wie der Server es nennt -- ungeprueft. Fuer
/// wer Geraete verwaltet (siegeln, freigeben, anzeigen); wer eine
/// Unterschrift prueft, nimmt [`verzeichnis_vertraut`].
pub async fn verzeichnis(client: &OpenanyClient, name: &str) -> Result<Verzeichnis, OpenanyError> {
    let a = client.nachrichten_schluessel(name).await?;
    let konto = a.get("konto").filter(|k| !k.is_null()).and_then(|k| {
        Some((
            k.get("version")?.as_u64()? as u32,
            k.get("age")?.as_str()?.to_string(),
        ))
    });
    let geraete = a
        .get("geraete")
        .cloned()
        .and_then(|w| serde_json::from_value(w).ok())
        .unwrap_or_default();
    let text = |pfad: &str| a.pointer(pfad).and_then(Value::as_str).map(str::to_string);
    Ok(Verzeichnis {
        konto,
        geraete,
        kontosiegel: text("/konto/siegel"),
        unterschrift: text("/konto/unterschrift"),
    })
}

/// Was dieses Geraet ueber das Kontosiegel EINES Kontos weiss.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct SiegelWissen {
    /// Das beim ersten Sehen gemerkte Kontosiegel eines FREMDEN Kontos --
    /// danach glaubt das Geraet dem Server kein anderes mehr. Beim eigenen
    /// Konto leer: Dort gilt [`vertrautes_siegel`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    siegel: Option<String>,
    /// Die hoechste Fassung des Kontoschluessels, die `siegel` hier gueltig
    /// unterschrieben hatte. Eine aeltere nimmt das Geraet nicht mehr: Nach
    /// einem Wechsel nennte der Server sonst wieder den Schluessel, den ein
    /// zurueckgezogenes Geraet noch hat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fassung: Option<u32>,
    /// Der Server nannte zuletzt ein anderes Siegel als `siegel`. Bis ein
    /// Mensch entscheidet, zaehlt kein Geraet, das nur das andere traegt.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    anderes_genannt: bool,
}

impl SiegelWissen {
    /// Das vertraute Siegel eines fremden Kontos: beim ersten Sehen gemerkt,
    /// danach nur noch das Gemerkte.
    fn vertrautes(&mut self, genannt: Option<&str>) -> Option<String> {
        if self.siegel.is_none() {
            self.siegel = genannt.map(str::to_string);
        }
        if genannt.is_some() {
            self.anderes_genannt = genannt != self.siegel.as_deref();
        }
        self.siegel.clone()
    }
}

fn siegel_datei(g: &dyn Geraet) -> PathBuf {
    g.ordner().join("kontosiegel.json")
}

/// Lesen, aendern, schreiben -- unter einer Sperre, denn mehrere Laeufe
/// (Abgleich, Wachdienst, Befehle) fragen zugleich.
static SIEGEL_SPERRE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn siegel_wissen_aendern<T>(
    g: &dyn Geraet,
    f: impl FnOnce(&mut HashMap<String, SiegelWissen>) -> T,
) -> T {
    let _sperre = SIEGEL_SPERRE.lock().unwrap_or_else(|e| e.into_inner());
    let datei = siegel_datei(g);
    let mut alle: HashMap<String, SiegelWissen> = std::fs::read(&datei)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let vorher = alle.clone();
    let aus = f(&mut alle);
    if alle != vorher {
        let _ = crate::sicher::json(&datei, &alle);
    }
    aus
}

fn schluessel_fuer(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Die Regel, ohne Datei und Netz: Welche Geraete eines Kontos zaehlen?
///
/// Nur, wer vom vertrauten Kontosiegel gesiegelt ist: Ein Scheingeraet des
/// Servers hat kein Siegel und zaehlt nie. OHNE vertrautes Kontosiegel zaehlt
/// KEINES -- sonst reichte es dem Server, das Siegel eines Kontos zu
/// verschweigen (oder ein Konto ohne eines zu erfinden), und jedes Geraet,
/// das er nennt, gaelte.
fn beschneiden(geraete: Vec<Eintrag>, vertraut: Option<&str>) -> Vec<Eintrag> {
    match vertraut {
        None => Vec::new(),
        Some(k) => geraete.into_iter().filter(|g| g.gesiegelt(k)).collect(),
    }
}

/// Das Verzeichnis eines Kontos, beschnitten auf die Geraete, denen dieses
/// Geraet traut (`beschneiden`). Fuer alles, was mit den Schluesseln
/// eines Geraets eine Unterschrift prueft.
pub async fn verzeichnis_vertraut(
    g: &dyn Geraet,
    client: &OpenanyClient,
    name: &str,
) -> Result<Verzeichnis, OpenanyError> {
    let v = verzeichnis(client, name).await?;
    Ok(vertraut_machen(g, name, v))
}

fn vertraut_machen(g: &dyn Geraet, name: &str, mut v: Verzeichnis) -> Verzeichnis {
    let schluessel = schluessel_fuer(name);
    let eigen = mein_name(g).is_some_and(|n| schluessel_fuer(&n) == schluessel);
    let eigenes = if eigen {
        vertrautes_siegel(g, konto(g).as_ref())
    } else {
        None
    };
    let geraete = std::mem::take(&mut v.geraete);
    v.geraete = siegel_wissen_aendern(g, |alle| {
        let w = alle.entry(schluessel).or_default();
        let vertraut = if eigen {
            eigenes
        } else {
            w.vertrautes(v.kontosiegel.as_deref())
        };
        beschneiden(geraete, vertraut.as_deref())
    });
    v
}

/// Der Kontoschluessel eines FREMDEN Kontos, an den dieses Geraet etwas
/// verschliessen darf: nur mit gueltiger Unterschrift des gemerkten
/// Kontosiegels und nie eine aeltere Fassung als schon gesehen. `None`: Es
/// gibt keinen solchen -- auch wenn der Server einen nennt.
///
/// Fuer das eigene Konto nicht: Dort gilt der Schluessel von hier
/// ([`konto`]).
pub async fn kontoschluessel_vertraut(
    g: &dyn Geraet,
    client: &OpenanyClient,
    name: &str,
) -> Result<Option<String>, OpenanyError> {
    let v = verzeichnis(client, name).await?;
    Ok(schluessel_pruefen(g, name, &v))
}

/// Dieselbe Pruefung an einem schon geholten Verzeichnis -- fuer wer daraus
/// noch mehr liest, etwa ob das Kontosiegel gewechselt hat
/// ([`siegel_gewechselt`]). Aus EINER Antwort: Zwischen zwei Anfragen koennte
/// der Server seine Angaben wechseln.
pub fn schluessel_pruefen(g: &dyn Geraet, name: &str, v: &Verzeichnis) -> Option<String> {
    siegel_wissen_aendern(g, |alle| {
        let w = alle.entry(schluessel_fuer(name)).or_default();
        let siegel = w.vertrautes(v.kontosiegel.as_deref())?;
        let (fassung, age) = v.unterschriebener_schluessel(&siegel)?;
        if w.fassung.is_some_and(|gesehen| fassung < gesehen) {
            return None;
        }
        w.fassung = Some(fassung);
        Some(age.to_string())
    })
}

/// Das gemerkte Kontosiegel eines fremden Kontos neu setzen -- nachdem ein
/// Mensch die Sicherheitsnummer verglichen hat.
pub fn siegel_neu_merken(g: &dyn Geraet, name: &str, siegel: Option<String>) {
    siegel_wissen_aendern(g, |alle| {
        alle.insert(
            schluessel_fuer(name),
            SiegelWissen {
                siegel,
                ..SiegelWissen::default()
            },
        );
    });
}

/// Hat der Server fuer ein fremdes Konto heute ein anderes Kontosiegel als
/// das gemerkte?
pub fn siegel_gewechselt(g: &dyn Geraet, name: &str, heute: Option<&str>) -> bool {
    siegel_wissen_aendern(g, |alle| {
        alle.get(&schluessel_fuer(name))
            .and_then(|w| w.siegel.as_deref())
            .is_some_and(|gemerkt| heute.is_some_and(|h| h != gemerkt))
    })
}

/// Die Konten (klein geschrieben), fuer die der Server zuletzt ein anderes
/// Kontosiegel nannte als das gemerkte -- ohne Anfrage, aus dem, was dieses
/// Geraet zuletzt sah. Was ihre Geraete seither schrieben, nimmt es nicht an,
/// bis ein Mensch das neue Siegel gelten laesst ([`siegel_neu_merken`]).
pub fn unbestaetigte_konten(g: &dyn Geraet) -> Vec<String> {
    siegel_wissen_aendern(g, |alle| {
        let mut namen: Vec<String> = alle
            .iter()
            .filter(|(_, w)| w.anderes_genannt)
            .map(|(name, _)| name.clone())
            .collect();
        namen.sort();
        namen
    })
}

/// Der Unterschriftsschluessel eines AKTIVEN, nicht abgelehnten Geraets von
/// `name`.
pub async fn aktives_geraet(
    g: &dyn Geraet,
    client: &OpenanyClient,
    name: &str,
    geraet: i64,
) -> Option<String> {
    verzeichnis_vertraut(g, client, name)
        .await
        .ok()?
        .geraete
        .into_iter()
        .find(|e| e.geraet == geraet && e.aktiv && !e.abgelehnt)
        .map(|e| e.ed25519)
}

/// Wie [`bereit`] das Konto vorfand und hinterliess.
#[derive(Clone)]
pub struct Bereit {
    pub ich: Gemeldet,
    /// Das eigene Verzeichnis, wie der Server es zuletzt nannte.
    pub verzeichnis: Verzeichnis,
    /// Der Kontoschluessel hier -- `None`, solange auf Freigabe gewartet wird.
    pub hier: Option<Kontoschluessel>,
}

impl Bereit {
    /// Hat dieses Geraet die gueltige Fassung des Kontoschluessels?
    pub fn ist_bereit(&self) -> bool {
        matches!((&self.hier, &self.verzeichnis.konto), (Some(k), Some((f, _))) if k.aktuell_fassung() >= *f)
    }
}

/// Das Konto dieses Geraets in Ordnung bringen (siehe Modulkopf).
pub async fn bereit(g: &dyn Geraet, client: &OpenanyClient) -> Result<Bereit, OpenanyError> {
    let ich = melden(g, client).await?;
    let mut v = verzeichnis(client, &ich.name).await?;
    let s = schluessel(g).map_err(unlesbar)?;
    let mut hier = konto(g);
    let hier_fassung = hier.as_ref().map_or(0, |k| k.aktuell_fassung());

    match &v.konto {
        // Noch kein Konto-Schluessel -- dies ist das erste Geraet. (Liegt
        // hier schon einer, etwa aus einer Sicherung, wird DER angelegt.)
        None => {
            let k = hier.take().unwrap_or_else(Kontoschluessel::neu);
            let (c, sig) = openany_direktpost::kiste_packen(&s, &k, ich.geraet, &s.oeffentlich().0)
                .map_err(unlesbar)?;
            client
                .nachrichten_konto_setzen(
                    k.aktuell_fassung(),
                    &k.oeffentlich(),
                    &[(ich.geraet, c, sig)],
                )
                .await?;
            konto_merken(g, &k).map_err(unlesbar)?;
            hier = Some(k);
            v = verzeichnis(client, &ich.name).await?;
        }
        // Hier fehlt die gueltige Fassung -- oder das Kontosiegel, das ein
        // anderes Geraet inzwischen angelegt und mit einer neuen Kiste
        // verteilt hat: die Kiste abholen.
        Some((fassung, _))
            if hier_fassung < *fassung
                || (v.kontosiegel.is_some()
                    && hier.as_ref().is_some_and(|k| k.siegel().is_none())) =>
        {
            let vertraut = vertrautes_siegel(g, hier.as_ref());
            if let Some(neu) = kiste_abholen(client, &s, &ich, &v, vertraut.as_deref()).await? {
                // Ergaenzen, nicht ersetzen: Fassungen, die hier schon
                // liegen, nimmt keine Kiste weg (Kontoschluessel::ergaenzen).
                let k = match hier.take() {
                    Some(mut alt) => {
                        alt.ergaenzen(neu);
                        alt
                    }
                    None => neu,
                };
                konto_merken(g, &k).map_err(unlesbar)?;
                hier = Some(k);
            }
        }
        _ => {}
    }

    // Geraete, die ein Mensch hier eben per Ziffern freigeschaltet hat,
    // bekommen ihre Kiste, sobald sie mit genau den bewiesenen Schluesseln im
    // Verzeichnis stehen -- und nur dann.
    if let Some(k) = hier.as_ref() {
        if freigeschaltete_bedienen(g, client, &s, &ich, &v, k).await? {
            v = verzeichnis(client, &ich.name).await?;
        }
    }

    // Das Kontosiegel: anlegen, wo es fehlt, und das eigene Geraet gesiegelt
    // halten.
    let bereit_hier =
        matches!((&hier, &v.konto), (Some(k), Some((f, _))) if k.aktuell_fassung() >= *f);
    if bereit_hier {
        if let Some(k) = hier.as_mut() {
            if siegel_pflegen(g, client, &s, &ich, &v, k).await? {
                v = verzeichnis(client, &ich.name).await?;
            }
        }
    }

    Ok(Bereit {
        ich,
        verzeichnis: v,
        hier,
    })
}

/// Das Kontosiegel pflegen. `true`, wenn sich im Verzeichnis etwas geaendert
/// hat.
///
/// HAT DAS KONTO NOCH KEINS (das erste Geraet), legt dieses Geraet es an:
/// erst beim Server, wer zuerst kommt, dann hier -- und siegelt SICH. Andere
/// Geraete siegelt es hier nicht: Welche „freigegeben" sind, sagt an dieser
/// Stelle nur der Server, und wer gesiegelt wird, bekaeme auch die Kiste.
/// Ein weiteres Geraet kommt ueber die Ziffern dazu
/// ([`freigeschaltete_bedienen`]). War ein anderes Geraet schneller, kommt
/// das Siegel mit dessen Kiste.
///
/// HAT ES EINS, haelt es nur das eigene Geraet gesiegelt (etwa nach neuen
/// Schluesseln).
///
/// In beiden Faellen unterschreibt es den Kontoschluessel von hier, wenn die
/// Unterschrift fehlt ([`unterschrift_faellig`]).
async fn siegel_pflegen(
    g: &dyn Geraet,
    client: &OpenanyClient,
    s: &Schluessel,
    ich: &Gemeldet,
    v: &Verzeichnis,
    k: &mut Kontoschluessel,
) -> Result<bool, OpenanyError> {
    let (eigenes_age, eigenes_ed) = s.oeffentlich();
    let Some(siegel) = k.siegel() else {
        // Ein anderes Geraet war schon da: Sein Siegel kommt mit der Kiste.
        if v.kontosiegel.is_some() {
            return Ok(false);
        }
        let neu = openany_direktpost::Kontosiegel::erzeugen().map_err(unlesbar)?;
        if client
            .nachrichten_kontosiegel_setzen(&neu.oeffentlich())
            .await?
            .is_some()
        {
            return Ok(false);
        }
        k.siegel_setzen(neu.clone());
        konto_merken(g, k).map_err(unlesbar)?;
        client
            .nachrichten_geraet_siegeln(ich.geraet, &neu.geraet_siegeln(&eigenes_age, &eigenes_ed))
            .await?;
        unterschreiben(client, v, k).await;
        return Ok(true);
    };

    let mut geaendert = false;
    let ich_im_verzeichnis = v.geraete.iter().find(|e| e.geraet == ich.geraet);
    if ich_im_verzeichnis.is_some_and(|e| !e.gesiegelt(&siegel.oeffentlich())) {
        client
            .nachrichten_geraet_siegeln(
                ich.geraet,
                &siegel.geraet_siegeln(&eigenes_age, &eigenes_ed),
            )
            .await?;
        geaendert = true;
    }
    geaendert |= unterschreiben(client, v, k).await;
    Ok(geaendert)
}

/// Fassung und Unterschrift, die beim Server fehlen: `None`, wenn schon eine
/// gueltige dort steht -- oder wenn er einen anderen Schluessel nennt als den
/// von hier. Unterschrieben wird nur, was hier liegt.
fn unterschrift_faellig(v: &Verzeichnis, k: &Kontoschluessel) -> Option<(u32, String)> {
    let siegel = k.siegel()?;
    let (fassung, age) = v.konto.as_ref()?;
    if *fassung != k.aktuell_fassung() || *age != k.oeffentlich() {
        return None;
    }
    if v.unterschriebener_schluessel(&siegel.oeffentlich())
        .is_some()
    {
        return None;
    }
    Some((*fassung, siegel.konto_unterschreiben(*fassung, age)))
}

/// `true`, wenn eine Unterschrift eingetragen wurde. Misslingt es, laeuft das
/// Konto trotzdem weiter: Beim naechsten Mal wird es wieder versucht.
async fn unterschreiben(client: &OpenanyClient, v: &Verzeichnis, k: &Kontoschluessel) -> bool {
    let Some((fassung, unterschrift)) = unterschrift_faellig(v, k) else {
        return false;
    };
    match client
        .nachrichten_konto_unterschreiben(fassung, &unterschrift)
        .await
    {
        Ok(()) => true,
        Err(e) => {
            eprintln!("Kontoschluessel nicht unterschrieben: {e}");
            false
        }
    }
}

/// Die Kisten fuer frisch freigeschaltete Geraete legen. `true`, wenn eine
/// gelegt wurde.
async fn freigeschaltete_bedienen(
    g: &dyn Geraet,
    client: &OpenanyClient,
    s: &Schluessel,
    ich: &Gemeldet,
    v: &Verzeichnis,
    k: &Kontoschluessel,
) -> Result<bool, OpenanyError> {
    let mut gelegt = false;
    for (age, ed25519) in g.erwartete() {
        let Some(e) = v.geraete.iter().find(|e| {
            e.aktiv
                && e.geraet != ich.geraet
                && e.ed25519 == ed25519
                && e.age.as_deref() == Some(age.as_str())
        }) else {
            continue;
        };
        // Auch ein Geraet, das der Server schon als freigegeben fuehrt, dem
        // aber das Siegel fehlt: Die Ziffern sind der Beweis, nicht der Server.
        let gesiegelt = k
            .siegel()
            .is_some_and(|siegel| e.gesiegelt(&siegel.oeffentlich()));
        if !e.freigegeben || !gesiegelt {
            let (c, sig) =
                openany_direktpost::kiste_packen(s, k, e.geraet, &age).map_err(unlesbar)?;
            client
                .nachrichten_kiste_legen(e.geraet, k.aktuell_fassung(), &c, &sig)
                .await?;
            // Siegeln mit denselben, per Ziffern bewiesenen Schluesseln.
            if let Some(siegel) = k.siegel() {
                client
                    .nachrichten_geraet_siegeln(e.geraet, &siegel.geraet_siegeln(&age, &ed25519))
                    .await?;
            }
            gelegt = true;
        }
        g.erledigt(&age, &ed25519);
    }
    Ok(gelegt)
}

/// `vertraut`: das Kontosiegel, dem dieses Geraet vertraut. Es zaehlt nur
/// eine Kiste von einem Geraet mit diesem Siegel, und sie muss dasselbe
/// Siegel tragen -- ein Scheingeraet des Servers hat keins.
///
/// OHNE vertrautes Siegel keine Kiste: Ein Geraet, das noch nicht per Ziffern
/// freigeschaltet ist, weiss nicht, welchem Geraet im Verzeichnis es glauben
/// darf -- naehme es eine Kiste an, bestimmte der Server seinen
/// Kontoschluessel.
async fn kiste_abholen(
    client: &OpenanyClient,
    s: &Schluessel,
    ich: &Gemeldet,
    v: &Verzeichnis,
    vertraut: Option<&str>,
) -> Result<Option<Kontoschluessel>, OpenanyError> {
    let Some(vertraut) = vertraut else {
        return Ok(None);
    };
    let a = client.nachrichten_kisten().await?;
    for k in a
        .get("kisten")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let version = k.get("version").and_then(Value::as_u64).unwrap_or(0) as u32;
        let von = k.get("von_geraet").and_then(Value::as_i64);
        let Some(von) = v.geraete.iter().find(|e| Some(e.geraet) == von) else {
            continue;
        };
        if !von.gesiegelt(vertraut) {
            continue;
        }
        let (Some(c), Some(sig)) = (
            k.get("chiffrat").and_then(Value::as_str),
            k.get("signatur").and_then(Value::as_str),
        ) else {
            continue;
        };
        if let Ok(konto) =
            openany_direktpost::kiste_oeffnen(s, ich.geraet, version, c, sig, &von.ed25519)
        {
            // Ein ANDERES Siegel in der Kiste heisst: nicht unser Konto. KEINS
            // dagegen ist erlaubt -- eine aeltere App ueberliest das Feld und
            // packt beim Wechseln Kisten ohne. Der Absender ist oben schon als
            // gesiegelt geprueft, und `ergaenzen` behaelt das eigene Siegel.
            if kiste_passt(vertraut, &konto) {
                return Ok(Some(konto));
            }
        }
    }
    Ok(None)
}

/// Traegt die Kiste das vertraute Kontosiegel -- oder keins?
fn kiste_passt(vertraut: &str, konto: &Kontoschluessel) -> bool {
    konto
        .siegel()
        .is_none_or(|siegel| siegel.oeffentlich() == vertraut)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openany_direktpost::Kontosiegel;
    use std::sync::Mutex;

    /// Ein Geraet im Arbeitsspeicher, Merkdateien in einem Wegwerfordner.
    struct Probe {
        ordner: tempfile::TempDir,
        tresor: Mutex<HashMap<String, String>>,
    }

    impl Probe {
        fn neu() -> Self {
            Probe {
                ordner: tempfile::tempdir().unwrap(),
                tresor: Mutex::default(),
            }
        }
    }

    impl Geraet for Probe {
        fn ordner(&self) -> PathBuf {
            self.ordner.path().to_path_buf()
        }
        fn tresor_lesen(&self, name: &str) -> Result<Option<String>, String> {
            Ok(self.tresor.lock().unwrap().get(name).cloned())
        }
        fn tresor_schreiben(&self, name: &str, text: &str) -> Result<(), String> {
            self.tresor.lock().unwrap().insert(name.into(), text.into());
            Ok(())
        }
        fn zugang(&self) -> Option<String> {
            None
        }
    }

    fn eintrag(age: &str, ed25519: &str, siegel: Option<String>) -> Eintrag {
        Eintrag {
            geraet: 1,
            ed25519: ed25519.into(),
            aktiv: true,
            age: Some(age.into()),
            name: None,
            freigegeben: true,
            abgelehnt: false,
            siegel,
            seit: None,
        }
    }

    /// Bestaetigt ist ein Geraet nur mit einem Siegel des VERTRAUTEN Kontos
    /// ueber genau seine Schluessel -- das Scheingeraet des Servers hat keins,
    /// und eins mit fremdem Siegel zaehlt nicht.
    #[test]
    fn gesiegelt_nur_vom_vertrauten_siegel_und_ueber_die_eigenen_schluessel() {
        let konto = Kontosiegel::erzeugen().unwrap();
        let (age, ed) = Schluessel::erzeugen().unwrap().oeffentlich();

        let echt = eintrag(&age, &ed, Some(konto.geraet_siegeln(&age, &ed)));
        assert!(echt.gesiegelt(&konto.oeffentlich()));

        assert!(!eintrag(&age, &ed, None).gesiegelt(&konto.oeffentlich()));

        let fremd = Kontosiegel::erzeugen().unwrap();
        let mit_fremdem = eintrag(&age, &ed, Some(fremd.geraet_siegeln(&age, &ed)));
        assert!(!mit_fremdem.gesiegelt(&konto.oeffentlich()));

        // Ein echtes Siegel, an ein anderes Geraet gehaengt.
        let (anderes_age, anderes_ed) = Schluessel::erzeugen().unwrap().oeffentlich();
        let umgehaengt = eintrag(
            &anderes_age,
            &anderes_ed,
            Some(konto.geraet_siegeln(&age, &ed)),
        );
        assert!(!umgehaengt.gesiegelt(&konto.oeffentlich()));
    }

    fn geraet(nr: i64, konto: Option<&Kontosiegel>, freigegeben: bool) -> Eintrag {
        let (age, ed) = Schluessel::erzeugen().unwrap().oeffentlich();
        let mut e = eintrag(&age, &ed, konto.map(|k| k.geraet_siegeln(&age, &ed)));
        e.geraet = nr;
        e.freigegeben = freigegeben;
        e
    }

    fn nummern(g: &[Eintrag]) -> Vec<i64> {
        g.iter().map(|e| e.geraet).collect()
    }

    /// Ohne vertrautes Siegel zaehlt kein Geraet -- auch keins, das ein
    /// (dann unbekanntes) Siegel traegt.
    #[test]
    fn ohne_vertrautes_siegel_keines() {
        let konto = Kontosiegel::erzeugen().unwrap();
        let g = vec![geraet(1, Some(&konto), true), geraet(2, None, true)];
        assert!(beschneiden(g, None).is_empty());
    }

    /// Eine Kiste mit einem ANDEREN Kontosiegel ist nicht die dieses Kontos.
    #[test]
    fn kiste_mit_fremdem_siegel_passt_nicht() {
        let eigen = Kontosiegel::erzeugen().unwrap();
        let fremd = Kontosiegel::erzeugen().unwrap();
        let mut mit_eigenem = Kontoschluessel::neu();
        mit_eigenem.siegel_setzen(eigen.clone());
        let mut mit_fremdem = Kontoschluessel::neu();
        mit_fremdem.siegel_setzen(fremd);
        assert!(kiste_passt(&eigen.oeffentlich(), &mit_eigenem));
        assert!(kiste_passt(&eigen.oeffentlich(), &Kontoschluessel::neu()));
        assert!(!kiste_passt(&eigen.oeffentlich(), &mit_fremdem));
    }

    /// Mit einem vertrauten Siegel zaehlt sofort nur, wer gesiegelt ist --
    /// auch ein ungesiegeltes Geraet, das der Server als freigegeben fuehrt.
    #[test]
    fn ungesiegelt_zaehlt_nie() {
        let konto = Kontosiegel::erzeugen().unwrap();
        let k = konto.oeffentlich();
        let g = vec![
            geraet(1, Some(&konto), true),
            geraet(2, None, true),
            geraet(3, None, false),
        ];
        assert_eq!(nummern(&beschneiden(g, Some(&k))), [1]);
    }

    /// Ein fremdes Siegel macht kein Geraet vertrauenswuerdig.
    #[test]
    fn fremdes_siegel_zaehlt_nicht() {
        let konto = Kontosiegel::erzeugen().unwrap();
        let fremd = Kontosiegel::erzeugen().unwrap();
        let g = vec![geraet(1, Some(&konto), true), geraet(2, Some(&fremd), true)];
        assert_eq!(nummern(&beschneiden(g, Some(&konto.oeffentlich()))), [1]);
    }

    /// Die Geraeteschluessel entstehen einmal und bleiben dann dieselben.
    #[test]
    fn schluessel_entstehen_einmal() {
        let p = Probe::neu();
        let a = schluessel(&p).unwrap().oeffentlich();
        let b = schluessel(&p).unwrap().oeffentlich();
        assert_eq!(a, b);
        assert!(konto(&p).is_none());
    }

    /// Ein fremdes Konto: Das erste gesehene Kontosiegel gilt, ein spaeter
    /// anderes vom Server faellt auf und zaehlt nicht.
    #[test]
    fn fremdes_kontosiegel_beim_ersten_sehen_gemerkt() {
        let p = Probe::neu();
        let erstes = Kontosiegel::erzeugen().unwrap();
        let zweites = Kontosiegel::erzeugen().unwrap();
        let v = |s: &Kontosiegel| Verzeichnis {
            konto: Some((1, "age1x".into())),
            geraete: vec![geraet(1, Some(&erstes), true), geraet(2, Some(s), true)],
            kontosiegel: Some(s.oeffentlich()),
            unterschrift: None,
        };
        assert_eq!(
            nummern(&vertraut_machen(&p, "Beispiel", v(&erstes)).geraete),
            [1, 2]
        );
        assert!(unbestaetigte_konten(&p).is_empty());
        // Der Server nennt nun ein anderes Siegel: nur noch das Gemerkte zaehlt.
        assert_eq!(
            nummern(&vertraut_machen(&p, "beispiel ", v(&zweites)).geraete),
            [1]
        );
        assert!(siegel_gewechselt(
            &p,
            "Beispiel",
            Some(&zweites.oeffentlich())
        ));
        assert_eq!(unbestaetigte_konten(&p), ["beispiel"]);
        // Nennt er gar keines, bleibt die Frage offen.
        let ohne = Verzeichnis {
            kontosiegel: None,
            ..v(&zweites)
        };
        vertraut_machen(&p, "Beispiel", ohne);
        assert_eq!(unbestaetigte_konten(&p), ["beispiel"]);
        siegel_neu_merken(&p, "Beispiel", Some(zweites.oeffentlich()));
        assert!(unbestaetigte_konten(&p).is_empty());
        assert!(!siegel_gewechselt(
            &p,
            "Beispiel",
            Some(&zweites.oeffentlich())
        ));
    }

    /// Ein Verzeichnis, wie ein ehrlicher Server es nennt.
    fn unterschrieben(siegel: &Kontosiegel, fassung: u32, age: &str) -> Verzeichnis {
        Verzeichnis {
            konto: Some((fassung, age.into())),
            geraete: Vec::new(),
            kontosiegel: Some(siegel.oeffentlich()),
            unterschrift: Some(siegel.konto_unterschreiben(fassung, age)),
        }
    }

    /// Ein fremder Kontoschluessel zaehlt nur mit der Unterschrift des
    /// gemerkten Siegels ueber genau diese Fassung und diesen Schluessel.
    #[test]
    fn fremder_kontoschluessel_nur_mit_unterschrift() {
        let p = Probe::neu();
        let siegel = Kontosiegel::erzeugen().unwrap();
        let (age, spion) = (
            Kontoschluessel::neu().oeffentlich(),
            Kontoschluessel::neu().oeffentlich(),
        );
        let gut = unterschrieben(&siegel, 1, &age);

        // Noch ohne Unterschrift: nichts -- und sobald sie da ist, doch.
        let ohne = Verzeichnis {
            unterschrift: None,
            ..gut.clone()
        };
        assert_eq!(schluessel_pruefen(&p, "Ben", &ohne), None);
        assert_eq!(schluessel_pruefen(&p, "Ben", &gut), Some(age.clone()));

        // Der Server nennt einen eigenen Schluessel unter Bens Unterschrift.
        let untergeschoben = Verzeichnis {
            konto: Some((1, spion.clone())),
            ..gut.clone()
        };
        assert_eq!(schluessel_pruefen(&p, "Ben", &untergeschoben), None);

        // Er unterschreibt selbst, mit eigenem Siegel.
        let eigenes = Kontosiegel::erzeugen().unwrap();
        let v = unterschrieben(&eigenes, 1, &spion);
        assert_eq!(schluessel_pruefen(&p, " ben", &v), None);

        // Die Unterschrift gehoert zu einer anderen Fassung.
        let andere = Verzeichnis {
            konto: Some((2, age.clone())),
            ..gut.clone()
        };
        assert_eq!(schluessel_pruefen(&p, "Ben", &andere), None);
        assert_eq!(schluessel_pruefen(&p, "Ben", &gut), Some(age));
    }

    /// Nach einem Wechsel gilt der alte Schluessel nicht mehr, auch wenn er
    /// echt unterschrieben ist -- bis ein Mensch die Nummer neu vergleicht.
    #[test]
    fn aeltere_fassung_nach_einer_neueren_zaehlt_nicht() {
        let p = Probe::neu();
        let siegel = Kontosiegel::erzeugen().unwrap();
        let (alt, neu) = (
            unterschrieben(&siegel, 1, &Kontoschluessel::neu().oeffentlich()),
            unterschrieben(&siegel, 2, &Kontoschluessel::neu().oeffentlich()),
        );
        assert!(schluessel_pruefen(&p, "Ben", &alt).is_some());
        assert!(schluessel_pruefen(&p, "Ben", &neu).is_some());
        assert!(schluessel_pruefen(&p, "Ben", &alt).is_none());
        assert!(schluessel_pruefen(&p, "Ben", &neu).is_some());
        // Das Verzeichnis zu lesen laesst die gemerkte Fassung stehen.
        vertraut_machen(&p, "Ben", alt.clone());
        assert!(schluessel_pruefen(&p, "Ben", &alt).is_none());

        siegel_neu_merken(&p, "Ben", Some(siegel.oeffentlich()));
        assert!(schluessel_pruefen(&p, "Ben", &alt).is_some());
    }

    /// Unterschrieben wird der Schluessel von hier, wenn die Unterschrift
    /// fehlt oder nicht passt -- nie ein anderer, den der Server nennt.
    #[test]
    fn unterschrieben_wird_nur_der_schluessel_von_hier() {
        let siegel = Kontosiegel::erzeugen().unwrap();
        let mut k = Kontoschluessel::neu();
        k.siegel_setzen(siegel.clone());
        let gut = unterschrieben(&siegel, 1, &k.oeffentlich());
        assert!(unterschrift_faellig(&gut, &k).is_none());

        for falsch in [None, Some("falsch".to_string())] {
            let v = Verzeichnis {
                unterschrift: falsch,
                ..gut.clone()
            };
            let (fassung, u) = unterschrift_faellig(&v, &k).unwrap();
            let nachher = Verzeichnis {
                unterschrift: Some(u),
                ..gut.clone()
            };
            assert_eq!(fassung, 1);
            assert!(unterschrift_faellig(&nachher, &k).is_none());
        }

        let spion = Kontoschluessel::neu().oeffentlich();
        for konto in [(1, spion), (2, k.oeffentlich())] {
            let v = Verzeichnis {
                konto: Some(konto),
                unterschrift: None,
                ..gut.clone()
            };
            assert!(unterschrift_faellig(&v, &k).is_none());
        }

        // Nach einem Wechsel ist die neue Fassung dran.
        k.wechseln();
        let v = Verzeichnis {
            konto: Some((2, k.oeffentlich())),
            ..gut
        };
        assert_eq!(unterschrift_faellig(&v, &k).unwrap().0, 2);
    }
}
