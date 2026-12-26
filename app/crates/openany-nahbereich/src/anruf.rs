//! Die anrufende Seite: ein anderes Geraet ansprechen, dessen Fingerabdruck
//! man erwartet. Stimmt er nicht, scheitert schon der TLS-Handschlag -- es
//! geht kein einziges Byte der Anfrage hinaus.

use crate::dienst::{Gastgeber, GemeinsameKopplungen};
use crate::koppeln::{self, grund, Beginn, Schritt};
use crate::tls::anruf_konfiguration;
use crate::Identitaet;
use serde::de::DeserializeOwned;
use serde::Serialize;

pub(crate) fn wurzel(adresse: &str, port: u16) -> String {
    if adresse.contains(':') {
        // IPv6: in Klammern, ohne Zonenangabe -- die versteht die Adresszeile nicht.
        let ohne_zone = adresse.split('%').next().unwrap_or(adresse);
        format!("https://[{ohne_zone}]:{port}")
    } else {
        format!("https://{adresse}:{port}")
    }
}

fn client(ident: &Identitaet, erwartet: &str) -> Result<reqwest::Client, String> {
    client_mit_frist(ident, erwartet, std::time::Duration::from_secs(8))
}

fn client_mit_frist(
    ident: &Identitaet,
    erwartet: &str,
    frist: std::time::Duration,
) -> Result<reqwest::Client, String> {
    let tls = anruf_konfiguration(&ident.zertifikat_pem, &ident.schluessel_pem, erwartet)
        .map_err(|e| e.to_string())?;
    reqwest::Client::builder()
        .use_preconfigured_tls(tls)
        .timeout(frist)
        .build()
        .map_err(|e| e.to_string())
}

async fn senden<A: Serialize, T: DeserializeOwned>(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    erwartet: &str,
    methode: reqwest::Method,
    pfad: &str,
    koerper: Option<&A>,
) -> Result<T, String> {
    senden_mit(
        client(ident, erwartet)?,
        adresse,
        port,
        methode,
        pfad,
        koerper,
    )
    .await
}

async fn senden_mit<A: Serialize, T: DeserializeOwned>(
    client: reqwest::Client,
    adresse: &str,
    port: u16,
    methode: reqwest::Method,
    pfad: &str,
    koerper: Option<&A>,
) -> Result<T, String> {
    let mut anfrage = client.request(methode, format!("{}{pfad}", wurzel(adresse, port)));
    if let Some(k) = koerper {
        anfrage = anfrage.json(k);
    }
    let antwort = anfrage
        .send()
        .await
        .map_err(|e| format!("The other device is not reachable: {e}"))?;
    if !antwort.status().is_success() {
        let meldung = antwort
            .json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|v| v["message"].as_str().map(str::to_string))
            .unwrap_or_else(|| "The other device refused.".into());
        return Err(meldung);
    }
    antwort.json::<T>().await.map_err(|e| e.to_string())
}

/// Die Person mit einem gepaarten eigenen Geraet austauschen (person.rs).
///
/// ZWEIMAL HINUEBER: Das erste Mal nimmt das andere Geraet auf und buergt fuer
/// dieses; dann nimmt dieses die Antwort auf und buergt seinerseits -- und
/// diese Buergschaft muss noch hinueber. Danach haben beide dieselbe Liste.
pub async fn person_tauschen(
    ident: &Identitaet,
    gastgeber: &dyn Gastgeber,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
) -> Result<crate::Person, String> {
    let mut eigene = gastgeber.person().ok_or("No person yet.")?;
    for _ in 0..2 {
        let antwort: crate::Person = senden(
            ident,
            adresse,
            port,
            fp_anderer,
            reqwest::Method::POST,
            "/openany/v1/person",
            Some(&crate::Person {
                konto: gastgeber.konto(),
                ..eigene.clone()
            }),
        )
        .await?;
        match crate::person::aufnehmen(
            ident,
            &mut eigene,
            &antwort,
            fp_anderer,
            gastgeber.konto().as_deref(),
        ) {
            Ok(()) => {}
            Err(crate::PersonFehler::FremdesKonto) => {
                gastgeber.fremdes_geraet(fp_anderer);
                return Err(grund::FREMDES_KONTO.into());
            }
            Err(e) => return Err(e.to_string()),
        }
        gastgeber.person_merken(eigene.clone());
    }
    Ok(eigene)
}

/* ── Einladung vor Ort (einladen.rs) ─────────────────────────────────── */

/// A laedt das Geraet `fp_anderer` in ein Projekt ein. Gibt den Code zurueck.
#[allow(clippy::too_many_arguments)]
pub async fn einladen(
    ident: &Identitaet,
    einladungen: &crate::einladen::GemeinsameEinladungen,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    anfrage: &crate::einladen::Anfrage,
) -> Result<String, String> {
    // Erst die Zusage, die Zufallszahl erst nach B's Antwort (einladen.rs).
    let antwort: crate::einladen::Antwort = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/einladung",
        Some(&crate::einladen::Leitung::from(anfrage)),
    )
    .await?;
    let e = einladungen
        .lock()
        .map_err(|_| "Invitation not possible.".to_string())?
        .ausgang(
            fp_anderer,
            &antwort.geraet,
            &ident.fingerabdruck,
            anfrage,
            &antwort.zufall,
        );
    let aufgedeckt: Result<serde_json::Value, String> = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/einladung/aufdecken",
        Some(&crate::einladen::Aufdecken {
            zufall: anfrage.zufall.clone(),
        }),
    )
    .await;
    if let Err(fehler) = aufgedeckt {
        if let Ok(mut e) = einladungen.lock() {
            e.entfernen(fp_anderer);
        }
        return Err(fehler);
    }
    Ok(e.code)
}

/// A: Hat B schon bestaetigt? Dann kommt B's Person mit und wird gemerkt.
pub async fn einladung_nachsehen(
    ident: &Identitaet,
    einladungen: &crate::einladen::GemeinsameEinladungen,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
) -> Result<bool, String> {
    let stand: crate::einladen::Stand = senden::<(), _>(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::GET,
        "/openany/v1/einladung/stand",
        None,
    )
    .await?;
    match (stand.bestaetigt, stand.person) {
        (true, Some(p)) => {
            // Stellt die Person sich mit DIESEM Geraet vor? Sonst gilt sie nicht.
            if !p.gueltige(&[fp_anderer]).contains_key(fp_anderer) {
                return Err("The other device does not introduce itself.".into());
            }
            einladungen
                .lock()
                .map_err(|_| "Invitation not possible.".to_string())?
                .dort_bestaetigt(fp_anderer, p);
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// A: Die Liste mit B's Beitritt hinueber.
pub async fn aufnahme_senden(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    aufnahme: &crate::einladen::Aufnahme,
) -> Result<(), String> {
    let _: serde_json::Value = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/einladung/aufnahme",
        Some(aufnahme),
    )
    .await?;
    Ok(())
}

/// A: nach beidseitigem „Passt" die eigene Person hinueber (Kontakt).
pub async fn kontakt_aufnahme_senden(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    ich: &crate::Person,
) -> Result<(), String> {
    let _: serde_json::Value = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/kontakt/aufnahme",
        Some(ich),
    )
    .await?;
    Ok(())
}

/// A: abbrechen, drueben auch.
pub async fn einladung_abbrechen(
    ident: &Identitaet,
    einladungen: &crate::einladen::GemeinsameEinladungen,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
) {
    if let Ok(mut e) = einladungen.lock() {
        e.entfernen(fp_anderer);
    }
    let _ = senden::<(), serde_json::Value>(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/einladung/abbrechen",
        None,
    )
    .await;
}

/// Den Stand eines lokalen Projekts bei einem Mitgliedsgeraet holen
/// (projektnah.rs). Uebernommen wird er vom Aufrufer, nach Pruefung.
pub async fn projekt_stand(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    projekt: &str,
) -> Result<crate::projektnah::Stand, String> {
    senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/projekt/stand",
        Some(&crate::projektnah::Frage {
            projekt: projekt.to_string(),
        }),
    )
    .await
}

/// Die Bytes einer freigegebenen Datei bei ihrem Geraet holen und ablegen
/// (stueckweise, wie im Abgleich). Stimmt der Abdruck am Ende nicht, gilt
/// sie nicht.
#[allow(clippy::too_many_arguments)]
pub async fn projekt_inhalt_holen(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    projekt: &str,
    abdruck: &str,
    groesse: u64,
    inhalte: &openany_store::Inhalte,
) -> Result<(), String> {
    if inhalte.hat(abdruck) {
        return Ok(());
    }
    let c = client(ident, fp_anderer)?;
    let mut ladung = inhalte.ladung().map_err(|e| e.to_string())?;
    let mut von = 0u64;
    let mut versuche = 0;
    loop {
        let antwort = c
            .get(format!(
                "{}/openany/v1/projekt/inhalt",
                wurzel(adresse, port)
            ))
            .query(&[
                ("projekt", projekt.to_string()),
                ("hash", abdruck.to_string()),
                ("von", von.to_string()),
                ("laenge", openany_sync::STUECK.to_string()),
            ])
            .timeout(std::time::Duration::from_secs(120))
            .send()
            .await
            .map_err(|e| format!("The other device is not reachable: {e}"))?;
        if !antwort.status().is_success() {
            // Drueben wird das Original gerade besorgt: gleich noch einmal,
            // hoechstens fuenf Minuten lang.
            if antwort.status() == reqwest::StatusCode::SERVICE_UNAVAILABLE && versuche < 100 {
                versuche += 1;
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                continue;
            }
            let meldung = antwort
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| v["message"].as_str().map(str::to_string))
                .unwrap_or_else(|| "The other device refused.".into());
            inhalte.verwerfen(ladung);
            return Err(meldung);
        }
        let stueck = antwort.bytes().await.map_err(|e| e.to_string())?;
        if stueck.is_empty() {
            break;
        }
        ladung.schreiben(&stueck).map_err(|e| e.to_string())?;
        von += stueck.len() as u64;
        if von >= groesse || (stueck.len() as u64) < openany_sync::STUECK {
            break;
        }
    }
    let (da, _) = inhalte.ablegen(ladung).map_err(|e| e.to_string())?;
    if da != abdruck {
        return Err("The content does not match its fingerprint.".into());
    }
    Ok(())
}

