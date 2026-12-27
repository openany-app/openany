//! Planung auf beiden Wegen (docs/plan-projekte-eine-art.md, E5).
//!
//! Das Whiteboard eines Hubs ist eine
//! Menge unterschriebener Eintraege (`openany_nahbereich::planung`), die
//! immer HIER liegen, als Projektsachen. Vor Ort reisen sie im Stand; mit
//! Wolke zusaetzlich verschluesselt ueber openany.de (`/planung`), mit ihrer
//! id als Kennung -- eine neuere Fassung ersetzt dort die vorige.
//!
//! Hochgeladen wird jede Fassung, die dort fehlt -- auch Eintraege anderer,
//! die dieses Geraet vor Ort bekam (die Bruecke). Was vom Server kommt,
//! landet hier und reist beim naechsten Treffen vor Ort weiter.
//!
//! `projektwhiteboard.rs` baut daraus, was die Oberflaeche braucht.

use std::collections::BTreeMap;
use std::sync::Arc;

use openany_client::{Method, OpenanyClient};
use openany_nahbereich::planung::Eintrag;
use openany_nahbereich::{projektnah, Gastgeber, Mitglied};
use serde_json::{json, Value};

use crate::nachrichten::direktpost;
use crate::projekte::projektchat;
use crate::projekte::projektmerker::{
    auf_server, lauf_beginnen, lesemarke_merken, merken, merker, PLANUNGSMARKE as MARKE,
};
use crate::{fehler, Zustand};

/// Wer ich in diesem Projekt bin, und wer dabei ist.
pub(crate) struct Lage {
    pub ich: Mitglied,
}

pub(crate) fn lage(
    zustand: &Zustand,
    speicher: &openany_store::Speicher,
    projekt: &str,
) -> Result<Lage, String> {
    let g = zustand.gastgeber.clone();
    let person = g.person().ok_or("This device has no person yet.")?;
    let (_, liste, _) = projektnah::lesen(speicher, projekt)?;
    let mitglieder = liste.mitglieder(&|id| g.person_von(id)).map_err(fehler)?;
    let ich = mitglieder
        .iter()
        .find(|m| m.personen_id == person.personen_id || person.frueher.contains(&m.personen_id))
        .cloned()
        .ok_or("You are not a member of this project.")?;
    Ok(Lage { ich })
}

/// Einen Eintrag schreiben (oder mit `inhalt: None` loeschen): hier
/// unterschreiben und ablegen, mit Wolke gleich hochladen. `hinweis`: Die
/// Mitglieder bekommen einen Hinweis (ohne Inhalt) -- nur mit Wolke.
pub(crate) async fn schreiben(
    zustand: &Arc<Zustand>,
    projekt: &str,
    sorte: &str,
    sache: &str,
    id: &str,
    inhalt: Option<&Value>,
    hinweis: bool,
) -> Result<Eintrag, String> {
    let ident = crate::nah::nahbefehle::geraet_identitaet(zustand)?;
    let roh = inhalt
        .map(serde_json::to_string)
        .transpose()
        .map_err(fehler)?;
    let e = {
        let speicher = zustand.speicher.lock().await;
        let l = lage(zustand, &speicher, projekt)?;
        let e = Eintrag::schreiben(
            &ident,
            projekt,
            id,
            sache,
            sorte,
            &l.ich.personen_id,
            roh.as_deref(),
        )
        .map_err(fehler)?;
        let neu = projektnah::planung_eintraege_aufnehmen(
            &speicher,
            zustand.gastgeber.as_ref(),
            projekt,
            std::slice::from_ref(&e),
        )?;
        if neu == 0 {
            return Err("You may not change this entry.".into());
        }
        e
    };
    if auf_server(zustand, projekt).await {
        if let Some(client) = crate::abgleich::serverabgleich::server_client(zustand).await {
            let hoch = async {
                match schreibzeug(zustand, &client, projekt).await? {
                    Some(s) => hochladen_eine(zustand, &client, projekt, &s, &e, hinweis).await,
                    None => Ok(()),
                }
            };
            if let Err(err) = hoch.await {
                eprintln!("Planung nicht hochgeladen ({projekt}): {err}");
            }
        }
    }
    Ok(e)
}

