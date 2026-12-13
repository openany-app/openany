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
