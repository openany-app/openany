//! Koppeln: Anfrage, Stand, Beweis, Abbruch (koppeln.rs).

use super::*;

/// Ein anderes Geraet moechte koppeln.
pub(super) async fn anfragen(
    anfrage: Request<Incoming>,
    anrufer: &str,
    kopplungen: &GemeinsameKopplungen,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(a) = lesen::<koppeln::Anfrage>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let eingang = kopplungen
        .lock()
        .map_err(|_| koppeln::grund::ABGELAUFEN)
        .and_then(|mut k| k.eingang(anrufer, &a));
    match eingang {
        Ok(()) => {
            gastgeber.angenommen();
            json(
                StatusCode::OK,
                &koppeln::Antwort {
                    name: gastgeber.mein_name(),
                },
            )
        }
        Err(g) if g == koppeln::grund::GESPERRT => fehler(StatusCode::TOO_MANY_REQUESTS, g),
        Err(g) => fehler(StatusCode::BAD_REQUEST, g),
    }
}

/// Wie weit die Kopplung mit dem Anrufer hier ist.
pub(super) fn stand(anrufer: &str, kopplungen: &GemeinsameKopplungen) -> Antwort {
    let stand = kopplungen
        .lock()
        .map(|mut k| k.stand(anrufer))
        .unwrap_or_default();
    json(StatusCode::OK, &stand)
}

/// Der Beweis, dass drueben die richtigen Ziffern eingetippt wurden. Stimmt
/// er, sind die Geraete gekoppelt.
pub(super) async fn beweis(
    anfrage: Request<Incoming>,
    anrufer: &str,
    kopplungen: &GemeinsameKopplungen,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(b) = lesen::<koppeln::Beweis>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let geprueft = kopplungen
        .lock()
        .map_err(|_| koppeln::grund::ABGELAUFEN)
        .and_then(|mut k| k.beweis_pruefen(anrufer, &b));
    gastgeber.angenommen();
    match geprueft {
        Ok(name) => {
            gastgeber.gepaart(anrufer, &name);
            json(StatusCode::OK, &serde_json::json!({}))
        }
        Err(g) => {
            if g == koppeln::grund::FREMDES_KONTO {
                gastgeber.fremdes_geraet(anrufer);
            }
            fehler(StatusCode::FORBIDDEN, g)
        }
    }
}

/// Drueben wurde abgebrochen.
pub(super) fn abbrechen(
    anrufer: &str,
    kopplungen: &GemeinsameKopplungen,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    if let Ok(mut k) = kopplungen.lock() {
        k.abbruch_von_drueben(anrufer);
    }
    gastgeber.angenommen();
    json(StatusCode::OK, &serde_json::json!({}))
}
