//! Freigaben in lokale Projekte.

use super::*;

//
// Notiz-Mappen, Ordner (Dateien, Dokumente) und Alben, erst nur lesen; was
// andere freigeben, liegt im Projekt. Die Regeln stehen
// in openany-nahbereich (freigaben.rs, projektnah.rs). Bytes kommen beim
// Oeffnen vom Geraet dessen, der freigegeben hat, und bleiben dann hier.

#[derive(Serialize)]
pub struct GeteiltesAnzeige {
    id: String,
    name: String,
    /// Der Weg unterhalb der Freigabe (Unterordner, Unteralben, Mappe).
    pfad: String,
    mime: String,
    groesse: u64,
    /// Liegen die Bytes auf diesem Geraet?
    da: bool,
    /// Nur bei Bildern: Liegt das Vorschaubild hier?
    vorschau_da: bool,
}

#[derive(Serialize)]
pub struct LokaleFreigabeAnzeige {
    /// `note_folder` oder `file_folder` (auch ein Album: Zone `galerie`).
    art: String,
    /// `read` oder `edit` (nur Notiz-Mappen).
    stufe: String,
    schluessel: String,
    name: String,
    /// Bei Ordnern: `files`, `galerie` oder `documents` (soweit bekannt).
    zone: String,
    von: String,
    eigen: bool,
    eintraege: Vec<GeteiltesAnzeige>,
}

#[derive(Serialize)]
pub struct Wahl {
    art: String,
    schluessel: String,
    name: String,
    /// Wo es liegt, zum Unterscheiden gleicher Namen.
    ort: String,
    /// Bei Ordnern `files`, `galerie` (Album) oder `documents` (Akte) -- fuer
    /// die Ueberschriften.
    zone: String,
}

#[derive(Serialize)]
pub struct LokaleFreigaben {
    freigaben: Vec<LokaleFreigabeAnzeige>,
    /// Was sich von dieser Person noch freigeben laesst.
    waehlbar: Vec<Wahl>,
}

pub(super) fn zonenname(zone: &str) -> &'static str {
    match zone {
        "documents" => "Dokumente",
        "galerie" => "Medien",
        _ => "Dateien",
    }
}

