//! Der Hub-Schluessel (openany docs/plan-projektchat-e2e.md, 3b).
//!
//! **Der Schluessel pflegt sich selbst**: Wer ihn braucht, holt seine Kiste
//! -- und erledigt nebenbei, was der Server als offen meldet:
//!
//! - noch keine Fassung: Fassung 1 anlegen, Kisten fuer alle Mitglieder mit
//!   Kontoschluessel;
//! - Wechsel faellig (jemand ist gegangen): neue Fassung, Kisten fuer alle
//!   Verbliebenen;
//! - einem Mitglied fehlt die Kiste der gueltigen Fassung: nachreichen.
//!
//! Gespeichert wird der Hub-Schluessel nicht: Die Kiste liegt beim Server und
//! ist in Millisekunden geoeffnet. So gibt es keinen zweiten Ort, an dem ein
//! Schluessel veralten kann.
//!
//! Kisten gibt es nur fuer Konten der unterschriebenen Mitgliederliste, und
//! angenommen wird nur, was ein Geraet eines solchen Kontos unterschrieben
//! hat ([`Verzeichnisse::fuer_hub`]). Verschlossen wird eine Kiste nur mit
//! einem Kontoschluessel, den das Kontosiegel dieses Mitglieds unterschrieben
//! hat (`empfaenger`, openany docs/plan-hubschluessel.md).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use openany_client::{Method, OpenanyClient};
use openany_direktpost::Kontoschluessel;
use openany_konto::Verzeichnis;
use serde_json::{json, Value};

use crate::Hubgeraet;

fn text(e: impl ToString) -> String {
    e.to_string()
}

/// Verzeichnisse je Kontoname, einmal je Aufruf geholt -- auf die Geraete
/// beschnitten, denen dieses Geraet traut
/// (`openany_konto::verzeichnis_vertraut`): Ein Geraet ohne Siegel des
/// Kontos unterschreibt nichts.
///
/// Fuer einen HUB ([`Verzeichnisse::fuer_hub`]) kommt dazu: Einen
/// Pruefschluessel gibt es nur fuer Konten, die in der unterschriebenen
/// Mitgliederliste stehen. Wer eine Kiste oder einen Inhalt unterschrieben
/// haben soll, nennt der Server -- ohne diese Pruefung genuegte ihm ein
/// eigenes Konto mit gesiegeltem Geraet, um einen Hub-Schluessel
/// unterzuschieben.
///
/// **Nein ist nicht dasselbe wie „gerade nicht zu erfahren"**
/// ([`Verzeichnisse::pruefschluessel`]). Wer sich merkt, bis wohin er gelesen
/// hat, darf nur ein Nein uebergehen; vor allem anderen bleibt er stehen,
/// sonst fehlte ihm der Eintrag fuer immer.
pub struct Verzeichnisse<'a> {
    geraet: Option<&'a dyn Hubgeraet>,
    client: &'a OpenanyClient,
    /// Je Kontoname; ein Fehler heisst: gerade nicht zu erfahren.
    da: HashMap<String, Result<Verzeichnis, String>>,
    hub: Option<Hub<'a>>,
    /// Ein Nein der Mitgliederliste gilt nur, wenn sie nicht aelter ist.
    seit: Instant,
}

struct Hub<'a> {
    geraet: &'a dyn Hubgeraet,
    projekt: String,
}

/// Wer zu einem Hub gehoert -- eine Minute lang gemerkt, wie der Schluessel
/// ([`schluessel`]): Liste und Bindungen zu holen kostet je Konto Anfragen.
#[derive(Default)]
struct Zugehoerigkeit {
    /// Die gepruefte Liste; `None`: Der Hub hat keine.
    liste: Option<openany_nahbereich::Mitgliederliste>,
    /// Kontoname (klein) → gehoert dazu.
    konten: HashMap<String, bool>,
}

type Zugehoerig = Mutex<Option<HashMap<String, (Instant, Zugehoerigkeit)>>>;
static ZUGEHOERIG: Zugehoerig = Mutex::new(None);

