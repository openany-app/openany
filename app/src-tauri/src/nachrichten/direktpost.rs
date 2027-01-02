//! Direktnachrichten Ende-zu-Ende -- Konto-Modell (docs/plan-direktnachrichten-e2e.md).
//!
//! Die Kryptographie steht in `openany-direktpost`; hier die Verdrahtung:
//!
//! - **Geraeteschluessel** im Tresor (`ausweise/nachrichten-schluessel`),
//!   **Konto-Schluessel** samt frueheren Fassungen ebenda
//!   (`ausweise/nachrichten-konto`). Beide gehen in die Sicherungsdatei.
//! - [`bereit`]: Geraeteschluessel melden; gibt es noch keinen
//!   Konto-Schluessel, ihn anlegen (erstes Geraet); fehlt er hier, die Kiste
//!   abholen -- oder, solange keine da ist, auf Freigabe warten.
//! - Senden verschluesselt an den Konto-Schluessel des Empfaengers und den
//!   eigenen; hat der Empfaenger noch keinen, den sein Konto unterschrieben
//!   hat, geht nichts hinaus (der Server nimmt keinen Klartext an).
//! - Lesen prueft gegen das unterschreibende Geraet und entschluesselt mit
//!   irgendeiner Fassung des eigenen Konto-Schluessels.
//! - Freigeben, Ablehnen, Zurueckziehen, Wechseln: die Befehle unten fuer die
//!   Kachel in den Einstellungen und den Hinweis in den Nachrichten.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use openany_client::{OpenanyClient, OpenanyError};
use openany_direktpost::{Geraet, Kontoschluessel, Schluessel, Verschluesselt};
use serde::Serialize;
use serde_json::Value;

use crate::konto::tresor;
use crate::Zustand;

use openany_konto::vertrautes_siegel;
pub(crate) use openany_konto::{Eintrag, Gemeldet, Verzeichnis, TRESOR_KONTO};

/// Was die App dem Konto-Teil (`openany_konto`) bereitstellt.
impl openany_konto::Geraet for Zustand {
    fn ordner(&self) -> PathBuf {
        self.ordner.clone()
    }
    fn tresor_lesen(&self, name: &str) -> Result<Option<String>, String> {
        ablage(self, name).lesen().map_err(|e| e.to_string())
    }
    fn tresor_schreiben(&self, name: &str, text: &str) -> Result<(), String> {
        ablage(self, name)
            .schreiben(text)
            .map_err(|e| e.to_string())
    }
    fn zugang(&self) -> Option<String> {
        self.schluesselablage().lesen().ok().flatten()
    }
    fn bewiesenes_kontosiegel(&self) -> Option<String> {
        crate::konto::freischalten::gemerktes_kontosiegel(self)
    }
    fn erwartete(&self) -> Vec<(String, String)> {
        crate::konto::freischalten::erwartete(self)
            .into_iter()
            .map(|e| (e.age, e.ed25519))
            .collect()
    }
    fn erledigt(&self, age: &str, ed25519: &str) {
        crate::konto::freischalten::erledigt(self, age, ed25519);
    }
}

/// Dieselbe Datei, in die `openany_konto` das Gemeldete schreibt -- hier nur
/// zum Vergessen beim Loeschen des Kontos.
fn marke(zustand: &Zustand) -> PathBuf {
    zustand.ordner.join("direktpost.json")
}

fn unlesbar(e: impl ToString) -> OpenanyError {
    OpenanyError::Unlesbar(e.to_string())
}

fn ablage(zustand: &Zustand, name: &str) -> Box<dyn anyid_client::Tokenspeicher + Send + Sync> {
    tresor::ablage(zustand.ordner.join("ausweise").join(name))
}

/// Woran zu erkennen ist, ob der Kontoschluessel im Tresor noch derselbe ist,
/// ohne ihn zu entschluesseln. `None`: Es gibt keinen.
pub(crate) fn konto_stempel(zustand: &Zustand) -> Option<(std::time::SystemTime, u64)> {
    let daten = std::fs::metadata(
        zustand
            .ordner
            .join("ausweise")
            .join(openany_konto::TRESOR_KONTO),
    )
    .ok()?;
    Some((daten.modified().ok()?, daten.len()))
}

/// Die Geraeteschluessel -- erzeugt, wenn es noch keine gibt.
pub(crate) fn schluessel(zustand: &Zustand) -> Result<Schluessel, String> {
    openany_konto::schluessel(zustand)
}

fn konto_merken(zustand: &Zustand, k: &Kontoschluessel) -> Result<(), String> {
    openany_konto::konto_merken(zustand, k)
}

/// Das Kontosiegel von `name` gelten lassen -- nach dem Vergleich oder ohne.
///
/// Loest es ein anderes ab, liest das Geraet nach: Was die Geraete dieses
/// Kontos seither in Hubs und geteilte Mappen schrieben, hat es uebergangen.
async fn siegel_gelten_lassen(zustand: &Zustand, name: &str, siegel: String) -> Result<(), String> {
    let gewechselt = siegel_gewechselt(zustand, name, Some(&siegel));
    openany_konto::siegel_neu_merken(zustand, name, Some(siegel));
    if gewechselt {
        crate::abgleich::serverabgleich::freigaben_wieder_nachlesen(zustand);
        crate::projekte::projektmerker::alles_nachlesen(&*zustand.speicher.lock().await)?;
    }
    Ok(())
}

fn siegel_gewechselt(zustand: &Zustand, name: &str, heute: Option<&str>) -> bool {
    openany_konto::siegel_gewechselt(zustand, name, heute)
}

/// Das oeffentliche Kontosiegel des eigenen Kontos, falls dieses Geraet es
/// kennt -- woran Geraete desselben Kontos sich beim Koppeln erkennen.
pub(crate) fn eigenes_siegel(zustand: &Zustand) -> Option<String> {
    vertrautes_siegel(zustand, konto(zustand).as_ref())
}