#[tauri::command]
pub async fn projekt_lokale_freigaben(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<LokaleFreigaben, String> {
    use openany_nahbereich::freigaben::{geltende, KALENDER, NOTIZ_MAPPE, ORDNER};
    use openany_nahbereich::projektnah::{GETEILTE_DATEI, GETEILTE_NOTIZ};
    use openany_nahbereich::Gastgeber;
    let g = zustand.gastgeber.clone();
    let ich = g.person().ok_or("This device has no person yet.")?;
    let speicher = zustand.speicher.lock().await;
    let (_, liste, freigaben) = openany_nahbereich::projektnah::lesen(&speicher, &projekt)?;
    let m = liste.mitglieder(&|id| g.person_von(id)).map_err(fehler)?;
    let (n, d) = openany_nahbereich::projektnah::meine_geteilten(
        &speicher,
        g.as_ref(),
        &projekt,
        &m,
        &freigaben,
    )?;
    let hat = |a: &Option<String>| a.as_deref().is_some_and(|a| zustand.inhalte.hat(a));

    let mut aus = Vec::new();
    // Kalender zeigt der Freigaben-Reiter in eigenem Abschnitt (E7).
    for f in geltende(&freigaben, &projekt, &m, &|id| g.person_von(id))
        .into_iter()
        .filter(|f| f.art != KALENDER)
    {
        let eigen = f.personen_id == ich.personen_id || ich.frueher.contains(&f.personen_id);
        let von = m
            .iter()
            .find(|x| x.personen_id == f.personen_id)
            .map(|x| x.name.clone())
            .unwrap_or_default();
        let mut eintraege: Vec<GeteiltesAnzeige> = if eigen {
            match f.art.as_str() {
                NOTIZ_MAPPE => n
                    .iter()
                    .filter(|x| {
                        openany_nahbereich::freigaben::in_mappe(x.mappe.as_deref(), &f.schluessel)
                    })
                    .map(|x| GeteiltesAnzeige {
                        id: x.zk_id.clone(),
                        name: x.titel.clone(),
                        pfad: String::new(),
                        mime: "text/markdown".into(),
                        groesse: 0,
                        da: true,
                        vorschau_da: false,
                    })
                    .collect(),
                _ => d
                    .iter()
                    .filter(|x| x.freigabe == f.schluessel)
                    .map(|x| GeteiltesAnzeige {
                        id: x.uuid.clone(),
                        name: x.name.clone(),
                        pfad: x.pfad.clone(),
                        mime: x.mime.clone(),
                        groesse: x.groesse,
                        da: hat(&x.abdruck),
                        vorschau_da: hat(&x.vorschau),
                    })
                    .collect(),
            }
        } else {
            let art = if f.art == NOTIZ_MAPPE {
                GETEILTE_NOTIZ
            } else {
                GETEILTE_DATEI
            };
            speicher
                .projektsachen(&projekt, art)
                .map_err(fehler)?
                .into_iter()
                .filter(|s| s.text("von") == f.personen_id)
                .filter(|s| {
                    if art == GETEILTE_NOTIZ {
                        openany_nahbereich::freigaben::in_mappe(
                            s.felder.get("mappe").and_then(|v| v.as_str()),
                            &f.schluessel,
                        )
                    } else {
                        s.text("freigabe") == f.schluessel
                    }
                })
                .map(|s| {
                    let feld =
                        |k: &str| s.felder.get(k).and_then(|v| v.as_str()).map(str::to_string);
                    GeteiltesAnzeige {
                        id: s.uuid.clone(),
                        name: if art == GETEILTE_NOTIZ {
                            s.text("titel")
                        } else {
                            s.text("name")
                        }
                        .to_string(),
                        pfad: s.text("pfad").to_string(),
                        mime: s.text("mime").to_string(),
                        groesse: s.zahl("groesse") as u64,
                        da: art == GETEILTE_NOTIZ || hat(&feld("abdruck")),
                        vorschau_da: hat(&feld("vorschau")),
                    }
                })
                .collect()
        };
        eintraege.sort_by_key(|e| (e.pfad.to_lowercase(), e.name.to_lowercase()));
        let zone = if f.art == ORDNER {
            if eigen {
                speicher
                    .datei(&f.schluessel)
                    .ok()
                    .flatten()
                    .map(|o| o.zone)
                    .unwrap_or_default()
            } else {
                speicher
                    .projektsachen(&projekt, GETEILTE_DATEI)
                    .ok()
                    .and_then(|l| l.into_iter().find(|s| s.text("freigabe") == f.schluessel))
                    .map(|s| s.text("zone").to_string())
                    .unwrap_or_default()
            }
        } else {
            String::new()
        };
        aus.push(LokaleFreigabeAnzeige {
            stufe: f.stufe.clone(),
            art: f.art.clone(),
            schluessel: f.schluessel.clone(),
            name: f.name.clone(),
            zone,
            von,
            eigen,
            eintraege,
        });
    }

    // Was sich noch freigeben laesst: eigene Mappen, Ordner, Alben.
    let schon: Vec<(String, String)> = aus
        .iter()
        .filter(|f| f.eigen)
        .map(|f| (f.art.clone(), f.schluessel.clone()))
        .collect();
    let frei = |art: &str, k: &str| !schon.iter().any(|(a, s)| a == art && s == k);
    let mut waehlbar: Vec<Wahl> = speicher
        .mappen()
        .map_err(fehler)?
        .into_iter()
        .filter(|x| frei(NOTIZ_MAPPE, &x.pfad))
        .map(|x| Wahl {
            art: NOTIZ_MAPPE.into(),
            ort: format!("Notizen/{}", x.pfad),
            schluessel: x.pfad,
            name: x.name,
            zone: String::new(),
        })
        .collect();
    for zone in [
        "files",
        crate::dateien::galeriebefehle::GALERIE,
        "documents",
    ] {
        for o in speicher.ordner_der_zone(zone).map_err(fehler)? {
            if o.papierkorb_at.is_some() || !frei(ORDNER, &o.uuid) {
                continue;
            }
            let weg: Vec<String> = speicher
                .ordnerweg(Some(&o.uuid))
                .map_err(fehler)?
                .into_iter()
                .map(|x| x.name)
                .collect();
            waehlbar.push(Wahl {
                art: ORDNER.into(),
                schluessel: o.uuid,
                name: o.name,
                ort: format!("{}/{}", zonenname(zone), weg.join("/")),
                zone: zone.to_string(),
            });
        }
    }
    Ok(LokaleFreigaben {
        freigaben: aus,
        waehlbar,
    })
}

/// Etwas Eigenes in ein lokales Projekt freigeben -- oder die Freigabe
/// zuruecknehmen (`freigeben` = false).
#[tauri::command]
pub async fn projekt_lokal_freigeben(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    art: String,
    schluessel: String,
    name: String,
    freigeben: bool,
    bearbeiten: Option<bool>,
) -> Result<(), String> {
    lokal_freigeben(
        &zustand, projekt, art, schluessel, name, freigeben, bearbeiten,
    )
    .await
}

pub(crate) async fn lokal_freigeben(
    zustand: &Arc<Zustand>,
    projekt: String,
    art: String,
    schluessel: String,
    name: String,
    freigeben: bool,
    bearbeiten: Option<bool>,
) -> Result<(), String> {
    use openany_nahbereich::freigaben::{
        Freigabe, BEARBEITEN, KALENDER, LESEN, NOTIZ_MAPPE, ORDNER,
    };
    use openany_nahbereich::Gastgeber;
    if ![NOTIZ_MAPPE, ORDNER, KALENDER].contains(&art.as_str()) {
        return Err("Unknown kind.".into());
    }
    let g = zustand.gastgeber.clone();
    let ich = g.person().ok_or("This device has no person yet.")?;
    let ident = crate::nah::nahbefehle::geraet_identitaet(zustand)?;
    let speicher = zustand.speicher.lock().await;
    let (_, liste, mut freigaben) = openany_nahbereich::projektnah::lesen(&speicher, &projekt)?;
    let m = liste.mitglieder(&|id| g.person_von(id)).map_err(fehler)?;
    let meine_id = m
        .iter()
        .find(|x| x.personen_id == ich.personen_id || ich.frueher.contains(&x.personen_id))
        .map(|x| x.personen_id.clone())
        .ok_or("You are not a member of this project.")?;
    // Freigeben laesst sich nur, was hier liegt -- es ist ja das Eigene.
    let da = match art.as_str() {
        NOTIZ_MAPPE => true,
        ORDNER => speicher
            .datei(&schluessel)
            .map_err(fehler)?
            .is_some_and(|d| d.ist_ordner),
        _ => speicher
            .kalender(&schluessel)
            .map_err(fehler)?
            .is_some_and(|k| k.papierkorb_at.is_none()),
    };
    if freigeben && !da {
        return Err("This does not exist on this device.".into());
    }
    let f = Freigabe::unterschreiben(
        &ident,
        &projekt,
        &meine_id,
        &art,
        &schluessel,
        &name,
        match (freigeben, art == NOTIZ_MAPPE && bearbeiten.unwrap_or(false)) {
            (false, _) => "",
            (true, true) => BEARBEITEN,
            (true, false) => LESEN,
        },
    )
    .map_err(fehler)?;
    if !f.gilt(&projekt, &m, &|id| g.person_von(id)) {
        return Err("This share would not be valid.".into());
    }
    freigaben.push(f);
    speicher
        .projekt_freigaben_schreiben(
            &projekt,
            &serde_json::to_string(&freigaben).map_err(fehler)?,
        )
        .map_err(fehler)
}

#[derive(Serialize)]
pub struct GeteilteNotizInhalt {
    titel: String,
    inhalt: String,
    von: String,
}

/// Eine Notiz aus einer Freigabe lesen: eine eigene aus dem Notizbuch, eine
/// fremde aus dem Projekt.
#[tauri::command]
pub async fn projekt_geteilte_notiz(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    id: String,
) -> Result<GeteilteNotizInhalt, String> {
    let speicher = zustand.speicher.lock().await;
    if let Some(s) = speicher.projektsache(&projekt, &id).map_err(fehler)? {
        return Ok(GeteilteNotizInhalt {
            titel: s.text("titel").to_string(),
            inhalt: s.text("inhalt").to_string(),
            von: s.text("von_name").to_string(),
        });
    }
    let n = speicher
        .notiz(&id)
        .map_err(fehler)?
        .ok_or("This note does not exist here.")?;
    Ok(GeteilteNotizInhalt {
        titel: n.titel,
        inhalt: n.inhalt,
        von: String::new(),
    })
}

/// Die Geraete in der Naehe, die zu dieser Person gehoeren (Anker und Kette)
/// -- ohne die, die ihr Konto zurueckgezogen hat.
pub(crate) async fn geraete_von(
    zustand: &Zustand,
    personen_id: &str,
    anker: &str,
) -> Vec<openany_nahbereich::GeraetInDerNaehe> {
    use openany_nahbereich::Gastgeber;
    let gueltig: Vec<String> = zustand
        .gastgeber
        .person_von(personen_id)
        .map(|p| p.gueltige(&[anker]).into_keys().collect())
        .unwrap_or_default();
    zustand
        .nah
        .lock()
        .await
        .as_ref()
        .map(|n| n.geraete())
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.fingerabdruck == anker || gueltig.contains(&d.fingerabdruck))
        .filter(|d| {
            !crate::nachrichten::direktbefehle::gesperrt(
                &zustand.gastgeber,
                personen_id,
                &d.fingerabdruck,
            )
        })
        .collect()
}