/// Gehoert das Konto `name` zum Hub `projekt`
/// ([`crate::serverkette::konto_mitglied`])?
///
/// Ein gemerktes Ja gilt eine Minute. Ein Nein gilt nur aus einer Liste, die
/// nicht vor `seit` geholt ist: Wer eben erst beitrat, steht in der
/// gemerkten noch nicht. Ein Fehler heisst: gerade nicht zu erfahren. Dazu
/// zaehlt auch eine Liste, die sich nicht pruefen laesst -- sonst gingen mit
/// ihr alle Eintraege der anderen verloren.
async fn gehoert_zum_hub(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    projekt: &str,
    name: &str,
    seit: Instant,
) -> Result<bool, String> {
    let konto = name.trim().to_lowercase();
    let gemerkt = ZUGEHOERIG.lock().ok().and_then(|g| {
        let (t, z) = g.as_ref()?.get(projekt)?;
        (t.elapsed() < Duration::from_secs(60))
            .then(|| (*t, z.liste.clone(), z.konten.get(&konto).copied()))
    });
    if let Some((geholt, liste, ja)) = gemerkt {
        let ja = match ja {
            Some(ja) => ja,
            None => zugehoerigkeit_fragen(g, client, projekt, liste.as_ref(), name).await?,
        };
        if ja || geholt >= seit {
            return Ok(ja);
        }
    }
    let geholt = Instant::now();
    let liste = match crate::serverkette::holen(g, client, projekt).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Mitgliederliste nicht uebernommen ({projekt}): {e}");
            // Das eigene Konto gehoert ohne Liste dazu.
            return match crate::serverkette::eigenes_konto(g, name) {
                true => Ok(true),
                false => Err(e),
            };
        }
    };
    if let Ok(mut g) = ZUGEHOERIG.lock() {
        g.get_or_insert_with(HashMap::new).insert(
            projekt.to_string(),
            (
                geholt,
                Zugehoerigkeit {
                    liste: liste.clone(),
                    konten: HashMap::new(),
                },
            ),
        );
    }
    zugehoerigkeit_fragen(g, client, projekt, liste.as_ref(), name).await
}

/// Die Antwort aus dieser Liste -- und sie merken.
async fn zugehoerigkeit_fragen(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    projekt: &str,
    liste: Option<&openany_nahbereich::Mitgliederliste>,
    name: &str,
) -> Result<bool, String> {
    let ja = crate::serverkette::konto_mitglied(g, client, liste, name)
        .await
        .map_err(text)?;
    if let Ok(mut g) = ZUGEHOERIG.lock() {
        if let Some((_, z)) = g.as_mut().and_then(|g| g.get_mut(projekt)) {
            z.konten.insert(name.trim().to_lowercase(), ja);
        }
    }
    Ok(ja)
}

/// Die gemerkte Zugehoerigkeit vergessen -- wenn sich die Mitgliederliste
/// hier eben geaendert hat.
pub fn zugehoerigkeit_vergessen(projekt: &str) {
    if let Ok(mut g) = ZUGEHOERIG.lock() {
        if let Some(k) = g.as_mut() {
            k.remove(projekt);
        }
    }
}

impl<'a> Verzeichnisse<'a> {
    pub fn neu(g: &'a dyn Hubgeraet, client: &'a OpenanyClient) -> Self {
        Self::mit(Some(g), client)
    }

    /// Fuer alles, was in einem Hub unterschrieben ist: Kisten, Chat, Board,
    /// geteilte Mappen, Kalender, Dateien.
    pub fn fuer_hub(g: &'a dyn Hubgeraet, client: &'a OpenanyClient, projekt: &str) -> Self {
        Self {
            hub: Some(Hub {
                geraet: g,
                projekt: projekt.to_string(),
            }),
            ..Self::mit(Some(g), client)
        }
    }

