//! Einladungen vor Ort (einladen.rs): in ein Projekt oder als Kontakt.

use super::*;

/// Eine Einladung kommt an; der eigene Zufall geht zurueck.
pub(super) async fn anfragen(
    anfrage: Request<Incoming>,
    anrufer: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let (Some(einladungen), Some(_)) = (gastgeber.einladungen(), gastgeber.person()) else {
        return fehler(
            StatusCode::SERVICE_UNAVAILABLE,
            "This device does not accept invitations.",
        );
    };
    let Some(a) = lesen::<crate::einladen::Leitung>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let zufall = uuid::Uuid::new_v4().simple().to_string();
    if let Ok(mut e) = einladungen.lock() {
        e.eingang(anrufer, &a.geraet, &a, &zufall);
    }
    json(
        StatusCode::OK,
        &crate::einladen::Antwort {
            geraet: gastgeber.mein_name(),
            zufall,
        },
    )
}

/// Der Zufall der Gegenseite, passend zu ihrer Festlegung.
pub(super) async fn aufdecken(
    anfrage: Request<Incoming>,
    anrufer: &str,
    ich: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(a) = lesen::<crate::einladen::Aufdecken>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let passt = gastgeber
        .einladungen()
        .and_then(|e| Some(e.lock().ok()?.aufdecken(anrufer, ich, &a.zufall)))
        .unwrap_or(false);
    if !passt {
        return fehler(StatusCode::FORBIDDEN, "The commitment does not match.");
    }
    json(StatusCode::OK, &serde_json::json!({}))
}

/// Ist die Einladung hier bestaetigt? Dann reist die eigene Person mit.
pub(super) fn stand(anrufer: &str, gastgeber: &dyn Gastgeber) -> Antwort {
    let bestaetigt = gastgeber
        .einladungen()
        .and_then(|e| e.lock().ok()?.get(anrufer).map(|o| o.hier_bestaetigt))
        .unwrap_or(false);
    json(
        StatusCode::OK,
        &crate::einladen::Stand {
            bestaetigt,
            person: if bestaetigt { gastgeber.person() } else { None },
        },
    )
}

/// Die Einladung zurueckziehen.
pub(super) fn abbrechen(anrufer: &str, gastgeber: &dyn Gastgeber) -> Antwort {
    if let Some(e) = gastgeber.einladungen() {
        if let Ok(mut e) = e.lock() {
            e.entfernen(anrufer);
        }
    }
    json(StatusCode::OK, &serde_json::json!({}))
}

/// B nimmt einen Kontakt auf: nur zu einer hier bestaetigten
/// Kontakt-Einladung von genau diesem Geraet, und nur, wenn die Person sich
/// mit diesem Geraet vorstellt.
pub(super) async fn kontakt_aufnehmen(
    anfrage: Request<Incoming>,
    anrufer: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(einladungen) = gastgeber.einladungen() else {
        return fehler(
            StatusCode::SERVICE_UNAVAILABLE,
            "This device does not accept invitations.",
        );
    };
    let Some(person) = lesen::<crate::Person>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let Some(offen) = einladungen
        .lock()
        .ok()
        .and_then(|mut e| e.get(anrufer).cloned())
    else {
        return fehler(StatusCode::NOT_FOUND, "No open invitation.");
    };
    if offen.projekt != crate::einladen::KONTAKT
        || offen.rolle != crate::paaren::Rolle::Gefragt
        || !offen.hier_bestaetigt
    {
        return fehler(StatusCode::FORBIDDEN, "not confirmed here");
    }
    if !person.gueltige(&[anrufer]).contains_key(anrufer) {
        return fehler(
            StatusCode::FORBIDDEN,
            "The other device does not introduce itself.",
        );
    }
    gastgeber.kontakt_bestaetigt(person, anrufer);
    if let Ok(mut e) = einladungen.lock() {
        e.entfernen(anrufer);
    }
    json(StatusCode::OK, &serde_json::json!({}))
}

/// B nimmt ein Projekt auf, in das A eingeladen hat -- erst nach eigener
/// Pruefung (einladen.rs, `aufnahme_pruefen`).
pub(super) async fn aufnahme(
    anfrage: Request<Incoming>,
    anrufer: &str,
    ich: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let (Some(einladungen), Some(person), Some(speicher)) = (
        gastgeber.einladungen(),
        gastgeber.person(),
        gastgeber.speicher(),
    ) else {
        return fehler(
            StatusCode::SERVICE_UNAVAILABLE,
            "This device does not accept invitations.",
        );
    };
    let Some(aufnahme) = lesen::<crate::einladen::Aufnahme>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let Some(offen) = einladungen
        .lock()
        .ok()
        .and_then(|mut e| e.get(anrufer).cloned())
    else {
        return fehler(StatusCode::NOT_FOUND, "No open invitation.");
    };
    let mitglieder = match crate::einladen::aufnahme_pruefen(&aufnahme, &offen, &person, ich) {
        Ok(m) => m,
        Err(e) => return fehler(StatusCode::FORBIDDEN, &e.to_string()),
    };
    let Ok(liste) = serde_json::to_string(&aufnahme.mitgliederliste) else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let projekt = openany_store::Projekt {
        uuid: aufnahme.mitgliederliste.projekt.clone(),
        name: aufnahme.projekt_name.clone(),
        rolle: crate::mitglieder::MITGLIED.into(),
        geaendert_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        mitgliederliste: None,
        auf_server: false,
    };
    if let Err(e) = speicher
        .lock()
        .await
        .projekt_lokal_schreiben(&projekt, &liste)
    {
        return fehler(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
    }
    // Nur die Geraete, die von ihrem Anker in der Liste aus tragen.
    if let Some(m) = mitglieder
        .iter()
        .find(|m| m.personen_id == aufnahme.eigentuemer.personen_id)
    {
        gastgeber.person_fremd_merken(aufnahme.eigentuemer.nur_gueltige(&[&m.geraet]));
    }
    if let Ok(mut e) = einladungen.lock() {
        e.entfernen(anrufer);
    }
    gastgeber.projekt_aufgenommen();
    json(StatusCode::OK, &serde_json::json!({}))
}
