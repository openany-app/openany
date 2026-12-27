//! Lokale Projekte: anlegen, einladen, austreten.

use super::*;

/// Ein Projekt auf diesem Geraet anlegen, mit unterschriebener
/// Mitgliederliste; die eigene Person ist Eigentuemerin. Ob es auch auf
/// openany.de kommt, entscheidet `projektschalter::projekt_anlegen` (E3).
pub(crate) async fn projekt_lokal_anlegen(
    zustand: &Arc<Zustand>,
    name: String,
) -> Result<String, String> {
    use openany_nahbereich::Gastgeber;
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("A project needs a name.".into());
    }
    let ident = crate::nah::nahbefehle::geraet_identitaet(zustand)?;
    let mut person = zustand
        .gastgeber
        .person()
        .ok_or("This device has no person yet -- has \"Nearby devices\" started?")?;
    // Mit Konto steht der Kontoname in der Gruendung, wie bei Hubs, die auf
    // openany.de entstehen (serverkette.rs): Der Buerge fragt genau das Konto,
    // das die Liste nennt -- unter einem anderen Namen gaelten die weiteren
    // Geraete der Gruenderin bei den anderen nicht.
    if let Some(konto) = crate::nachrichten::direktpost::mein_name(zustand) {
        person.name = konto;
    }
    let uuid = uuid::Uuid::new_v4().to_string();
    let liste =
        openany_nahbereich::Mitgliederliste::gruenden(&ident, &person, &uuid).map_err(fehler)?;
    let projekt = Projekt {
        uuid: uuid.clone(),
        name,
        rolle: openany_nahbereich::mitglieder::EIGENTUEMER.into(),
        geaendert_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        mitgliederliste: None,
        auf_server: false,
    };
    zustand
        .speicher
        .lock()
        .await
        .projekt_lokal_schreiben(&projekt, &serde_json::to_string(&liste).map_err(fehler)?)
        .map_err(fehler)?;
    Ok(uuid)
}

#[derive(Serialize)]
pub struct MitgliedAnzeige {
    id: String,
    name: String,
    rolle: String,
    /// Das bin ich (meine Person).
    ich: bool,
    /// Darf ich es entfernen? (Ich bin Eigentuemer, und es bin nicht ich.)
    entfernbar: bool,
}

#[derive(Serialize)]
pub struct MitgliederAnzeige {
    mitglieder: Vec<MitgliedAnzeige>,
    /// Warum die Liste nicht gilt -- dann zeigt die Oberflaeche nichts an.
    fehler: Option<String>,
    /// Die Eigentuemerin hat nur dieses eine Geraet und keine Instanz: Geht
    /// es verloren, ist das Projekt nicht mehr zu verwalten (§11).
    einziges_geraet: bool,
    /// Darf ich austreten? (Ich bin Mitglied, und nicht die letzte
    /// Eigentuemerin.)
    kann_austreten: bool,
    /// Stehe ich (noch) in der Liste? Wer entfernt wurde, sieht es hier --
    /// auch ohne Abgleich, sobald die Liste einmal angekommen ist.
    bin_mitglied: bool,
}

