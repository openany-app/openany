//! Der laufende Abgleich mit den Homeservern.

use super::*;

/// Die Abgleiche starten, fuer jedes Konto, dessen nicht schon laeuft. Beim
/// Start des Programms.
pub async fn starten(app: tauri::AppHandle, zustand: Arc<Zustand>) {
    let _ = APP.set(app.clone());
    for s in sitzungen(&zustand) {
        starten_eines(app.clone(), zustand.clone(), s).await;
    }
    // Mitgereiste Zugänge, die sich noch nicht angemeldet haben (K5-4).
    wartende_anmelden(app, zustand).await;
}

pub(super) async fn starten_eines(app: tauri::AppHandle, zustand: Arc<Zustand>, sitzung: Sitzung) {
    let mut laeufe = zustand.matrix.lock().await;
    if laeufe.get(&sitzung.mxid).is_some_and(Lauf::laeuft) {
        return;
    }

    let client = match matrix::wiederaufnehmen(
        wiederaufnahme(&sitzung),
        &speicherordner(&zustand, &sitzung),
        &sitzung.passphrase,
    )
    .await
    {
        Ok(c) => c,
        Err(e) => {
            zustand
                .matrix_fehler
                .lock()
                .await
                .insert(sitzung.mxid.clone(), format!("{e:#}"));
            return;
        }
    };

    let aufgabe = tauri::async_runtime::spawn(schleife(
        app,
        zustand.clone(),
        client.clone(),
        sitzung.mxid.clone(),
    ));
    laeufe.insert(sitzung.mxid, Lauf { client, aufgabe });
}

/// Gleicht ab, bis es bricht -- und versucht es dann wieder, mit wachsender
/// Pause (15 s bis 2 min). Dieselbe Regel wie im Sidecar: Ein Abgleich, der
/// einmal abreisst und nie wiederkommt, sieht aus wie einer, dem niemand
/// schreibt.
///
/// **Die Pause faellt nach einer geglueckten Runde auf 15 s zurueck.** Sie
/// wuchs sonst mit jedem Abriss weiter, auch ueber Stunden hinweg mit Netz
/// dazwischen -- denn zurueckgesetzt wurde sie nur bei `Ok`, und das kommt
/// nie. Nach einem Tag im Zug wartete die App zwei Minuten, bevor sie eine
/// Nachricht holte, die laengst da war.
pub(super) async fn schleife(
    app: tauri::AppHandle,
    zustand: Arc<Zustand>,
    client: matrix::Client,
    mxid: String,
) {
    let anfangs = std::time::Duration::from_secs(15);
    let hoechstens = std::time::Duration::from_secs(120);
    let mut warten = anfangs;

    loop {
        let app_h = app.clone();
        let zustand_h = zustand.clone();
        let mxid_h = mxid.clone();

        let app_r = app.clone();
        let zustand_r = zustand.clone();
        let mxid_r = mxid.clone();
        // Wurde ueberhaupt eine Runde fertig? Nur dann war die Leitung da.
        let lief = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let lief_r = lief.clone();

        let ergebnis = matrix::abgleichen(
            &client,
            move |eingang| {
                let app = app_h.clone();
                let zustand = zustand_h.clone();
                let mxid = mxid_h.clone();
                async move {
                    // Weder Text noch Anhang -- dafuer hat openany keine Zeile.
                    if !eingang.hat_inhalt() {
                        return;
                    }
                    let neu = zustand
                        .speicher
                        .lock()
                        .await
                        .nachricht_ablegen(&aus_eingang(eingang, &mxid))
                        .unwrap_or(false);
                    if neu {
                        melden(&app);
                    }
                }
            },
            // JEDE GEGLUECKTE RUNDE LOESCHT DIE STOERUNG -- nicht erst ein
            // `Ok` von `abgleichen`, denn das gibt ein laufender Abgleich nie.
            // Sonst bliebe nach einer Minute ohne Netz die Warnung stehen.
            move || {
                let app = app_r.clone();
                let zustand = zustand_r.clone();
                let lief = lief_r.clone();
                let mxid = mxid_r.clone();
                async move {
                    lief.store(true, std::sync::atomic::Ordering::Relaxed);
                    let mut fehler = zustand.matrix_fehler.lock().await;
                    if fehler.remove(&mxid).is_some() {
                        drop(fehler);
                        melden(&app);
                    }
                }
            },
        )
        .await;

        if lief.load(std::sync::atomic::Ordering::Relaxed) {
            warten = anfangs;
        }

        match ergebnis {
            Ok(()) => warten = anfangs,
            Err(e) => {
                zustand
                    .matrix_fehler
                    .lock()
                    .await
                    .insert(mxid.clone(), kurzgefasst(&format!("{e:#}")));
                melden(&app);
                tokio::time::sleep(warten).await;
                warten = (warten * 2).min(hoechstens);
                continue;
            }
        }
        zustand.matrix_fehler.lock().await.remove(&mxid);
    }
}

