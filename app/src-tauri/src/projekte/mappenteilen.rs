//! Geteilte Notiz-Mappen Ende-zu-Ende (docs/plan-notizen-e2e.md, 6c-2).
//!
//! **Der Mappenschluessel.** Eine geteilte Mappe hat einen eigenen
//! Schluessel (mit Fassungen, derselbe Typ wie Konto- und Projektschluessel).
//! Er liegt beim Server in Kisten: eine an den eigenen Kontoschluessel, eine
//! je Projekt an dessen Projektschluessel. Gespeichert wird er hier nicht --
//! die Kiste ist in Millisekunden geoeffnet, wie beim Projektschluessel.
//!
//! **Die Notizen der Mappe** (und ihrer Unterordner) sind damit
//! verschluesselt, als Projektfeld `notiz:<zk_id>` unter `mappe:<freigabe>`.
//! Der eigene Abgleich macht das an der Grenze zum Server
//! ([`crate::abgleich::servergegenstelle`]); Mitglieder lesen und schreiben ueber die
//! Befehle hier. Ihr Abdruck ist mit dem Mappenschluessel verdeckt -- so
//! rechnen Besitzer und Mitglieder denselben.
//!
//! **Der Kopf** (Pfad und Name der Mappe beim Besitzer) ist ebenso
//! verschluesselt; Mitglieder brauchen den Pfad, um Unterordner zu zeigen.
//!
//! **Ordner** (docs/plan-dateien-e2e.md, 7c) gehen denselben Weg -- auch
//! Alben, die Ordner der Zone `galerie` sind: eine Freigabe der Art `ordner`,
//! im Kopf die uuid des Ordners (`wurzel`). Was darin liegt, reist mit dem
//! Freigabeschluessel ([`dateifreigaben`], [`crate::dateien::dateischloss`]).

use std::sync::Arc;

use openany_client::{Method, OpenanyClient};
use openany_direktpost::{Kontoschluessel, Schluessel, Verschluesselt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::nachrichten::direktpost;
use crate::projekte::projektchat::{self, Verzeichnisse};
use crate::{fehler, Zustand};

pub(crate) use openany_hub::freigaben::{
    bester, chiffrat, kopf_auf, ort, projekt_kiste_ort, Freigabe, Kopf,
};

/// Die eigenen Freigaben, geoeffnet und gepflegt (`openany_hub::freigaben`).
pub(crate) async fn eigene(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
) -> Result<Vec<Freigabe>, String> {
    openany_hub::freigaben::eigene(zustand.as_ref(), client).await
}

/// Eine eigene Sache im Hub teilen -- die vorhandene Freigabe oder eine neue.
pub(crate) async fn teilen_in(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    art: &str,
    kopf: Kopf,
    stufe: &str,
) -> Result<Freigabe, String> {
    openany_hub::freigaben::teilen_in(zustand.as_ref(), client, projekt, art, kopf, stufe).await
}

/// Der Freigabeschluessel ueber die Kiste des Hubs.
pub(crate) async fn ueber_projekt(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    freigabe: &str,
) -> Result<(Value, Kontoschluessel, Kopf), String> {
    openany_hub::freigaben::ueber_projekt(zustand.as_ref(), client, projekt, freigabe).await
}

/// Was in einer Notiz der Mappe steht -- dieselben Felder wie bei einer
/// eigenen Notiz (notizschloss.rs).
#[derive(Serialize, Deserialize)]
pub(crate) struct NotizInhalt {
    pub v: u8,
    pub zk_id: String,
    pub title: String,
    #[serde(default)]
    pub folder: Option<String>,
    pub content: String,
}

/// Welche Sache (Ordner oder Datei, auch Album und Bild -- und Anhang-Zuordnung, unter
/// ihrem Schluessel `mappe|pfad`) in welcher eigenen Freigabe liegt.
/// **Die erste gewinnt:** eine Sache, ein Schluessel. Gerechnet VOR dem
/// Abgleich, der Speicher ist waehrenddessen gesperrt.
pub(crate) fn dateifreigaben(
    speicher: &openany_store::Speicher,
    freigaben: &[Freigabe],
) -> std::collections::HashMap<String, String> {
    let mut karte = std::collections::HashMap::new();
    let mut eintragen = |k: String, f: &Freigabe| {
        karte.entry(k).or_insert_with(|| f.uuid.clone());
    };
    for f in freigaben {
        match (f.art.as_str(), &f.wurzel) {
            ("ordner", Some(w)) => {
                for d in speicher.ordner_mit_inhalt(w).unwrap_or_default() {
                    eintragen(d, f);
                }
            }
            ("mappe", _) => {
                for a in speicher.anhaenge_alle().unwrap_or_default() {
                    if f.umfasst(Some(&a.mappe)) {
                        eintragen(a.ziel_uuid.clone(), f);
                        eintragen(a.schluessel(), f);
                    }
                }
            }
            _ => {}
        }
    }
    karte
}

/// Die Freigabe fuer eine Notiz-Mappe -- die naechstgelegene.
pub(crate) fn zustaendig<'a>(
    freigaben: &'a [Freigabe],
    mappe: Option<&str>,
) -> Option<&'a Freigabe> {
    freigaben
        .iter()
        .filter(|f| f.umfasst(mappe))
        .max_by_key(|f| f.pfad.len())
}