    /// Ohne Zustand (eine Gegenstelle, die ohne gebaut wurde) ungeprueft wie
    /// vor dem Siegel.
    pub fn mit(geraet: Option<&'a dyn Hubgeraet>, client: &'a OpenanyClient) -> Self {
        Self {
            geraet,
            client,
            da: HashMap::new(),
            hub: None,
            seit: Instant::now(),
        }
    }

    /// Der Pruefschluessel eines Geraets dieses Kontos. `None`: Es gibt
    /// keinen, und spaeter auch nicht. Ein Fehler: gerade nicht zu erfahren.
    pub async fn pruefschluessel(
        &mut self,
        name: &str,
        geraet: i64,
    ) -> Result<Option<String>, String> {
        Ok(self
            .holen(name)
            .await?
            .geraete
            .iter()
            .find(|g| g.geraet == geraet)
            .map(|g| g.ed25519.clone()))
    }

    /// Wie [`Self::pruefschluessel`], fuer alle, die beim naechsten Mal
    /// ohnehin alles neu lesen.
    pub async fn ed25519(&mut self, name: &str, geraet: i64) -> Option<String> {
        self.pruefschluessel(name, geraet).await.ok().flatten()
    }

    /// Liess sich etwas gerade nicht erfahren? Der erste Grund.
    pub fn ungewiss(&self) -> Option<&str> {
        self.da
            .values()
            .find_map(|v| v.as_ref().err())
            .map(String::as_str)
    }

    /// Das Verzeichnis eines Kontos -- leer, wenn von ihm nichts anzunehmen
    /// ist.
    pub(crate) async fn holen(&mut self, name: &str) -> Result<&Verzeichnis, String> {
        if !self.da.contains_key(name) {
            let v = self.fragen(name).await;
            self.da.insert(name.to_string(), v);
        }
        self.da[name].as_ref().map_err(Clone::clone)
    }

    async fn fragen(&self, name: &str) -> Result<Verzeichnis, String> {
        if let Some(hub) = &self.hub {
            if !gehoert_zum_hub(hub.geraet, self.client, &hub.projekt, name, self.seit).await? {
                return Ok(Verzeichnis::default());
            }
        }
        let v = match self.geraet {
            Some(g) => openany_konto::verzeichnis_vertraut(g, self.client, name).await,
            None => openany_konto::verzeichnis(self.client, name).await,
        };
        match v {
            Ok(v) => Ok(v),
            Err(e) if e.voruebergehend() => Err(text(e)),
            Err(_) => Ok(Verzeichnis::default()),
        }
    }
}

/// An welchen Kontoschluessel die Kiste jedes Fehlenden geht: (Nutzer,
/// `age1…`). Was der Server in `fehlende` als Schluessel nennt, zaehlt nicht:
///
/// - das eigene Konto (`mein_id`) bekommt den Schluessel von hier;
/// - ein anderes den, den sein gemerktes Kontosiegel unterschrieben hat
///   ([`openany_konto::kontoschluessel_vertraut`]).
///
/// Wer keinen solchen hat (App nie eingerichtet, noch nicht aktualisiert,
/// Verzeichnis gerade nicht erreichbar), fehlt in der Antwort und wird bei
/// einem spaeteren Lauf bedient; die anderen bekommen ihre Kiste trotzdem.
async fn empfaenger(
    g: &dyn openany_konto::Geraet,
    client: &OpenanyClient,
    konto: &Kontoschluessel,
    mein_id: i64,
    fehlende: &[Value],
) -> Vec<(i64, String)> {
    let mein_name = openany_konto::mein_name(g).map(|n| n.trim().to_lowercase());
    let mut aus = Vec::new();
    for f in fehlende {
        let (Some(nutzer), Some(name)) = (
            f.get("user_id").and_then(Value::as_i64),
            f.get("name").and_then(Value::as_str),
        ) else {
            continue;
        };
        if nutzer == mein_id || mein_name == Some(name.trim().to_lowercase()) {
            aus.push((nutzer, konto.oeffentlich()));
            continue;
        }
        // Ohne Kontoschluessel braucht es keine Anfrage.
        if f.get("konto").is_none_or(Value::is_null) {
            continue;
        }
        match openany_konto::kontoschluessel_vertraut(g, client, name).await {
            Ok(Some(age)) => aus.push((nutzer, age)),
            Ok(None) => {}
            Err(e) => eprintln!("Kontoschluessel nicht geholt: {e}"),
        }
    }
    aus
}