/// Was von einem abgerissenen Abgleich in der Oberflaeche stehen soll.
///
/// **Warum nicht `{e:#}`.** Bricht der Abgleich, weil das Geraet gerade kein
/// Netz hat, haengt das SDK die ganze Sync-Adresse an -- samt `since`-Marke,
/// hundert Zeichen ohne Leerraum. Das half niemandem und sprengte die Zeile.
/// Ein Netzproblem ist ausserdem kein Fehler, den jemand beheben soll: Der
/// naechste Versuch laeuft von selbst.
pub(super) fn kurzgefasst(voll: &str) -> String {
    let klein = voll.to_lowercase();
    let netz = [
        "dns error",
        "error sending request",
        "connect",
        "timed out",
        "os error",
    ];

    if netz.iter().any(|w| klein.contains(w)) {
        "No connection to the homeserver -- openany keeps trying.".into()
    } else {
        voll.to_string()
    }
}

/// Eine Zeile aus einem Ereignis. **Das eigene Echo wird hier erkannt**, an
/// der Kennung -- der Sidecar ueberlaesst das Laravel, die App hat niemanden,
/// dem sie es ueberlassen koennte.
pub(super) fn aus_eingang(e: matrix::Eingang, mxid: &str) -> Nachricht {
    let konto = mxid.to_string();
    let von_mir = e.absender.eq_ignore_ascii_case(mxid);
    let gegenueber = if von_mir {
        e.gegenueber
    } else {
        Some(e.absender.clone())
    };
    let zeit = chrono::DateTime::from_timestamp_millis(e.zeit_ms as i64)
        .unwrap_or_else(chrono::Utc::now)
        .to_rfc3339();
    let anhang = e.anhang.and_then(|a| {
        serde_json::to_string(&AnhangGespeichert {
            name: a.name,
            mime: a.mime,
            groesse: a.groesse,
            abdruck: None,
            quelle: Some(a.quelle),
        })
        .ok()
    });

    Nachricht {
        konto,
        event_id: e.event_id,
        raum: e.raum,
        gegenueber,
        absender: e.absender,
        von_mir,
        text: e.text,
        zeit,
        // Die eigenen sind gelesen -- auch die von einem anderen Geraet.
        gelesen_at: von_mir.then(|| chrono::Utc::now().to_rfc3339()),
        anhang,
    }
}

/// Dem offenen Fenster sagen, dass etwas kam. Ohne Berechtigung: Ein
/// Ereignis ueber `eval` braucht keine, ein `listen` in der Oberflaeche
/// schon -- und eine fehlende Berechtigung schweigt.
pub(crate) fn melden(app: &tauri::AppHandle) {
    if let Some(fenster) = app.get_webview_window("main") {
        let _ = fenster.eval("window.dispatchEvent(new Event('openany-nachrichten'))");
    }
}