/// Eine Notiz verschluesseln (Besitzer und Mitglieder gleich).
pub(crate) fn notiz_zu(
    ich: &Schluessel,
    f_uuid: &str,
    schluessel: &Kontoschluessel,
    inhalt: &NotizInhalt,
) -> Result<(Verschluesselt, u32), String> {
    let roh = serde_json::to_string(inhalt).map_err(fehler)?;
    openany_direktpost::projektfeld_verschluesseln(
        ich,
        schluessel,
        &ort(f_uuid),
        &format!("notiz:{}", inhalt.zk_id),
        &roh,
    )
    .map_err(fehler)
}

/// Eine Notiz oeffnen -- `None`, wenn sie nicht aufgeht.
pub(crate) fn notiz_auf(
    f_uuid: &str,
    schluessel: &Kontoschluessel,
    zk_id: &str,
    version: u32,
    v: &Verschluesselt,
    ed25519: &str,
) -> Option<NotizInhalt> {
    let roh = openany_direktpost::projektfeld_oeffnen(
        schluessel,
        &ort(f_uuid),
        &format!("notiz:{zk_id}"),
        version,
        v,
        ed25519,
    )
    .ok()?;
    let n: NotizInhalt = serde_json::from_str(&roh).ok()?;
    (n.zk_id == zk_id).then_some(n)
}

/* ── Befehle ───────────────────────────────────────────────────────────── */

/// Die geteilten Mappen eines Projekts -- Name, Stufe, von wem.
#[tauri::command]
pub async fn projekt_mappen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<Value, String> {
    mappen_liste(&zustand, projekt).await
}

pub(crate) async fn mappen_liste(zustand: &Arc<Zustand>, projekt: String) -> Result<Value, String> {
    let client = projektchat::verbunden(zustand).await?;
    let liste = client
        .projekt_json(&format!("/projects/{projekt}/mappen"), &[])
        .await
        .map_err(fehler)?;
    let p = projektchat::schluessel(zustand, &client, &projekt).await?;
    let mut verz = Verzeichnisse::fuer_hub(zustand.as_ref(), &client, &projekt);
    let mut aus = Vec::new();
    for m in liste
        .get("mappen")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let (Some(uuid), Some(besitzer)) = (
            m.get("uuid").and_then(Value::as_str),
            m.get("besitzer_name").and_then(Value::as_str),
        ) else {
            continue;
        };
        let kisten = m
            .get("kisten")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let kopf = match &p {
            Some(p) => match bester(
                &kisten,
                p,
                &projekt_kiste_ort(uuid, &projekt),
                besitzer,
                &mut verz,
            )
            .await
            {
                Some(s) => kopf_auf(&m, &s, &mut verz).await,
                None => None,
            },
            None => None,
        };
        aus.push(json!({
            "uuid": uuid,
            "name": kopf.as_ref().map(|k| k.name.clone()),
            "pfad": kopf.as_ref().map(|k| k.pfad.clone()),
            // Bei Alben und Ordnern deren uuid -- daran erkennt das Spiegeln
            // die Freigabe vor Ort wieder (E6).
            "wurzel": kopf.as_ref().and_then(|k| k.wurzel.clone()),
            "zone": kopf.as_ref().and_then(|k| k.zone.clone()),
            "stufe": m.get("stufe"),
            "eigen": m.get("eigen"),
            "von_name": besitzer,
            "art": m.get("art").cloned().unwrap_or_else(|| "mappe".into()),
            "anzahl": m.get("anzahl").or_else(|| m.get("notizen_anzahl")),
        }));
    }
    Ok(json!({ "mappen": aus }))
}