/// Mit Wolke: vor dem Lesen abgleichen. Geht das nicht (kein Netz), gilt,
/// was hier liegt.
pub(crate) async fn vorher_abgleichen(zustand: &Arc<Zustand>, projekt: &str) {
    if !auf_server(zustand, projekt).await || eben_erst(projekt) {
        return;
    }
    if let Some(client) = crate::abgleich::serverabgleich::server_client(zustand).await {
        if let Err(e) = abgleichen(zustand, &client, projekt).await {
            eprintln!("Planung nicht mit openany.de abgeglichen ({projekt}): {e}");
        }
    }
}

/// Eben erst abgeglichen? Die Planung oeffnet Abstimmungen UND Whiteboards
/// -- zweimal kurz hintereinander abzugleichen kostet nur Anfragen.
fn eben_erst(projekt: &str) -> bool {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static ZULETZT: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
    let Ok(mut z) = ZULETZT.lock() else {
        return false;
    };
    let karte = z.get_or_insert_with(HashMap::new);
    if karte
        .get(projekt)
        .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
    {
        return true;
    }
    karte.insert(projekt.to_string(), Instant::now());
    false
}

/* ── Der Weg ueber openany.de ───────────────────────────────────────────── */

/// Merker, die nur hier gelten und nicht reisen.
const HOCHGELADEN: &str = "planung_hochgeladen";

/// Welche Fassung (Zeit) je Eintrag schon dort liegt.
fn hochgeladene(speicher: &openany_store::Speicher, projekt: &str) -> BTreeMap<String, String> {
    serde_json::from_value(merker(speicher, projekt, HOCHGELADEN)).unwrap_or_default()
}

fn als_hochgeladen(
    speicher: &openany_store::Speicher,
    projekt: &str,
    neu: &[&Eintrag],
) -> Result<(), String> {
    if neu.is_empty() {
        return Ok(());
    }
    let mut dort = hochgeladene(speicher, projekt);
    for e in neu {
        dort.insert(e.id.clone(), e.at.clone());
    }
    merken(
        speicher,
        projekt,
        HOCHGELADEN,
        serde_json::to_value(dort).map_err(fehler)?,
    )
}

pub(crate) fn feld(id: &str) -> String {
    format!("planung:{id}")
}

/// Was zum Hochladen gebraucht wird -- EINMAL je Lauf geholt. Den
/// Projektschluessel zu holen kostet mehrere Anfragen; je Eintrag geholt,
/// stiesse ein Abgleich mit ein paar Eintraegen an die Drossel des Servers.
pub(crate) struct Schreibzeug {
    p: openany_direktpost::Kontoschluessel,
    ich: openany_direktpost::Schluessel,
}

async fn schreibzeug(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
) -> Result<Option<Schreibzeug>, String> {
    let Some(p) = projektchat::schluessel(zustand, client, projekt).await? else {
        return Ok(None);
    };
    Ok(Some(Schreibzeug {
        p,
        ich: direktpost::schluessel(zustand)?,
    }))
}

async fn hochladen_eine(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    s: &Schreibzeug,
    e: &Eintrag,
    hinweis: bool,
) -> Result<(), String> {
    let (p, ich) = (&s.p, &s.ich);
    let roh = serde_json::to_string(e).map_err(fehler)?;
    let (v, version) =
        openany_direktpost::projektfeld_verschluesseln(ich, p, projekt, &feld(&e.id), &roh)
            .map_err(fehler)?;
    let mut koerper = json!({ "inhalt": v.inhalt, "signatur": v.signatur, "version": version });
    if hinweis {
        koerper["hinweis"] = json!("abstimmung");
    }
    client
        .projekt_senden(
            Method::PUT,
            &format!("/projects/{projekt}/planung/{}", e.id),
            Some(koerper),
        )
        .await
        .map_err(fehler)?;
    als_hochgeladen(&*zustand.speicher.lock().await, projekt, &[e])
}

/// Einen Eintrag vom Server oeffnen. `None`: Er geht nicht auf, und spaeter
/// auch nicht. Ein Fehler: Es laesst sich gerade nicht pruefen, wer schrieb.
async fn eintrag_oeffnen(
    p: &openany_direktpost::Kontoschluessel,
    projekt: &str,
    verz: &mut projektchat::Verzeichnisse<'_>,
    w: &Value,
) -> Result<Option<Eintrag>, String> {
    let text = |k: &str| w.get(k).and_then(Value::as_str);
    let (Some(kennung), Some(von), Some(geraet)) = (
        text("kennung"),
        text("von_name"),
        w.get("geraet").and_then(Value::as_i64),
    ) else {
        return Ok(None);
    };
    let Some(ed) = verz.pruefschluessel(von, geraet).await? else {
        return Ok(None);
    };
    let v = openany_direktpost::Verschluesselt {
        inhalt: text("inhalt").unwrap_or_default().to_string(),
        signatur: text("signatur").unwrap_or_default().to_string(),
    };
    Ok(openany_direktpost::projektfeld_oeffnen(
        p,
        projekt,
        &feld(kennung),
        projektchat::fassung(w),
        &v,
        &ed,
    )
    .ok()
    .and_then(|roh| serde_json::from_str::<Eintrag>(&roh).ok())
    .filter(|e| e.id == kennung))
}

