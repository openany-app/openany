//! openany.de im Kleinen: nimmt an und liefert aus wie `SyncApply`,
//! `PackageMerge` und `DeltaFeed` dort -- schon entschluesselt, so wie die
//! Eintraege beim Laeufer ankommen.
//!
//! Vier Unterschiede zu einem Geraet, und an jedem haengt eine Regel:
//! Er nennt keinen gemeinsamen Stand. Bei einem Konflikt schreibt er nichts.
//! Einem neuen Geraet nennt er den Bestand, nicht das Protokoll. Und einen
//! Termin, dessen Kalender er nicht kennt, nimmt er nicht.

use async_trait::async_trait;
use openany_client::{Art, Delta, Eintrag, Ergebnis, OpenanyError, Was};
use openany_sync::{entscheiden, Entscheidung, Gegenstelle};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone)]
pub struct Sache {
    pub eintrag: Eintrag,
    /// Seit wann im Papierkorb.
    pub weggelegt: Option<String>,
    abdruck: String,
    text: String,
    foto: Option<String>,
}

type Schluessel = (String, String);

#[derive(Default)]
struct Stand {
    sachen: BTreeMap<Schluessel, Sache>,
    protokoll: Vec<Schluessel>,
}

#[derive(Default)]
pub struct Server(Mutex<Stand>);

fn schluessel(e: &Eintrag) -> Schluessel {
    (e.art.ueber_die_leitung().to_string(), e.key.clone())
}

/// Der Server nennt die Zeit, zu der etwas ankam. Er rundet auf Sekunden;
/// hier vergeht zwischen zwei Schritten aber keine.
fn jetzt() -> String {
    chrono::Utc::now().to_rfc3339()
}

impl Server {
    /// Was lebt: (Art, Schluessel) und der Eintrag samt Notiztext.
    pub fn lebendig(&self) -> Vec<(Schluessel, Eintrag, String)> {
        let s = self.0.lock().unwrap();
        s.sachen
            .iter()
            .filter(|(_, x)| x.weggelegt.is_none())
            .map(|(k, x)| (k.clone(), x.eintrag.clone(), x.text.clone()))
            .collect()
    }
}

impl Stand {
    fn annehmen(&mut self, e: &Eintrag) -> &'static str {
        let k = schluessel(e);
        if e.was != Was::Da {
            return self.fortnehmen(&k, e);
        }
        let vorher = self.sachen.get(&k).cloned();
        if e.art == Art::Termin {
            let kalender = (
                Art::Kalender.ueber_die_leitung().to_string(),
                e.text("calendar").unwrap_or_default().to_string(),
            );
            if !self.sachen.contains_key(&kalender) {
                return "skipped";
            }
        }
        let abdruck = e.text("hash").unwrap_or_default().to_string();
        if matches!(e.art, Art::Notiz | Art::Termin) {
            let hier = vorher.as_ref().map(|v| v.abdruck.as_str());
            let im_papierkorb = vorher.as_ref().is_some_and(|v| v.weggelegt.is_some());
            match entscheiden(e.text("base_hash"), hier, &abdruck) {
                Entscheidung::HierBleibt => {
                    if !im_papierkorb {
                        return "unchanged";
                    }
                    let da = self.sachen.get_mut(&k).unwrap();
                    da.weggelegt = None;
                    da.eintrag = da.eintrag.clone().mit("updated_at", jetzt());
                    self.protokoll.push(k);
                    return "updated";
                }
                Entscheidung::Konflikt if !im_papierkorb => return "conflict",
                _ => {}
            }
        }
        self.schreiben(k, e, abdruck, vorher.as_ref());
        if vorher.is_some() {
            "updated"
        } else {
            "created"
        }
    }

    fn schreiben(&mut self, k: Schluessel, e: &Eintrag, abdruck: String, vorher: Option<&Sache>) {
        let mut klar = e.clone().mit("updated_at", jetzt());
        for feld in ["base_hash", "base_beiwerk", "origin", "auf_server"] {
            klar.felder.remove(feld);
        }
        let text = match klar.felder.remove("content") {
            Some(Value::String(t)) => t,
            _ => String::new(),
        };
        let foto = match klar.felder.remove("photo_bytes") {
            Some(Value::String(b)) => Some(b),
            Some(_) => None,
            None => vorher.and_then(|v| v.foto.clone()),
        };
        // Ohne Bytes weiss niemand, wie das Foto aufgeht: Das Feld bleibt weg.
        if foto.is_none() && klar.text("photo").is_some() {
            klar.felder.remove("photo");
        }
        self.sachen.insert(
            k.clone(),
            Sache {
                eintrag: klar,
                weggelegt: None,
                abdruck,
                text,
                foto,
            },
        );
        self.protokoll.push(k);
    }

    fn fortnehmen(&mut self, k: &Schluessel, e: &Eintrag) -> &'static str {
        if !self.sachen.contains_key(k) {
            return "gone";
        }
        self.protokoll.push(k.clone());
        if e.was == Was::Papierkorb {
            self.sachen.get_mut(k).unwrap().weggelegt = Some(jetzt());
            return "trashed";
        }
        self.sachen.remove(k);
        // Mit einem Kalender gehen seine Termine -- die Datenbank nimmt sie
        // mit, ohne dass es im Protokoll steht.
        if k.0 == Art::Kalender.ueber_die_leitung() {
            self.sachen
                .retain(|_, x| x.eintrag.text("calendar") != Some(k.1.as_str()));
        }
        "deleted"
    }

    fn beschreiben(&self, k: &Schluessel) -> Eintrag {
        let art = Art::aus(&k.0);
        match self.sachen.get(k) {
            None => Eintrag::neu(art, k.1.clone(), Was::Fort),
            Some(x) => match &x.weggelegt {
                Some(seit) => {
                    Eintrag::neu(art, k.1.clone(), Was::Papierkorb).mit("deleted_at", seit.clone())
                }
                None => x.eintrag.clone(),
            },
        }
    }
}