/// Eine eigene Mappe im Projekt teilen. Gibt es fuer sie noch keine
/// Freigabe, entsteht sie hier (neuer Mappenschluessel); ihre Notizen und
/// die Bilder darin gehen beim naechsten Abgleich mit dem Mappenschluessel
/// hinaus.
#[tauri::command]
pub async fn projekt_mappe_teilen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    mappe: u32,
    stufe: String,
) -> Result<String, String> {
    let uuid = mappe_teilen(&zustand, projekt.clone(), mappe, stufe).await?;
    // Gleich auch vor Ort (E6, freigabenspiegel.rs).
    let _ = crate::projekte::freigabenspiegel::spiegeln(&zustand, &projekt).await;
    Ok(uuid)
}

pub(crate) async fn mappe_teilen(
    zustand: &Arc<Zustand>,
    projekt: String,
    mappe: u32,
    stufe: String,
) -> Result<String, String> {
    if !matches!(stufe.as_str(), "view" | "edit") {
        return Err("Unknown level.".into());
    }
    let client = projektchat::verbunden(zustand).await?;
    let (pfad, name) = {
        let speicher = zustand.speicher.lock().await;
        let m = speicher
            .mappen()
            .map_err(fehler)?
            .into_iter()
            .find(|m| m.id == mappe)
            .ok_or("This folder no longer exists.")?;
        (m.pfad, m.name)
    };
    let kopf = Kopf {
        v: 1,
        pfad,
        name,
        wurzel: None,
        zone: None,
    };
    let f = teilen_in(zustand, &client, &projekt, "mappe", kopf, &stufe).await?;

    // Die Notizen der Mappe noch einmal hinaus -- jetzt mit dem
    // Mappenschluessel. Ebenso ihre Bilder (7c): Zuordnung und Bild.
    {
        use openany_client::{Art, Was};
        let speicher = zustand.speicher.lock().await;
        for n in speicher.notizen().map_err(fehler)? {
            if n.papierkorb_at.is_none() && f.umfasst(n.mappe.as_deref()) {
                speicher
                    .merken(&Art::Notiz, &n.zk_id, Was::Da)
                    .map_err(fehler)?;
            }
        }
        for a in speicher.anhaenge_alle().map_err(fehler)? {
            if f.umfasst(Some(&a.mappe)) {
                speicher
                    .merken(&Art::Notizanhang, &a.schluessel(), Was::Da)
                    .map_err(fehler)?;
                speicher
                    .merken(&Art::Datei, &a.ziel_uuid, Was::Da)
                    .map_err(fehler)?;
            }
        }
    }
    let _ = crate::abgleich::serverabgleich::server_abgleich(zustand, false).await;
    Ok(f.uuid)
}

/// Teilen im Projekt beenden -- nur der Besitzer (das prueft der Server).
#[tauri::command]
pub async fn projekt_mappe_beenden(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    freigabe: String,
) -> Result<(), String> {
    let client = projektchat::verbunden(&zustand).await?;
    // Was beendet wird, auch vor Ort beenden -- sonst braechte das Spiegeln
    // es beim naechsten Abgleich zurueck. Ohne diese Auskunft (etwa wenn die
    // Abfrage an der Drossel scheitert) lieber gar nicht beenden: Sonst
    // endete die Freigabe nur beim Server.
    let vor_ort = crate::projekte::freigabenspiegel::eigene_server(&zustand, &projekt)
        .await?
        .into_iter()
        .find(|f| f.uuid == freigabe);
    client
        .projekt_senden(
            Method::DELETE,
            &format!("/projects/{projekt}/mappen/{freigabe}"),
            None,
        )
        .await
        .map_err(fehler)?;
    if let Some(f) = vor_ort {
        let _ = crate::projekte::projektbefehle::lokal_freigeben(
            &zustand,
            projekt,
            f.art,
            f.schluessel,
            f.name,
            false,
            None,
        )
        .await;
    }
    Ok(())
}