/// Holen, was dort neu ist; dann hochladen, was dort fehlt oder aelter ist.
pub(crate) async fn abgleichen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
) -> Result<(), String> {
    let Some(mut zeug) = schreibzeug(zustand, client, projekt).await? else {
        return Ok(());
    };

    let mut marke = lauf_beginnen(&*zustand.speicher.lock().await, projekt, MARKE, "folge")?;
    let mut geholt = false;
    loop {
        let antwort = client
            .projekt_json(
                &format!("/projects/{projekt}/planung"),
                &[("seit", marke.to_string())],
            )
            .await
            .map_err(fehler)?;
        let seite: Vec<Value> = antwort
            .get("eintraege")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if seite.is_empty() {
            break;
        }
        // Wie im Chat: je Seite neu, und vor dem stehen bleiben, was sich nur
        // gerade nicht lesen laesst (projektchat.rs).
        let mut verz = projektchat::Verzeichnisse::fuer_hub(zustand.as_ref(), client, projekt);
        let mut warten = false;
        // Was aufging, mit der Marke davor.
        let mut gekommen: Vec<(i64, Eintrag)> = Vec::new();
        for w in &seite {
            if !projektchat::traegt_fassung(
                zustand,
                client,
                projekt,
                &mut zeug.p,
                &mut geholt,
                projektchat::fassung(w),
            )
            .await
            {
                eprintln!("Board {projekt}: wartet auf den neuen Hub-Schluessel");
                warten = true;
                break;
            }
            match eintrag_oeffnen(&zeug.p, projekt, &mut verz, w).await {
                Ok(e) => gekommen.extend(e.map(|e| (marke, e))),
                Err(e) => {
                    eprintln!("Board {projekt}: wartet: {e}");
                    warten = true;
                    break;
                }
            }
            marke = marke.max(w.get("folge").and_then(Value::as_i64).unwrap_or(0));
        }
        // Wie im Chat: Traegt die Liste einen Eintrag nicht, erst den Buergen
        // fragen (docs/plan-buergen.md).
        let g = zustand.gastgeber.as_ref();
        let person = |id: &str| g.person_von(id);
        let offen = |liste: &openany_nahbereich::Mitgliederliste| {
            gekommen
                .iter()
                .position(|(_, e)| !e.gilt(projekt, liste, &person))
        };
        let liste = projektnah::lesen(&*zustand.speicher.lock().await, projekt)?.1;
        if offen(&liste).is_some()
            && !crate::projekte::buergen::nachfragen(zustand, client, &liste).await
        {
            if let Some(n) = offen(&liste) {
                eprintln!("Board {projekt}: wartet auf das Verzeichnis eines Mitglieds");
                marke = gekommen[n].0;
                gekommen.truncate(n);
                warten = true;
            }
        }
        let gekommen: Vec<Eintrag> = gekommen.into_iter().map(|(_, e)| e).collect();
        {
            let speicher = zustand.speicher.lock().await;
            projektnah::planung_eintraege_aufnehmen(&speicher, g, projekt, &gekommen)?;
            // Was vom Server kam, liegt dort -- in dieser Fassung.
            als_hochgeladen(&speicher, projekt, &gekommen.iter().collect::<Vec<_>>())?;
            lesemarke_merken(&speicher, projekt, MARKE, "folge", marke)?;
        }
        if warten || seite.len() < 200 {
            break;
        }
    }

    let fehlen: Vec<Eintrag> = {
        let speicher = zustand.speicher.lock().await;
        let dort = hochgeladene(&speicher, projekt);
        projektnah::planung_eintraege_lesen(&speicher, projekt)?
            .into_iter()
            .filter(|e| dort.get(&e.id).is_none_or(|at| at < &e.at))
            .collect()
    };
    for e in fehlen {
        hochladen_eine(zustand, client, projekt, &zeug, &e, false).await?;
    }
    Ok(())
}