/// Die Mitglieder eines LOKALEN Projekts, wie die unterschriebene Liste sie
/// ergibt. `None` bei einem Projekt vom Server.
#[tauri::command]
pub async fn projekt_mitglieder(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<Option<MitgliederAnzeige>, String> {
    use openany_nahbereich::Gastgeber;
    let Some(json) = zustand
        .speicher
        .lock()
        .await
        .projekt(&projekt)
        .map_err(fehler)?
        .and_then(|p| p.mitgliederliste)
    else {
        return Ok(None);
    };
    let liste: openany_nahbereich::Mitgliederliste = serde_json::from_str(&json).map_err(fehler)?;
    let ich = zustand.gastgeber.person();
    let ident = crate::nah::nahbefehle::geraet_identitaet(&zustand).ok();
    // Bekannte Personen: die eigene und die anderer Mitglieder; fuer
    // Unbekannte gilt ihr Anker (das Geraet, das beim Beitritt dabei war).
    let g = zustand.gastgeber.clone();
    let kennt = move |id: &str| g.bekannte_person(id);
    let einziges_geraet = match (&ich, &ident) {
        (Some(p), Some(i)) => {
            p.geraete(&[&i.fingerabdruck]).len() < 2
                && crate::abgleich::serverabgleich::server_client(&zustand)
                    .await
                    .is_none()
        }
        _ => true,
    };
    Ok(Some(match liste.mitglieder(&kennt) {
        Ok(m) => {
            let bin = |id: &str| {
                ich.as_ref()
                    .is_some_and(|p| p.personen_id == id || p.frueher.iter().any(|f| f == id))
            };
            let eigentuemer = |x: &openany_nahbereich::Mitglied| {
                x.rolle == openany_nahbereich::mitglieder::EIGENTUEMER
            };
            let bin_eigentuemer = m.iter().any(|x| bin(&x.personen_id) && eigentuemer(x));
            let zahl_eigentuemer = m.iter().filter(|x| eigentuemer(x)).count();
            let kann_austreten = m
                .iter()
                .any(|x| bin(&x.personen_id) && !(eigentuemer(x) && zahl_eigentuemer == 1));
            MitgliederAnzeige {
                mitglieder: m
                    .iter()
                    .map(|x| MitgliedAnzeige {
                        id: x.personen_id.clone(),
                        name: x.name.clone(),
                        rolle: x.rolle.clone(),
                        ich: bin(&x.personen_id),
                        entfernbar: bin_eigentuemer && !bin(&x.personen_id),
                    })
                    .collect(),
                fehler: None,
                einziges_geraet,
                kann_austreten,
                bin_mitglied: m.iter().any(|x| bin(&x.personen_id)),
            }
        }
        Err(e) => MitgliederAnzeige {
            mitglieder: Vec::new(),
            fehler: Some(e.to_string()),
            einziges_geraet,
            kann_austreten: false,
            bin_mitglied: false,
        },
    }))
}

/// Ein Mitglied entfernen (nur die Eigentuemerin). Die anderen erfahren es
/// beim naechsten Abgleich; das entfernte Geraet auch -- es bekommt noch die
/// Liste, aber nichts mehr sonst, und raeumt das Projekt weg. Was es schon
/// hatte, bleibt auf seinen Geraeten.
#[tauri::command]
pub async fn projekt_mitglied_entfernen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    personen_id: String,
) -> Result<(), String> {
    use openany_nahbereich::Gastgeber;
    let g = zustand.gastgeber.clone();
    let ident = crate::nah::nahbefehle::geraet_identitaet(&zustand)?;
    let speicher = zustand.speicher.lock().await;
    let (p, mut liste, _) = openany_nahbereich::projektnah::lesen(&speicher, &projekt)?;
    let m = liste.mitglieder(&|id| g.person_von(id)).map_err(fehler)?;
    let wer = m
        .iter()
        .find(|x| x.personen_id == personen_id)
        .ok_or("Not a member.")?
        .clone();
    liste
        .eintragen(
            &ident,
            "austritt",
            &wer.personen_id,
            &wer.name,
            "",
            &wer.geraet,
        )
        .map_err(fehler)?;
    // Gilt das? (Nur die Eigentuemerin entfernt; die letzte bleibt.)
    let neu = liste.mitglieder(&|id| g.person_von(id)).map_err(fehler)?;
    speicher
        .projekt_lokal_schreiben(&p, &serde_json::to_string(&liste).map_err(fehler)?)
        .map_err(fehler)?;
    // Was die Entfernte geteilt hat -- auch ihren Kalender -- gleich hier fort.
    openany_nahbereich::projektnah::ausgeschiedene_raeumen(&speicher, &projekt, &neu)
}

/// Selbst austreten -- NUR VOR ORT: Der unterschriebene Austritt geht erst an
/// ein Mitgliedsgeraet in der Naehe, dann raeumt dieses Geraet das Projekt
/// weg. Sonst erfuehre niemand davon.
#[tauri::command]
pub async fn projekt_austreten(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<String, String> {
    use openany_nahbereich::Gastgeber;
    let g = zustand.gastgeber.clone();
    let ich = g.person().ok_or("This device has no person yet.")?;
    let ident = crate::nah::nahbefehle::geraet_identitaet(&zustand)?;
    let (mut liste, m) = {
        let speicher = zustand.speicher.lock().await;
        let (_, liste, _) = openany_nahbereich::projektnah::lesen(&speicher, &projekt)?;
        let m = liste.mitglieder(&|id| g.person_von(id)).map_err(fehler)?;
        (liste, m)
    };
    let selbst = m
        .iter()
        .find(|x| x.personen_id == ich.personen_id || ich.frueher.contains(&x.personen_id))
        .ok_or("You are not a member of this project.")?
        .clone();
    liste
        .eintragen(
            &ident,
            "austritt",
            &selbst.personen_id,
            &selbst.name,
            "",
            &selbst.geraet,
        )
        .map_err(fehler)?;
    liste.mitglieder(&|id| g.person_von(id)).map_err(fehler)?;

    // Wer von den anderen ist in der Naehe?
    let geraete: Vec<openany_nahbereich::GeraetInDerNaehe> = zustand
        .nah
        .lock()
        .await
        .as_ref()
        .map(|n| n.geraete())
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.openany && d.fingerabdruck != ident.fingerabdruck)
        .filter(|d| {
            m.iter().any(|x| {
                x.personen_id != selbst.personen_id
                    && openany_nahbereich::freigaben::geraet_von(x, &d.fingerabdruck, &|id| {
                        g.person_von(id)
                    })
            })
        })
        .collect();
    let mut bei = None;
    let mut letzter = "No other member is nearby -- leaving only works in person.".to_string();
    for d in geraete {
        match openany_nahbereich::anruf::liste_senden(
            &ident,
            &d.adresse,
            openany_nahbereich::DIENST_PORT,
            &d.fingerabdruck,
            &liste,
        )
        .await
        {
            Ok(()) => {
                bei = Some(d.name.clone());
                break;
            }
            Err(e) => letzter = format!("{}: {e}", d.name),
        }
    }
    let bei = bei.ok_or(letzter)?;
    zustand
        .speicher
        .lock()
        .await
        .projekt_vergessen("lokal", &projekt)
        .map_err(fehler)?;
    Ok(bei)
}