/// Fuer jeden Empfaenger ([`empfaenger`]) eine Kiste packen.
fn kisten_packen(
    ich: &openany_direktpost::Schluessel,
    p: &Kontoschluessel,
    projekt: &str,
    empfaenger: &[(i64, String)],
) -> Result<Vec<Value>, String> {
    let mut aus = Vec::new();
    for (nutzer, age) in empfaenger {
        let (chiffrat, signatur) =
            openany_direktpost::projektkiste_packen(ich, p, projekt, *nutzer, age).map_err(text)?;
        aus.push(json!({ "user_id": nutzer, "chiffrat": chiffrat, "signatur": signatur }));
    }
    Ok(aus)
}

type Gemerkt = Mutex<Option<HashMap<String, (Instant, String)>>>;
static GEMERKT: Gemerkt = Mutex::new(None);

/// Den gemerkten Projektschluessel vergessen -- beim Ein- und Ausschalten:
/// Das Projekt bekommt dort einen NEUEN Schluessel; mit dem alten
/// verschluesselt, waere alles danach unlesbar.
pub fn schluessel_vergessen(projekt: &str) {
    if let Ok(mut g) = GEMERKT.lock() {
        if let Some(k) = g.as_mut() {
            k.remove(projekt);
        }
    }
}

/// Den Projektschluessel -- eine Minute lang aus dem Zwischenspeicher.
///
/// Chat, Planung, Freigaben und Mitgliederliste fragen ihn je Projekt, und
/// ihn zu holen kostet mehrere Anfragen; der Abgleich aller Projekte stiesse
/// sonst an die Drossel des Servers. Wechselt der Schluessel in
/// dieser Minute, merkt es der naechste Lauf.
pub async fn schluessel(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    projekt: &str,
) -> Result<Option<Kontoschluessel>, String> {
    if let Some(text) = GEMERKT.lock().ok().and_then(|g| {
        g.as_ref()?
            .get(projekt)
            .filter(|(t, _)| t.elapsed() < Duration::from_secs(60))
            .map(|(_, k)| k.clone())
    }) {
        if let Ok(k) = Kontoschluessel::aus_text(&text) {
            return Ok(Some(k));
        }
    }
    let k = schluessel_frisch(g, client, projekt).await?;
    if let (Some(k), Ok(mut g)) = (&k, GEMERKT.lock()) {
        g.get_or_insert_with(HashMap::new)
            .insert(projekt.to_string(), (Instant::now(), k.als_text()));
    }
    Ok(k)
}

