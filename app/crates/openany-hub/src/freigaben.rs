//! Freigaben in Hubs (openany docs/plan-notizen-e2e.md 6c-2,
//! docs/plan-dateien-e2e.md 7c, docs/plan-kalender-bearbeiten.md).
//!
//! **Der Freigabeschluessel.** Eine Freigabe -- Mappe, Album, Ordner,
//! Kalender -- hat einen eigenen Schluessel (mit Fassungen, derselbe Typ wie
//! Konto- und Hub-Schluessel). Er liegt beim Server in Kisten: eine an den
//! eigenen Kontoschluessel, eine je Hub an dessen Hub-Schluessel. Gespeichert
//! wird er nicht -- die Kiste ist in Millisekunden geoeffnet.
//!
//! **Der Kopf** (Pfad und Name beim Besitzer, bei Alben, Ordnern und
//! Kalendern die uuid als `wurzel`) ist mit dem Freigabeschluessel
//! verschluesselt.
//!
//! Was mit dem Schluessel verschluesselt wird, entscheidet der Besitzer;
//! hier stehen Anlegen ([`teilen_in`]), Pflegen ([`eigene`]) und Oeffnen
//! ueber den Hub ([`ueber_projekt`]).

use openany_client::{Method, OpenanyClient};
use openany_direktpost::{Kontoschluessel, Schluessel, Verschluesselt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::hubschluessel::{self, Verzeichnisse};
use crate::Hubgeraet;

fn text(e: impl ToString) -> String {
    e.to_string()
}

pub fn ort(freigabe: &str) -> String {
    format!("mappe:{freigabe}")
}

pub fn konto_kiste_ort(freigabe: &str) -> String {
    format!("mappe:{freigabe}:konto")
}

pub fn projekt_kiste_ort(freigabe: &str, projekt: &str) -> String {
    format!("mappe:{freigabe}:projekt:{projekt}")
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Kopf {
    pub v: u8,
    /// Der Pfad der Mappe beim Besitzer (bei Alben und Ordnern leer).
    pub pfad: String,
    pub name: String,
    /// Bei Alben und Ordnern: deren uuid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wurzel: Option<String>,
    /// Bei Ordnern: `files` oder `documents` (Akte), fuer die Ueberschriften
    /// unter Freigaben. Fehlt sie, gilt `files`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
}

/// Eine eigene Freigabe, geoeffnet.
#[derive(Clone)]
pub struct Freigabe {
    pub uuid: String,
    /// `mappe`, `album` oder `ordner`.
    pub art: String,
    pub pfad: String,
    /// Bei Alben und Ordnern: deren uuid.
    pub wurzel: Option<String>,
    pub schluessel: Kontoschluessel,
}

impl Freigabe {
    /// Gehoert eine Notiz mit dieser Mappe hierher (die Mappe selbst oder darunter)?
    pub fn umfasst(&self, mappe: Option<&str>) -> bool {
        self.art == "mappe"
            && mappe.is_some_and(|m| m == self.pfad || m.starts_with(&format!("{}/", self.pfad)))
    }
}

pub fn kopf_zu(
    ich: &Schluessel,
    f_uuid: &str,
    schluessel: &Kontoschluessel,
    kopf: &Kopf,
) -> Result<Value, String> {
    let roh = serde_json::to_string(kopf).map_err(text)?;
    let (v, version) =
        openany_direktpost::projektfeld_verschluesseln(ich, schluessel, &ort(f_uuid), "kopf", &roh)
            .map_err(text)?;
    Ok(json!({ "inhalt": v.inhalt, "signatur": v.signatur, "version": version }))
}

pub fn chiffrat(v: &Value) -> Option<Verschluesselt> {
    Some(Verschluesselt {
        inhalt: v.get("inhalt")?.as_str()?.to_string(),
        signatur: v.get("signatur")?.as_str()?.to_string(),
    })
}

pub async fn kopf_auf(
    f: &Value,
    schluessel: &Kontoschluessel,
    verz: &mut Verzeichnisse<'_>,
) -> Option<Kopf> {
    let uuid = f.get("uuid")?.as_str()?;
    let besitzer = f.get("besitzer_name")?.as_str()?;
    let geraet = f.get("geraet")?.as_i64()?;
    let version = f.get("version")?.as_u64()? as u32;
    let ed = verz.ed25519(besitzer, geraet).await?;
    let roh = openany_direktpost::projektfeld_oeffnen(
        schluessel,
        &ort(uuid),
        "kopf",
        version,
        &chiffrat(f)?,
        &ed,
    )
    .ok()?;
    serde_json::from_str(&roh).ok()
}

/// Eine Kiste oeffnen (Konto- oder Projekt-Kiste), unterschrieben von einem
/// Geraet des Besitzers.
pub async fn kiste_auf(
    k: &Value,
    oeffner: &Kontoschluessel,
    wo: &str,
    besitzer: &str,
    verz: &mut Verzeichnisse<'_>,
) -> Option<Kontoschluessel> {
    let ed = verz
        .ed25519(besitzer, k.get("von_geraet")?.as_i64()?)
        .await?;
    openany_direktpost::projektkiste_oeffnen(
        oeffner,
        wo,
        0,
        k.get("version")?.as_u64()? as u32,
        k.get("chiffrat")?.as_str()?,
        k.get("signatur")?.as_str()?,
        &ed,
    )
    .ok()
}

/// Aus mehreren Kisten den Schluessel mit der hoechsten Fassung.
pub async fn bester(
    kisten: &[Value],
    oeffner: &Kontoschluessel,
    wo: &str,
    besitzer: &str,
    verz: &mut Verzeichnisse<'_>,
) -> Option<Kontoschluessel> {
    let mut beste: Option<Kontoschluessel> = None;
    for k in kisten {
        if let Some(s) = kiste_auf(k, oeffner, wo, besitzer, verz).await {
            if beste
                .as_ref()
                .is_none_or(|b| s.aktuell_fassung() > b.aktuell_fassung())
            {
                beste = Some(s);
            }
        }
    }
    beste
}

/// Die eigenen Freigaben, geoeffnet -- und nebenbei gepflegt: faelligen
/// Wechsel erledigen, fehlende Projekt-Kisten nachreichen.
///
/// **Ein Fehler beim Holen ist ein Fehler** (kein leeres Ergebnis): Ohne die
/// Freigaben gingen Notizen geteilter Mappen mit dem Kontoschluessel hinaus,
/// und die Mitglieder verloeren sie.
pub async fn eigene(g: &dyn Hubgeraet, client: &OpenanyClient) -> Result<Vec<Freigabe>, String> {
    let (Some(konto), Ok(ich), Some(name)) = (
        openany_konto::konto(g),
        openany_konto::schluessel(g),
        openany_konto::mein_name(g),
    ) else {
        return Ok(Vec::new());
    };
    let antwort = client
        .projekt_json("/mappen-freigaben", &[])
        .await
        .map_err(text)?;
    let freigaben = antwort
        .get("freigaben")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut verz = Verzeichnisse::neu(g, client);
    if !freigaben.is_empty() {
        // Ohne das eigene Verzeichnis ginge unten keine auf, und das saehe
        // aus, als gaebe es keine.
        verz.holen(&name).await?;
    }
    let mut aus = Vec::new();
    for f in freigaben {
        let Some(uuid) = f.get("uuid").and_then(Value::as_str).map(str::to_string) else {
            continue;
        };
        let kisten = f
            .get("kisten")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let Some(mut schluessel) =
            bester(&kisten, &konto, &konto_kiste_ort(&uuid), &name, &mut verz).await
        else {
            continue;
        };
        let Some(kopf) = kopf_auf(&f, &schluessel, &mut verz).await else {
            continue;
        };
        let art = f
            .get("art")
            .and_then(Value::as_str)
            .unwrap_or("mappe")
            .to_string();
        let _ = pflegen(g, client, &ich, &konto, &uuid, &mut schluessel, &kopf, &f).await;
        aus.push(Freigabe {
            uuid,
            art,
            pfad: kopf.pfad,
            wurzel: kopf.wurzel,
            schluessel,
        });
    }
    Ok(aus)
}

/// Wechsel faellig: neue Fassung, Kisten fuer mich und alle Projekte, Kopf
/// neu. Fehlt einem Projekt die Kiste der gueltigen Fassung: nachreichen.
#[allow(clippy::too_many_arguments)]
async fn pflegen(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    ich: &Schluessel,
    konto: &Kontoschluessel,
    uuid: &str,
    schluessel: &mut Kontoschluessel,
    kopf: &Kopf,
    f: &Value,
) -> Result<(), String> {
    let wechsel = f.get("wechsel_faellig").and_then(Value::as_bool) == Some(true);
    let projekte: Vec<(String, bool)> = f
        .get("projekte")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| {
            Some((
                p.get("projekt")?.as_str()?.to_string(),
                p.get("kiste_fehlt")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            ))
        })
        .collect();
    if !wechsel && !projekte.iter().any(|(_, fehlt)| *fehlt) {
        return Ok(());
    }
    if wechsel {
        schluessel.wechseln();
    }
    let mut kisten = Vec::new();
    if wechsel {
        let (c, s) = openany_direktpost::projektkiste_packen(
            ich,
            schluessel,
            &konto_kiste_ort(uuid),
            0,
            &konto.oeffentlich(),
        )
        .map_err(text)?;
        kisten.push(json!({ "version": schluessel.aktuell_fassung(), "ziel_art": "konto", "chiffrat": c, "signatur": s }));
    }
    for (projekt, fehlt) in &projekte {
        if !wechsel && !fehlt {
            continue;
        }
        let Some(p) = hubschluessel::schluessel(g, client, projekt).await? else {
            continue;
        };
        let (c, s) = openany_direktpost::projektkiste_packen(
            ich,
            schluessel,
            &projekt_kiste_ort(uuid, projekt),
            0,
            &p.oeffentlich(),
        )
        .map_err(text)?;
        kisten.push(json!({ "version": schluessel.aktuell_fassung(), "ziel_art": "projekt", "projekt": projekt, "chiffrat": c, "signatur": s }));
    }
    let mut koerper = json!({ "kisten": kisten });
    if wechsel {
        let k = kopf_zu(ich, uuid, schluessel, kopf)?;
        for feld in ["inhalt", "signatur", "version"] {
            koerper[feld] = k[feld].clone();
        }
    }
    client
        .projekt_senden(
            Method::PUT,
            &format!("/mappen-freigaben/{uuid}"),
            Some(koerper),
        )
        .await
        .map_err(text)?;
    Ok(())
}

/// Eine eigene Sache im Projekt teilen: die vorhandene Freigabe dafuer
/// (gleiche Art, gleicher Pfad bzw. gleiche Wurzel) oder eine neue mit
/// frischem Schluessel, dazu die Kiste fuer das Projekt.
pub async fn teilen_in(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    projekt: &str,
    art: &str,
    kopf: Kopf,
    stufe: &str,
) -> Result<Freigabe, String> {
    let konto = openany_konto::konto(g).ok_or("This device is not approved yet.")?;
    let ich = openany_konto::schluessel(g)?;
    let eigene = eigene(g, client).await?;
    let gleich = |f: &&Freigabe| {
        f.art == art
            && if art == "mappe" {
                f.pfad == kopf.pfad
            } else {
                f.wurzel == kopf.wurzel
            }
    };
    let f = match eigene.iter().find(gleich) {
        Some(f) => f.clone(),
        None => {
            let uuid = uuid::Uuid::new_v4().to_string();
            let schluessel = Kontoschluessel::neu();
            let k = kopf_zu(&ich, &uuid, &schluessel, &kopf)?;
            let (c, s) = openany_direktpost::projektkiste_packen(
                &ich,
                &schluessel,
                &konto_kiste_ort(&uuid),
                0,
                &konto.oeffentlich(),
            )
            .map_err(text)?;
            client
                .projekt_senden(
                    Method::POST,
                    "/mappen-freigaben",
                    Some(json!({ "uuid": uuid, "art": art, "inhalt": k["inhalt"], "signatur": k["signatur"], "version": k["version"], "kiste": { "chiffrat": c, "signatur": s } })),
                )
                .await
                .map_err(text)?;
            Freigabe {
                uuid,
                art: art.to_string(),
                pfad: kopf.pfad,
                wurzel: kopf.wurzel,
                schluessel,
            }
        }
    };

    let p = hubschluessel::schluessel(g, client, projekt)
        .await?
        .ok_or("This device has no key for this project yet.")?;
    let (c, s) = openany_direktpost::projektkiste_packen(
        &ich,
        &f.schluessel,
        &projekt_kiste_ort(&f.uuid, projekt),
        0,
        &p.oeffentlich(),
    )
    .map_err(text)?;
    client
        .projekt_senden(
            Method::POST,
            &format!("/projects/{projekt}/mappen"),
            Some(json!({ "freigabe": f.uuid, "stufe": stufe, "kiste": { "version": f.schluessel.aktuell_fassung(), "chiffrat": c, "signatur": s } })),
        )
        .await
        .map_err(text)?;
    Ok(f)
}

/// Der Mappenschluessel ueber die Projekt-Kiste -- fuer Mitglieder (und den
/// Besitzer, wenn er die Mappe im Projekt oeffnet).
pub async fn ueber_projekt(
    g: &dyn Hubgeraet,
    client: &OpenanyClient,
    projekt: &str,
    freigabe: &str,
) -> Result<(Value, Kontoschluessel, Kopf), String> {
    let liste = client
        .projekt_json(&format!("/projects/{projekt}/mappen"), &[])
        .await
        .map_err(text)?;
    let m = liste
        .get("mappen")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|m| m.get("uuid").and_then(Value::as_str) == Some(freigabe))
        .cloned()
        .ok_or("This folder is not shared here (anymore).")?;
    let p = hubschluessel::schluessel(g, client, projekt)
        .await?
        .ok_or("This device has no key for this project yet.")?;
    let besitzer = m
        .get("besitzer_name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let kisten = m
        .get("kisten")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut verz = Verzeichnisse::fuer_hub(g, client, projekt);
    let s = bester(
        &kisten,
        &p,
        &projekt_kiste_ort(freigabe, projekt),
        &besitzer,
        &mut verz,
    )
    .await
    .ok_or("The folder key does not open here.")?;
    let kopf = kopf_auf(&m, &s, &mut verz)
        .await
        .ok_or("The folder does not open here.")?;
    Ok((m, s, kopf))
}
