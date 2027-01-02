//! Nachrichten: Matrix, Ende-zu-Ende **auf diesem Geraet**.
//!
//! Das Telefon ist selbst ein Matrix-Geraet mit eigenen Schluesseln. openany.de sieht keine Zeile, und
//! der Verlauf reist auch nicht ueber den Abgleich (Schema-Stand 11).
//!
//! **Die Kiste `matrix/core`**: anmelden, wieder aufnehmen, senden,
//! abgleichen, abmelden -- hier gerufen von Tauri-Befehlen.
//!
//! **Der Abgleich laeuft, solange das Fenster offen ist.** Im Hintergrund
//! (`hintergrund.rs`) gibt es ihn nicht: Ein dauerhafter Sync braeuchte einen
//! Vordergrunddienst mit Benachrichtigung, und das ist eine eigene
//! Entscheidung.
//!
//! **Mehrere Konten, ein Verlauf.** Jedes Konto hat
//! seine Sitzung, seinen SDK-Speicher und seinen Abgleich; jede Nachricht
//! weiss, zu welchem sie gehoert (Schema-Stand 16). Eine Antwort geht von dem
//! Konto, bei dem die Nachricht ankam; das erste ist das Standard-Konto.
//!
//! **Offen: die Geraete-Verifizierung** (Emoji-Vergleich). Ohne sie steht
//! dieses Geraet bei den Gegenuebern als "nicht verifiziert". Nachrichten
//! gehen trotzdem verschluesselt hin und her; die Oberflaeche sagt es.

use crate::{fehler, Zustand};
use anyid_client::Tokenspeicher;
use openany_matrix_core as matrix;
use openany_store::Nachricht;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::Manager;

mod abgleich;
mod anmelden;
mod push;
mod sitzungen;
mod verlauf;

pub(crate) use abgleich::*;
pub(crate) use anmelden::*;
pub(crate) use push::*;
pub(crate) use sitzungen::*;
pub(crate) use verlauf::*;

/// Was aufbewahrt wird, um die Sitzung wieder aufzunehmen -- im Tresor und
/// damit auch in der Sicherungsdatei (docs/plan-sichern-und-leeren.md).
#[derive(Serialize, Deserialize, Clone)]
struct Sitzung {
    homeserver: String,
    mxid: String,
    device_id: String,
    access_token: String,
    /// Schluessel fuer den verschluesselten Speicher des SDK -- je Geraet
    /// zufaellig, einmal erzeugt.
    passphrase: String,
    /// Der Ordner des SDK-Speichers unter dem Programmordner. Das erste
    /// Konto (aus der Zeit mit nur einem) liegt in `matrix`.
    #[serde(default = "erster_ordner")]
    ordner: String,
    /// Das Passwort vom Anmelden. Die Sitzung braucht es nicht; aufbewahrt
    /// wird es, damit es mit der Sicherung nicht verloren geht und ein
    /// weiteres Geraet sich ohne Nachfrage anmelden kann. `None` bei Konten,
    /// die vor dem Aufbewahren angemeldet wurden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    passwort: Option<String>,
    /// Der Wiederherstellungsschluessel (oder die Sicherheitsphrase), sobald
    /// dieses Geraet ihn kennt: eingegeben ([`matrix_bestaetigen`]) oder
    /// angelegt ([`matrix_sicherung_anlegen`]). Aus demselben Grund.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wiederherstellung: Option<String>,
}

fn erster_ordner() -> String {
    "matrix".into()
}

/// Ein laufender Abgleich mit dem Homeserver.
pub struct Lauf {
    client: matrix::Client,
    aufgabe: tauri::async_runtime::JoinHandle<()>,
}

impl Lauf {
    fn laeuft(&self) -> bool {
        !self.aufgabe.inner().is_finished()
    }
}

/// Die Sitzung traegt auch die Passphrase fuer den Speicher des SDK -- sie
/// gehoert deshalb in den Tresor wie die beiden anderen Ausweise.
fn sitzungsablage(zustand: &Zustand) -> Box<dyn Tokenspeicher + Send + Sync> {
    crate::konto::tresor::ablage(zustand.ordner.join("ausweise").join("matrix-sitzung"))
}

fn speicherordner(zustand: &Zustand, s: &Sitzung) -> PathBuf {
    zustand.ordner.join(&s.ordner)
}

/// Alle Sitzungen, das Standard-Konto zuerst.
fn sitzungen(zustand: &Zustand) -> Vec<Sitzung> {
    sitzungen_in(&*sitzungsablage(zustand))
}

