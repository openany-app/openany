//! Projekte vor Ort fuer Geraete ihrer Mitglieder: Stand, Inhalte, Liste,
//! Chat und das Bearbeiten freigegebener Notizen (projektnah.rs, sperren.rs).

use super::*;

/// Der Stand eines lokalen Projekts, fuer ein Geraet eines Mitglieds
/// (projektnah.rs).
pub(super) async fn stand(
    anfrage: Request<Incoming>,
    anrufer: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(speicher) = gastgeber.speicher() else {
        return fehler(StatusCode::SERVICE_UNAVAILABLE, "No storage.");
    };
    let Some(frage) = lesen::<crate::projektnah::Frage>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let speicher = speicher.lock().await;
    match crate::projektnah::stand_bauen(&speicher, gastgeber, &frage.projekt, anrufer) {
        Ok(stand) => json(StatusCode::OK, &stand),
        Err(e) => fehler(StatusCode::FORBIDDEN, &e),
    }
}

/// Die Bytes einer freigegebenen Datei (oder ihres Vorschaubilds) --
/// nur fuer ein Mitglied, und nur aus einer EIGENEN geltenden
/// Freigabe dieses Geraets (projektnah.rs, `inhalt_erlaubt`).
pub(super) async fn inhalt(
    anfrage: Request<Incoming>,
    anrufer: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let q = |n| {
        crate::abgleich::abfrage(&anfrage, n)
            .unwrap_or_default()
            .to_string()
    };
    let (projekt, hash) = (q("projekt"), q("hash"));
    let von: u64 = q("von").parse().unwrap_or(0);
    let laenge = q("laenge")
        .parse()
        .unwrap_or(openany_sync::STUECK)
        .min(openany_sync::STUECK);
    let (Some(speicher), Some(inhalte)) = (gastgeber.speicher(), gastgeber.inhalte()) else {
        return fehler(
            StatusCode::SERVICE_UNAVAILABLE,
            "This device does not deliver content.",
        );
    };
    let erlaubt = {
        let speicher = speicher.lock().await;
        crate::projektnah::inhalt_erlaubt(&speicher, gastgeber, &projekt, anrufer, &hash)
    };
    let groesse = match erlaubt {
        Ok(Some(g)) => g,
        Ok(None) => return fehler(StatusCode::FORBIDDEN, "Not shared."),
        Err(e) => return fehler(StatusCode::FORBIDDEN, &e),
    };
    if !inhalte.hat(&hash) {
        // Liegt hier nur „bei Bedarf": im Hintergrund besorgen und
        // den Anrufer gleich noch einmal fragen lassen -- ein grosses
        // Original vom Server dauerte laenger, als eine Anfrage
        // warten darf.
        let Some(besorger) = gastgeber.besorger() else {
            return fehler(
                StatusCode::NOT_FOUND,
                "This content is not on the sharing device.",
            );
        };
        let h = hash.clone();
        tokio::spawn(async move {
            let _ = besorger.besorgen(h, groesse).await;
        });
        return Response::builder()
            .status(StatusCode::SERVICE_UNAVAILABLE)
            .header("content-type", "application/json")
            .header("retry-after", "3")
            .body(Full::new(Bytes::from(
                serde_json::to_vec(&serde_json::json!({
                    "message": "The original is being fetched onto the sharing device right now.",
                }))
                .unwrap_or_default(),
            )))
            .unwrap_or_default();
    }
    match inhalte.lesen(&hash, von, laenge as usize) {
        Ok(b) => Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "application/octet-stream")
            .body(Full::new(Bytes::from(b)))
            .unwrap_or_default(),
        Err(e) => fehler(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// Eine fortgesetzte Mitgliederliste annehmen -- etwa ein Austritt,
/// den ein Mitglied vor Ort herueberschickt, bevor es geht.
pub(super) async fn liste(
    anfrage: Request<Incoming>,
    anrufer: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(speicher) = gastgeber.speicher() else {
        return fehler(StatusCode::SERVICE_UNAVAILABLE, "No storage.");
    };
    let Some(liste) = lesen::<crate::Mitgliederliste>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let ergebnis = {
        let speicher = speicher.lock().await;
        crate::projektnah::liste_annehmen(
            &speicher,
            gastgeber,
            &liste.projekt.clone(),
            anrufer,
            &liste,
        )
    };
    match ergebnis {
        Ok(()) => {
            gastgeber.projekt_aufgenommen();
            json(StatusCode::OK, &serde_json::json!({}))
        }
        Err(e) => fehler(StatusCode::FORBIDDEN, &e),
    }
}

/// Chat-Nachrichten, die ein Mitglied vor Ort gerade geschrieben hat.
pub(super) async fn chat(
    anfrage: Request<Incoming>,
    anrufer: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let Some(speicher) = gastgeber.speicher() else {
        return fehler(StatusCode::SERVICE_UNAVAILABLE, "No storage.");
    };
    let Some(post) = lesen::<ChatPost>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let ergebnis = {
        let speicher = speicher.lock().await;
        match crate::projektnah::ist_mitgliedsgeraet(&speicher, gastgeber, &post.projekt, anrufer) {
            Ok(true) => crate::projektnah::chat_aufnehmen(
                &speicher,
                gastgeber,
                &post.projekt,
                &post.nachrichten,
            )
            .and_then(|n| {
                Ok(n + crate::projektnah::aktionen_aufnehmen(
                    &speicher,
                    gastgeber,
                    &post.projekt,
                    &post.aktionen,
                )?)
            }),
            Ok(false) => Err("Not a member of this project.".to_string()),
            Err(e) => Err(e),
        }
    };
    match ergebnis {
        Ok(neu) => {
            if neu > 0 {
                gastgeber.chat_angekommen();
            }
            json(StatusCode::OK, &serde_json::json!({ "neu": neu }))
        }
        Err(e) => fehler(StatusCode::FORBIDDEN, &e),
    }
}

/// Eine freigegebene Notiz sperren, speichern oder loslassen -- auf dem
/// Geraet, das sie fuehrt (sperren.rs).
pub(super) async fn notiz_bearbeiten(
    pfad: &str,
    anfrage: Request<Incoming>,
    anrufer: &str,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    let (Some(speicher), Some(sperren)) = (gastgeber.speicher(), gastgeber.sperren()) else {
        return fehler(
            StatusCode::SERVICE_UNAVAILABLE,
            "Nothing is being edited here.",
        );
    };
    let Some(post) = lesen::<NotizPost>(anfrage).await else {
        return fehler(StatusCode::BAD_REQUEST, "unlesbar");
    };
    let speicher = speicher.lock().await;
    let (wer, mut notiz) = match crate::projektnah::bearbeitbare_notiz(
        &speicher,
        gastgeber,
        &post.projekt,
        anrufer,
        &post.notiz,
    ) {
        Ok(v) => v,
        Err(e) => return fehler(StatusCode::FORBIDDEN, &e),
    };
    let halter = crate::sperren::Halter {
        personen_id: wer.personen_id.clone(),
        name: wer.name.clone(),
        geraet: anrufer.to_string(),
    };
    let Ok(mut s) = sperren.lock() else {
        return fehler(StatusCode::INTERNAL_SERVER_ERROR, "Locks cannot be read.");
    };
    // Schreiben schon welche gemeinsam (neue App), bekommt eine alte App
    // keine Sperre -- sonst gaebe es doch zwei Fassungen.
    if pfad == "/openany/v1/projekt/notiz/sperren"
        && gastgeber
            .sitzungen()
            .and_then(|g| g.lock().ok().map(|mut g| g.laeuft(&notiz.zk_id)))
            .unwrap_or(false)
    {
        return fehler(
            StatusCode::CONFLICT,
            "This note is being edited together right now -- please update the app.",
        );
    }
    match pfad {
        "/openany/v1/projekt/notiz/sperren" => match s.nehmen(&notiz.zk_id, halter) {
            Ok(()) => json(
                StatusCode::OK,
                &NotizInhalt {
                    titel: notiz.titel,
                    inhalt: notiz.inhalt,
                    geaendert_at: notiz.geaendert_at,
                },
            ),
            Err(h) => fehler(
                StatusCode::CONFLICT,
                &format!(
                    "{} is editing this note right now.",
                    if h.name.is_empty() { "Jemand" } else { &h.name }
                ),
            ),
        },
        "/openany/v1/projekt/notiz/speichern" => {
            if !s.haelt(&notiz.zk_id, &halter) {
                return fehler(
                    StatusCode::CONFLICT,
                    "The lock has expired -- please open it for editing again.",
                );
            }
            let _ = s.nehmen(&notiz.zk_id, halter);
            drop(s);
            if let Some(t) = post.titel {
                notiz.titel = t;
            }
            if let Some(i) = post.inhalt {
                notiz.inhalt = i;
            }
            notiz.geaendert_at = String::new();
            // Gemerkt: Die Notiz gehoert der Person dieses Geraets und reist
            // zu ihren anderen Geraeten und ihrem Server wie jede eigene.
            match speicher.notiz_schreiben(&notiz, openany_store::Protokoll::Merken) {
                Ok(()) => {
                    gastgeber.angenommen();
                    json(StatusCode::OK, &serde_json::json!({}))
                }
                Err(e) => fehler(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
            }
        }
        _ => {
            s.loslassen(&notiz.zk_id, &halter);
            json(StatusCode::OK, &serde_json::json!({}))
        }
    }
}