/// Den Projektschluessel holen und pflegen. `None`: Dieses Geraet hat (noch)
/// keinen -- es wartet auf seine Freigabe oder auf eine Kiste.
async fn schluessel_frisch(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    projekt: &str,
) -> Result<Option<Kontoschluessel>, String> {
    // Kontoschluessel bereit? Ohne ihn oeffnet sich keine Kiste.
    openany_konto::bereit(g, client).await.map_err(text)?;
    let Some(konto) = openany_konto::konto(g) else {
        return Ok(None);
    };
    let ich = openany_konto::schluessel(g)?;
    let pfad = format!("/projects/{projekt}/schluessel");

    for _versuch in 0..2 {
        let stand = client.projekt_json(&pfad, &[]).await.map_err(text)?;
        let mein_id = stand.get("ich").and_then(Value::as_i64).unwrap_or(0);
        // Nur Kisten von Konten des Hubs: `von_name` nennt der Server.
        let mut verz = Verzeichnisse::fuer_hub(g, client, projekt);

        // Die eigenen Kisten -- die mit der hoechsten Fassung, die aufgeht.
        let mut p: Option<Kontoschluessel> = None;
        for k in stand
            .get("kisten")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let version = k.get("version").and_then(Value::as_u64).unwrap_or(0) as u32;
            let (Some(c), Some(sig), Some(von), Some(name)) = (
                k.get("chiffrat").and_then(Value::as_str),
                k.get("signatur").and_then(Value::as_str),
                k.get("von_geraet").and_then(Value::as_i64),
                k.get("von_name").and_then(Value::as_str),
            ) else {
                continue;
            };
            let Some(ed) = verz.ed25519(name, von).await else {
                continue;
            };
            if let Ok(offen) = openany_direktpost::projektkiste_oeffnen(
                &konto, projekt, mein_id, version, c, sig, &ed,
            ) {
                if p.as_ref()
                    .is_none_or(|x| x.aktuell_fassung() < offen.aktuell_fassung())
                {
                    p = Some(offen);
                }
            }
        }

        let fehlende: Vec<Value> = stand
            .get("fehlende")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let gueltig = stand
            .pointer("/fassung/version")
            .and_then(Value::as_u64)
            .map(|v| v as u32);
        let wechsel = stand
            .get("wechsel_faellig")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let neu = match (gueltig, &p) {
            // Noch keine Fassung: anlegen.
            (None, _) => Some(Kontoschluessel::neu()),
            // Wechsel faellig, und hier liegt die gueltige: neue Fassung.
            (Some(g), Some(k)) if wechsel && k.aktuell_fassung() >= g => {
                let mut k = Kontoschluessel::aus_text(&k.als_text()).map_err(text)?;
                k.wechseln();
                Some(k)
            }
            _ => None,
        };

        // Kisten nur fuer Konten, die in der unterschriebenen Mitgliederliste
        // stehen (docs/plan-projekte-eine-art.md, E2). Ohne gepruefte Liste
        // nur fuer das eigene Konto.
        let fehlende = {
            let mut erlaubt = Vec::new();
            for f in fehlende {
                let name = f.get("name").and_then(Value::as_str).unwrap_or_default();
                match gehoert_zum_hub(g, client, projekt, name, verz.seit).await {
                    Ok(true) => erlaubt.push(f),
                    Ok(false) => {}
                    // Beim naechsten Lauf wieder.
                    Err(_) => break,
                }
            }
            erlaubt
        };

        if let Some(k) = neu {
            let an = empfaenger(g, client, &konto, mein_id, &fehlende).await;
            let kisten = kisten_packen(&ich, &k, projekt, &an)?;
            let antwort = client
                .projekt_senden(
                    Method::POST,
                    &pfad,
                    Some(json!({ "version": k.aktuell_fassung(), "age": k.oeffentlich(), "kisten": kisten })),
                )
                .await;
            match antwort {
                Ok(_) => return Ok(Some(k)),
                // Jemand war schneller (409) -- noch einmal von vorn.
                Err(_) => continue,
            }
        }

        // Fehlende Kisten der gueltigen Fassung nachreichen.
        if let (Some(fassung), Some(k)) = (gueltig, &p) {
            if k.aktuell_fassung() >= fassung {
                let an = empfaenger(g, client, &konto, mein_id, &fehlende).await;
                let kisten = kisten_packen(&ich, k, projekt, &an)?;
                if !kisten.is_empty() {
                    let _ = client
                        .projekt_senden(
                            Method::POST,
                            &format!("{pfad}/kisten"),
                            Some(json!({ "version": fassung, "kisten": kisten })),
                        )
                        .await;
                }
            }
        }
        return Ok(p);
    }
    Ok(None)
}

