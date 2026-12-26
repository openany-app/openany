//! Was Chat (`chateinheit.rs`) und Planung (`planungseinheit.rs`) eines Hubs
//! gleich brauchen: Merker, die nur auf diesem Geraet gelten und nicht reisen
//! (`Protokoll::Still`), und ob das Projekt auf openany.de liegt.

use serde_json::{json, Value};

use crate::{fehler, Zustand};

/// Ein Merker des Projekts, `{}`, wenn es ihn noch nicht gibt.
pub(crate) fn merker(speicher: &openany_store::Speicher, projekt: &str, art: &str) -> Value {
    speicher
        .projektsache(projekt, art)
        .ok()
        .flatten()
        .map(|s| s.felder)
        .unwrap_or_else(|| json!({}))
}

/// Einen Merker setzen; `art` ist zugleich seine Kennung.
pub(crate) fn merken(
    speicher: &openany_store::Speicher,
    projekt: &str,
    art: &str,
    felder: Value,
) -> Result<(), String> {
    speicher
        .projektsache_schreiben(
            &openany_store::Projektsache {
                projekt: projekt.to_string(),
                art: art.into(),
                uuid: art.into(),
                eltern: None,
                felder,
                geaendert_at: String::new(),
            },
            openany_store::Protokoll::Still,
        )
        .map_err(fehler)
}

/// Die Lesemarken von Chat und Board, die gelten. Eine andere faengt von
/// vorn an: Wer sie setzte, ueberging auch, was sich nur gerade nicht lesen
/// liess. Noch einmal Gelesenes aendert nichts.
const MARKENFASSUNG: i64 = 2;

/// Bis wohin dieses Geraet gelesen hat (`feld` des Merkers `art`).
pub(crate) fn lesemarke(
    speicher: &openany_store::Speicher,
    projekt: &str,
    art: &str,
    feld: &str,
) -> i64 {
    let m = merker(speicher, projekt, art);
    if m.get("fassung").and_then(Value::as_i64) != Some(MARKENFASSUNG) {
        return 0;
    }
    m.get(feld).and_then(Value::as_i64).unwrap_or(0)
}

pub(crate) fn lesemarke_merken(
    speicher: &openany_store::Speicher,
    projekt: &str,
    art: &str,
    feld: &str,
    bis: i64,
) -> Result<(), String> {
    merken(
        speicher,
        projekt,
        art,
        json!({ feld: bis, "fassung": MARKENFASSUNG }),
    )
}

/// Liegt das Projekt (auch) auf openany.de?
pub(crate) async fn auf_server(zustand: &Zustand, projekt: &str) -> bool {
    zustand
        .speicher
        .lock()
        .await
        .projekt(projekt)
        .ok()
        .flatten()
        .is_some_and(|p| p.auf_server)
}