fn sitzung(zustand: &Zustand, mxid: &str) -> Option<Sitzung> {
    sitzungen(zustand).into_iter().find(|s| s.mxid == mxid)
}

fn sitzungen_speichern(zustand: &Zustand, liste: &[Sitzung]) -> Result<(), String> {
    if liste.is_empty() {
        return sitzungsablage(zustand).vergessen().map_err(fehler);
    }
    sitzungsablage(zustand)
        .schreiben(&serde_json::to_string(liste).map_err(fehler)?)
        .map_err(fehler)
}

/// Ein Matrix-Zugang, wie er zu einem gekoppelten Gerät reist
/// (docs/plan-geraetepaket.md): ohne Sitzung -- das Gerät meldet sich selbst
/// an und hat dann seine eigene.
#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Zugang {
    homeserver: String,
    mxid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    passwort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wiederherstellung: Option<String>,
}

/// Mitgereiste Zugänge, die sich hier noch nicht angemeldet haben -- im
/// Tresor, sie tragen Passwörter.
fn wartende_ablage(zustand: &Zustand) -> Box<dyn Tokenspeicher + Send + Sync> {
    crate::konto::tresor::ablage(zustand.ordner.join("ausweise").join("matrix-wartet"))
}

fn wartende(ablage: &dyn Tokenspeicher) -> Result<Vec<Zugang>, String> {
    match ablage.lesen().map_err(fehler)? {
        Some(roh) => serde_json::from_str(&roh).map_err(fehler),
        None => Ok(Vec::new()),
    }
}

fn sitzungen_in(ablage: &dyn Tokenspeicher) -> Vec<Sitzung> {
    ablage
        .lesen()
        .ok()
        .flatten()
        .and_then(|roh| serde_json::from_str(&roh).ok())
        .unwrap_or_default()
}

/// Die Matrix-Zugänge für den Geheimnis-Stand (geheimnisse.rs): angemeldete
/// und noch wartende, je Kennung einmal. Liest den Tresor streng: Eine leere
/// Liste hieße für die anderen Geräte „alle getrennt“.
pub(crate) fn fuer_stand(zustand: &Zustand) -> Result<Vec<(String, serde_json::Value)>, String> {
    let angemeldet: Vec<Sitzung> = match sitzungsablage(zustand).lesen().map_err(fehler)? {
        Some(roh) => serde_json::from_str(&roh).map_err(fehler)?,
        None => Vec::new(),
    };
    let mut zugaenge: Vec<Zugang> = angemeldet
        .into_iter()
        .map(|s| Zugang {
            homeserver: s.homeserver,
            mxid: s.mxid,
            passwort: s.passwort,
            wiederherstellung: s.wiederherstellung,
        })
        .collect();
    for w in wartende(&*wartende_ablage(zustand))? {
        if !zugaenge.iter().any(|z| z.mxid == w.mxid) {
            zugaenge.push(w);
        }
    }
    Ok(zugaenge
        .into_iter()
        .filter_map(|z| Some((z.mxid.clone(), serde_json::to_value(&z).ok()?)))
        .collect())
}

/// Matrix-Zugänge eines gekoppelten Geräts ergänzen: nur Kennungen, die
/// hier weder angemeldet sind noch warten. Gibt zurück, wie viele dazukamen.
pub(crate) fn ergaenzen(zustand: &Zustand, werte: &[serde_json::Value]) -> Result<u32, String> {
    ergaenzen_in(&*sitzungsablage(zustand), &*wartende_ablage(zustand), werte)
}

fn ergaenzen_in(
    sitzungen: &dyn Tokenspeicher,
    wartend: &dyn Tokenspeicher,
    werte: &[serde_json::Value],
) -> Result<u32, String> {
    let angemeldet: Vec<String> = sitzungen_in(sitzungen)
        .into_iter()
        .map(|s| s.mxid)
        .collect();
    let mut liste = wartende(wartend)?;
    let mut neu = 0;
    for wert in werte {
        let Ok(z) = serde_json::from_value::<Zugang>(wert.clone()) else {
            continue;
        };
        if z.mxid.is_empty()
            || angemeldet.contains(&z.mxid)
            || liste.iter().any(|w| w.mxid == z.mxid)
        {
            continue;
        }
        liste.push(z);
        neu += 1;
    }
    if neu > 0 {
        wartend
            .schreiben(&serde_json::to_string(&liste).map_err(fehler)?)
            .map_err(fehler)?;
    }
    Ok(neu)
}