/// Den Namen eines Hubs oeffnen: Der Server liefert ihn verschluesselt
/// (`name_inhalt`, `name_signatur`, `name_version`, `name_geraet`,
/// `name_von`), unterschrieben von einem Geraet eines Kontos der
/// Mitgliederliste. `None`: kein Name, oder er geht hier nicht auf.
pub async fn name_oeffnen(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    projekt: &str,
    e: &serde_json::Map<String, Value>,
) -> Option<String> {
    let v = openany_direktpost::Verschluesselt {
        inhalt: e.get("name_inhalt")?.as_str()?.to_string(),
        signatur: e.get("name_signatur")?.as_str()?.to_string(),
    };
    let version = e.get("name_version")?.as_u64()? as u32;
    let geraet = e.get("name_geraet")?.as_i64()?;
    let von = e.get("name_von")?.as_str()?;
    let p = schluessel(g, client, projekt).await.ok()??;
    let ed = Verzeichnisse::fuer_hub(g, client, projekt)
        .ed25519(von, geraet)
        .await?;
    openany_direktpost::projektfeld_oeffnen(&p, projekt, "name", version, &v, &ed).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use openany_direktpost::{Kontosiegel, Schluessel};
    use std::path::PathBuf;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    struct Probe(tempfile::TempDir);

    impl openany_konto::Geraet for Probe {
        fn ordner(&self) -> PathBuf {
            self.0.path().to_path_buf()
        }
        fn tresor_lesen(&self, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn tresor_schreiben(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn zugang(&self) -> Option<String> {
            None
        }
    }

    type Antworten = Arc<Mutex<HashMap<String, Value>>>;

    /// Ein Server, der nur Verzeichnisse nennt -- und zwar, was der Test will.
    /// `null`: Er antwortet gerade nicht (503).
    async fn server(antworten: Antworten) -> OpenanyClient {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = l.accept().await.unwrap();
                let mut roh = Vec::new();
                let mut puffer = [0u8; 4096];
                while !roh.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = s.read(&mut puffer).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    roh.extend_from_slice(&puffer[..n]);
                }
                let kopf = String::from_utf8_lossy(&roh).to_string();
                let name = kopf
                    .split("name=")
                    .nth(1)
                    .and_then(|r| r.split(' ').next())
                    .unwrap_or_default();
                let gefunden = antworten.lock().unwrap().get(name).cloned();
                let (status, text) = match gefunden {
                    Some(Value::Null) => ("503 Service Unavailable", "{}".to_string()),
                    Some(w) => ("200 OK", w.to_string()),
                    None => ("404 Not Found", "{}".to_string()),
                };
                let antwort = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
                s.write_all(antwort.as_bytes()).await.unwrap();
                let _ = s.shutdown().await;
            }
        });
        OpenanyClient::neu(format!("http://127.0.0.1:{port}"), "probe").unwrap()
    }

    fn fehlt(nutzer: i64, name: &str, age: &str) -> Value {
        json!({ "user_id": nutzer, "name": name, "konto": { "version": 1, "age": age } })
    }

    fn verzeichnis(siegel: &Kontosiegel, age: &str, unterschrift: Option<String>) -> Value {
        json!({
            "konto": { "version": 1, "age": age, "siegel": siegel.oeffentlich(), "unterschrift": unterschrift },
            "geraete": [],
        })
    }

    /// Nennt der Server fuer Ben und fuer das eigene Konto einen fremden
    /// Schluessel, oeffnet der keine Kiste: Ben bekommt keine, bis sein echter
    /// Schluessel unterschrieben dasteht, das eigene Konto eine an den
    /// Schluessel von hier -- und Cleo ihre trotzdem.
    #[tokio::test]
    async fn der_hubschluessel_geht_nur_an_unterschriebene_schluessel() {
        let g = Probe(tempfile::tempdir().unwrap());
        let ich = Schluessel::erzeugen().unwrap();
        let (mein, ben, cleo, spion, hub) = (
            Kontoschluessel::neu(),
            Kontoschluessel::neu(),
            Kontoschluessel::neu(),
            Kontoschluessel::neu(),
            Kontoschluessel::neu(),
        );
        let (bens, cleos) = (
            Kontosiegel::erzeugen().unwrap(),
            Kontosiegel::erzeugen().unwrap(),
        );
        let falsch = spion.oeffentlich();
        let unterschrift = |s: &Kontosiegel, k: &Kontoschluessel| {
            Some(s.konto_unterschreiben(1, &k.oeffentlich()))
        };
        let antworten: Antworten = Default::default();
        {
            let mut a = antworten.lock().unwrap();
            a.insert(
                "Ben".into(),
                verzeichnis(&bens, &falsch, unterschrift(&bens, &ben)),
            );
            a.insert(
                "Cleo".into(),
                verzeichnis(&cleos, &cleo.oeffentlich(), unterschrift(&cleos, &cleo)),
            );
        }
        let c = server(antworten.clone()).await;
        // Dora hat kein Verzeichnis (404), Emil keinen Kontoschluessel.
        let fehlende = [
            fehlt(1, "Anna", &falsch),
            fehlt(2, "Ben", &falsch),
            fehlt(4, "Dora", &falsch),
            json!({ "user_id": 5, "name": "Emil", "konto": null }),
            fehlt(3, "Cleo", &falsch),
        ];

        let an = empfaenger(&g, &c, &mein, 1, &fehlende).await;
        let nutzer: Vec<i64> = an.iter().map(|(n, _)| *n).collect();
        assert_eq!(nutzer, [1, 3]);

        let kisten = kisten_packen(&ich, &hub, "p1", &an).unwrap();
        let auf = |k: &Kontoschluessel, i: usize| {
            openany_direktpost::projektkiste_oeffnen(
                k,
                "p1",
                nutzer[i],
                1,
                kisten[i]["chiffrat"].as_str().unwrap(),
                kisten[i]["signatur"].as_str().unwrap(),
                &ich.oeffentlich().1,
            )
        };
        assert_eq!(auf(&mein, 0).unwrap().oeffentlich(), hub.oeffentlich());
        assert_eq!(auf(&cleo, 1).unwrap().oeffentlich(), hub.oeffentlich());
        assert!(auf(&spion, 0).is_err());
        assert!(auf(&spion, 1).is_err());

        // Nachreichen: Jetzt steht Bens Schluessel unterschrieben da.
        antworten.lock().unwrap().insert(
            "Ben".into(),
            verzeichnis(&bens, &ben.oeffentlich(), unterschrift(&bens, &ben)),
        );
        let an = empfaenger(&g, &c, &mein, 1, &fehlende[1..2]).await;
        assert_eq!(an, [(2, ben.oeffentlich())]);
    }

    /// „Gibt es nicht" darf uebergehen, wer sich merkt, bis wohin er gelesen
    /// hat; „gerade nicht zu erfahren" nicht.
    #[tokio::test]
    async fn ein_ausfall_ist_kein_nein() {
        let antworten: Antworten = Default::default();
        antworten.lock().unwrap().insert("Ben".into(), Value::Null);
        let c = server(antworten.clone()).await;

        let mut verz = Verzeichnisse::mit(None, &c);
        assert_eq!(verz.pruefschluessel("Dora", 1).await, Ok(None));
        assert_eq!(verz.ungewiss(), None);
        assert!(verz.pruefschluessel("Ben", 1).await.is_err());
        assert_eq!(verz.ed25519("Ben", 1).await, None);
        assert!(verz.ungewiss().is_some());

        // Beim naechsten Lauf ist das Verzeichnis wieder da.
        let ben = Schluessel::erzeugen().unwrap().oeffentlich();
        antworten.lock().unwrap().insert(
            "Ben".into(),
            json!({ "konto": null, "geraete": [{ "geraet": 1, "age": ben.0, "ed25519": ben.1,
                "aktiv": true, "freigegeben": true }] }),
        );
        let mut verz = Verzeichnisse::mit(None, &c);
        assert_eq!(verz.pruefschluessel("Ben", 1).await, Ok(Some(ben.1)));
        assert_eq!(verz.pruefschluessel("Ben", 2).await, Ok(None));
    }
}