#[async_trait]
impl Gegenstelle for &Server {
    fn basis(&self) -> &str {
        "https://openany.beispiel.test"
    }

    fn fotos_mitschicken(&self) -> bool {
        true
    }

    async fn delta(&self, seit: i64) -> Result<Delta, OpenanyError> {
        let s = self.0.lock().unwrap();
        let liste: Vec<Schluessel> = if seit <= 0 {
            s.sachen
                .iter()
                .filter(|(_, x)| x.weggelegt.is_none())
                .map(|(k, _)| k.clone())
                .collect()
        } else {
            let mut liste = Vec::new();
            for k in &s.protokoll[seit as usize..] {
                if !liste.contains(k) {
                    liste.push(k.clone());
                }
            }
            liste
        };
        Ok(Delta {
            cursor: s.protokoll.len() as i64,
            more: false,
            eintraege: liste.iter().map(|k| s.beschreiben(k)).collect(),
            speicher: None,
        })
    }

    async fn notiztext(&self, zk_id: &str) -> Result<String, OpenanyError> {
        let k = (Art::Notiz.ueber_die_leitung().to_string(), zk_id.into());
        let s = self.0.lock().unwrap();
        s.sachen
            .get(&k)
            .map(|x| x.text.clone())
            .ok_or_else(|| OpenanyError::Unlesbar("fort".into()))
    }

    async fn anwenden(&self, eintraege: &[Eintrag]) -> Result<Vec<Ergebnis>, OpenanyError> {
        let mut s = self.0.lock().unwrap();
        Ok(eintraege
            .iter()
            .map(|e| {
                let action = s.annehmen(e).to_string();
                Ergebnis {
                    art: e.art.ueber_die_leitung().into(),
                    key: e.key.clone(),
                    conflict: action == "conflict",
                    action,
                }
            })
            .collect())
    }

    async fn kontaktfoto(&self, uuid: &str) -> Result<Vec<u8>, OpenanyError> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let k = (Art::Kontakt.ueber_die_leitung().to_string(), uuid.into());
        let s = self.0.lock().unwrap();
        s.sachen
            .get(&k)
            .and_then(|x| x.foto.as_deref())
            .and_then(|b| STANDARD.decode(b).ok())
            .ok_or_else(|| OpenanyError::Unlesbar("kein Foto".into()))
    }
}