/// Der Konto-Schluessel, falls dieses Geraet ihn hat.
pub(crate) fn konto(zustand: &Zustand) -> Option<Kontoschluessel> {
    openany_konto::konto(zustand)
}

pub(crate) async fn verzeichnis(
    client: &OpenanyClient,
    name: &str,
) -> Result<Verzeichnis, OpenanyError> {
    openany_konto::verzeichnis(client, name).await
}

/// Das Verzeichnis eines Kontos, beschnitten auf die Geraete, denen dieses
/// Geraet traut. Fuer alles, was mit den Schluesseln eines Geraets eine
/// Unterschrift prueft. Wer Geraete verwaltet (siegeln, freigeben,
/// anzeigen), nimmt [`verzeichnis`].
pub(crate) async fn verzeichnis_vertraut(
    zustand: &Zustand,
    client: &OpenanyClient,
    name: &str,
) -> Result<Verzeichnis, OpenanyError> {
    openany_konto::verzeichnis_vertraut(zustand, client, name).await
}

/// Der eigene Konto-Name, wie er beim Melden hinterlegt wurde.
pub(crate) fn mein_name(zustand: &Zustand) -> Option<String> {
    openany_konto::mein_name(zustand)
}

/// Der eigene Eintrag im Verzeichnis (fuer den Ausweis vor Ort, W3a).
pub(crate) fn mein_geraet(zustand: &Zustand) -> Option<i64> {
    openany_konto::mein_geraet(zustand)
}

/// Der Unterschriftsschluessel eines AKTIVEN, nicht abgelehnten Geraets von
/// `name` -- fuer den Ausweis vor Ort (serverpruefer.rs).
pub(crate) async fn aktives_geraet(
    zustand: &Zustand,
    client: &OpenanyClient,
    name: &str,
    geraet: i64,
) -> Option<String> {
    openany_konto::aktives_geraet(zustand, client, name, geraet).await
}

