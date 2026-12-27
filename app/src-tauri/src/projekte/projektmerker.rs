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

/// Chat und Board: die Lesemarken, die [`alles_nachlesen`] zuruecksetzt.
pub(crate) const CHATMARKE: &str = "chat_marke";
pub(crate) const PLANUNGSMARKE: &str = "planung_marke";

fn nachlesen(art: &str) -> String {
    format!("{art}_nachlesen")
}

/// Die Lesemarke zu Beginn eines Laufs. Steht etwas zum Nachlesen an, faengt
/// er von vorn an.
pub(crate) fn lauf_beginnen(
    speicher: &openany_store::Speicher,
    projekt: &str,
    art: &str,
    feld: &str,
) -> Result<i64, String> {
    let offen = nachlesen(art);
    if merker(speicher, projekt, &offen).get("offen") == Some(&json!(true)) {
        // Erst die Marke: Bricht es hier ab, faengt der naechste Lauf noch
        // einmal von vorn an.
        lesemarke_merken(speicher, projekt, art, feld, 0)?;
        merken(speicher, projekt, &offen, json!({ "offen": false }))?;
    }
    Ok(lesemarke(speicher, projekt, art, feld))
}

/// Chat und Board jedes Hubs auf openany.de noch einmal von vorn lesen.
///
/// Fuer ein neu bestaetigtes Kontosiegel: Was dessen Geraete vorher schrieben,
/// wurde uebergangen, und die Marken stehen dahinter. Vorgemerkt und nicht
/// gleich zurueckgesetzt -- ein Lauf, der gerade liest, schriebe seine Marke
/// sonst darueber.
pub(crate) fn alles_nachlesen(speicher: &openany_store::Speicher) -> Result<(), String> {
    for p in speicher.projekte().map_err(fehler)? {
        if p.auf_server {
            for art in [CHATMARKE, PLANUNGSMARKE] {
                merken(speicher, &p.uuid, &nachlesen(art), json!({ "offen": true }))?;
            }
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein Lauf, der waehrend des Vormerkens liest, schreibt seine Marke noch
    /// -- der naechste faengt trotzdem von vorn an, und nur er.
    #[test]
    fn nachlesen_gilt_ab_dem_naechsten_lauf_und_einmal() {
        let s = openany_store::Speicher::im_arbeitsspeicher().unwrap();
        s.projekt_schreiben(&openany_store::Projekt {
            uuid: "p1".into(),
            name: "Garten".into(),
            rolle: "member".into(),
            geaendert_at: String::new(),
            mitgliederliste: None,
            auf_server: true,
        })
        .unwrap();
        let beginnen = || lauf_beginnen(&s, "p1", CHATMARKE, "id").unwrap();
        lesemarke_merken(&s, "p1", CHATMARKE, "id", 5).unwrap();
        assert_eq!(beginnen(), 5);

        alles_nachlesen(&s).unwrap();
        lesemarke_merken(&s, "p1", CHATMARKE, "id", 7).unwrap();
        assert_eq!(beginnen(), 0);
        lesemarke_merken(&s, "p1", CHATMARKE, "id", 9).unwrap();
        assert_eq!(beginnen(), 9);
    }
}