/// Zugänge eines gekoppelten Geräts ersetzen (K6): Passwort und
/// Wiederherstellungsschlüssel einer angemeldeten Sitzung, sonst den
/// wartenden Zugang. Die Sitzung selbst bleibt. Gibt zurück, wie viele.
pub(crate) fn ersetzen(zustand: &Zustand, werte: &[serde_json::Value]) -> Result<u32, String> {
    ersetzen_in(&*sitzungsablage(zustand), &*wartende_ablage(zustand), werte)
}

fn ersetzen_in(
    sitzungen: &dyn Tokenspeicher,
    wartend: &dyn Tokenspeicher,
    werte: &[serde_json::Value],
) -> Result<u32, String> {
    // Streng gelesen: Ließe sich der Tresor nicht lesen, schriebe das
    // Ersetzen eine leere Liste.
    let mut angemeldet: Vec<Sitzung> = match sitzungen.lesen().map_err(fehler)? {
        Some(roh) => serde_json::from_str(&roh).map_err(fehler)?,
        None => Vec::new(),
    };
    let mut liste = wartende(wartend)?;
    let (mut in_sitzung, mut in_warteliste) = (0, 0);
    for wert in werte {
        let Ok(z) = serde_json::from_value::<Zugang>(wert.clone()) else {
            continue;
        };
        if let Some(s) = angemeldet.iter_mut().find(|s| s.mxid == z.mxid) {
            s.passwort = z.passwort;
            s.wiederherstellung = z.wiederherstellung;
            in_sitzung += 1;
        } else if let Some(w) = liste.iter_mut().find(|w| w.mxid == z.mxid) {
            *w = z;
            in_warteliste += 1;
        }
    }
    if in_sitzung > 0 {
        sitzungen
            .schreiben(&serde_json::to_string(&angemeldet).map_err(fehler)?)
            .map_err(fehler)?;
    }
    if in_warteliste > 0 {
        wartend
            .schreiben(&serde_json::to_string(&liste).map_err(fehler)?)
            .map_err(fehler)?;
    }
    Ok(in_sitzung + in_warteliste)
}

/// Einen Zugang trennen, weil er auf einem gekoppelten Gerät getrennt wurde
/// (K6): angemeldet heißt abmelden, wartend heißt aus der Liste.
pub(crate) async fn trennen(zustand: &Zustand, mxid: &str) -> Result<(), String> {
    if sitzung(zustand, mxid).is_some() {
        abmelden(zustand, mxid).await?;
    }
    wartend_entfernen(zustand, mxid)
}

fn wiederaufnahme<'a>(s: &'a Sitzung) -> matrix::Wiederaufnahme<'a> {
    matrix::Wiederaufnahme {
        homeserver: &s.homeserver,
        mxid: &s.mxid,
        device_id: &s.device_id,
        access_token: &s.access_token,
    }
}

/// Eine Kennung aus der Ansicht: `<konto> <event_id>` (beide ohne
/// Leerzeichen). Ohne Konto -- eine Zeile von vor Stand 16, die noch offen
/// war -- das Standard-Konto.
fn teilen(zustand: &Zustand, id: &str) -> (String, String) {
    match id.split_once(' ') {
        Some((konto, ereignis)) => (konto.to_string(), ereignis.to_string()),
        None => (
            sitzungen(zustand)
                .first()
                .map(|s| s.mxid.clone())
                .unwrap_or_default(),
            id.to_string(),
        ),
    }
}

/* ── Was die Oberflaeche sieht ─────────────────────────────────────────── */

#[derive(Serialize)]
pub struct KontoLage {
    mxid: String,
    homeserver: String,
    /// Steht der Abgleich gerade?
    laeuft: bool,
    /// Warum er zuletzt abbrach -- `None`, wenn nichts war.
    fehler: Option<String>,
}

#[derive(Serialize)]
pub struct NachrichtenLage {
    /// Die verbundenen Konten, das Standard-Konto zuerst.
    konten: Vec<KontoLage>,
    /// Das Standard-Konto -- `None` ohne Konto. Für wen nur wissen will, ob
    /// Matrix geht.
    mxid: Option<String>,
    ungelesen: usize,
    /// Mit einer openany-Instanz gekoppelt? Ohne Kopplung gibt es den Weg
    /// „openany" nicht (local-first: nur zeigen, was hier geht).
    server: bool,
    /// Mitgereiste Zugänge, die sich hier noch nicht angemeldet haben.
    wartend: Vec<WartendLage>,
}

