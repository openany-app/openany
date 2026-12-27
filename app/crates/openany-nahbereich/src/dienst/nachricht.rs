//! Direktnachrichten vor Ort (direkt.rs).

use super::*;

/// Wer bin ich? Fuer jedes Geraet -- wer schreiben will, muss wissen,
/// an wen (direkt.rs).
pub(super) fn wer(gastgeber: &dyn Gastgeber) -> Antwort {
    match gastgeber.person() {
        Some(p) => json(
            StatusCode::OK,
            &crate::direkt::Wer {
                personen_id: p.personen_id,
                name: p.name,
            },
        ),
        None => fehler(StatusCode::SERVICE_UNAVAILABLE, "No person yet."),
    }
}

/// Eine Direktnachricht -- von jedem Geraet, aber nur echt und nur von
/// dem, das sie unterschrieben hat.
pub(super) async fn annehmen(
    anfrage: Request<Incoming>,
    anrufer: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(n) = lesen::<crate::direkt::DirektNachricht>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    if !n.echt_von(anrufer) {
        return fehler(StatusCode::FORBIDDEN, "Not genuine.");
    }
    // Der Grund geht als Kennung mit (`direkt::grund`), damit der
    // Absender „nicht zugestellt" in seiner Sprache sagen kann.
    if let Err(kennung) = gastgeber.direkt_annehmen(&n, anrufer) {
        return json(
            StatusCode::FORBIDDEN,
            &serde_json::json!({
                "message": crate::direkt::ablehnung_text(&kennung),
                "grund": kennung,
            }),
        );
    }
    let Some(speicher) = gastgeber.speicher() else {
        return fehler(StatusCode::SERVICE_UNAVAILABLE, "No storage.");
    };
    let abgelegt = crate::direkt::ablegen(&*speicher.lock().await, &n, false);
    match abgelegt {
        Ok(()) => {
            gastgeber.direkt_angekommen();
            json(StatusCode::OK, &serde_json::json!({}))
        }
        Err(e) => fehler(StatusCode::INTERNAL_SERVER_ERROR, &e),
    }
}
