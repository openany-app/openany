//! Was nur gekoppelte Geraete holen: Person, Geheimnisse, Konto.

use super::*;

/// Die Person austauschen (person.rs) -- nur mit eigenen, gepaarten
/// Geraeten. Andere Menschen bekommen sie spaeter mit der Einladung.
pub(super) async fn person(
    anfrage: Request<Incoming>,
    anrufer: &str,
    ident: &Identitaet,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(fremde) = lesen::<crate::Person>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let Some(mut eigene) = gastgeber.person() else {
        return fehler(StatusCode::SERVICE_UNAVAILABLE, "No person yet.");
    };
    let konto = gastgeber.konto();
    match crate::person::aufnehmen(ident, &mut eigene, &fremde, anrufer, konto.as_deref()) {
        Ok(()) => {
            gastgeber.person_merken(eigene.clone());
            json(StatusCode::OK, &crate::Person { konto, ..eigene })
        }
        // Eine Person, ein Konto (person.rs): das andere Geraet gehoert
        // nicht hierher.
        Err(crate::PersonFehler::FremdesKonto) => {
            gastgeber.fremdes_geraet(anrufer);
            fehler(StatusCode::FORBIDDEN, koppeln::grund::FREMDES_KONTO)
        }
        Err(e) => fehler(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// Der Geheimnis-Stand -- NUR fuer ein gekoppeltes Geraet. Die
/// Verbindung ist TLS mit festgenageltem Zertifikat, `anrufer` also
/// bewiesen.
pub(super) fn geheimnisse(gastgeber: &dyn Gastgeber) -> Antwort {
    match gastgeber.geheimnisse() {
        Some(stand) => json(StatusCode::OK, &stand),
        None => fehler(StatusCode::NOT_FOUND, "No secrets here."),
    }
}

/// Das Konto -- NUR fuer ein gekoppeltes Geraet (K5-6): sein Name, und
/// die Freischaltung mit Ziffern, die es nicht anzeigen muss.
pub(super) fn name(gastgeber: &dyn Gastgeber) -> Antwort {
    match gastgeber.kontoname() {
        Some(name) => json(StatusCode::OK, &Kontoname { name }),
        None => fehler(StatusCode::NOT_FOUND, "No account here."),
    }
}

/// Den Anrufer fuer das eigene Konto freischalten.
pub(super) async fn freischalten(
    anfrage: Request<Incoming>,
    anrufer: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(wunsch) = lesen::<Freischaltwunsch>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    if gastgeber.freischalten(anrufer, wunsch) {
        json(StatusCode::ACCEPTED, &serde_json::json!({ "ok": true }))
    } else {
        fehler(StatusCode::NOT_FOUND, "No account here.")
    }
}