#[derive(Serialize)]
pub struct WartendLage {
    mxid: String,
    homeserver: String,
    /// Kam ohne Passwort mit (vor dem Aufbewahren angemeldet).
    passwort_fehlt: bool,
    /// Warum das Anmelden zuletzt nicht ging.
    fehler: Option<String>,
}

/// In derselben Form wie drueben (`MessageResource`), damit die Ansicht
/// dieselben Felder liest: `id`, `body`, `created_at`, `read_at`, `peer`.
#[derive(Serialize)]
pub struct NachrichtAnzeige {
    id: String,
    body: String,
    /// `matrix` oder `openany` -- die Ansicht zeigt es an der Zeile, denn die
    /// beiden Wege haben verschiedene Zusagen: Was ueber Matrix geht, sieht
    /// openany.de nicht; was intern geht, liegt auf dem Server.
    transport: &'static str,
    created_at: String,
    read_at: Option<String>,
    von_mir: bool,
    peer: Option<String>,
    /// Ein Anhang, ohne seine Bytes -- die holt `nachricht_anhang`.
    anhang: Option<AnhangAnzeige>,
    /// E-Mail: alle Anhänge (eine Mail kann mehrere tragen).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    anhaenge: Vec<AnhangAnzeige>,
    /// E-Mail: der Betreff.
    #[serde(skip_serializing_if = "Option::is_none")]
    betreff: Option<String>,
    /// E-Mail: an wen eine Antwort geht (die Adresse, auch wenn `peer` einen
    /// Namen aus dem Adressbuch zeigt).
    #[serde(skip_serializing_if = "Option::is_none")]
    antwort_an: Option<String>,
    /// Matrix und E-Mail: über welches eigene Konto (Kennung, Adresse). Eine
    /// Antwort geht von dort.
    #[serde(skip_serializing_if = "Option::is_none")]
    konto: Option<String>,
    /// E-Mail: `verschluesselt` oder `unlesbar` (Schlüssel fehlt).
    #[serde(skip_serializing_if = "Option::is_none")]
    pgp: Option<String>,
    /// openany Ende-zu-Ende (direktpost.rs): `verschluesselt` oder
    /// `unlesbar` (nicht fuer dieses Geraet, oder die Unterschrift passt nicht).
    #[serde(skip_serializing_if = "Option::is_none")]
    e2e: Option<String>,
    /// Sicherheitsnummer des Gegenuebers (2c): `geprueft` oder `geaendert`.
    #[serde(skip_serializing_if = "Option::is_none")]
    e2e_geprueft: Option<String>,
    /// Ein Hinweis aus einem Projekt (docs/plan-projektchat-e2e.md, 3c): Der
    /// Server kennt den verschluesselten Namen nicht und schreibt
    /// `{projekt}`; hier wird der Name eingesetzt.
    #[serde(skip_serializing_if = "Option::is_none")]
    projekt: Option<String>,
    /// E-Mail: `gueltig`, `ungueltig` oder `unbekannt`.
    #[serde(skip_serializing_if = "Option::is_none")]
    signatur: Option<String>,
    /// Vor Ort: Die Person ist keine bekannte (kein gemeinsames Projekt).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unbekannt: bool,
    /// E-Mail von jemandem ohne Kontakt: Die Ansicht bietet „Als Kontakt
    /// anlegen“ an (docs/plan-pgp-am-kontakt.md, F2).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ohne_kontakt: bool,
    /// Vor Ort: eine Anfrage -- von jemandem, der weder bekannt noch
    /// angenommen ist. Die Ansicht legt sie in den Anfragen-Ordner.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    anfrage: bool,
    /// Vor Ort und openany: Die Nachricht wartet im Postausgang.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    wartet: bool,
    /// openany: Der Server hat eine wartende Nachricht abgelehnt (Satz).
    /// Vor Ort: Das andere Geraet hat sie abgelehnt -- als Kennung aus
    /// `direkt::grund`, die Ansicht sagt es in ihrer Sprache.
    #[serde(skip_serializing_if = "Option::is_none")]
    fehler: Option<String>,
}

/// Was die Ansicht von einem Anhang wissen muss (docs/plan-email-pgp.md).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AnhangAnzeige {
    name: String,
    mime: String,
    groesse: u64,
}

/// Was im Speicher am Anhang steht (Spalte `anhang`, JSON).
///
/// `abdruck`: ein selbst gesendeter Anhang, dessen Bytes in der
/// Inhaltsablage liegen. `quelle`: wo er beim Homeserver liegt, bei
/// verschlüsselten Räumen samt Schlüssel -- kommt mit dem Echo.
#[derive(Serialize, Deserialize, Default)]
struct AnhangGespeichert {
    name: String,
    mime: String,
    groesse: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    abdruck: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quelle: Option<String>,
}