/// Eine fortgesetzte Mitgliederliste hinueberschicken (Austritt vor Ort).
pub async fn liste_senden(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    liste: &crate::Mitgliederliste,
) -> Result<(), String> {
    let _: serde_json::Value = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/projekt/liste",
        Some(liste),
    )
    .await?;
    Ok(())
}

/// Chat-Nachrichten sofort an ein Mitgliedsgeraet in der Naehe.
pub async fn chat_senden(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    projekt: &str,
    nachrichten: &[crate::chat::Nachricht],
    aktionen: &[crate::chat::Aktion],
) -> Result<(), String> {
    let _: serde_json::Value = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/projekt/chat",
        Some(&crate::dienst::ChatPost {
            projekt: projekt.to_string(),
            nachrichten: nachrichten.to_vec(),
            aktionen: aktionen.to_vec(),
        }),
    )
    .await?;
    Ok(())
}

/// Wer ist dieses Geraet? (direkt.rs)
pub async fn wer(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
) -> Result<crate::direkt::Wer, String> {
    senden::<(), _>(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::GET,
        "/openany/v1/wer",
        None,
    )
    .await
}

/// Den Geheimnis-Stand eines GEKOPPELTEN Geraets holen (dienst.rs,
/// `/openany/v1/geheimnisse`). Drueben antwortet nur, wer dieses Geraet als
/// gekoppelt kennt.
pub async fn geheimnisse_holen(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
) -> Result<serde_json::Value, String> {
    senden::<(), _>(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::GET,
        "/openany/v1/geheimnisse",
        None,
    )
    .await
}

/// Den Anmeldenamen des Kontos eines GEKOPPELTEN Geraets (K5-6). `Ok(None)`:
/// drueben gibt es kein Konto.
pub async fn kontoname_holen(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
) -> Result<Option<String>, String> {
    match senden::<(), crate::dienst::Kontoname>(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::GET,
        "/openany/v1/konto",
        None,
    )
    .await
    {
        Ok(k) => Ok(Some(k.name)),
        Err(e) if e == "No account here." => Ok(None),
        Err(e) => Err(e),
    }
}

/// Ein GEKOPPELTES Geraet bitten, die eigene Anmeldung mit diesen Ziffern
/// freizuschalten (K5-6). Kehrt zurueck, sobald es angenommen hat; ob die
/// Freischaltung gelingt, zeigt die Anmeldung bei anyid.
pub async fn konto_freischalten(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    wunsch: &crate::dienst::Freischaltwunsch,
) -> Result<(), String> {
    senden::<_, serde_json::Value>(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/konto/freischalten",
        Some(wunsch),
    )
    .await
    .map(|_| ())
}

/// Wie eine Direktnachricht ausging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Zustellung {
    Zugestellt,
    /// Das andere Geraet hat sie gesehen und abgelehnt -- mit einer Kennung
    /// aus `direkt::grund`. Noch einmal versuchen hilft nicht.
    Abgelehnt(String),
    /// Nicht angekommen (Netz, Geraet fort): spaeter noch einmal.
    NichtErreichbar(String),
}

/// Eine Direktnachricht abgeben (direkt.rs) -- und sagen, ob sie abgelehnt
/// oder nur nicht angekommen ist. Das trennt den Postausgang: Eine
/// abgelehnte Nachricht alle drei Sekunden neu zu schicken, waere sinnlos
/// und fuer den Empfaenger laestig.
pub async fn nachricht_zustellen(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    n: &crate::direkt::DirektNachricht,
) -> Zustellung {
    let anfrage = match client(ident, fp_anderer) {
        Ok(c) => c.post(format!("{}/openany/v1/nachricht", wurzel(adresse, port))),
        Err(e) => return Zustellung::NichtErreichbar(e),
    };
    let antwort = match anfrage.json(n).send().await {
        Ok(a) => a,
        Err(e) => {
            return Zustellung::NichtErreichbar(format!("The other device is not reachable: {e}"))
        }
    };
    let status = antwort.status();
    if status.is_success() {
        return Zustellung::Zugestellt;
    }
    let v = antwort
        .json::<serde_json::Value>()
        .await
        .unwrap_or_default();
    if status == reqwest::StatusCode::FORBIDDEN {
        // Aeltere Gegenstellen schicken keinen Grund: dann gilt er als
        // „nicht angenommen".
        let kennung = v["grund"]
            .as_str()
            .unwrap_or(crate::direkt::grund::NICHT_ANGENOMMEN);
        return Zustellung::Abgelehnt(kennung.to_string());
    }
    Zustellung::NichtErreichbar(
        v["message"]
            .as_str()
            .unwrap_or("The other device refused.")
            .to_string(),
    )
}

/// Eine Direktnachricht abgeben (direkt.rs); jede Nichtzustellung als Fehler.
pub async fn nachricht_senden(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    n: &crate::direkt::DirektNachricht,
) -> Result<(), String> {
    match nachricht_zustellen(ident, adresse, port, fp_anderer, n).await {
        Zustellung::Zugestellt => Ok(()),
        Zustellung::Abgelehnt(k) => Err(crate::direkt::ablehnung_text(&k).to_string()),
        Zustellung::NichtErreichbar(e) => Err(e),
    }
}

/// Eine freigegebene Notiz beim fuehrenden Geraet sperren -- gibt den
/// frischen Inhalt zurueck (sperren.rs).
pub async fn notiz_sperren(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    projekt: &str,
    notiz: &str,
) -> Result<crate::dienst::NotizInhalt, String> {
    senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/projekt/notiz/sperren",
        Some(&crate::dienst::NotizPost {
            projekt: projekt.into(),
            notiz: notiz.into(),
            titel: None,
            inhalt: None,
        }),
    )
    .await
}

/// ... speichern (verlaengert die Sperre) ...
#[allow(clippy::too_many_arguments)]
pub async fn notiz_speichern(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    projekt: &str,
    notiz: &str,
    titel: &str,
    inhalt: &str,
) -> Result<(), String> {
    let _: serde_json::Value = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/projekt/notiz/speichern",
        Some(&crate::dienst::NotizPost {
            projekt: projekt.into(),
            notiz: notiz.into(),
            titel: Some(titel.into()),
            inhalt: Some(inhalt.into()),
        }),
    )
    .await?;
    Ok(())
}

/// ... und loslassen.
pub async fn notiz_entsperren(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    projekt: &str,
    notiz: &str,
) -> Result<(), String> {
    let _: serde_json::Value = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/projekt/notiz/entsperren",
        Some(&crate::dienst::NotizPost {
            projekt: projekt.into(),
            notiz: notiz.into(),
            titel: None,
            inhalt: None,
        }),
    )
    .await?;
    Ok(())
}

/// Gemeinsam schreiben (sitzungen.rs): einer der Wege unter
/// `/openany/v1/projekt/notiz/sitzung/` beim fuehrenden Geraet. `warten`
/// darf laenger brauchen -- dort antwortet der Knoten erst, wenn es Neues
/// gibt.
pub async fn sitzung<T: DeserializeOwned>(
    ident: &Identitaet,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    was: &str,
    post: &crate::sitzungen::http::SitzungPost,
) -> Result<T, String> {
    let frist = if was == "warten" {
        crate::sitzungen::WARTEN_HOECHSTENS + std::time::Duration::from_secs(10)
    } else {
        std::time::Duration::from_secs(8)
    };
    senden_mit(
        client_mit_frist(ident, fp_anderer, frist)?,
        adresse,
        port,
        reqwest::Method::POST,
        &format!("/openany/v1/projekt/notiz/sitzung/{was}"),
        Some(post),
    )
    .await
}

/// Koppeln anfragen (docs/plan-koppeln.md, K4): Dieses Geraet zeigt die
/// Ziffern, das andere tippt sie ein. Gibt die Ziffern zurueck.
pub async fn koppeln_anfragen(
    ident: &Identitaet,
    kopplungen: &GemeinsameKopplungen,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
    mein_name: &str,
) -> Result<String, String> {
    let beginn = Beginn::neu(&ident.fingerabdruck, fp_anderer);
    let antwort: koppeln::Antwort = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/koppeln",
        Some(&beginn.anfrage(mein_name)),
    )
    .await
    .map_err(|e| aelter_erkennen(&e))?;
    Ok(kopplungen
        .lock()
        .map_err(|_| grund::ABGELAUFEN.to_string())?
        .zeigt(fp_anderer, &antwort.name, beginn))
}

/// Eine Fassung ohne Koppeln kennt den Weg nicht -- der Dienst sagt dann
/// „Unbekannt.".
fn aelter_erkennen(fehler: &str) -> String {
    if fehler == "Unbekannt." {
        grund::AELTER.into()
    } else {
        fehler.into()
    }
}