/// Die Notizen einer geteilten Mappe, geoeffnet. `pfad` ist der Pfad der
/// Mappe beim Besitzer -- Unterordner stehen darunter.
#[tauri::command]
pub async fn projekt_mappe_notizen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    freigabe: String,
) -> Result<Value, String> {
    let client = projektchat::verbunden(&zustand).await?;
    let (m, s, kopf) = ueber_projekt(&zustand, &client, &projekt, &freigabe).await?;
    let roh = client
        .projekt_json(
            &format!("/projects/{projekt}/mappen/{freigabe}/notizen"),
            &[],
        )
        .await
        .map_err(fehler)?;
    let mut verz = Verzeichnisse::fuer_hub(zustand.inner().as_ref(), &client, &projekt);
    let mut notizen = Vec::new();
    for n in roh
        .get("notizen")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (Some(zk), Some(von), Some(geraet), Some(version), Some(v)) = (
            n.get("zk_id").and_then(Value::as_str),
            n.get("von_name").and_then(Value::as_str),
            n.get("geraet").and_then(Value::as_i64),
            n.get("version").and_then(Value::as_u64),
            chiffrat(n),
        ) else {
            continue;
        };
        let Some(ed) = verz.ed25519(von, geraet).await else {
            continue;
        };
        let Some(inhalt) = notiz_auf(&freigabe, &s, zk, version as u32, &v, &ed) else {
            continue;
        };
        notizen.push(json!({
            "zk_id": zk,
            "title": inhalt.title,
            "folder": inhalt.folder,
            "content": inhalt.content,
            "hash": openany_client::notizabdruck(&inhalt.content),
            "von_name": von,
            "updated_at": n.get("updated_at"),
        }));
    }
    Ok(json!({
        "pfad": kopf.pfad,
        "name": kopf.name,
        "stufe": m.get("stufe"),
        "notizen": notizen,
    }))
}

/// Eine Notiz der geteilten Mappe speichern (Stufe „bearbeiten") -- neu
/// (`zk_id` leer) oder geaendert, mit der Basis, auf der sie beruht. Bei
/// einem Konflikt entsteht eine Kopie daneben; die Antwort sagt es.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn projekt_mappe_notiz_speichern(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    freigabe: String,
    zk_id: Option<String>,
    titel: String,
    inhalt: String,
    mappe: Option<String>,
    basis: Option<String>,
) -> Result<Value, String> {
    let client = projektchat::verbunden(&zustand).await?;
    let (_, s, kopf) = ueber_projekt(&zustand, &client, &projekt, &freigabe).await?;
    let ich = direktpost::schluessel(&zustand)?;
    // Nur innerhalb der Mappe.
    let mappe = mappe.filter(|m| m == &kopf.pfad || m.starts_with(&format!("{}/", kopf.pfad)));
    let mappe = Some(mappe.unwrap_or(kopf.pfad.clone()));

    let schreiben = |zk: String, titel: String, basis: Option<String>| {
        let s = s.clone();
        let ich = &ich;
        let inhalt = inhalt.clone();
        let mappe = mappe.clone();
        let client = &client;
        let projekt = &projekt;
        let freigabe = &freigabe;
        async move {
            let abdruck = openany_client::notizabdruck(&inhalt);
            let (v, version) = notiz_zu(
                ich,
                freigabe,
                &s,
                &NotizInhalt {
                    v: 1,
                    zk_id: zk.clone(),
                    title: titel,
                    folder: mappe,
                    content: inhalt,
                },
            )?;
            client
                .projekt_senden(
                    Method::PUT,
                    &format!("/projects/{projekt}/mappen/{freigabe}/notizen/{zk}"),
                    Some(json!({
                        "inhalt": v.inhalt, "signatur": v.signatur, "version": version,
                        "hash": s.abdruck_verdecken(&zk, &abdruck),
                        "base_hash": basis.map(|b| s.abdruck_verdecken(&zk, &b)),
                    })),
                )
                .await
                .map(|_| zk)
                .map_err(|e| e.to_string())
        }
    };

    let neue_zk = || chrono::Local::now().format("%Y%m%d%H%M%S").to_string();
    match zk_id.filter(|z| !z.is_empty()) {
        Some(zk) => match schreiben(zk.clone(), titel.clone(), basis).await {
            Ok(zk) => Ok(json!({ "zk_id": zk, "konflikt": false })),
            // 409: jemand war schneller -- die eigene Fassung als Kopie daneben.
            Err(e) if e.contains("409") => {
                let kopie = schreiben(
                    neue_zk(),
                    format!("{titel} (Konflikt {})", openany_store::konfliktzeit()),
                    None,
                )
                .await?;
                Ok(json!({ "zk_id": kopie, "konflikt": true }))
            }
            Err(e) => Err(e),
        },
        None => {
            // Eine neue Notiz; trifft die Kennung zufaellig eine vorhandene,
            // eine Sekunde weiter.
            let mut zk = neue_zk();
            for _ in 0..5 {
                match schreiben(zk.clone(), titel.clone(), None).await {
                    Ok(zk) => return Ok(json!({ "zk_id": zk, "konflikt": false })),
                    Err(e) if e.contains("409") || e.contains("422") => {
                        zk = (zk.parse::<u64>().unwrap_or(0) + 1).to_string();
                    }
                    Err(e) => return Err(e),
                }
            }
            Err("No free note id.".into())
        }
    }
}