fn anhang_lesen(roh: Option<&str>) -> Option<AnhangGespeichert> {
    serde_json::from_str(roh?).ok()
}

/// openanys eigene Obergrenze fuer einen Matrix-Anhang: „kleine Dateien".
/// Der Homeserver darf weniger erlauben (`m.upload.size`), nie mehr.
pub const ANHANG_HOECHSTENS: u64 = 10 * 1024 * 1024;

/// Ein Anhang an ein openany-Konto (Ende-zu-Ende, Schritt 4): wie bei E-Mail.
pub const ANHANG_OPENANY_HOECHSTENS: u64 = 10 * 1024 * 1024;

#[derive(Serialize)]
pub struct NachrichtenSeite {
    items: Vec<NachrichtAnzeige>,
    next_page: Option<usize>,
    /// Warum der interne Teil fehlt -- `None`, wenn er da ist.
    ///
    /// NICHT ALS FEHLER DES GANZEN BEFEHLS: Der Matrix-Verlauf liegt auf dem
    /// Geraet und steht auch ohne Netz. Waere der Server der Grund, die Liste
    /// gar nicht zu zeigen, saehe ein Mensch im Zug nichts mehr.
    serverfehler: Option<String>,
}

fn anzeige(n: Nachricht) -> NachrichtAnzeige {
    let anhang = anhang_lesen(n.anhang.as_deref()).map(|a| AnhangAnzeige {
        name: a.name,
        mime: a.mime,
        groesse: a.groesse,
    });
    NachrichtAnzeige {
        anhang,
        anhaenge: Vec::new(),
        betreff: None,
        antwort_an: None,
        id: format!("{} {}", n.konto, n.event_id),
        konto: Some(n.konto),
        pgp: None,
        e2e: None,
        e2e_geprueft: None,
        projekt: None,
        signatur: None,
        body: n.text,
        transport: "matrix",
        created_at: n.zeit,
        read_at: n.gelesen_at,
        von_mir: n.von_mir,
        peer: n.gegenueber,
        unbekannt: false,
        ohne_kontakt: false,
        anfrage: false,
        wartet: false,
        fehler: None,
    }
}

/// Eine Nachricht aus dem openany-Postausgang (postausgang.rs).
fn wartend_anzeige(w: crate::nachrichten::postausgang::Wartend) -> NachrichtAnzeige {
    NachrichtAnzeige {
        id: format!("{}{}", crate::nachrichten::postausgang::VORSILBE, w.id),
        body: w.text,
        transport: "openany",
        created_at: w.at,
        read_at: None,
        von_mir: true,
        peer: Some(w.ziel),
        anhang: None,
        anhaenge: Vec::new(),
        betreff: None,
        antwort_an: None,
        konto: None,
        pgp: None,
        e2e: None,
        e2e_geprueft: None,
        projekt: None,
        signatur: None,
        unbekannt: false,
        ohne_kontakt: false,
        anfrage: false,
        wartet: w.fehler.is_none(),
        fehler: w.fehler,
    }
}

/// Passt eine wartende Nachricht auf den Filter? Sie ist eigene, ohne
/// Anhang -- nur Suche und Unterhaltung zaehlen.
fn wartend_passt(w: &crate::nachrichten::postausgang::Wartend, f: &FilterArg) -> bool {
    if f.ungelesen || f.anhang {
        return false;
    }
    if !f.mit.is_empty() && !f.mit.iter().any(|m| m == &format!("openany:{}", w.ziel)) {
        return false;
    }
    let q = f.q.trim().to_lowercase();
    q.is_empty() || w.text.to_lowercase().contains(&q) || w.ziel.to_lowercase().contains(&q)
}

/// Eine Direktnachricht vor Ort. Geantwortet wird an die Person (`raum`).
fn nah_anzeige(n: Nachricht, g: &crate::nah::nahbefehle::NahGastgeber) -> NachrichtAnzeige {
    let unbekannt = !crate::nachrichten::direktbefehle::ist_bekannt(g, &n.raum);
    let anfrage = !n.von_mir && crate::nachrichten::direktbefehle::ist_anfrage(g, &n.raum);
    let wartet = n.von_mir && g.direkt.wartet(&n.event_id);
    let fehler = if n.von_mir {
        g.direkt.abgelehnt_weil(&n.event_id)
    } else {
        None
    };
    let antwort_an = Some(format!("person:{}", n.raum));
    NachrichtAnzeige {
        transport: "nah",
        konto: None,
        antwort_an,
        unbekannt,
        ohne_kontakt: false,
        anfrage,
        wartet,
        fehler,
        ..anzeige(n)
    }
}

