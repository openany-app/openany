//! Koppeln mit 6 Ziffern.

use super::*;

/// Mit einem gefundenen Geraet koppeln (docs/plan-koppeln.md, K4): Dieses
/// Geraet zeigt die Ziffern, das andere tippt sie ein. Fehler sind
/// Kennungen aus `koppeln::grund`, `NICHT_BESTAETIGT` oder Netzfehler.
///
/// VORHER BESTÄTIGEN (K3), auf beiden Seiten: Sonst koppelte, wer sich ein
/// entsperrtes Telefon leiht, es hier mit seinem eigenen Gerät.
#[tauri::command]
pub async fn nah_koppeln(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
    abfrage: geraetebestaetigung::Abfrage,
) -> Result<geraetebestaetigung::Ergebnis, String> {
    use openany_nahbereich::Gastgeber;
    let ident = ident_laden(&zustand).await?;
    let adresse = adresse_von(&zustand, &fingerabdruck).await?;
    let ergebnis = geraetebestaetigung::bestaetigen(&app, &abfrage).await?;
    openany_nahbereich::anruf::koppeln_anfragen(
        &ident,
        &zustand.kopplungen,
        &adresse,
        openany_nahbereich::DIENST_PORT,
        &fingerabdruck,
        &zustand.gastgeber.mein_name(),
    )
    .await?;
    Ok(ergebnis)
}

/// Das eigene Kontosiegel fuer den Dienst bereitlegen (`Gastgeber::konto`).
/// Bei jedem Blick der Oberflaeche: Nach dem Freischalten oder Abmelden
/// stimmt es so nach drei Sekunden.
///
/// Entschluesselt wird nur, wenn sich der Kontoschluessel geaendert hat: Unter
/// Android geht das jedes Mal durch den gesicherten Bereich des Geraets.
pub(super) fn konto_auffrischen(zustand: &Zustand) {
    let g = &zustand.gastgeber;
    // Vor dem Lesen: Wird er waehrenddessen ersetzt, faellt es beim naechsten
    // Blick auf.
    let stempel = crate::nachrichten::direktpost::konto_stempel(zustand);
    let Ok(mut gelesen) = g.konto_stempel.lock() else {
        return;
    };
    if stempel.is_some() && *gelesen == stempel {
        return;
    }
    let schluessel = crate::nachrichten::direktpost::konto(zustand);
    // Laesst er sich gerade nicht lesen, beim naechsten Blick noch einmal.
    *gelesen = stempel.filter(|_| schluessel.as_ref().is_some_and(|k| k.siegel().is_some()));
    let siegel = openany_konto::vertrautes_siegel(zustand, schluessel.as_ref());
    if let Ok(mut k) = g.konto.lock() {
        *k = siegel;
    }
}

/// Die Ziffern, die das andere Geraet zeigt, hier eingetippt. Ob sie
/// passen, zeigt sich, wenn das andere Geraet nachsieht -- die Kopplung
/// steht dann auf `fertig` oder `falsch`.
///
/// Vorher bestätigen (K3) -- aber erst, wenn es etwas zu bestätigen gibt:
/// nicht bei verschriebenen Ziffern und nicht für eine Kopplung, die
/// schon abgelaufen ist.
#[tauri::command]
pub async fn nah_koppeln_eintippen(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
    ziffern: String,
    abfrage: geraetebestaetigung::Abfrage,
) -> Result<geraetebestaetigung::Ergebnis, String> {
    use openany_nahbereich::koppeln::{grund, Rolle, Schritt};
    use openany_nahbereich::Gastgeber;
    if !sechs_ziffern(&ziffern) {
        return Err(grund::ZIFFERN.into());
    }
    let wartet = zustand.kopplungen.lock().is_ok_and(|mut k| {
        k.alle().into_iter().any(|o| {
            o.fingerabdruck == fingerabdruck
                && o.rolle == Rolle::Tippt
                && o.schritt == Schritt::Wartet
        })
    });
    if !wartet {
        return Err(grund::ABGELAUFEN.into());
    }
    let ergebnis = geraetebestaetigung::bestaetigen(&app, &abfrage).await?;
    let ident = ident_laden(&zustand).await?;
    konto_auffrischen(&zustand);
    let konto = zustand.gastgeber.konto();
    zustand
        .kopplungen
        .lock()
        .map_err(|_| openany_nahbereich::koppeln::grund::ABGELAUFEN.to_string())?
        .eintippen(
            &ident.fingerabdruck,
            &fingerabdruck,
            &ziffern,
            konto.as_deref(),
        )
        .map_err(str::to_string)?;
    Ok(ergebnis)
}

/// Grob wie `koppeln::ziffern_lesen`: sechs Ziffern, Leerzeichen und
/// Striche dazwischen. Genau prüft danach die Kopplung selbst.
pub(super) fn sechs_ziffern(eingabe: &str) -> bool {
    eingabe
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '\u{a0}'))
        && eingabe.chars().filter(char::is_ascii_digit).count() == 6
}

/// Abbrechen, ablehnen oder ein Ergebnis schliessen. Wartet die zeigende
/// Seite noch, erfaehrt das andere Geraet davon.
#[tauri::command]
pub async fn nah_koppeln_schliessen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<(), String> {
    use openany_nahbereich::koppeln::{Rolle, Schritt};
    let offen = zustand.kopplungen.lock().ok().and_then(|mut k| {
        k.alle()
            .into_iter()
            .find(|o| o.fingerabdruck == fingerabdruck)
    });
    if offen.as_ref().is_some_and(|o| o.schritt == Schritt::Fertig) {
        frisch_geschlossen(&fingerabdruck);
    }
    if let Some(o) = offen.filter(|o| o.rolle == Rolle::Zeigt && o.schritt == Schritt::Wartet) {
        if let (Ok(ident), Ok(adresse)) = (
            ident_laden(&zustand).await,
            adresse_von(&zustand, &o.fingerabdruck).await,
        ) {
            openany_nahbereich::anruf::koppeln_abbrechen(
                &ident,
                &zustand.kopplungen,
                &adresse,
                openany_nahbereich::DIENST_PORT,
                &fingerabdruck,
            )
            .await;
            return Ok(());
        }
    }
    if let Ok(mut k) = zustand.kopplungen.lock() {
        k.entfernen(&fingerabdruck);
    }
    Ok(())
}