/// Hat drueben jemand getippt? Dann die Beweise tauschen. `Ok(true)`:
/// gekoppelt und gemerkt. Abgelehnt, abgelaufen oder falsch steht danach in
/// der Kopplung ([`Schritt`]) -- die Oberflaeche zeigt es.
pub async fn koppeln_nachsehen(
    ident: &Identitaet,
    kopplungen: &GemeinsameKopplungen,
    gastgeber: &dyn Gastgeber,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
) -> Result<bool, String> {
    let setzen = |schritt| {
        if let Ok(mut k) = kopplungen.lock() {
            k.setzen(fp_anderer, schritt);
        }
    };
    let stand: koppeln::Stand = senden::<(), _>(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::GET,
        "/openany/v1/koppeln/stand",
        None,
    )
    .await?;
    if !stand.bekannt {
        setzen(Schritt::Abgelehnt);
        return Ok(false);
    }
    if stand.pake.is_none() {
        return Ok(false);
    }
    let geprueft = kopplungen
        .lock()
        .map_err(|_| grund::ABGELAUFEN.to_string())?
        .antwort_pruefen(
            &ident.fingerabdruck,
            fp_anderer,
            &stand,
            gastgeber.konto().as_deref(),
        );
    let koppeln::Pruefung { beweis, fremd } = match geprueft {
        Ok(p) => p,
        Err(g) => {
            // Drueben erfaehrt es und zaehlt den Fehlschlag.
            let _ = senden::<(), serde_json::Value>(
                ident,
                adresse,
                port,
                fp_anderer,
                reqwest::Method::POST,
                "/openany/v1/koppeln/abbrechen",
                None,
            )
            .await;
            return Err(g.into());
        }
    };
    let angenommen: Result<serde_json::Value, String> = senden(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/koppeln/beweis",
        Some(&beweis),
    )
    .await;
    // Ein anderes Konto: Der Beweis ging trotzdem hinueber, damit drueben
    // dasselbe steht. Gemerkt wird nichts.
    if fremd {
        gastgeber.fremdes_geraet(fp_anderer);
        return Err(grund::FREMDES_KONTO.into());
    }
    if let Err(e) = angenommen {
        if e == grund::FREMDES_KONTO {
            gastgeber.fremdes_geraet(fp_anderer);
            setzen(Schritt::FremdesKonto);
        } else {
            setzen(Schritt::Falsch);
        }
        return Err(e);
    }
    let name = kopplungen
        .lock()
        .ok()
        .and_then(|mut k| k.name(fp_anderer))
        .unwrap_or_default();
    gastgeber.gepaart(fp_anderer, &name);
    setzen(Schritt::Fertig);
    Ok(true)
}