/// Ungelesene Direktnachrichten auf openany.de. Sie liegen nur dort (Ende-zu-
/// Ende, die App holt sie erst beim Öffnen der Liste) und stünden sonst in
/// keiner Zählung. Höchstens einmal je Minute gefragt; ohne Verbindung oder
/// bei einem Fehler gilt die letzte bekannte Zahl.
static SERVER_ZAEHLUNG: std::sync::Mutex<Option<(std::time::Instant, usize)>> =
    std::sync::Mutex::new(None);

pub(crate) fn server_zaehlung_vergessen() {
    *SERVER_ZAEHLUNG.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

async fn ungelesen_auf_dem_server(zustand: &Arc<Zustand>) -> usize {
    use std::time::{Duration, Instant};
    const FRISCH: Duration = Duration::from_secs(60);

    let gemerkt = *SERVER_ZAEHLUNG.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((wann, zahl)) = gemerkt {
        if wann.elapsed() < FRISCH {
            return zahl;
        }
    }
    let Some(client) = crate::abgleich::serverabgleich::server_client(zustand).await else {
        server_zaehlung_vergessen();
        return 0;
    };
    let filter = [
        ("ungelesen".to_string(), "1".to_string()),
        crate::nachrichten::anfragen::ohne_anfragen(),
    ];
    let zahl = match client.unterhaltungen(&filter).await {
        Ok(roh) => roh
            .get("items")
            .and_then(|v| v.as_array())
            .map(|zeilen| {
                zeilen
                    .iter()
                    .filter_map(|z| z.get("ungelesen").and_then(|v| v.as_u64()))
                    .sum::<u64>() as usize
            })
            .unwrap_or(0),
        Err(_) => return gemerkt.map(|(_, z)| z).unwrap_or(0),
    };
    *SERVER_ZAEHLUNG.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), zahl));
    zahl
}

async fn lage_von(zustand: &Arc<Zustand>) -> NachrichtenLage {
    // NICHT AUF DIE SPERRE WARTEN. Hält sie gerade ein Matrix-Gang
    // (Wachdienst, Anhang holen), hinge hier die ganze Ansicht:
    // Ladeanzeige, „+ Nachricht" aus. Belegt heißt: es wird gearbeitet.
    let laufend: Option<Vec<String>> = zustand.matrix.try_lock().ok().map(|l| {
        l.iter()
            .filter(|(_, l)| l.laeuft())
            .map(|(k, _)| k.clone())
            .collect()
    });
    // EINE Sperre für beide Zählungen. Zwei `lock()` in einem Ausdruck
    // verklemmen sich: Die erste lebt bis zum Ende der
    // Anweisung, die zweite wartet auf sie -- für immer.
    //
    // Anfragen von Unbekannten zählen mit: Wer schreibt, soll gesehen
    // werden, auch wenn er noch nicht bestätigt ist.
    let lokal = {
        let speicher = zustand.speicher.lock().await;
        speicher.ungelesene_nachrichten().unwrap_or(0) + speicher.ungelesene_mails().unwrap_or(0)
    };
    // Dazu die Hinweise der App selbst (neue Version, neue_version.rs).
    let ungelesen = lokal
        + ungelesen_auf_dem_server(zustand).await
        + crate::system::neue_version::ungelesen(&zustand.ordner);
    let fehler = zustand.matrix_fehler.lock().await.clone();

    let konten: Vec<KontoLage> = sitzungen(zustand)
        .into_iter()
        .map(|s| KontoLage {
            laeuft: laufend.as_ref().is_none_or(|l| l.contains(&s.mxid)),
            fehler: fehler.get(&s.mxid).cloned(),
            mxid: s.mxid,
            homeserver: s.homeserver,
        })
        .collect();
    NachrichtenLage {
        mxid: konten.first().map(|k| k.mxid.clone()),
        konten,
        ungelesen,
        server: zustand.einstellungen.lock().await.verbunden(),
        wartend: {
            let fehler = WARTEND_FEHLER.lock().map(|f| f.clone()).unwrap_or_default();
            wartende(&*wartende_ablage(zustand))
                .unwrap_or_default()
                .into_iter()
                .map(|z| WartendLage {
                    passwort_fehlt: z.passwort.as_deref().is_none_or(str::is_empty),
                    fehler: fehler.get(&z.mxid).cloned(),
                    mxid: z.mxid,
                    homeserver: z.homeserver,
                })
                .collect()
        },
    }
}

