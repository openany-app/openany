//! Was nach dem Koppeln mitkommt: Zugänge, Kontakte und das Konto.

use super::*;

/// Nach einer Kopplung den Geheimnis-Stand des anderen Geraets holen und
/// hier ergaenzen (geheimnisse.rs) -- auf beiden Seiten, einmal je Kopplung.
///
/// Kennt das andere Geraet dieses noch nicht als gekoppelt (gleich nach dem
/// Koppeln moeglich), beim naechsten Blick noch einmal, solange die Kopplung
/// offen steht. Jeder andere Fehler -- etwa eine aeltere Fassung drueben ohne
/// diese Route -- zaehlt als „nichts uebernommen“: Die Kopplung selbst steht.
pub(super) async fn geheimnisse_tauschen(
    zustand: &Zustand,
    gefunden: &[openany_nahbereich::GeraetInDerNaehe],
) {
    let g = &zustand.gastgeber;
    for fp in frische_kopplungen(zustand) {
        let schon = g
            .uebernommen
            .lock()
            .map(|u| u.contains_key(&fp))
            .unwrap_or(true);
        let Some(ziel) = gefunden.iter().find(|x| x.fingerabdruck == fp) else {
            continue;
        };
        if schon {
            continue;
        }
        let Ok(ident) = ident_laden(zustand).await else {
            return;
        };
        let ergebnis =
            match geheimnisse_holen_und_aufnehmen(zustand, &ident, &ziel.adresse, &fp).await {
                Err(e) if e == openany_nahbereich::dienst::NICHT_GEKOPPELT => continue,
                e => e,
            };
        let uebernommen = ergebnis.unwrap_or_else(|e| {
            eprintln!("Geheimnisse von {fp}: {e}");
            Default::default()
        });
        if let Ok(mut u) = g.uebernommen.lock() {
            u.insert(fp, uebernommen);
        }
    }
}

/// Den Geheimnis-Stand eines gekoppelten Geräts holen und aufnehmen -- beim
/// Koppeln (K5) und bei jedem Abgleich danach (K6).
pub(super) async fn geheimnisse_holen_und_aufnehmen(
    zustand: &Zustand,
    ident: &openany_nahbereich::Identitaet,
    adresse: &str,
    fp: &str,
) -> Result<crate::konto::geheimnisse::Uebernommen, String> {
    let wert = openany_nahbereich::anruf::geheimnisse_holen(
        ident,
        adresse,
        openany_nahbereich::DIENST_PORT,
        fp,
    )
    .await?;
    let stand = serde_json::from_value::<crate::konto::geheimnisse::Stand>(wert)
        .map_err(|e| e.to_string())?;
    crate::nachrichten::nachrichtenbefehle::fremde_merken(
        &zustand.ordner,
        fp,
        stand.sitzungen.clone(),
    );
    crate::konto::geheimnisse::aufnehmen(zustand, &stand).await
}

/// Wie lange nach dem Koppeln Übernahme und Konto noch versucht werden --
/// auch wenn der Dialog längst zu ist.
pub(super) const FRISCH_FUER: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Frische Kopplungen: wann sie fertig wurden und ob ihr Dialog schon zu ist.
/// Getrennt vom Dialog, damit ein schnelles „Schließen“ nichts verhindert.
pub(super) static FRISCH: std::sync::Mutex<
    std::collections::BTreeMap<String, (std::time::Instant, bool)>,
> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Der Dialog einer fertigen Kopplung geht zu: Die Frist läuft weiter.
pub(super) fn frisch_geschlossen(fp: &str) {
    if let Ok(mut f) = FRISCH.lock() {
        f.entry(fp.to_string())
            .or_insert((std::time::Instant::now(), false))
            .1 = true;
    }
}

/// Die Geräte, mit denen dieses gerade frisch gekoppelt ist: jede fertige
/// Kopplung, solange ihr Dialog offen ist, und danach bis `FRISCH_FUER` um.
/// Eine neue Kopplung mit demselben Gerät holt alles noch einmal.
pub(super) fn frische_kopplungen(zustand: &Zustand) -> Vec<String> {
    let offen: Vec<String> = zustand
        .kopplungen
        .lock()
        .map(|mut k| k.alle())
        .unwrap_or_default()
        .into_iter()
        .filter(|a| a.schritt == openany_nahbereich::koppeln::Schritt::Fertig)
        .map(|a| a.fingerabdruck)
        .collect();
    let Ok(mut f) = FRISCH.lock() else {
        return offen;
    };
    let mut neu = Vec::new();
    for fp in &offen {
        let schon = f.get(fp).is_some_and(|(_, zu)| !zu);
        if !schon {
            f.insert(fp.clone(), (std::time::Instant::now(), false));
            neu.push(fp.clone());
        }
    }
    let mut alt = Vec::new();
    f.retain(|fp, (seit, zu)| {
        let bleibt = !*zu || seit.elapsed() < FRISCH_FUER;
        if !bleibt {
            alt.push(fp.clone());
        }
        bleibt
    });
    let frische: Vec<String> = f.keys().cloned().collect();
    drop(f);
    // Neu gekoppelt oder abgelaufen: Der Vermerk vom letzten Mal fällt weg.
    for fp in neu.iter().chain(&alt) {
        if let Ok(mut u) = zustand.gastgeber.uebernommen.lock() {
            u.remove(fp);
        }
        crate::konto::kontonah::vergessen(fp);
    }
    frische
}

/// Nach dem Koppeln: Hat dieses Gerät kein Konto und das andere eins, das
/// Konto über die Nähe holen (kontonah.rs, K5-6).
pub(super) async fn konto_versuchen(
    zustand: &Zustand,
    gefunden: &[openany_nahbereich::GeraetInDerNaehe],
) {
    let Some(geteilt) = GETEILT.get().cloned() else {
        return;
    };
    let fertige = frische_kopplungen(zustand);
    if fertige.is_empty() {
        return;
    }
    let Ok(ident) = ident_laden(zustand).await else {
        return;
    };
    for fp in fertige {
        if let Some(ziel) = gefunden.iter().find(|x| x.fingerabdruck == fp) {
            crate::konto::kontonah::versuchen(&geteilt, &ident, &ziel.adresse, &fp).await;
        }
    }
}