/// Hier abbrechen und drueben Bescheid sagen.
pub async fn koppeln_abbrechen(
    ident: &Identitaet,
    kopplungen: &GemeinsameKopplungen,
    adresse: &str,
    port: u16,
    fp_anderer: &str,
) {
    if let Ok(mut k) = kopplungen.lock() {
        k.entfernen(fp_anderer);
    }
    let _ = senden::<(), serde_json::Value>(
        ident,
        adresse,
        port,
        fp_anderer,
        reqwest::Method::POST,
        "/openany/v1/koppeln/abbrechen",
        None,
    )
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dienst::Dienst;
    use crate::koppeln::Kopplungen;
    use std::sync::{Arc, Mutex};

    struct Merker {
        name: String,
        gepaart: Mutex<Vec<(String, String)>>,
        person: Mutex<Option<crate::Person>>,
        einladungen: crate::einladen::GemeinsameEinladungen,
        speicher: crate::GemeinsamerSpeicher,
        fremde: Mutex<Vec<crate::Person>>,
        inhalte: Arc<openany_store::Inhalte>,
        /// Was ein „Server" auf Wunsch nachliefert (Abdruck -> Bytes).
        nachschub: Mutex<std::collections::HashMap<String, Vec<u8>>>,
        sperren: crate::sperren::GemeinsameSperren,
        sitzungen: crate::sitzungen::GemeinsameSitzungen,
        konto: Mutex<Option<String>>,
        geheimnisse: Mutex<Option<serde_json::Value>>,
        kontoname: Mutex<Option<String>>,
        wuensche: Mutex<Vec<(String, crate::dienst::Freischaltwunsch)>>,
    }

    struct Nachschub(Arc<openany_store::Inhalte>, Vec<u8>);

    #[async_trait::async_trait]
    impl crate::dienst::Besorger for Nachschub {
        async fn besorgen(&self, _abdruck: String, _groesse: u64) -> Result<(), String> {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let mut l = self.0.ladung().map_err(|e| e.to_string())?;
            l.schreiben(&self.1).map_err(|e| e.to_string())?;
            self.0.ablegen(l).map_err(|e| e.to_string())?;
            Ok(())
        }
    }

    impl Gastgeber for Merker {
        fn mein_name(&self) -> String {
            self.name.clone()
        }
        // Wie die App: nur an die eigene Person (direktbefehle.rs prueft mehr).
        fn direkt_annehmen(
            &self,
            n: &crate::direkt::DirektNachricht,
            _anrufer: &str,
        ) -> Result<(), String> {
            match self.person() {
                Some(p) if p.personen_id == n.an_person => Ok(()),
                _ => Err(crate::direkt::grund::NICHT_ANGENOMMEN.into()),
            }
        }
        fn gepaart(&self, fp: &str, name: &str) {
            self.gepaart.lock().unwrap().push((fp.into(), name.into()));
        }
        fn ist_gepaart(&self, fp: &str) -> bool {
            self.gepaart.lock().unwrap().iter().any(|(f, _)| f == fp)
        }
        fn konto(&self) -> Option<String> {
            self.konto.lock().unwrap().clone()
        }
        fn geheimnisse(&self) -> Option<serde_json::Value> {
            self.geheimnisse.lock().unwrap().clone()
        }
        fn kontoname(&self) -> Option<String> {
            self.kontoname.lock().unwrap().clone()
        }
        fn freischalten(&self, anrufer: &str, wunsch: crate::dienst::Freischaltwunsch) -> bool {
            if self.kontoname.lock().unwrap().is_none() {
                return false;
            }
            self.wuensche.lock().unwrap().push((anrufer.into(), wunsch));
            true
        }
        fn person(&self) -> Option<crate::Person> {
            self.person.lock().unwrap().clone()
        }
        fn person_merken(&self, p: crate::Person) {
            *self.person.lock().unwrap() = Some(p);
        }
        fn einladungen(&self) -> Option<crate::einladen::GemeinsameEinladungen> {
            Some(self.einladungen.clone())
        }
        fn speicher(&self) -> Option<crate::GemeinsamerSpeicher> {
            Some(self.speicher.clone())
        }
        fn inhalte(&self) -> Option<Arc<openany_store::Inhalte>> {
            Some(self.inhalte.clone())
        }
        fn sperren(&self) -> Option<crate::sperren::GemeinsameSperren> {
            Some(self.sperren.clone())
        }
        fn sitzungen(&self) -> Option<crate::sitzungen::GemeinsameSitzungen> {
            Some(self.sitzungen.clone())
        }
        fn besorger(&self) -> Option<Arc<dyn crate::dienst::Besorger>> {
            let n = self.nachschub.lock().unwrap();
            let bytes = n.values().next()?.clone();
            Some(Arc::new(Nachschub(self.inhalte.clone(), bytes)))
        }
        fn person_fremd_merken(&self, p: crate::Person) {
            self.fremde.lock().unwrap().push(p);
        }
        fn person_von(&self, id: &str) -> Option<crate::Person> {
            self.person().filter(|p| p.personen_id == id).or_else(|| {
                self.fremde
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|p| p.personen_id == id)
                    .cloned()
            })
        }
    }

    fn geraet(name: &str) -> (Identitaet, GemeinsameKopplungen, Arc<Merker>) {
        let ordner = tempfile::tempdir().unwrap();
        let ident = Identitaet::laden_oder_erzeugen(&ordner.path().join("i.json")).unwrap();
        (
            ident.clone(),
            Arc::new(Mutex::new(Kopplungen::default())),
            Arc::new(Merker {
                name: name.into(),
                gepaart: Mutex::new(vec![]),
                person: Mutex::new(Some(crate::Person::neu(&ident, name).unwrap())),
                einladungen: Default::default(),
                speicher: Arc::new(tokio::sync::Mutex::new(
                    openany_store::Speicher::im_arbeitsspeicher().unwrap(),
                )),
                fremde: Mutex::new(vec![]),
                inhalte: Arc::new(
                    openany_store::Inhalte::oeffnen(
                        std::env::temp_dir().join(format!("oa-inhalte-{}", uuid::Uuid::new_v4())),
                    )
                    .unwrap(),
                ),
                nachschub: Mutex::new(Default::default()),
                sperren: Default::default(),
                sitzungen: Default::default(),
                konto: Mutex::new(None),
                geheimnisse: Mutex::new(None),
                kontoname: Mutex::new(None),
                wuensche: Mutex::new(Vec::new()),
            }),
        )
    }

    /// Wer entfernt wird, waehrend er mitschreibt, liest und schreibt ab da
    /// nicht mehr mit -- auch eine schon wartende Anfrage bekommt nichts.
    #[tokio::test(flavor = "multi_thread")]
    async fn ein_entferntes_mitglied_faellt_aus_der_sitzung() {
        use crate::freigaben::{Freigabe, BEARBEITEN, NOTIZ_MAPPE};
        use crate::mitglieder::MITGLIED;
        use crate::sitzungen::http::{BeitrittLeitung, NeuesLeitung, SitzungPost};
        use openany_store::{Notiz, Projekt, Protokoll};
        let (id_a, k_a, g_a) = geraet("Anna");
        let (id_b, _, g_b) = geraet("Ben");
        let dienst = Dienst::starten(&id_a, 0, k_a, g_a.clone()).await.unwrap();
        let (anna, ben) = (g_a.person().unwrap(), g_b.person().unwrap());
        let mut liste = crate::Mitgliederliste::gruenden(&id_a, &anna, "p1").unwrap();
        let fp_b = id_b.fingerabdruck.clone();
        liste
            .eintragen(&id_a, "beitritt", &ben.personen_id, "Ben", MITGLIED, &fp_b)
            .unwrap();
        let projekt = Projekt {
            uuid: "p1".into(),
            name: "Garten".into(),
            rolle: "owner".into(),
            ..Default::default()
        };
        {
            let s = g_a.speicher.lock().await;
            s.projekt_lokal_schreiben(&projekt, &serde_json::to_string(&liste).unwrap())
                .unwrap();
            let notiz = Notiz {
                zk_id: "n1".into(),
                titel: "Plan".into(),
                inhalt: "x".into(),
                mappe: Some("Garten".into()),
                ..Default::default()
            };
            s.notiz_schreiben(&notiz, Protokoll::Merken).unwrap();
            let f = Freigabe::unterschreiben(
                &id_a,
                "p1",
                &anna.personen_id,
                NOTIZ_MAPPE,
                "Garten",
                "Garten",
                BEARBEITEN,
            )
            .unwrap();
            s.projekt_freigaben_schreiben("p1", &serde_json::to_string(&vec![f]).unwrap())
                .unwrap();
        }
        let (port, fp) = (dienst.port, id_a.fingerabdruck.clone());
        let post = SitzungPost {
            projekt: "p1".into(),
            notiz: "n1".into(),
            ..Default::default()
        };
        let bei: BeitrittLeitung = sitzung(&id_b, "127.0.0.1", port, &fp, "beitreten", &post)
            .await
            .unwrap();
        let weiter = SitzungPost {
            kennung: bei.kennung.clone(),
            ab: bei.nr,
            aenderungen: vec!["YmVu".into()],
            ..post.clone()
        };
        let gesendet: serde_json::Value = sitzung(&id_b, "127.0.0.1", port, &fp, "senden", &weiter)
            .await
            .unwrap();

        // Ben wartet; waehrenddessen entfernt Anna ihn und schreibt weiter.
        let wartend = {
            let (id_b, fp) = (id_b.clone(), fp.clone());
            let post = SitzungPost {
                ab: gesendet["nr"].as_u64().unwrap(),
                ..weiter.clone()
            };
            tokio::spawn(async move {
                sitzung::<NeuesLeitung>(&id_b, "127.0.0.1", port, &fp, "warten", &post).await
            })
        };
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        liste
            .eintragen(&id_a, "austritt", &ben.personen_id, "Ben", "", &fp_b)
            .unwrap();
        g_a.speicher
            .lock()
            .await
            .projekt_lokal_schreiben(&projekt, &serde_json::to_string(&liste).unwrap())
            .unwrap();
        {
            let mut s = g_a.sitzungen.lock().unwrap();
            let a = s.beitreten("n1", &anna.personen_id, "Anna", "", "");
            s.senden("n1", &a.kennung, "", vec![b"danach".to_vec()], None)
                .unwrap();
        }
        assert!(wartend.await.unwrap().is_err(), "wartete schon");
        for was in ["warten", "senden", "zusammenfassen", "speichern"] {
            assert!(
                sitzung::<serde_json::Value>(&id_b, "127.0.0.1", port, &fp, was, &weiter)
                    .await
                    .is_err(),
                "{was}"
            );
        }
        assert!(
            g_a.sitzungen.lock().unwrap().laeuft("n1"),
            "Anna schreibt weiter"
        );
    }

    #[tokio::test]
    async fn zwei_geraete_koppeln_sich_ueber_echtes_tls() {
        let (id_a, k_a, g_a) = geraet("Mac");
        let (id_b, k_b, g_b) = geraet("Tablet");
        let dienst_b = Dienst::starten(&id_b, 0, k_b.clone(), g_b.clone())
            .await
            .unwrap();
        let port = dienst_b.port;
        let fp_b = id_b.fingerabdruck.clone();

        let ziffern = koppeln_anfragen(&id_a, &k_a, "127.0.0.1", port, &fp_b, "Mac")
            .await
            .unwrap();
        let drueben = k_b.lock().unwrap().alle();
        assert_eq!(drueben[0].name, "Mac");
        assert_eq!(drueben[0].rolle, koppeln::Rolle::Tippt);
        assert_eq!(drueben[0].ziffern, None, "die Ziffern reisen nicht mit");

        // Noch nicht getippt: nichts zu tun.
        assert!(
            !koppeln_nachsehen(&id_a, &k_a, g_a.as_ref(), "127.0.0.1", port, &fp_b)
                .await
                .unwrap()
        );

        // Der Mensch am Tablet tippt die Ziffern ein.
        k_b.lock()
            .unwrap()
            .eintippen(&fp_b, &id_a.fingerabdruck, &ziffern, None)
            .unwrap();
        assert!(
            koppeln_nachsehen(&id_a, &k_a, g_a.as_ref(), "127.0.0.1", port, &fp_b)
                .await
                .unwrap()
        );
        assert_eq!(
            g_b.gepaart.lock().unwrap()[0],
            (id_a.fingerabdruck.clone(), "Mac".into())
        );
        assert_eq!(
            g_a.gepaart.lock().unwrap()[0],
            (fp_b.clone(), "Tablet".into())
        );
        assert_eq!(k_a.lock().unwrap().alle()[0].schritt, Schritt::Fertig);
        assert_eq!(k_b.lock().unwrap().alle()[0].schritt, Schritt::Fertig);
    }

    #[tokio::test]
    async fn geheimnisse_nur_fuer_gekoppelte() {
        let (id_a, _k_a, _g_a) = geraet("Mac");
        let (id_b, k_b, g_b) = geraet("Tablet");
        *g_b.geheimnisse.lock().unwrap() = Some(serde_json::json!({ "v": 1 }));
        let dienst_b = Dienst::starten(&id_b, 0, k_b.clone(), g_b.clone())
            .await
            .unwrap();
        let port = dienst_b.port;
        let fp_b = id_b.fingerabdruck.clone();

        // Nicht gekoppelt: nichts.
        assert!(geheimnisse_holen(&id_a, "127.0.0.1", port, &fp_b)
            .await
            .is_err());

        // Gekoppelt: der Stand.
        g_b.gepaart(&id_a.fingerabdruck, "Mac");
        assert_eq!(
            geheimnisse_holen(&id_a, "127.0.0.1", port, &fp_b)
                .await
                .unwrap(),
            serde_json::json!({ "v": 1 })
        );

        // Teilt das Geraet keine, sagt es das.
        *g_b.geheimnisse.lock().unwrap() = None;
        assert!(geheimnisse_holen(&id_a, "127.0.0.1", port, &fp_b)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn konto_nur_fuer_gekoppelte() {
        let (id_a, _k_a, _g_a) = geraet("Neu");
        let (id_b, k_b, g_b) = geraet("Tablet");
        let dienst_b = Dienst::starten(&id_b, 0, k_b.clone(), g_b.clone())
            .await
            .unwrap();
        let port = dienst_b.port;
        let fp_b = id_b.fingerabdruck.clone();
        let wunsch = crate::dienst::Freischaltwunsch {
            anfrage: "a-1".into(),
            ziffern: "123456".into(),
        };
        *g_b.kontoname.lock().unwrap() = Some("tiffy".into());

        // Nicht gekoppelt: weder Name noch Freischaltung.
        assert!(kontoname_holen(&id_a, "127.0.0.1", port, &fp_b)
            .await
            .is_err());
        assert!(konto_freischalten(&id_a, "127.0.0.1", port, &fp_b, &wunsch)
            .await
            .is_err());
        assert!(g_b.wuensche.lock().unwrap().is_empty());

        // Gekoppelt: der Name, und der Wunsch kommt an -- mit dem Anrufer.
        g_b.gepaart(&id_a.fingerabdruck, "Neu");
        assert_eq!(
            kontoname_holen(&id_a, "127.0.0.1", port, &fp_b)
                .await
                .unwrap(),
            Some("tiffy".into())
        );
        konto_freischalten(&id_a, "127.0.0.1", port, &fp_b, &wunsch)
            .await
            .unwrap();
        assert_eq!(
            *g_b.wuensche.lock().unwrap(),
            vec![(id_a.fingerabdruck.clone(), wunsch.clone())]
        );

        // Ohne Konto drueben: kein Name, keine Freischaltung.
        *g_b.kontoname.lock().unwrap() = None;
        assert_eq!(
            kontoname_holen(&id_a, "127.0.0.1", port, &fp_b)
                .await
                .unwrap(),
            None
        );
        assert!(konto_freischalten(&id_a, "127.0.0.1", port, &fp_b, &wunsch)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn falsch_getippt_koppelt_nicht_und_zaehlt_drueben() {
        let (id_a, k_a, g_a) = geraet("Mac");
        let (id_b, k_b, g_b) = geraet("Tablet");
        let dienst_b = Dienst::starten(&id_b, 0, k_b.clone(), g_b.clone())
            .await
            .unwrap();
        let port = dienst_b.port;
        let fp_b = id_b.fingerabdruck.clone();

        for _ in 0..koppeln::FEHLVERSUCHE {
            let ziffern = koppeln_anfragen(&id_a, &k_a, "127.0.0.1", port, &fp_b, "Mac")
                .await
                .unwrap();
            let falsch = if ziffern == "000 000" {
                "111 111"
            } else {
                "000 000"
            };
            k_b.lock()
                .unwrap()
                .eintippen(&fp_b, &id_a.fingerabdruck, falsch, None)
                .unwrap();
            assert_eq!(
                koppeln_nachsehen(&id_a, &k_a, g_a.as_ref(), "127.0.0.1", port, &fp_b).await,
                Err(grund::FALSCH.into())
            );
            assert_eq!(k_b.lock().unwrap().alle()[0].schritt, Schritt::Falsch);
            k_b.lock().unwrap().entfernen(&id_a.fingerabdruck);
        }
        assert!(g_a.gepaart.lock().unwrap().is_empty());
        assert!(g_b.gepaart.lock().unwrap().is_empty());
        // Nach drei Fehlschlaegen: eine Stunde Pause.
        assert_eq!(
            koppeln_anfragen(&id_a, &k_a, "127.0.0.1", port, &fp_b, "Mac").await,
            Err(grund::GESPERRT.into())
        );
    }

    #[tokio::test]
    async fn zwei_konten_koppeln_sich_auch_ueber_tls_nicht() {
        let (id_a, k_a, g_a) = geraet("S7");
        let (id_b, k_b, g_b) = geraet("Tablet");
        *g_a.konto.lock().unwrap() = Some("siegel-beispiel".into());
        *g_b.konto.lock().unwrap() = Some("siegel-tiffy".into());
        let dienst_b = Dienst::starten(&id_b, 0, k_b.clone(), g_b.clone())
            .await
            .unwrap();
        let port = dienst_b.port;
        let fp_b = id_b.fingerabdruck.clone();

        let ziffern = koppeln_anfragen(&id_a, &k_a, "127.0.0.1", port, &fp_b, "S7")
            .await
            .unwrap();
        k_b.lock()
            .unwrap()
            .eintippen(&fp_b, &id_a.fingerabdruck, &ziffern, g_b.konto().as_deref())
            .unwrap();
        assert_eq!(
            koppeln_nachsehen(&id_a, &k_a, g_a.as_ref(), "127.0.0.1", port, &fp_b).await,
            Err(grund::FREMDES_KONTO.into())
        );
        assert!(g_a.gepaart.lock().unwrap().is_empty());
        assert!(g_b.gepaart.lock().unwrap().is_empty());
        assert_eq!(k_a.lock().unwrap().alle()[0].schritt, Schritt::FremdesKonto);
        assert_eq!(k_b.lock().unwrap().alle()[0].schritt, Schritt::FremdesKonto);
    }

    #[tokio::test]
    async fn abgelehnt_sieht_die_zeigende_seite() {
        let (id_a, k_a, g_a) = geraet("Mac");
        let (id_b, k_b, g_b) = geraet("Tablet");
        let dienst_b = Dienst::starten(&id_b, 0, k_b.clone(), g_b).await.unwrap();
        let port = dienst_b.port;
        let fp_b = id_b.fingerabdruck.clone();

        koppeln_anfragen(&id_a, &k_a, "127.0.0.1", port, &fp_b, "Mac")
            .await
            .unwrap();
        k_b.lock().unwrap().entfernen(&id_a.fingerabdruck);
        assert!(
            !koppeln_nachsehen(&id_a, &k_a, g_a.as_ref(), "127.0.0.1", port, &fp_b)
                .await
                .unwrap()
        );
        assert_eq!(k_a.lock().unwrap().alle()[0].schritt, Schritt::Abgelehnt);
    }

    #[tokio::test]
    async fn ein_falscher_fingerabdruck_scheitert_im_handschlag() {
        let (id_a, k_a, _) = geraet("Mac");
        let (id_b, k_b, g_b) = geraet("Tablet");
        let (id_m, _, _) = geraet("Fremd");
        let dienst_b = Dienst::starten(&id_b, 0, k_b.clone(), g_b).await.unwrap();

        let fehler = koppeln_anfragen(
            &id_a,
            &k_a,
            "127.0.0.1",
            dienst_b.port,
            &id_m.fingerabdruck,
            "Mac",
        )
        .await;
        assert!(fehler.is_err());
        assert!(
            k_b.lock().unwrap().alle().is_empty(),
            "drueben kam nichts an"
        );
    }

    #[tokio::test]
    async fn gepaarte_tauschen_ihre_person_und_buergen_fuereinander() {
        let (id_a, _, g_a) = geraet("Tablet");
        let (id_b, p_b, g_b) = geraet("Telefon");
        let dienst_b = Dienst::starten(&id_b, 0, p_b, g_b.clone()).await.unwrap();

        // Ungepaart: abgewiesen.
        assert!(person_tauschen(
            &id_a,
            g_a.as_ref(),
            "127.0.0.1",
            dienst_b.port,
            &id_b.fingerabdruck
        )
        .await
        .is_err());

        g_b.gepaart(&id_a.fingerabdruck, "Tablet");
        g_a.gepaart(&id_b.fingerabdruck, "Telefon");
        let a = person_tauschen(
            &id_a,
            g_a.as_ref(),
            "127.0.0.1",
            dienst_b.port,
            &id_b.fingerabdruck,
        )
        .await
        .unwrap();
        let b = g_b.person().unwrap();

        assert_eq!(a.personen_id, b.personen_id);
        for p in [&a, &b] {
            assert_eq!(p.gueltige(&[&id_a.fingerabdruck]).len(), 2);
            assert_eq!(p.gueltige(&[&id_b.fingerabdruck]).len(), 2);
        }
    }

    #[tokio::test]
    async fn ein_kontakt_vor_ort_ueber_echtes_tls() {
        use crate::einladen::{Anfrage, KONTAKT};
        let (id_a, _, g_a) = geraet("Annas Telefon");
        let (id_b, p_b, g_b) = geraet("Bens Telefon");
        let dienst_b = Dienst::starten(&id_b, 0, p_b, g_b.clone()).await.unwrap();
        let port = dienst_b.port;
        let fp_b = id_b.fingerabdruck.clone();
        let anna = g_a.person().unwrap();

        let kontakt = Anfrage {
            projekt: KONTAKT.into(),
            projekt_name: String::new(),
            von: "Anna".into(),
            geraet: "Annas Telefon".into(),
            zufall: "za".into(),
        };
        einladen(&id_a, &g_a.einladungen, "127.0.0.1", port, &fp_b, &kontakt)
            .await
            .unwrap();

        // B hat noch nicht bestaetigt: Die Person wird abgewiesen.
        assert!(
            kontakt_aufnahme_senden(&id_a, "127.0.0.1", port, &fp_b, &anna)
                .await
                .is_err()
        );

        g_b.einladungen
            .lock()
            .unwrap()
            .hier_bestaetigen(&id_a.fingerabdruck);
        assert!(
            einladung_nachsehen(&id_a, &g_a.einladungen, "127.0.0.1", port, &fp_b)
                .await
                .unwrap()
        );
        // Eine Person, die sich nicht mit Annas Geraet vorstellt: abgewiesen.
        let (_, _, g_c) = geraet("Carlas Telefon");
        assert!(
            kontakt_aufnahme_senden(&id_a, "127.0.0.1", port, &fp_b, &g_c.person().unwrap())
                .await
                .is_err()
        );
        kontakt_aufnahme_senden(&id_a, "127.0.0.1", port, &fp_b, &anna)
            .await
            .unwrap();
        // Erledigt: drueben ist nichts mehr offen.
        assert!(g_b
            .einladungen
            .lock()
            .unwrap()
            .get(&id_a.fingerabdruck)
            .is_none());
    }

    #[tokio::test]
    async fn eine_einladung_vor_ort_ueber_echtes_tls() {
        use crate::einladen::{Anfrage, Aufnahme};
        use crate::mitglieder::MITGLIED;
        let (id_a, _, g_a) = geraet("Annas Telefon");
        let (id_b, p_b, g_b) = geraet("Bens Telefon");
        let dienst_b = Dienst::starten(&id_b, 0, p_b, g_b.clone()).await.unwrap();
        let port = dienst_b.port;
        let fp_b = id_b.fingerabdruck.clone();

        let mut anna = g_a.person().unwrap();
        anna.name = "Anna".into();
        let mut liste = crate::Mitgliederliste::gruenden(&id_a, &anna, "p1").unwrap();

        let anfrage = Anfrage {
            projekt: "p1".into(),
            projekt_name: "Garten".into(),
            von: "Anna".into(),
            geraet: "Annas Telefon".into(),
            zufall: "za".into(),
        };
        let code_a = einladen(&id_a, &g_a.einladungen, "127.0.0.1", port, &fp_b, &anfrage)
            .await
            .unwrap();
        let bei_b = g_b
            .einladungen
            .lock()
            .unwrap()
            .get(&id_a.fingerabdruck)
            .unwrap()
            .clone();
        assert_eq!(code_a, bei_b.code);
        assert_eq!(
            (bei_b.von.as_str(), bei_b.projekt_name.as_str()),
            ("Anna", "Garten")
        );

        // B hat noch nicht bestaetigt: Es kommt keine Person, und eine
        // Aufnahme wird abgewiesen.
        assert!(
            !einladung_nachsehen(&id_a, &g_a.einladungen, "127.0.0.1", port, &fp_b)
                .await
                .unwrap()
        );
        let ben = g_b.person().unwrap();
        let mut vorschnell = liste.clone();
        vorschnell
            .eintragen(&id_a, "beitritt", &ben.personen_id, "", MITGLIED, &fp_b)
            .unwrap();
        let aufnahme = Aufnahme {
            projekt_name: "Garten".into(),
            mitgliederliste: vorschnell,
            eigentuemer: anna.clone(),
        };
        assert!(aufnahme_senden(&id_a, "127.0.0.1", port, &fp_b, &aufnahme)
            .await
            .is_err());

        // B bestaetigt; A sieht nach, bekommt B's Person, unterschreibt.
        g_b.einladungen
            .lock()
            .unwrap()
            .hier_bestaetigen(&id_a.fingerabdruck);
        assert!(
            einladung_nachsehen(&id_a, &g_a.einladungen, "127.0.0.1", port, &fp_b)
                .await
                .unwrap()
        );
        let b_person = g_a
            .einladungen
            .lock()
            .unwrap()
            .get(&fp_b)
            .unwrap()
            .person
            .clone()
            .unwrap();
        liste
            .eintragen(
                &id_a,
                "beitritt",
                &b_person.personen_id,
                &b_person.name,
                MITGLIED,
                &fp_b,
            )
            .unwrap();
        let aufnahme = Aufnahme {
            projekt_name: "Garten".into(),
            mitgliederliste: liste,
            eigentuemer: anna,
        };
        aufnahme_senden(&id_a, "127.0.0.1", port, &fp_b, &aufnahme)
            .await
            .unwrap();

        let bei_ben = g_b.speicher.lock().await.projekt("p1").unwrap().unwrap();
        assert_eq!(bei_ben.name, "Garten");
        assert_eq!(bei_ben.rolle, MITGLIED);
        assert!(bei_ben.mitgliederliste.is_some());
        assert_eq!(g_b.fremde.lock().unwrap().len(), 1);
        assert!(g_b
            .einladungen
            .lock()
            .unwrap()
            .get(&id_a.fingerabdruck)
            .is_none());
    }

    #[tokio::test]
    async fn ein_mitglied_bekommt_nur_freigegebene_notizen_und_nur_als_mitglied() {
        use crate::freigaben::{Freigabe, LESEN, NOTIZ_MAPPE};
        use crate::mitglieder::MITGLIED;
        use crate::projektnah::{stand_uebernehmen, GETEILTE_NOTIZ};
        use openany_store::{Notiz, Projekt, Protokoll};

        let (id_a, p_a, g_a) = geraet("Annas Telefon");
        let (id_b, _, g_b) = geraet("Bens Telefon");
        let (id_c, _, g_c) = geraet("Fremd");
        let dienst_a = Dienst::starten(&id_a, 0, p_a, g_a.clone()).await.unwrap();
        let port = dienst_a.port;
        let anna = g_a.person().unwrap();
        let ben = g_b.person().unwrap();

        // Annas Projekt mit Ben als Mitglied, auf beiden Geraeten.
        let mut liste = crate::Mitgliederliste::gruenden(&id_a, &anna, "p1").unwrap();
        liste
            .eintragen(
                &id_a,
                "beitritt",
                &ben.personen_id,
                "Ben",
                MITGLIED,
                &id_b.fingerabdruck,
            )
            .unwrap();
        let json = serde_json::to_string(&liste).unwrap();
        let projekt = Projekt {
            uuid: "p1".into(),
            name: "Garten".into(),
            rolle: "owner".into(),
            ..Default::default()
        };
        for g in [&g_a, &g_b] {
            g.speicher
                .lock()
                .await
                .projekt_lokal_schreiben(&projekt, &json)
                .unwrap();
        }
        g_b.person_fremd_merken(anna.clone());

        // Anna: zwei Notizen, nur die Mappe "Garten" ist freigegeben.
        {
            let s = g_a.speicher.lock().await;
            for (id, mappe) in [("n1", "Garten/Beete"), ("n2", "Privat")] {
                s.notiz_schreiben(
                    &Notiz {
                        zk_id: id.into(),
                        titel: format!("Notiz {id}"),
                        inhalt: "Inhalt".into(),
                        mappe: Some(mappe.into()),
                        ..Default::default()
                    },
                    Protokoll::Merken,
                )
                .unwrap();
            }
            let f = Freigabe::unterschreiben(
                &id_a,
                "p1",
                &anna.personen_id,
                NOTIZ_MAPPE,
                "Garten",
                "Garten",
                LESEN,
            )
            .unwrap();
            s.projekt_freigaben_schreiben("p1", &serde_json::to_string(&vec![f]).unwrap())
                .unwrap();
        }

        // Ein Fremder bekommt nichts.
        assert!(
            projekt_stand(&id_c, "127.0.0.1", port, &id_a.fingerabdruck, "p1")
                .await
                .is_err()
        );
        drop(g_c);

        // Ben holt und uebernimmt: nur n1.
        let stand = projekt_stand(&id_b, "127.0.0.1", port, &id_a.fingerabdruck, "p1")
            .await
            .unwrap();
        let bericht = {
            let s = g_b.speicher.lock().await;
            stand_uebernehmen(&s, g_b.as_ref(), "p1", &id_a.fingerabdruck, &stand).unwrap()
        };
        assert_eq!((bericht.freigaben, bericht.notizen), (1, 1));
        let bei_ben = g_b
            .speicher
            .lock()
            .await
            .projektsachen("p1", GETEILTE_NOTIZ)
            .unwrap();
        assert_eq!(bei_ben.len(), 1);
        assert_eq!(bei_ben[0].text("titel"), "Notiz n1");

        // Anna nimmt die Freigabe zurueck: Bei Ben verschwindet die Notiz.
        std::thread::sleep(std::time::Duration::from_millis(5));
        {
            let s = g_a.speicher.lock().await;
            let mut alle: Vec<Freigabe> =
                serde_json::from_str(&s.projekt_freigaben("p1").unwrap().unwrap()).unwrap();
            alle.push(
                Freigabe::unterschreiben(
                    &id_a,
                    "p1",
                    &anna.personen_id,
                    NOTIZ_MAPPE,
                    "Garten",
                    "Garten",
                    "",
                )
                .unwrap(),
            );
            s.projekt_freigaben_schreiben("p1", &serde_json::to_string(&alle).unwrap())
                .unwrap();
        }
        let stand = projekt_stand(&id_b, "127.0.0.1", port, &id_a.fingerabdruck, "p1")
            .await
            .unwrap();
        {
            let s = g_b.speicher.lock().await;
            stand_uebernehmen(&s, g_b.as_ref(), "p1", &id_a.fingerabdruck, &stand).unwrap();
        }
        assert!(g_b
            .speicher
            .lock()
            .await
            .projektsachen("p1", GETEILTE_NOTIZ)
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn eine_freigegebene_datei_reist_mit_ihren_bytes_nur_zu_mitgliedern() {
        use crate::freigaben::{Freigabe, LESEN, ORDNER};
        use crate::mitglieder::MITGLIED;
        use crate::projektnah::{stand_uebernehmen, GETEILTE_DATEI};
        use openany_store::{Datei, Projekt, Protokoll};

        let (id_a, p_a, g_a) = geraet("Annas Telefon");
        let (id_b, _, g_b) = geraet("Bens Telefon");
        let (id_c, _, _) = geraet("Fremd");
        let dienst_a = Dienst::starten(&id_a, 0, p_a, g_a.clone()).await.unwrap();
        let port = dienst_a.port;
        let anna = g_a.person().unwrap();
        let ben = g_b.person().unwrap();

        let mut liste = crate::Mitgliederliste::gruenden(&id_a, &anna, "p1").unwrap();
        liste
            .eintragen(
                &id_a,
                "beitritt",
                &ben.personen_id,
                "Ben",
                MITGLIED,
                &id_b.fingerabdruck,
            )
            .unwrap();
        let json = serde_json::to_string(&liste).unwrap();
        let projekt = Projekt {
            uuid: "p1".into(),
            name: "Garten".into(),
            rolle: "owner".into(),
            ..Default::default()
        };
        for g in [&g_a, &g_b] {
            g.speicher
                .lock()
                .await
                .projekt_lokal_schreiben(&projekt, &json)
                .unwrap();
        }
        g_b.person_fremd_merken(anna.clone());

        // Anna: Ordner "Pläne" mit plan.pdf, daneben privat.pdf.
        let ablegen = |text: &[u8]| {
            let mut l = g_a.inhalte.ladung().unwrap();
            l.schreiben(text).unwrap();
            g_a.inhalte.ablegen(l).unwrap()
        };
        let (plan, plan_groesse) = ablegen(b"%PDF-1.4 Plan");
        let (privat, _) = ablegen(b"%PDF-1.4 Privat");
        {
            let s = g_a.speicher.lock().await;
            let datei = |uuid: &str,
                         ordner: bool,
                         eltern: Option<&str>,
                         name: &str,
                         abdruck: Option<&str>,
                         groesse: u64| Datei {
                uuid: uuid.into(),
                zone: "documents".into(),
                ist_ordner: ordner,
                eltern: eltern.map(Into::into),
                name: name.into(),
                groesse,
                mime: if ordner {
                    String::new()
                } else {
                    "application/pdf".into()
                },
                abdruck: abdruck.map(Into::into),
                ..Default::default()
            };
            s.datei_schreiben(
                &datei("o1", true, None, "Pläne", None, 0),
                Protokoll::Merken,
            )
            .unwrap();
            s.datei_schreiben(
                &datei(
                    "d1",
                    false,
                    Some("o1"),
                    "plan.pdf",
                    Some(&plan),
                    plan_groesse,
                ),
                Protokoll::Merken,
            )
            .unwrap();
            s.datei_schreiben(
                &datei("d2", false, None, "privat.pdf", Some(&privat), 15),
                Protokoll::Merken,
            )
            .unwrap();
            let f = Freigabe::unterschreiben(
                &id_a,
                "p1",
                &anna.personen_id,
                ORDNER,
                "o1",
                "Pläne",
                LESEN,
            )
            .unwrap();
            s.projekt_freigaben_schreiben("p1", &serde_json::to_string(&vec![f]).unwrap())
                .unwrap();
        }

        // Ben gleicht ab: plan.pdf steht da, privat.pdf nicht.
        let stand = projekt_stand(&id_b, "127.0.0.1", port, &id_a.fingerabdruck, "p1")
            .await
            .unwrap();
        let bericht = {
            let s = g_b.speicher.lock().await;
            stand_uebernehmen(&s, g_b.as_ref(), "p1", &id_a.fingerabdruck, &stand).unwrap()
        };
        assert_eq!(bericht.dateien, 1);
        let bei_ben = g_b
            .speicher
            .lock()
            .await
            .projektsachen("p1", GETEILTE_DATEI)
            .unwrap();
        assert_eq!(bei_ben[0].text("name"), "plan.pdf");
        assert_eq!(bei_ben[0].text("zone"), "documents");

        // Die Bytes: Ben bekommt plan.pdf ...
        projekt_inhalt_holen(
            &id_b,
            "127.0.0.1",
            port,
            &id_a.fingerabdruck,
            "p1",
            &plan,
            plan_groesse,
            &g_b.inhalte,
        )
        .await
        .unwrap();
        assert!(g_b.inhalte.hat(&plan));
        // ... aber nicht privat.pdf, und ein Fremder gar nichts.
        assert!(projekt_inhalt_holen(
            &id_b,
            "127.0.0.1",
            port,
            &id_a.fingerabdruck,
            "p1",
            &privat,
            15,
            &g_b.inhalte
        )
        .await
        .is_err());
        let fremd = openany_store::Inhalte::oeffnen(
            std::env::temp_dir().join(format!("oa-fremd-{}", uuid::Uuid::new_v4())),
        )
        .unwrap();
        assert!(projekt_inhalt_holen(
            &id_c,
            "127.0.0.1",
            port,
            &id_a.fingerabdruck,
            "p1",
            &plan,
            plan_groesse,
            &fremd
        )
        .await
        .is_err());

        // Ein Original, das bei Anna nur „bei Bedarf" liegt: Annas Geraet
        // besorgt es erst (hier nach einer halben Sekunde), Ben wartet.
        let spaeter = b"%PDF-1.4 erst vom Server".to_vec();
        let abdruck_spaeter = {
            use sha2::{Digest, Sha256};
            Sha256::digest(&spaeter)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        g_a.speicher
            .lock()
            .await
            .datei_schreiben(
                &Datei {
                    uuid: "d3".into(),
                    zone: "documents".into(),
                    eltern: Some("o1".into()),
                    name: "spaeter.pdf".into(),
                    groesse: spaeter.len() as u64,
                    mime: "application/pdf".into(),
                    abdruck: Some(abdruck_spaeter.clone()),
                    ..Default::default()
                },
                Protokoll::Merken,
            )
            .unwrap();
        assert!(!g_a.inhalte.hat(&abdruck_spaeter));
        g_a.nachschub
            .lock()
            .unwrap()
            .insert(abdruck_spaeter.clone(), spaeter.clone());
        projekt_inhalt_holen(
            &id_b,
            "127.0.0.1",
            port,
            &id_a.fingerabdruck,
            "p1",
            &abdruck_spaeter,
            spaeter.len() as u64,
            &g_b.inhalte,
        )
        .await
        .unwrap();
        assert!(g_b.inhalte.hat(&abdruck_spaeter));
    }

    #[tokio::test]
    async fn entfernte_erfahren_es_und_wer_geht_sagt_es_vorher() {
        use crate::mitglieder::MITGLIED;
        use crate::projektnah::stand_uebernehmen;
        use openany_store::Projekt;

        let (id_a, p_a, g_a) = geraet("Annas Telefon");
        let (id_b, _, g_b) = geraet("Bens Telefon");
        let dienst_a = Dienst::starten(&id_a, 0, p_a, g_a.clone()).await.unwrap();
        let port = dienst_a.port;
        let anna = g_a.person().unwrap();
        let ben = g_b.person().unwrap();
        let mut liste = crate::Mitgliederliste::gruenden(&id_a, &anna, "p1").unwrap();
        liste
            .eintragen(
                &id_a,
                "beitritt",
                &ben.personen_id,
                "Ben",
                MITGLIED,
                &id_b.fingerabdruck,
            )
            .unwrap();
        let projekt = Projekt {
            uuid: "p1".into(),
            name: "Garten".into(),
            rolle: "owner".into(),
            ..Default::default()
        };
        let schreiben = |l: &crate::Mitgliederliste| serde_json::to_string(l).unwrap();
        for g in [&g_a, &g_b] {
            g.speicher
                .lock()
                .await
                .projekt_lokal_schreiben(&projekt, &schreiben(&liste))
                .unwrap();
        }
        g_b.person_fremd_merken(anna.clone());

        // 1. Ben tritt aus: Er schickt die fortgesetzte Liste zu Anna.
        let mut austritt = liste.clone();
        austritt
            .eintragen(
                &id_b,
                "austritt",
                &ben.personen_id,
                "Ben",
                "",
                &id_b.fingerabdruck,
            )
            .unwrap();
        liste_senden(&id_b, "127.0.0.1", port, &id_a.fingerabdruck, &austritt)
            .await
            .unwrap();
        let bei_anna = crate::projektnah::lesen(&*g_a.speicher.lock().await, "p1")
            .unwrap()
            .1;
        assert_eq!(bei_anna.mitglieder(&|_| None).unwrap().len(), 1);
        // Eine Liste, die nicht fortsetzt, nimmt Anna nicht an.
        assert!(
            liste_senden(&id_b, "127.0.0.1", port, &id_a.fingerabdruck, &liste)
                .await
                .is_err()
        );

        // 2. Anna laedt Ben wieder ein und entfernt ihn dann.
        let mut neu = bei_anna.clone();
        neu.eintragen(
            &id_a,
            "beitritt",
            &ben.personen_id,
            "Ben",
            MITGLIED,
            &id_b.fingerabdruck,
        )
        .unwrap();
        g_b.speicher
            .lock()
            .await
            .projekt_lokal_schreiben(&projekt, &schreiben(&neu))
            .unwrap();
        neu.eintragen(
            &id_a,
            "austritt",
            &ben.personen_id,
            "Ben",
            "",
            &id_b.fingerabdruck,
        )
        .unwrap();
        g_a.speicher
            .lock()
            .await
            .projekt_lokal_schreiben(&projekt, &schreiben(&neu))
            .unwrap();

        // Ben holt noch die Liste -- und erfaehrt, dass er draussen ist.
        let stand = projekt_stand(&id_b, "127.0.0.1", port, &id_a.fingerabdruck, "p1")
            .await
            .unwrap();
        assert!(stand.freigaben.is_empty() && stand.notizen.is_empty());
        let bericht = {
            let s = g_b.speicher.lock().await;
            stand_uebernehmen(&s, g_b.as_ref(), "p1", &id_a.fingerabdruck, &stand).unwrap()
        };
        assert!(bericht.nicht_mehr_mitglied);
    }

    #[tokio::test]
    async fn der_chat_kommt_sofort_an_und_reist_mit_dem_stand() {
        use crate::chat::Nachricht;
        use crate::mitglieder::MITGLIED;
        use crate::projektnah::{chat_lesen, stand_uebernehmen};
        use openany_store::Projekt;

        let (id_a, p_a, g_a) = geraet("Annas Telefon");
        let (id_b, _, g_b) = geraet("Bens Telefon");
        let (id_c, _, _) = geraet("Fremd");
        let dienst_a = Dienst::starten(&id_a, 0, p_a, g_a.clone()).await.unwrap();
        let port = dienst_a.port;
        let anna = g_a.person().unwrap();
        let ben = g_b.person().unwrap();
        let mut liste = crate::Mitgliederliste::gruenden(&id_a, &anna, "p1").unwrap();
        liste
            .eintragen(
                &id_a,
                "beitritt",
                &ben.personen_id,
                "Ben",
                MITGLIED,
                &id_b.fingerabdruck,
            )
            .unwrap();
        let projekt = Projekt {
            uuid: "p1".into(),
            name: "Garten".into(),
            rolle: "owner".into(),
            ..Default::default()
        };
        let json = serde_json::to_string(&liste).unwrap();
        for g in [&g_a, &g_b] {
            g.speicher
                .lock()
                .await
                .projekt_lokal_schreiben(&projekt, &json)
                .unwrap();
        }
        g_b.person_fremd_merken(anna.clone());

        // Ben schreibt (bei sich abgelegt, wie es die App tut) -- sofort bei Anna.
        let hallo =
            Nachricht::schreiben(&id_b, "p1", &ben.personen_id, "Ben", "Hallo Anna!").unwrap();
        crate::projektnah::chat_aufnehmen(
            &*g_b.speicher.lock().await,
            g_b.as_ref(),
            "p1",
            std::slice::from_ref(&hallo),
        )
        .unwrap();
        chat_senden(
            &id_b,
            "127.0.0.1",
            port,
            &id_a.fingerabdruck,
            "p1",
            std::slice::from_ref(&hallo),
            &[],
        )
        .await
        .unwrap();
        let bei_anna = chat_lesen(&*g_a.speicher.lock().await, "p1").unwrap();
        assert_eq!(bei_anna.len(), 1);
        assert_eq!(bei_anna[0].text, "Hallo Anna!");

        // Ein Fremder: abgewiesen.
        let spam = Nachricht::schreiben(&id_c, "p1", "x", "X", "Spam").unwrap();
        assert!(chat_senden(
            &id_c,
            "127.0.0.1",
            port,
            &id_a.fingerabdruck,
            "p1",
            &[spam],
            &[]
        )
        .await
        .is_err());

        // Annas Antwort kommt bei Ben mit dem Stand an -- doppelt zaehlt nichts.
        let antwort =
            Nachricht::schreiben(&id_a, "p1", &anna.personen_id, "Anna", "Hallo Ben!").unwrap();
        crate::projektnah::chat_aufnehmen(
            &*g_a.speicher.lock().await,
            g_a.as_ref(),
            "p1",
            &[antwort],
        )
        .unwrap();
        let stand = projekt_stand(&id_b, "127.0.0.1", port, &id_a.fingerabdruck, "p1")
            .await
            .unwrap();
        let bericht = {
            let s = g_b.speicher.lock().await;
            stand_uebernehmen(&s, g_b.as_ref(), "p1", &id_a.fingerabdruck, &stand).unwrap()
        };
        assert_eq!(
            bericht.chat, 1,
            "nur Annas Antwort ist neu -- Bens eigene hatte Ben nicht"
        );
        let bei_ben = chat_lesen(&*g_b.speicher.lock().await, "p1").unwrap();
        assert_eq!(
            bei_ben.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(),
            ["Hallo Anna!", "Hallo Ben!"]
        );
    }

    #[tokio::test]
    async fn eine_direktnachricht_kommt_nur_echt_und_nur_an_die_richtige_person() {
        use crate::direkt::{DirektNachricht, Wer, KONTO};

        let (id_a, _, g_a) = geraet("Annas Telefon");
        let (id_b, p_b, g_b) = geraet("Bens Telefon");
        let (id_c, _, _) = geraet("Fremd");
        let dienst_b = Dienst::starten(&id_b, 0, p_b, g_b.clone()).await.unwrap();
        let port = dienst_b.port;

        // Wer ist das Geraet? Jeder darf fragen.
        let ben = wer(&id_a, "127.0.0.1", port, &id_b.fingerabdruck)
            .await
            .unwrap();
        assert_eq!(ben.personen_id, g_b.person().unwrap().personen_id);

        let anna = Wer {
            personen_id: g_a.person().unwrap().personen_id,
            name: "Anna".into(),
        };
        let hallo =
            DirektNachricht::schreiben(&id_a, &anna, &ben.personen_id, "Hallo Ben").unwrap();
        nachricht_senden(&id_a, "127.0.0.1", port, &id_b.fingerabdruck, &hallo)
            .await
            .unwrap();
        let bei_ben = g_b
            .speicher
            .lock()
            .await
            .nachricht(KONTO, &hallo.id)
            .unwrap()
            .unwrap();
        assert_eq!(bei_ben.text, "Hallo Ben");
        assert_eq!(bei_ben.raum, anna.personen_id);
        assert_eq!(bei_ben.gegenueber.as_deref(), Some("Anna"));
        assert!(!bei_ben.von_mir);

        // Ein anderes Geraet reicht Annas Nachricht ein: nicht echt.
        assert!(
            nachricht_senden(&id_c, "127.0.0.1", port, &id_b.fingerabdruck, &hallo)
                .await
                .is_err()
        );
        // An jemand anderen: abgelehnt -- mit Grund, nicht „nicht erreichbar".
        let falsch = DirektNachricht::schreiben(&id_a, &anna, "p-jemand", "Hallo?").unwrap();
        assert_eq!(
            nachricht_zustellen(&id_a, "127.0.0.1", port, &id_b.fingerabdruck, &falsch).await,
            Zustellung::Abgelehnt(crate::direkt::grund::NICHT_ANGENOMMEN.into())
        );
        assert!(g_b
            .speicher
            .lock()
            .await
            .nachricht(KONTO, &falsch.id)
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn bearbeiten_nur_mit_sperre_beim_fuehrenden_geraet() {
        use crate::freigaben::{Freigabe, BEARBEITEN, LESEN, NOTIZ_MAPPE};
        use crate::mitglieder::MITGLIED;
        use openany_store::{Notiz, Projekt, Protokoll};

        let (id_a, p_a, g_a) = geraet("Annas Telefon");
        let (id_b, _, g_b) = geraet("Bens Telefon");
        let dienst_a = Dienst::starten(&id_a, 0, p_a, g_a.clone()).await.unwrap();
        let port = dienst_a.port;
        let fp_a = id_a.fingerabdruck.clone();
        let anna = g_a.person().unwrap();
        let ben = g_b.person().unwrap();
        let mut liste = crate::Mitgliederliste::gruenden(&id_a, &anna, "p1").unwrap();
        liste
            .eintragen(
                &id_a,
                "beitritt",
                &ben.personen_id,
                "Ben",
                MITGLIED,
                &id_b.fingerabdruck,
            )
            .unwrap();
        let projekt = Projekt {
            uuid: "p1".into(),
            name: "Garten".into(),
            rolle: "owner".into(),
            ..Default::default()
        };
        {
            let s = g_a.speicher.lock().await;
            s.projekt_lokal_schreiben(&projekt, &serde_json::to_string(&liste).unwrap())
                .unwrap();
            for (id, mappe) in [("n1", "Garten"), ("n2", "Lesen")] {
                s.notiz_schreiben(
                    &Notiz {
                        zk_id: id.into(),
                        titel: "Beete".into(),
                        inhalt: "Tomaten".into(),
                        mappe: Some(mappe.into()),
                        ..Default::default()
                    },
                    Protokoll::Merken,
                )
                .unwrap();
            }
            let f = vec![
                Freigabe::unterschreiben(
                    &id_a,
                    "p1",
                    &anna.personen_id,
                    NOTIZ_MAPPE,
                    "Garten",
                    "Garten",
                    BEARBEITEN,
                )
                .unwrap(),
                Freigabe::unterschreiben(
                    &id_a,
                    "p1",
                    &anna.personen_id,
                    NOTIZ_MAPPE,
                    "Lesen",
                    "Lesen",
                    LESEN,
                )
                .unwrap(),
            ];
            s.projekt_freigaben_schreiben("p1", &serde_json::to_string(&f).unwrap())
                .unwrap();
        }

        // Nur lesen: keine Sperre.
        assert!(notiz_sperren(&id_b, "127.0.0.1", port, &fp_a, "p1", "n2")
            .await
            .is_err());

        // Anna schreibt selbst gerade: Ben bekommt sie nicht.
        let anna_halter = crate::sperren::Halter {
            personen_id: anna.personen_id.clone(),
            name: "Anna".into(),
            geraet: String::new(),
        };
        g_a.sperren
            .lock()
            .unwrap()
            .nehmen("n1", anna_halter.clone())
            .unwrap();
        let e = notiz_sperren(&id_b, "127.0.0.1", port, &fp_a, "p1", "n1")
            .await
            .unwrap_err();
        assert!(e.contains("Anna"), "{e}");
        g_a.sperren.lock().unwrap().loslassen("n1", &anna_halter);

        // Speichern ohne Sperre: nein.
        assert!(
            notiz_speichern(&id_b, "127.0.0.1", port, &fp_a, "p1", "n1", "Beete", "x")
                .await
                .is_err()
        );

        // Ben sperrt, bekommt den Inhalt, speichert -- in Annas Notizbuch.
        let inhalt = notiz_sperren(&id_b, "127.0.0.1", port, &fp_a, "p1", "n1")
            .await
            .unwrap();
        assert_eq!(inhalt.inhalt, "Tomaten");
        notiz_speichern(
            &id_b,
            "127.0.0.1",
            port,
            &fp_a,
            "p1",
            "n1",
            "Beete",
            "Tomaten und Bohnen",
        )
        .await
        .unwrap();
        assert_eq!(
            g_a.speicher
                .lock()
                .await
                .notiz("n1")
                .unwrap()
                .unwrap()
                .inhalt,
            "Tomaten und Bohnen"
        );
        // Solange Ben haelt, wird Anna abgewiesen.
        assert!(g_a
            .sperren
            .lock()
            .unwrap()
            .nehmen("n1", anna_halter.clone())
            .is_err());

        // Ben schliesst: frei.
        notiz_entsperren(&id_b, "127.0.0.1", port, &fp_a, "p1", "n1")
            .await
            .unwrap();
        assert!(g_a
            .sperren
            .lock()
            .unwrap()
            .nehmen("n1", anna_halter)
            .is_ok());
    }
}
