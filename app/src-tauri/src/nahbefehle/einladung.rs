//! Einladen vor Ort: in ein lokales Projekt oder als Kontakt.

use super::*;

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
pub(super) async fn einladung_abschliessen(zustand: &Zustand, fp: &str) -> Result<bool, String> {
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
    // Bestaetigt ist genau dieses Geraet -- dazu, wofuer es buergt.
    g.person_fremd_merken(person_b.nur_gueltige(&[fp]));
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