/// Wie es um die Schluessel dieses Geraets steht.
#[derive(Debug, Clone, Serialize)]
pub struct Lage {
    /// `bereit` (Konto-Schluessel hier), `wartet` (auf Freigabe).
    stand: &'static str,
    /// Wurde dieses Geraet eben von einem anderen freigeschaltet? Dann kommt
    /// die Kiste von selbst (freischalten.rs).
    kiste_erwartet: bool,
    fassung: Option<u32>,
    geraete: Vec<GeraetAnzeige>,
    /// Aktive, freigegebene Geraete ohne gueltiges Siegel -- fuer den
    /// dezenten Hinweis im Kopf.
    unbestaetigt: usize,
    /// Kein Schluesselbund: Die Zugangsdaten liegen auf diesem Geraet
    /// unverschluesselt (B22).
    ohne_schluesselbund: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GeraetAnzeige {
    geraet: i64,
    name: String,
    /// Seit wann dabei (vom Server; beim eingespielten Geraet der erste
    /// Eintrag mit denselben Schluesseln).
    seit: Option<String>,
    /// Der Fingerabdruck im Nahbereich, wenn das Geraet ihn gueltig gebunden
    /// hat -- damit „Meine Geraete" es mit dem gepaarten Geraet vor Ort
    /// zusammenfuehrt (docs/plan-koppeln.md, K1).
    fingerabdruck: Option<String>,
    dieses: bool,
    aktiv: bool,
    freigegeben: bool,
    /// Wartet auf Freigabe (aktiv, nicht freigegeben, nicht abgelehnt).
    wartet: bool,
    /// Vom Konto gesiegelt (docs/plan-geraete-vertrauen.md). Ohne Kontosiegel
    /// auf diesem Geraet gibt es nichts zu bestaetigen -- dann `true`.
    bestaetigt: bool,
}

/// Bereit machen: melden, Konto-Schluessel anlegen oder abholen, Siegel
/// pflegen (`openany_konto::bereit`).
pub(crate) async fn bereit(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
) -> Result<(Gemeldet, Lage), OpenanyError> {
    let b = openany_konto::bereit(zustand.as_ref(), client).await?;
    let lage = lage_aus(zustand, &b.ich, &b.verzeichnis, b.hier.as_ref());
    Ok((b.ich, lage))
}

/// Die Lage fuer die Kachel „Meine Geraete": dazu je Geraet sein
/// Fingerabdruck vor Ort. Fehlen die Bindungen (Server nicht erreichbar),
/// bleibt die Liste ohne -- dann steht ein Geraet eben zweimal da.
async fn anzeige(zustand: &Arc<Zustand>, client: &OpenanyClient) -> Result<Lage, String> {
    let mut lage = bereit(zustand, client).await.map_err(|e| e.to_string())?.1;
    if let Ok(fp) =
        openany_konto::personenbindung::eigene_fingerabdruecke(zustand.as_ref(), client).await
    {
        for g in &mut lage.geraete {
            g.fingerabdruck = fp.get(&g.geraet).cloned();
        }
    }
    Ok(lage)
}

/// Fuer das Adressbuch (adressbuch.rs): Schluessel, Konto-Schluessel und die
/// eigenen Geraete -- `None`, solange dieses Geraet auf Freigabe wartet.
pub(crate) async fn adressbuch(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
) -> Option<crate::kontakte::adressbuch::Adressbuch> {
    let (ich, lage) = bereit(zustand, client).await.ok()?;
    if lage.stand != "bereit" {
        return None;
    }
    let konto = konto(zustand)?;
    let v = verzeichnis_vertraut(zustand, client, &ich.name)
        .await
        .ok()?;
    Some(crate::kontakte::adressbuch::Adressbuch {
        ich: schluessel(zustand).ok()?,
        konto,
        geraet: ich.geraet,
        geraete: v
            .geraete
            .into_iter()
            .map(|g| (g.geraet, g.ed25519))
            .collect(),
    })
}

/// Alle lebenden Kontakte zum Hinausschicken vormerken -- nach einem
/// Wechsel des Konto-Schluessels: Dann gehen sie an die neue Fassung, und ein
/// zurueckgezogenes Geraet liest den neuen Stand nicht mehr.
pub(crate) async fn kontakte_vormerken(zustand: &Zustand) -> Result<usize, String> {
    let speicher = zustand.speicher.lock().await;
    let mut n = 0;
    for k in speicher.kontakte().map_err(|e| e.to_string())? {
        if k.papierkorb_at.is_none() {
            speicher
                .merken(
                    &openany_client::Art::Kontakt,
                    &k.uuid,
                    openany_client::Was::Da,
                )
                .map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

/// So nannten sich Geräte bei openany.de bis zu K1 (docs/plan-koppeln.md).
/// Auf einem anderen Gerät liest sich das wie das eigene -- also wie kein
/// Name: Dann gilt der Name aus der Nähe (meineGeraete.js).
const ALTER_NAME: &str = "Dieses Gerät";

fn lage_aus(
    zustand: &Zustand,
    ich: &Gemeldet,
    v: &Verzeichnis,
    hier: Option<&Kontoschluessel>,
) -> Lage {
    let fassung = v.konto.as_ref().map(|(f, _)| *f);
    let bereit = matches!((hier, fassung), (Some(k), Some(f)) if k.aktuell_fassung() >= f);
    let vertraut = vertrautes_siegel(zustand, hier);
    let bestaetigt = |g: &Eintrag| vertraut.as_deref().is_none_or(|k| g.gesiegelt(k));
    Lage {
        stand: if bereit { "bereit" } else { "wartet" },
        kiste_erwartet: !bereit && crate::konto::freischalten::kiste_erwartet(zustand),
        fassung,
        ohne_schluesselbund: crate::konto::tresor::ohne_schluesselbund(),
        unbestaetigt: v
            .geraete
            .iter()
            .filter(|g| g.aktiv && g.freigegeben && !bestaetigt(g))
            .count(),
        geraete: v
            .geraete
            .iter()
            .filter(|g| !abgeloest(&v.geraete, g))
            .map(|g| GeraetAnzeige {
                geraet: g.geraet,
                name: g
                    .name
                    .clone()
                    .filter(|n| n != ALTER_NAME)
                    .unwrap_or_default(),
                seit: g.seit.clone(),
                fingerabdruck: None,
                dieses: g.geraet == ich.geraet,
                aktiv: g.aktiv,
                freigegeben: g.freigegeben,
                wartet: g.aktiv && !g.freigegeben && !g.abgelehnt && g.geraet != ich.geraet,
                bestaetigt: bestaetigt(g),
            })
            .collect(),
    }
}

/// Ein zurueckgezogener Eintrag, den ein aktiver mit denselben Schluesseln
/// abgeloest hat: dasselbe Geraet nach dem Einspielen seiner Sicherung
/// (docs/plan-koppeln.md, K2). Der Server liefert ihn weiter -- mit ihm
/// pruefen andere Geraete alte Unterschriften --, in der Liste stuende er
/// nur doppelt.
fn abgeloest(alle: &[Eintrag], g: &Eintrag) -> bool {
    !g.aktiv
        && alle
            .iter()
            .any(|o| o.aktiv && o.geraet != g.geraet && o.ed25519 == g.ed25519)
}

/// Ein Anhang, wie er aus der Ansicht kommt -- noch unverschluesselt.
pub(crate) struct Datei {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// Die Anhang-Angaben der zuletzt entschluesselten Nachrichten, nach
/// Server-Id. Der Schluessel einer Datei steht nur im verschluesselten
/// Inhalt; wer einen Anhang oeffnet, hat die Zeile gerade gesehen -- so
/// braucht es keinen zweiten Weg zum Inhalt.
static ANHAENGE: std::sync::Mutex<Option<HashMap<i64, openany_direktpost::AnhangInfo>>> =
    std::sync::Mutex::new(None);

fn anhang_merken(id: i64, info: openany_direktpost::AnhangInfo) {
    if let Ok(mut m) = ANHAENGE.lock() {
        m.get_or_insert_with(HashMap::new).insert(id, info);
    }
}

/// Die Bytes eines Anhangs: vom Server holen, pruefen, entschluesseln.
pub(crate) async fn anhang_laden(client: &OpenanyClient, id: i64) -> Result<Vec<u8>, String> {
    let info = ANHAENGE
        .lock()
        .ok()
        .and_then(|m| m.as_ref().and_then(|m| m.get(&id).cloned()))
        .ok_or("Reload the messages, then open the attachment again.")?;
    let chiffrat = client
        .nachricht_anhang(id)
        .await
        .map_err(|e| e.to_string())?;
    openany_direktpost::anhang_oeffnen(&chiffrat, &info).map_err(|e| e.to_string())
}

/// An wen eine Nachricht an `an` verschluesselt wird: der gepruefte
/// Konto-Schluessel des Empfaengers und der eigene.
///
/// Den Schluessel des Empfaengers nennt der Server. Deshalb geht nichts
/// hinaus, eine Warnung danach kaeme zu spaet:
/// - wenn sich die verglichene Sicherheitsnummer oder das gemerkte
///   Kontosiegel geaendert hat ([`nummer_geaendert`]);
/// - wenn das gemerkte Siegel den Schluessel nicht unterschrieben hat oder es
///   noch keinen gibt (`OhneSchluessel`). Beides erledigt die App des
///   Empfaengers, sobald sie einmal laeuft; bis dahin kann ein Text im
///   Postausgang warten.
async fn ziele(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    an: &str,
) -> Result<Vec<String>, OpenanyError> {
    let empfaenger = verzeichnis(client, an).await?;
    let Some((_, genannt)) = &empfaenger.konto else {
        return Err(OpenanyError::OhneSchluessel(an.to_string()));
    };
    let siegel_neu = siegel_gewechselt(zustand, an, empfaenger.kontosiegel.as_deref());
    if stand_aus(&pruefungen(zustand).await, an, Some(genannt), siegel_neu) == Some("geaendert") {
        return Err(OpenanyError::Unlesbar(NUMMER_GEAENDERT.into()));
    }
    let an_age = openany_konto::schluessel_pruefen(zustand.as_ref(), an, &empfaenger)
        .ok_or_else(|| OpenanyError::OhneSchluessel(an.to_string()))?;
    let mut ziele = vec![an_age];
    // Der eigene Konto-Schluessel -- der von hier, nie der aus dem
    // Verzeichnis: Den nennt der Server, und mit seinem laese er mit. Wartet
    // dieses Geraet noch auf Freigabe, kennt es keinen; dann bleibt die
    // eigene Zeile spaeter unlesbar.
    if let Some(eigen) = konto(zustand) {
        ziele.push(eigen.oeffentlich());
    }
    Ok(ziele)
}

/// Einen Text an `an` verschluesseln, ohne ihn als Nachricht zu schicken --
/// etwa den Namen eines Hubs in einer Einladung.
pub(crate) async fn versiegeln(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    an: &str,
    text: &str,
) -> Result<Verschluesselt, OpenanyError> {
    let (ich, _) = bereit(zustand, client).await?;
    let ziele = ziele(zustand, client, an).await?;
    let s = schluessel(zustand).map_err(unlesbar)?;
    openany_direktpost::verschluesseln(&s, &ich.name, an, text, None, &ziele).map_err(unlesbar)
}

/// Eine Direktnachricht hinaus -- verschluesselt an den Konto-Schluessel des
/// Empfaengers und den eigenen ([`ziele`]). Ein Anhang wird mit eigenem
/// Schluessel verschluesselt; der steht im Inhalt.
pub(crate) async fn senden(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    an: &str,
    text: &str,
    datei: Option<Datei>,
) -> Result<Value, OpenanyError> {
    let (ich, _) = bereit(zustand, client).await?;
    let ziele = ziele(zustand, client, an).await?;
    let s = schluessel(zustand).map_err(unlesbar)?;
    let (chiffrat, info) = match datei {
        Some(d) => {
            let (c, i) = openany_direktpost::anhang_verschluesseln(&d.name, &d.mime, &d.bytes)
                .map_err(unlesbar)?;
            (Some(c), Some(i))
        }
        None => (None, None),
    };
    let v = openany_direktpost::verschluesseln(&s, &ich.name, an, text, info.clone(), &ziele)
        .map_err(unlesbar)?;
    let mut antwort = client
        .nachricht_senden_verschluesselt(an, &v.inhalt, &v.signatur, ich.geraet, chiffrat)
        .await?;
    // Die eigene Zeile zeigt gleich, was hinausging.
    if let Some(i) = info {
        if let Some(id) = antwort.get("id").and_then(Value::as_i64) {
            anhang_merken(id, i.clone());
        }
        anhang_eintragen(&mut antwort, &i);
    }
    markieren(&mut antwort, Some(text.to_string()));
    Ok(antwort)
}

/// Die verschluesselten Zeilen einer Server-Antwort entschluesseln -- an Ort
/// und Stelle: `body` bekommt den Text, `e2e` sagt `verschluesselt` oder
/// `unlesbar`.
pub(crate) async fn entschluesseln(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    zeilen: Vec<&mut Value>,
) {
    if zeilen
        .iter()
        .all(|z| z.get("inhalt").is_none_or(Value::is_null))
    {
        return;
    }
    let k = konto(zustand);
    let mut verzeichnisse: HashMap<String, Verzeichnis> = HashMap::new();
    let ich = mein_name(zustand);
    let pruefungen = pruefungen(zustand).await;
    // Je Gegenueber einmal nachsehen, nicht je Nachricht.
    let mut siegel_neu: HashMap<String, bool> = HashMap::new();

    for z in zeilen {
        let Some(inhalt) = z.get("inhalt").and_then(Value::as_str).map(str::to_string) else {
            continue;
        };
        let name = |feld: &str| {
            z.get(feld)
                .and_then(|w| w.get("name"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let (von, an) = (name("sender"), name("recipient"));
        let signatur = z
            .get("signatur")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let geraet_id = z.get("geraet").and_then(Value::as_i64);

        // Das Gegenueber: bei eigenen Nachrichten der Empfaenger.
        let gegenueber = if ich.as_deref() == Some(von.as_str()) {
            an.clone()
        } else {
            von.clone()
        };
        for n in [&von, &gegenueber] {
            if !verzeichnisse.contains_key(n) {
                let v = verzeichnis_vertraut(zustand, client, n)
                    .await
                    .unwrap_or_default();
                verzeichnisse.insert(n.clone(), v);
            }
        }
        let absender = verzeichnisse
            .get(&von)
            .and_then(|v| v.geraete.iter().find(|g| Some(g.geraet) == geraet_id))
            .map(|g| Geraet {
                geraet: g.geraet,
                ed25519: g.ed25519.clone(),
                aktiv: g.aktiv,
            });

        let inhalt = match (&k, absender) {
            (Some(k), Some(g)) => {
                openany_direktpost::oeffnen(k, &von, &an, &Verschluesselt { inhalt, signatur }, &g)
                    .ok()
            }
            _ => None,
        };
        if let Some(info) = inhalt.as_ref().and_then(|i| i.anhang.clone()) {
            if let Some(id) = z.get("id").and_then(Value::as_i64) {
                anhang_merken(id, info.clone());
            }
            anhang_eintragen(z, &info);
        }
        let gelesen = inhalt.is_some();
        markieren(z, inhalt.map(|i| i.text));

        // Sicherheitsnummer (2c): geprueft, oder seither geaendert? Nach
        // einem neuen Kontosiegel sind auch die neuen Zeilen unlesbar --
        // gerade dann muss der Hinweis erscheinen.
        {
            let v = verzeichnisse.get(&gegenueber);
            let age = v.and_then(|v| v.konto.as_ref()).map(|(_, a)| a.as_str());
            let neu = *siegel_neu.entry(gegenueber.clone()).or_insert_with(|| {
                siegel_gewechselt(
                    zustand,
                    &gegenueber,
                    v.and_then(|v| v.kontosiegel.as_deref()),
                )
            });
            let stand = stand_aus(&pruefungen, &gegenueber, age, neu)
                .filter(|s| gelesen || *s == "geaendert");
            if let (Some(stand), Some(o)) = (stand, z.as_object_mut()) {
                o.insert("e2e_geprueft".into(), Value::String(stand.into()));
            }
        }
    }
}

/// Name, Typ und Groesse fuer die Ansicht -- ohne Schluessel.
fn anhang_eintragen(z: &mut Value, info: &openany_direktpost::AnhangInfo) {
    if let Some(o) = z.as_object_mut() {
        o.insert(
            "e2e_anhang".into(),
            serde_json::json!({ "name": info.name, "mime": info.mime, "groesse": info.groesse }),
        );
    }
}

fn markieren(z: &mut Value, text: Option<String>) {
    if let Some(o) = z.as_object_mut() {
        match text {
            Some(t) => {
                o.insert("body".into(), Value::String(t));
                o.insert("e2e".into(), Value::String("verschluesselt".into()));
            }
            None => {
                o.insert("body".into(), Value::String(String::new()));
                o.insert("e2e".into(), Value::String("unlesbar".into()));
            }
        }
    }
}

// --- Befehle fuer die Oberflaeche ------------------------------------------

async fn verbunden(zustand: &Arc<Zustand>) -> Result<OpenanyClient, String> {
    crate::abgleich::serverabgleich::server_client(zustand)
        .await
        .ok_or_else(|| "Not connected to openany.de.".to_string())
}

/// Wie es steht -- fuer die Kachel und den Hinweis in den Nachrichten.
#[tauri::command]
pub async fn nachrichtenschluessel_lage(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Lage, String> {
    let client = verbunden(&zustand).await?;
    anzeige(&zustand, &client).await
}

#[tauri::command]
pub async fn nachrichtenschluessel_ablehnen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    geraet: i64,
) -> Result<Lage, String> {
    let client = verbunden(&zustand).await?;
    client
        .nachrichten_geraet(geraet, "ablehnen")
        .await
        .map_err(|e| e.to_string())?;
    anzeige(&zustand, &client).await
}

/// Eine Supportanfrage (docs/plan-support.md): als verschluesselte
/// Direktnachricht an jeden Verwalter. Die Antwort kommt in den Nachrichten.
/// Ob der Text personenbezogene Daten enthaelt, prueft die Oberflaeche vor
/// dem Senden (packages/oberflaeche/support/personenbezug.js); der Server
/// koennte es gar nicht.
#[tauri::command]
pub async fn support_senden(
    zustand: tauri::State<'_, Arc<Zustand>>,
    text: String,
) -> Result<usize, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Empty request.".into());
    }
    let client = verbunden(&zustand).await?;
    let verwalter = client
        .support_verwalter()
        .await
        .map_err(|e| e.to_string())?;
    if verwalter.is_empty() {
        return Err("grund:kein_verwalter".into());
    }

    let nachricht = format!("Supportanfrage\n\n{text}");
    let mut zugestellt = 0;
    let mut letzter_fehler = None;
    for name in &verwalter {
        match senden(&zustand, &client, name, &nachricht, None).await {
            Ok(_) => zugestellt += 1,
            Err(e) => letzter_fehler = Some(e.to_string()),
        }
    }
    if zugestellt == 0 {
        return Err(letzter_fehler.unwrap_or_else(|| "grund:kein_verwalter".into()));
    }
    Ok(zugestellt)
}

/// Das eigene Konto loeschen (docs/plan-konto-loeschen.md) -- sofort und
/// endgueltig. Danach ist dieses Geraet getrennt; was hier liegt, bleibt
/// hier. Lehnt der Server ab, kommt sein Grund als `grund:<code>` zurueck,
/// damit die Oberflaeche ihn in der eigenen Sprache sagen kann.
#[tauri::command]
pub async fn konto_loeschen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
) -> Result<(), String> {
    let client = verbunden(&zustand).await?;
    if let Some(grund) = client
        .konto_loeschen(name.trim())
        .await
        .map_err(|e| e.to_string())?
    {
        return Err(format!("grund:{grund}"));
    }
    // Den Kontoschluessel des geloeschten Kontos vergessen -- sonst legte
    // `bereit` ihn bei der naechsten Anmeldung als Schluessel eines neuen
    // Kontos an. Die Geraeteschluessel bleiben; sie gehoeren dem Geraet.
    let _ = ablage(&zustand, TRESOR_KONTO).vergessen();
    let _ = std::fs::remove_file(marke(&zustand));
    crate::konto::verbindung::verbindung_vergessen(&zustand).await
}

/// Ein Geraet zurueckziehen (verloren, verkauft) -- und gleich wechseln, damit
/// es neue Nachrichten nicht mehr liest.
#[tauri::command]
pub async fn nachrichtenschluessel_zurueckziehen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    geraet: i64,
) -> Result<Lage, String> {
    let client = verbunden(&zustand).await?;
    client
        .nachrichten_geraet(geraet, "zurueckziehen")
        .await
        .map_err(|e| e.to_string())?;
    wechseln(&zustand, &client).await
}

/// Den Konto-Schluessel wechseln: neue Fassung, Kisten fuer alle aktiven,
/// freigegebenen Geraete mit gueltigem Siegel. Die Geraeteliste kommt vom
/// Server, und in der Kiste liegt auch das geheime Kontosiegel -- ein
/// Geraet, das er dazuschreibt, bekaeme sonst das ganze Konto. Alte Fassungen
/// bleiben -- der Verlauf bleibt lesbar.
#[tauri::command]
pub async fn nachrichtenschluessel_wechseln(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Lage, String> {
    let client = verbunden(&zustand).await?;
    wechseln(&zustand, &client).await
}

pub(crate) async fn wechseln(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
) -> Result<Lage, String> {
    let (ich, _) = bereit(zustand, client).await.map_err(|e| e.to_string())?;
    let mut k = konto(zustand).ok_or("This device does not have the message key yet.")?;
    let v = verzeichnis(client, &ich.name)
        .await
        .map_err(|e| e.to_string())?;
    let s = schluessel(zustand)?;
    let siegel = vertrautes_siegel(zustand.as_ref(), Some(&k));
    k.wechseln();

    let mut kisten = Vec::new();
    let eigen = s.oeffentlich().0;
    for g in v.geraete.iter().filter(|g| g.aktiv) {
        let age = if g.geraet == ich.geraet {
            &eigen
        } else {
            match (&g.age, &siegel) {
                (Some(age), Some(k)) if g.freigegeben && g.gesiegelt(k) => age,
                _ => continue,
            }
        };
        let (c, sig) =
            openany_direktpost::kiste_packen(&s, &k, g.geraet, age).map_err(|e| e.to_string())?;
        kisten.push((g.geraet, c, sig));
    }
    client
        .nachrichten_konto_setzen(k.aktuell_fassung(), &k.oeffentlich(), &kisten)
        .await
        .map_err(|e| e.to_string())?;
    konto_merken(zustand, &k)?;
    kontakte_vormerken(zustand).await?;
    anzeige(zustand, client).await
}

// --- Sicherheitsnummer (docs/plan-adressbuch-e2e.md, 2c) --------------------

/// Alle Pruefungen aus dem Adressbuch: Name (klein) -> (Schluessel, Kontakt).
async fn pruefungen(zustand: &Zustand) -> HashMap<String, (String, String)> {
    let speicher = zustand.speicher.lock().await;
    let mut aus = HashMap::new();
    for k in speicher.kontakte().unwrap_or_default() {
        for g in &k.geprueft {
            aus.entry(g.name.trim().to_lowercase())
                .or_insert((g.age.clone(), k.uuid.clone()));
        }
    }
    aus
}

/// `geprueft`, `geaendert` -- oder `None`, wenn nie verglichen (bzw. drueben
/// kein Schluessel bekannt ist). `siegel_neu`: Das Konto nennt ein anderes
/// Kontosiegel als das gemerkte ([`siegel_gewechselt`]) -- das heisst auch
/// ohne frueheren Vergleich `geaendert`.
fn stand_aus(
    pruefungen: &HashMap<String, (String, String)>,
    name: &str,
    age: Option<&str>,
    siegel_neu: bool,
) -> Option<&'static str> {
    if siegel_neu {
        return Some("geaendert");
    }
    let (geprueft, _) = pruefungen.get(&name.trim().to_lowercase())?;
    let age = age?;
    Some(if geprueft == age {
        "geprueft"
    } else {
        "geaendert"
    })
}

/// Was in die Haelfte eines Kontos eingeht: der Kontoschluessel UND das
/// Kontosiegel. Ohne das Siegel buergte ein Vergleich fuer die Geraete des
/// anderen, ohne dass die Nummer sie deckt
/// (docs/plan-zurueckziehen-siegel.md, Schritt 1).
fn nummernteil(age: &str, siegel: &str) -> String {
    format!("{}\n{}", age.trim(), siegel.trim())
}

/// Hat die Oberflaeche dieselbe Nummer verglichen, die jetzt gilt?
fn dieselbe_nummer(verglichen: &str, jetzt: Option<&str>) -> bool {
    jetzt.is_some_and(|j| j == verglichen)
}

/// Die Nummer hat sich zwischen Anzeigen und Bestaetigen geaendert. Die
/// Oberflaeche erkennt den Wortlaut und zeigt ihren eigenen Satz
/// (`SicherheitsnummerDialog.vue`).
const NUMMER_GEAENDERT: &str = "The safety number has changed -- compare it again.";

/// Blieb eine Nachricht liegen, weil die Nummer neu zu vergleichen ist?
pub(crate) fn nummer_geaendert(fehler: &str) -> bool {
    fehler.contains(NUMMER_GEAENDERT)
}

/// Der erste Kontakt mit diesem openany-Namen.
fn kontakt_mit_namen(
    speicher: &openany_store::Speicher,
    name: &str,
) -> Option<openany_store::Kontakt> {
    let name = name.trim().to_lowercase();
    speicher
        .kontakte()
        .unwrap_or_default()
        .into_iter()
        .find(|k| {
            k.wege
                .iter()
                .any(|w| w.art == "openany" && w.wert.trim().to_lowercase() == name)
                || k.geprueft
                    .iter()
                    .any(|g| g.name.trim().to_lowercase() == name)
        })
}

#[derive(Debug, Clone, Serialize)]
pub struct Sicherheit {
    name: String,
    ich: String,
    /// Zwoelf Fuenfergruppen -- `None`, wenn einem der beiden noch der
    /// Konto-Schluessel oder das Kontosiegel fehlt.
    pub(crate) nummer: Option<String>,
    /// `geprueft`, `geaendert`, `offen` oder `ohne_schluessel`.
    pub(crate) stand: &'static str,
    /// Der Kontakt, an dem die Pruefung steht bzw. stehen wird.
    kontakt: Option<String>,
}

/// Die Nummer mit `name`, dazu Kontoschluessel und Kontosiegel, aus denen sie
/// gerechnet ist -- beide aus derselben Antwort des Servers.
pub(crate) async fn sicherheit(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    name: &str,
) -> Result<(Sicherheit, Option<(String, String)>), String> {
    let (ich, _) = bereit(zustand, client).await.map_err(|e| e.to_string())?;
    let mein = konto(zustand)
        .map(|k| k.oeffentlich())
        .zip(eigenes_siegel(zustand));
    let v = verzeichnis(client, name).await.map_err(|e| e.to_string())?;
    let sein = v.konto.map(|(_, a)| a).zip(v.kontosiegel);
    let nummer = match (&mein, &sein) {
        (Some((ma, ms)), Some((sa, ss))) => Some(openany_direktpost::sicherheitsnummer(
            (&ich.name, &nummernteil(ma, ms)),
            (name, &nummernteil(sa, ss)),
        )),
        _ => None,
    };
    let kontakt = {
        let speicher = zustand.speicher.lock().await;
        kontakt_mit_namen(&speicher, name).map(|k| k.uuid)
    };
    let stand = match nummer {
        None => "ohne_schluessel",
        Some(_) => stand_aus(
            &pruefungen(zustand).await,
            name,
            sein.as_ref().map(|(a, _)| a.as_str()),
            siegel_gewechselt(zustand, name, sein.as_ref().map(|(_, s)| s.as_str())),
        )
        .unwrap_or("offen"),
    };
    Ok((
        Sicherheit {
            name: name.trim().to_string(),
            ich: ich.name,
            nummer,
            stand,
            kontakt,
        },
        sein,
    ))
}

/// Die Sicherheitsnummer mit einem Konto -- zum Vergleichen.
#[tauri::command]
pub async fn sicherheitsnummer(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
) -> Result<Sicherheit, String> {
    let client = verbunden(&zustand).await?;
    Ok(sicherheit(&zustand, &client, &name).await?.0)
}

/// „Stimmt überein": den Schluessel als geprueft im Kontakt festhalten und
/// das Kontosiegel als vertraut merken. `nummer` ist die, die verglichen
/// wurde: Rechnet sich aus der Antwort des Servers jetzt eine andere, wird
/// nichts gemerkt. Steht der Name in keinem Kontakt, wird einer angelegt.
#[tauri::command]
pub async fn sicherheitsnummer_bestaetigen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
    nummer: String,
) -> Result<Sicherheit, String> {
    let client = verbunden(&zustand).await?;
    let (jetzt, sein) = sicherheit(&zustand, &client, &name).await?;
    let (age, siegel) = sein.ok_or("This account has no message key yet.")?;
    if !dieselbe_nummer(&nummer, jetzt.nummer.as_deref()) {
        return Err(NUMMER_GEAENDERT.into());
    }
    let name = name.trim().to_string();
    // Das Siegel steckt in der verglichenen Nummer -- es loest das beim
    // ersten Sehen gemerkte ab.
    siegel_gelten_lassen(&zustand, &name, siegel).await?;
    {
        let speicher = zustand.speicher.lock().await;
        let mut k = kontakt_mit_namen(&speicher, &name).unwrap_or_else(|| openany_store::Kontakt {
            uuid: uuid::Uuid::new_v4().to_string(),
            anzeigename: name.clone(),
            wege: vec![openany_store::Weg {
                art: "openany".into(),
                beschriftung: None,
                wert: name.clone(),
                ..Default::default()
            }],
            ..Default::default()
        });
        k.geprueft
            .retain(|g| g.name.trim().to_lowercase() != name.to_lowercase());
        k.geprueft.push(openany_store::Geprueft {
            name: name.clone(),
            age,
        });
        k.geaendert_at = String::new();
        speicher
            .kontakt_schreiben(&k, openany_store::Protokoll::Merken)
            .map_err(|e| e.to_string())?;
    }
    Ok(sicherheit(&zustand, &client, &name).await?.0)
}

/// Den Vergleich mit `name` aus allen Kontakten nehmen.
async fn pruefung_entfernen(zustand: &Zustand, name: &str) -> Result<(), String> {
    let klein = name.trim().to_lowercase();
    let speicher = zustand.speicher.lock().await;
    for mut k in speicher.kontakte().map_err(|e| e.to_string())? {
        let vorher = k.geprueft.len();
        k.geprueft.retain(|g| g.name.trim().to_lowercase() != klein);
        if k.geprueft.len() != vorher {
            k.geaendert_at = String::new();
            speicher
                .kontakt_schreiben(&k, openany_store::Protokoll::Merken)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Die Pruefung zuruecknehmen.
#[tauri::command]
pub async fn sicherheitsnummer_aufheben(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
) -> Result<Sicherheit, String> {
    let client = verbunden(&zustand).await?;
    pruefung_entfernen(&zustand, &name).await?;
    Ok(sicherheit(&zustand, &client, &name).await?.0)
}

/// Den geaenderten Schluessel ohne Vergleich gelten lassen: Die Nummer steht
/// danach auf „nicht verglichen". `nummer` ist die angezeigte -- gilt
/// inzwischen eine andere, wird nichts uebernommen.
#[tauri::command]
pub async fn sicherheitsnummer_uebernehmen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
    nummer: String,
) -> Result<Sicherheit, String> {
    let client = verbunden(&zustand).await?;
    uebernehmen(&zustand, &client, &name, &nummer).await
}

pub(crate) async fn uebernehmen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    name: &str,
    nummer: &str,
) -> Result<Sicherheit, String> {
    let (jetzt, sein) = sicherheit(zustand, client, name).await?;
    let (_, siegel) = sein.ok_or("This account has no message key yet.")?;
    if !dieselbe_nummer(nummer, jetzt.nummer.as_deref()) {
        return Err(NUMMER_GEAENDERT.into());
    }
    // Nur ein NEUES Siegel merken: Mit dem alten vergaesse das Geraet sonst,
    // welche Fassung es schon gesehen hat, und der Server koennte einen
    // abgeloesten Schluessel wieder nennen.
    if siegel_gewechselt(zustand, name, Some(&siegel)) {
        siegel_gelten_lassen(zustand, name, siegel).await?;
    }
    pruefung_entfernen(zustand, name).await?;
    Ok(sicherheit(zustand, client, name).await?.0)
}

/// Wie es um mehrere Namen steht (Abschnitt „Sicherheit" im Kontakt):
/// Name -> `geprueft`/`geaendert`/`offen`/`ohne_schluessel`.
#[tauri::command]
pub async fn sicherheitsnummer_stand(
    zustand: tauri::State<'_, Arc<Zustand>>,
    namen: Vec<String>,
) -> Result<HashMap<String, &'static str>, String> {
    let client = verbunden(&zustand).await?;
    let pruefungen = pruefungen(&zustand).await;
    let mut aus = HashMap::new();
    for name in namen.into_iter().take(20) {
        let sein = verzeichnis(&client, &name)
            .await
            .ok()
            .and_then(|v| v.konto.map(|(_, a)| a).zip(v.kontosiegel));
        let stand = match &sein {
            None => "ohne_schluessel",
            Some((a, s)) => stand_aus(
                &pruefungen,
                &name,
                Some(a),
                siegel_gewechselt(&zustand, &name, Some(s)),
            )
            .unwrap_or("offen"),
        };
        aus.insert(name, stand);
    }
    Ok(aus)
}

/// Ein Kontakt, dessen Sicherheitsnummer sich seit der Pruefung geaendert hat.
#[derive(Debug, Clone, Serialize)]
pub struct Gewechselt {
    name: String,
    kontakt: String,
}

/// Fuer die Einstellungen: geprueft, seither gewechselt
/// (docs/plan-geraete-vertrauen.md, D). Je Kontakt eine Anfrage ans
/// Verzeichnis -- deshalb hoechstens 50, und nur auf Nachfrage.
#[tauri::command]
pub async fn sicherheitsnummern_geaendert(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<Gewechselt>, String> {
    let client = verbunden(&zustand).await?;
    // Die Namen in IHRER Schreibweise, nicht klein wie in `pruefungen`: Das
    // Verzeichnis sucht genau, und „hannah“ faende „Hannah“ nicht.
    let geprueft_bei: Vec<(String, String, String)> = {
        let speicher = zustand.speicher.lock().await;
        let mut gesehen = std::collections::HashSet::new();
        speicher
            .kontakte()
            .unwrap_or_default()
            .into_iter()
            .flat_map(|k| {
                k.geprueft
                    .iter()
                    .map(|g| (g.name.trim().to_string(), g.age.clone(), k.uuid.clone()))
                    .collect::<Vec<_>>()
            })
            .filter(|(name, _, _)| gesehen.insert(name.to_lowercase()))
            .take(50)
            .collect()
    };
    let mut aus = Vec::new();
    for (name, geprueft, kontakt) in geprueft_bei {
        let Ok(v) = verzeichnis(&client, &name).await else {
            continue;
        };
        // Gewechselt: der Konto-Schluessel -- oder das Kontosiegel, das sich
        // dieses Geraet gemerkt hat (dann zaehlen dessen Geraete nicht mehr).
        let schluessel = v.konto.as_ref().is_some_and(|(_, a)| *a != geprueft);
        if schluessel || siegel_gewechselt(&zustand, &name, v.kontosiegel.as_deref()) {
            aus.push(Gewechselt { name, kontakt });
        }
    }
    aus.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eintrag(geraet: i64, ed25519: &str, aktiv: bool) -> Eintrag {
        serde_json::from_value(serde_json::json!({
            "geraet": geraet, "ed25519": ed25519, "aktiv": aktiv
        }))
        .unwrap()
    }

    /// Ein anderes Kontosiegel ergibt eine andere Nummer, auch bei gleichem
    /// Kontoschluessel -- und beide Seiten rechnen dieselbe.
    #[test]
    fn die_nummer_deckt_das_kontosiegel() {
        let nummer = |ich: (&str, &str, &str), du: (&str, &str, &str)| {
            openany_direktpost::sicherheitsnummer(
                (ich.0, &nummernteil(ich.1, ich.2)),
                (du.0, &nummernteil(du.1, du.2)),
            )
        };
        let anna = ("Anna", "age1anna", "siegel-anna");
        let ben = ("Ben", "age1ben", "siegel-ben");
        let echt = nummer(anna, ben);
        assert_eq!(echt, nummer(ben, anna));
        let untergeschoben = nummer(anna, ("Ben", "age1ben", "siegel-fremd"));
        assert_ne!(echt, untergeschoben);

        // Bestaetigt wird nur, was verglichen wurde.
        assert!(dieselbe_nummer(&echt, Some(&echt)));
        assert!(!dieselbe_nummer(&echt, Some(&untergeschoben)));
        assert!(!dieselbe_nummer(&echt, None));
    }

    /// Ansicht und Warnliste sagen dasselbe: Ein gewechseltes Siegel zaehlt
    /// wie ein gewechselter Schluessel.
    #[test]
    fn ein_gewechseltes_siegel_heisst_geaendert() {
        let p = HashMap::from([(
            "anna".to_string(),
            ("age1anna".to_string(), "kontakt".to_string()),
        )]);
        assert_eq!(
            stand_aus(&p, "Anna", Some("age1anna"), false),
            Some("geprueft")
        );
        assert_eq!(
            stand_aus(&p, "Anna", Some("age1anna"), true),
            Some("geaendert")
        );
        assert_eq!(
            stand_aus(&p, "Anna", Some("age1neu"), false),
            Some("geaendert")
        );
        // Nie verglichen: Nur ein neues Siegel faellt auf.
        assert_eq!(stand_aus(&p, "Ben", Some("age1ben"), false), None);
        assert_eq!(
            stand_aus(&p, "Ben", Some("age1ben"), true),
            Some("geaendert")
        );
    }

    /// Nach dem Einspielen steht dasselbe Geraet einmal in der Liste, nicht
    /// je Einspielen einmal mehr.
    #[test]
    fn eingespielte_vorgaenger_stehen_nicht_doppelt() {
        let alle = vec![
            eintrag(1, "tablet", false),
            eintrag(2, "tablet", false),
            eintrag(3, "tablet", true),
            eintrag(4, "telefon", false),
        ];
        let sichtbar: Vec<i64> = alle
            .iter()
            .filter(|g| !abgeloest(&alle, g))
            .map(|g| g.geraet)
            .collect();
        assert_eq!(
            sichtbar,
            vec![3, 4],
            "ein zurueckgezogenes anderes Geraet bleibt"
        );
    }
}