/// Die Bytes einer freigegebenen Datei oder eines Bilds (oder seines
/// Vorschaubilds), als Base64. Eigene kommen aus der eigenen Ablage; fremde
/// aus dem Projekt -- und liegen sie noch nicht hier, vom Geraet dessen, der
/// sie freigegeben hat, wenn es in der Naehe ist.
#[tauri::command]
pub async fn projekt_geteilter_inhalt(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
    id: String,
    vorschau: bool,
) -> Result<String, String> {
    use base64::Engine;
    use openany_nahbereich::Gastgeber;
    let (abdruck, groesse, von) = {
        let speicher = zustand.speicher.lock().await;
        if let Some(s) = speicher.projektsache(&projekt, &id).map_err(fehler)? {
            let feld = if vorschau { "vorschau" } else { "abdruck" };
            let a = s
                .felder
                .get(feld)
                .and_then(|v| v.as_str())
                .ok_or("There is no content for this.")?
                .to_string();
            let g = if vorschau {
                u64::MAX
            } else {
                s.zahl("groesse") as u64
            };
            (a, g, Some(s.text("von").to_string()))
        } else if let Some(d) = speicher.datei(&id).map_err(fehler)? {
            let a = if vorschau { d.vorschau } else { d.abdruck };
            (a.ok_or("There is no content for this.")?, d.groesse, None)
        } else {
            return Err("This does not exist here.".into());
        }
    };

    if !zustand.inhalte.hat(&abdruck) {
        let Some(von) = von else {
            // Eigenes, das hier nur „bei Bedarf" liegt: holen wie beim
            // eigenen Oeffnen (Server oder gepaartes Geraet).
            crate::dateien::dateibefehle::von_geraeten_holen(zustand.inner(), &abdruck, groesse)
                .await?;
            let bytes = zustand
                .inhalte
                .lesen(&abdruck, 0, usize::MAX)
                .map_err(fehler)?;
            return Ok(base64::engine::general_purpose::STANDARD.encode(bytes));
        };
        // Wer hat freigegeben, und welches seiner Geraete ist in der Naehe?
        let g = zustand.gastgeber.clone();
        let anker = {
            let speicher = zustand.speicher.lock().await;
            let (_, liste, _) = openany_nahbereich::projektnah::lesen(&speicher, &projekt)?;
            liste
                .mitglieder(&|id| g.person_von(id))
                .map_err(fehler)?
                .into_iter()
                .find(|m| m.personen_id == von)
                .map(|m| m.geraet)
                .ok_or("Whoever shared this is no longer a member.")?
        };
        let geraete = geraete_von(&zustand, &von, &anker).await;
        if geraete.is_empty() {
            return Err(
                "Not on this device yet -- the device that shared it is not nearby right now."
                    .into(),
            );
        }
        let ident = crate::nah::nahbefehle::geraet_identitaet(&zustand)?;
        let mut letzter = String::new();
        for d in geraete {
            match openany_nahbereich::anruf::projekt_inhalt_holen(
                &ident,
                &d.adresse,
                openany_nahbereich::DIENST_PORT,
                &d.fingerabdruck,
                &projekt,
                &abdruck,
                groesse,
                &zustand.inhalte,
            )
            .await
            {
                Ok(()) => break,
                Err(e) => letzter = e,
            }
        }
        if !zustand.inhalte.hat(&abdruck) {
            return Err(letzter);
        }
    }
    let bytes = zustand
        .inhalte
        .lesen(&abdruck, 0, usize::MAX)
        .map_err(fehler)?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}