#[tauri::command]
pub async fn nachrichten_lage(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<NachrichtenLage, String> {
    Ok(lage_von(&zustand).await)
}

/* ── Anmelden und abmelden ─────────────────────────────────────────────── */

#[cfg(test)]
mod tests {
    use super::*;

    /// Gemerkte Sitzungen eines Geräts: ersetzt vom nächsten Stand, fort,
    /// wenn das Gerät vergessen ist oder keine mehr nennt.
    #[test]
    fn sitzungen_anderer_geraete_merken_und_vergessen() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("nah")).unwrap();
        let s = |d: &str| MatrixSitzung {
            mxid: "@probe:beispiel.test".into(),
            device_id: d.into(),
        };
        fremde_merken(dir.path(), "A", vec![s("EINS")]);
        fremde_merken(dir.path(), "B", vec![s("ZWEI")]);
        fremde_merken(dir.path(), "A", vec![s("DREI")]);
        assert_eq!(fremde_lesen(dir.path())["A"], vec![s("DREI")]);
        fremde_vergessen(dir.path(), "A");
        fremde_merken(dir.path(), "B", vec![]);
        assert!(fremde_lesen(dir.path()).is_empty());
    }

    /// Sitzungen von vor dem Aufbewahren lesen sich weiter; neue tragen
    /// Passwort und Wiederherstellungsschluessel mit in Tresor und Sicherung.
    #[test]
    fn sitzung_traegt_passwort_und_wiederherstellung() {
        let alt: Sitzung = serde_json::from_str(
            r#"{"homeserver":"https://beispiel.test","mxid":"@probe:beispiel.test","device_id":"D","access_token":"t","passphrase":"p"}"#,
        )
        .unwrap();
        assert!(alt.passwort.is_none() && alt.wiederherstellung.is_none());
        assert!(!serde_json::to_string(&alt).unwrap().contains("passwort"));

        let neu = Sitzung {
            passwort: Some("geheim".into()),
            wiederherstellung: Some("EsTc 1234".into()),
            ..alt
        };
        let zurueck: Sitzung = serde_json::from_str(&serde_json::to_string(&neu).unwrap()).unwrap();
        assert_eq!(zurueck.passwort.as_deref(), Some("geheim"));
        assert_eq!(zurueck.wiederherstellung.as_deref(), Some("EsTc 1234"));
    }

    fn eingang(absender: &str, gegenueber: Option<&str>) -> matrix::Eingang {
        matrix::Eingang {
            event_id: "$1".into(),
            absender: absender.into(),
            text: "Hallo".into(),
            raum: "!r:m.org".into(),
            gegenueber: gegenueber.map(Into::into),
            zeit_ms: 1_789_000_000_000,
            anhang: None,
        }
    }

    #[test]
    fn eine_fremde_nachricht_hat_den_absender_als_gegenueber() {
        let n = aus_eingang(
            eingang("@ferdinand:m.org", Some("@ferdinand:m.org")),
            "@tiffy:m.org",
        );
        assert!(!n.von_mir);
        assert_eq!(n.gegenueber.as_deref(), Some("@ferdinand:m.org"));
        assert!(n.gelesen_at.is_none());
    }

    /// Von einem ANDEREN eigenen Geraet geschrieben: Absender ist man selbst,
    /// das Gegenueber kommt aus dem Raum.
    #[test]
    fn das_eigene_echo_nennt_den_empfaenger() {
        let n = aus_eingang(
            eingang("@Tiffy:m.org", Some("@ferdinand:m.org")),
            "@tiffy:m.org",
        );
        assert!(n.von_mir);
        assert_eq!(n.gegenueber.as_deref(), Some("@ferdinand:m.org"));
        assert!(n.gelesen_at.is_some());
    }

    #[test]
    fn die_zeit_kommt_vom_homeserver() {
        let n = aus_eingang(eingang("@f:m.org", None), "@tiffy:m.org");
        assert_eq!(n.zeit, "2026-09-10T00:26:40+00:00");
    }

    /// Das Geraet hat kurz kein Netz, und das SDK haengt die ganze
    /// Sync-Adresse an die Meldung.
    #[test]
    fn ein_netzausfall_wird_zu_einem_satz() {
        let voll = "Abgleich mit dem Homeserver abgebrochen: error sending request \
            for url (https://matrix.org/_matrix/client/v3/sync?since=m7403448551%7E1): \
            dns error: failed to lookup address information";

        assert_eq!(
            kurzgefasst(voll),
            "No connection to the homeserver -- openany keeps trying."
        );
    }

    /// Was KEIN Netzproblem ist, bleibt wortwoertlich stehen -- sonst
    /// verschwiege die Oberflaeche gerade das, was jemand beheben koennte.
    #[test]
    fn ein_abgelehntes_token_bleibt_im_wortlaut() {
        let voll = "Sitzung konnte nicht wieder aufgenommen werden: M_UNKNOWN_TOKEN";

        assert_eq!(kurzgefasst(voll), voll);
    }

    #[test]
    fn matrix_zugaenge_warten_nur_wenn_sie_hier_fehlen() {
        let o = tempfile::tempdir().unwrap();
        let sitzungen = anyid_client::Dateispeicher::neu(o.path().join("matrix-sitzung"));
        let wartend = anyid_client::Dateispeicher::neu(o.path().join("matrix-wartet"));
        sitzungen
            .schreiben(
                &serde_json::to_string(&[Sitzung {
                    homeserver: "https://matrix.beispiel.test".into(),
                    mxid: "@hier:beispiel.test".into(),
                    device_id: "GERAET".into(),
                    access_token: "geheim".into(),
                    passphrase: "speicher".into(),
                    ordner: "matrix".into(),
                    passwort: None,
                    wiederherstellung: None,
                }])
                .unwrap(),
            )
            .unwrap();
        let zugang = |mxid: &str| {
            serde_json::to_value(Zugang {
                homeserver: "https://matrix.beispiel.test".into(),
                mxid: mxid.into(),
                passwort: Some("pw".into()),
                wiederherstellung: Some("schluessel".into()),
            })
            .unwrap()
        };
        let drueben = [zugang("@hier:beispiel.test"), zugang("@neu:beispiel.test")];
        // Angemeldet bleibt angemeldet; nur der neue wartet.
        assert_eq!(ergaenzen_in(&sitzungen, &wartend, &drueben).unwrap(), 1);
        assert_eq!(ergaenzen_in(&sitzungen, &wartend, &drueben).unwrap(), 0);
        let w = wartende(&wartend).unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].mxid, "@neu:beispiel.test");
        assert_eq!(w[0].passwort.as_deref(), Some("pw"));

        // Angemeldet oder verworfen: Er wartet nicht mehr, und mit dem
        // letzten geht der Eintrag im Tresor.
        ohne_in(&wartend, "@neu:beispiel.test").unwrap();
        assert!(wartende(&wartend).unwrap().is_empty());
        assert!(wartend.lesen().unwrap().is_none());
    }
    #[test]
    fn matrix_ersetzen_behaelt_die_sitzung_und_ersetzt_den_wartenden() {
        let o = tempfile::tempdir().unwrap();
        let sitzungen = anyid_client::Dateispeicher::neu(o.path().join("matrix-sitzung"));
        let wartend = anyid_client::Dateispeicher::neu(o.path().join("matrix-wartet"));
        let sitzung = Sitzung {
            homeserver: "https://matrix.beispiel.test".into(),
            mxid: "@hier:beispiel.test".into(),
            device_id: "GERAET".into(),
            access_token: "geheim".into(),
            passphrase: "speicher".into(),
            ordner: "matrix".into(),
            passwort: Some("alt".into()),
            wiederherstellung: None,
        };
        sitzungen
            .schreiben(&serde_json::to_string(&[sitzung]).unwrap())
            .unwrap();
        let zugang = |mxid: &str, pw: &str| {
            serde_json::to_value(Zugang {
                homeserver: "https://matrix.beispiel.test".into(),
                mxid: mxid.into(),
                passwort: Some(pw.into()),
                wiederherstellung: Some("schluessel".into()),
            })
            .unwrap()
        };
        ergaenzen_in(
            &sitzungen,
            &wartend,
            &[zugang("@wartet:beispiel.test", "alt")],
        )
        .unwrap();
        let drueben = [
            zugang("@hier:beispiel.test", "neu"),
            zugang("@wartet:beispiel.test", "neu"),
            zugang("@fremd:beispiel.test", "neu"),
        ];
        assert_eq!(ersetzen_in(&sitzungen, &wartend, &drueben).unwrap(), 2);
        let s = sitzungen_in(&sitzungen);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].access_token, "geheim");
        assert_eq!(s[0].passwort.as_deref(), Some("neu"));
        assert_eq!(s[0].wiederherstellung.as_deref(), Some("schluessel"));
        let w = wartende(&wartend).unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].passwort.as_deref(), Some("neu"));
    }
}
