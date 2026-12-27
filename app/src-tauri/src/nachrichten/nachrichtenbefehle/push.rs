//! Matrix für den Wachdienst: Push eintragen und beim Wecken nachsehen.

use super::*;

/// Die App-Kennung beim Homeserver. Zusammen mit dem `pushkey` bestimmt sie
/// das Push-Ziel -- ein zweites Eintragen ersetzt das erste.
pub(super) const PUSH_APP_ID: &str = "de.openany.app";

/// Ein Client fuer einen kurzen Gang -- **der laufende, wenn es einen gibt.**
///
/// Zwei Clients auf demselben verschluesselten Speicher gleichzeitig waeren
/// zwei Schreiber auf einer SQLite-Datei samt Krypto-Zustand: im besten
/// Fall eine Sperre, im schlechtesten ein Schluessel, der doppelt verbraucht
/// wird. Laeuft der Abgleich der App, nimmt der Wachdienst dessen Client.
/// Laeuft keiner, haelt er die Sperre `zustand.matrix`, solange er arbeitet
/// -- ein `starten` der App wartet dann, statt daneben einen zu bauen.
pub(super) async fn mit_client<T, F, Fut>(zustand: &Arc<Zustand>, mxid: &str, f: F) -> Option<T>
where
    F: FnOnce(matrix::Client, String, bool) -> Fut,
    Fut: std::future::Future<Output = Option<T>>,
{
    // EIN GANG DARF DIE SPERRE NICHT FÜR IMMER HALTEN. Reißt mittendrin das
    // Netz ab (WLAN-Wechsel), wartete ein Abgleich oder ein Download ohne
    // Ende -- und mit ihm alles, was die Sperre braucht. Nach
    // 90 Sekunden wird aufgegeben; der nächste Anlauf kommt von selbst.
    const HOECHSTENS: std::time::Duration = std::time::Duration::from_secs(90);

    let sitzung = sitzung(zustand, mxid)?;
    let laeufe = zustand.matrix.lock().await;
    if let Some(l) = laeufe.get(mxid).filter(|l| l.laeuft()) {
        let client = l.client.clone();
        drop(laeufe);
        return tokio::time::timeout(HOECHSTENS, f(client, sitzung.mxid, true))
            .await
            .ok()
            .flatten();
    }
    let client = matrix::wiederaufnehmen(
        wiederaufnahme(&sitzung),
        &speicherordner(zustand, &sitzung),
        &sitzung.passphrase,
    )
    .await
    .ok()?;
    let ergebnis = tokio::time::timeout(HOECHSTENS, f(client, sitzung.mxid.clone(), false))
        .await
        .ok()
        .flatten();
    drop(laeufe);
    ergebnis
}

/// ntfy als Push-Ziel beim Homeserver eintragen (oder austragen) -- fuer
/// jedes Konto. `None`, wenn keines verbunden ist; ein Fehler nennt die
/// Konten, bei denen es nicht ging.
pub(crate) async fn weckruf(
    zustand: &Arc<Zustand>,
    pushkey: &str,
    gateway: &str,
    geraetename: &str,
    eintragen: bool,
) -> Option<Result<(), String>> {
    let liste = sitzungen(zustand);
    if liste.is_empty() {
        return None;
    }
    let mut fehler = Vec::new();
    for s in liste {
        let r = mit_client(zustand, &s.mxid, |client, _, _| async move {
            let r = if eintragen {
                matrix::weckruf_eintragen(&client, PUSH_APP_ID, pushkey, gateway, geraetename).await
            } else {
                matrix::weckruf_austragen(&client, PUSH_APP_ID, pushkey).await
            };
            Some(r.map_err(|e| format!("{e:#}")))
        })
        .await;
        match r {
            Some(Ok(())) => {}
            Some(Err(e)) => fehler.push(format!("{}: {e}", s.mxid)),
            None => fehler.push(format!("{}: not reachable", s.mxid)),
        }
    }
    Some(if fehler.is_empty() {
        Ok(())
    } else {
        Err(fehler.join("; "))
    })
}

/// Nach einem Matrix-Signal: die Nachricht holen, entschluesselt ablegen
/// und `(Absender, Anfang)` fuer die Benachrichtigung zurueckgeben.
///
/// Laeuft der Abgleich der App, holt DER sie -- hier wird nur kurz
/// gewartet, bis sie im Speicher steht. Sonst ein einzelner Durchgang.
/// `None`, wenn nichts Fremdes kam (das eigene Echo von einem anderen Geraet
/// weckt auch, soll aber nichts melden).
pub(crate) async fn im_hintergrund_holen(
    zustand: &Arc<Zustand>,
    ereignis: Option<&str>,
) -> Option<(String, String)> {
    // Welches Konto gemeint ist, sagt das Signal nicht (ein Push-Ziel fuer
    // alle). Also der Reihe nach, bis eines etwas Fremdes gefunden hat.
    for s in sitzungen(zustand) {
        if let Some(treffer) = im_hintergrund_holen_bei(zustand, &s.mxid, ereignis).await {
            return Some(treffer);
        }
    }
    None
}

pub(super) async fn im_hintergrund_holen_bei(
    zustand: &Arc<Zustand>,
    konto: &str,
    ereignis: Option<&str>,
) -> Option<(String, String)> {
    let z = zustand.clone();
    mit_client(zustand, konto, |client, mxid, laeuft| async move {
        if laeuft {
            for _ in 0..10 {
                if let Some(treffer) = suchen(&z, ereignis).await {
                    return Some(treffer);
                }
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
            return None;
        }
        let ablage = z.clone();
        let r = matrix::einmal_abgleichen(&client, move |eingang| {
            let z = ablage.clone();
            let mxid = mxid.clone();
            async move {
                if !eingang.hat_inhalt() {
                    return;
                }
                let _ = z
                    .speicher
                    .lock()
                    .await
                    .nachricht_ablegen(&aus_eingang(eingang, &mxid));
            }
        })
        .await;
        if r.is_err() {
            return None;
        }
        suchen(&z, ereignis).await
    })
    .await
}

/// Die gemeldete Nachricht im Speicher -- oder, ohne Kennung, die neueste
/// ungelesene von jemand anderem. Schreiben sich zwei eigene Konten, steht
/// dasselbe Ereignis zweimal da; gemeldet wird die empfangene Zeile.
pub(super) async fn suchen(zustand: &Zustand, ereignis: Option<&str>) -> Option<(String, String)> {
    let (liste, _) = zustand.speicher.lock().await.nachrichten(1).ok()?;
    let n = liste.into_iter().find(|n| {
        !n.von_mir
            && match ereignis {
                Some(id) => n.event_id == id,
                None => n.gelesen_at.is_none(),
            }
    })?;
    let mut anfang: String = n.text.chars().take(120).collect();
    if anfang.is_empty() {
        if let Some(a) = anhang_lesen(n.anhang.as_deref()) {
            anfang = format!("📎 {}", a.name);
        }
    }
    Some((n.absender, anfang))
}