/// Eine Notiz der geteilten Mappe löschen (Stufe „bearbeiten“): Sie kommt
/// in den Papierkorb der Besitzerin; ihr Gerät erfährt es im Abgleich.
#[tauri::command]
pub async fn projekt_mappe_notiz_loeschen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    freigabe: String,
    zk_id: String,
) -> Result<(), String> {
    let client = projektchat::verbunden(&zustand).await?;
    client
        .projekt_senden(
            Method::DELETE,
            &format!("/projects/{projekt}/mappen/{freigabe}/notizen/{zk_id}"),
            None,
        )
        .await
        .map(|_| ())
        .map_err(fehler)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_naechstgelegene_freigabe_ist_zustaendig() {
        let f = |uuid: &str, pfad: &str| Freigabe {
            uuid: uuid.into(),
            art: "mappe".into(),
            pfad: pfad.into(),
            wurzel: None,
            schluessel: Kontoschluessel::neu(),
        };
        // Ein geteilter Ordner (oder ein Album) ist fuer keine Notiz zustaendig.
        let album = Freigabe {
            art: "ordner".into(),
            pfad: String::new(),
            wurzel: Some("a-1".into()),
            ..f("c", "")
        };
        let liste = vec![album, f("a", "Uni"), f("b", "Uni/Hausarbeit")];
        assert_eq!(
            zustaendig(&liste, Some("Uni/Hausarbeit/Teil"))
                .unwrap()
                .uuid,
            "b"
        );
        assert_eq!(zustaendig(&liste, Some("Uni")).unwrap().uuid, "a");
        assert!(zustaendig(&liste, Some("Unisport")).is_none());
        assert!(zustaendig(&liste, None).is_none());
    }

    #[test]
    fn notiz_hin_und_zurueck_nur_in_ihrer_mappe() {
        let ich = Schluessel::erzeugen().unwrap();
        let ed = ich.oeffentlich().1;
        let s = Kontoschluessel::neu();
        let n = NotizInhalt {
            v: 1,
            zk_id: "20261019120000".into(),
            title: "Beispiel".into(),
            folder: Some("Uni".into()),
            content: "Text".into(),
        };
        let (v, version) = notiz_zu(&ich, "f-1", &s, &n).unwrap();
        let auf = notiz_auf("f-1", &s, "20261019120000", version, &v, &ed).unwrap();
        assert_eq!(auf.content, "Text");
        assert!(notiz_auf("f-2", &s, "20261019120000", version, &v, &ed).is_none());
        assert!(notiz_auf("f-1", &s, "20261019120001", version, &v, &ed).is_none());
    }
}
