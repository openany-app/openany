//! Boards unter den Notizen: zwei Fassungen je Element zusammenfuehren,
//! statt eine Konfliktkopie anzulegen.
//!
//! Ein Board ist eine Notiz, deren Text die Zeichnung traegt
//! (openany: packages/oberflaeche/notizen/boardnotiz.js):
//!
//! ~~~text
//! ---
//! openany: board
//! ---
//!
//! [[20261203101500 Einkauf]]        <- eingebundene Notizen
//!
//! Texte vom Board                   <- fuer die Suche
//!
//! %% openany-board
//! ```json
//! {"elements":[...]}
//! ```
//! ~~~
//!
//! **Zusammenfuehren statt raten.** Bei einem Notiz-Text hiesse
//! Zusammenfuehren raten; bei einem Board nicht: Jedes Element traegt seine
//! `version`, und die hoehere gewinnt (bei Gleichstand die kleinere
//! `versionNonce`) -- so wie Excalidraw es selbst tut und wie das Board eines
//! Hubs die Fassungen seiner Mitglieder zusammenfuehrt. Geloeschte Elemente
//! bleiben als Grabstein (`isDeleted`), sonst kaeme Geloeschtes zurueck.
//!
//! Der Text drumherum (Verweise, Texte) entsteht neu aus den Elementen --
//! dieselben Regeln wie in boardnotiz.js. Hier und dort muss es gleich sein.

use std::collections::BTreeSet;

use serde_json::{json, Value};

const KOPF: &str = "---\nopenany: board\n---\n";
const MARKE: &str = "%% openany-board";

/// Ist dieser Notiztext ein Board?
pub(crate) fn ist_board(text: &str) -> bool {
    text.starts_with(KOPF)
}

/// Die Elemente eines Boards; `None`, wenn der Text keines ist oder sich
/// nicht lesen laesst -- dann wird nicht zusammengefuehrt.
fn elemente(text: &str) -> Option<Vec<Value>> {
    if !ist_board(text) {
        return None;
    }
    let auf = format!("{MARKE}\n```json\n");
    let start = text.rfind(&auf)? + auf.len();
    let rest = &text[start..];
    let ende = rest.find("\n```").unwrap_or(rest.len());
    let daten: Value = serde_json::from_str(&rest[..ende]).ok()?;
    daten.get("elements")?.as_array().cloned()
}

fn zahl(e: &Value, feld: &str) -> f64 {
    e.get(feld).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Ist `a` die neuere Fassung desselben Elements?
fn neuer(a: &Value, b: &Value) -> bool {
    let (va, vb) = (zahl(a, "version"), zahl(b, "version"));
    if va != vb {
        return va > vb;
    }
    zahl(a, "versionNonce") < zahl(b, "versionNonce")
}

/// Je Element die neuere Fassung; was nur eine Seite hat, bleibt. Die
/// Reihenfolge ist die hiesige, Neues von drueben haengt hinten an.
fn je_element(hier: Vec<Value>, drueben: Vec<Value>) -> Vec<Value> {
    let mut aus = hier;
    for d in drueben {
        let id = d.get("id").and_then(Value::as_str).map(str::to_string);
        match id.and_then(|id| {
            aus.iter()
                .position(|e| e.get("id").and_then(Value::as_str) == Some(id.as_str()))
        }) {
            Some(i) => {
                if neuer(&d, &aus[i]) {
                    aus[i] = d;
                }
            }
            None => aus.push(d),
        }
    }
    aus
}

fn lebendig(e: &Value) -> bool {
    !e.get("isDeleted").and_then(Value::as_bool).unwrap_or(false)
}

/// JSON ohne `[[` und `]]`: Klammern in Zeichenketten als `[`/`]`,
/// doppelte Klammern der Struktur mit Leerzeichen -- sonst saehe der Graph
/// Scheinverweise. Wie `ohneDoppelklammern` in boardnotiz.js.
fn ohne_doppelklammern(json: &str) -> String {
    let mut aus = String::with_capacity(json.len() + 16);
    let (mut in_text, mut maskiert) = (false, false);
    for c in json.chars() {
        if in_text {
            if maskiert {
                maskiert = false;
                aus.push(c);
            } else if c == '\\' {
                maskiert = true;
                aus.push(c);
            } else if c == '"' {
                in_text = false;
                aus.push(c);
            } else if c == '[' {
                aus.push_str("\\u005b");
            } else if c == ']' {
                aus.push_str("\\u005d");
            } else {
                aus.push(c);
            }
        } else {
            if c == '"' {
                in_text = true;
            } else if (c == '[' || c == ']') && aus.ends_with(c) {
                aus.push(' ');
            }
            aus.push(c);
        }
    }
    aus
}

/// Der Text eines Boards aus seinen Elementen. `titel(zk_id)` nennt den
/// aktuellen Titel einer eingebundenen Notiz, sonst gilt der beim Einbinden.
fn text(elemente: &[Value], titel: &dyn Fn(&str) -> Option<String>) -> String {
    let mut verweise = Vec::new();
    let mut gesehen = BTreeSet::new();
    let mut karten = BTreeSet::new();
    for e in elemente.iter().filter(|e| lebendig(e)) {
        let Some(v) = e.pointer("/customData/verweis") else {
            continue;
        };
        if let Some(id) = e.get("id").and_then(Value::as_str) {
            karten.insert(id.to_string());
        }
        let Some(uuid) = v.get("uuid").and_then(|u| {
            u.as_str()
                .map(str::to_string)
                .or_else(|| u.as_i64().map(|n| n.to_string()))
        }) else {
            continue;
        };
        if v.get("art").and_then(Value::as_str) != Some("notiz") || !gesehen.insert(uuid.clone()) {
            continue;
        }
        let name = titel(&uuid).unwrap_or_else(|| {
            v.get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        });
        let name: String = name
            .chars()
            .map(|c| {
                if matches!(c, '[' | ']' | '\n') {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        let name = name.trim();
        verweise.push(if name.is_empty() {
            format!("[[{uuid}]]")
        } else {
            format!("[[{uuid} {name}]]")
        });
    }
    let texte: Vec<String> = elemente
        .iter()
        .filter(|e| lebendig(e) && e.get("type").and_then(Value::as_str) == Some("text"))
        .filter(|e| {
            !e.get("containerId")
                .and_then(Value::as_str)
                .is_some_and(|c| karten.contains(c))
        })
        .map(|e| {
            e.get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|t| !t.is_empty())
        .collect();

    let mut teile = vec![KOPF.to_string()];
    if !verweise.is_empty() {
        teile.push(verweise.join("\n"));
    }
    if !texte.is_empty() {
        teile.push(texte.join("\n"));
    }
    let json = serde_json::to_string(&json!({ "elements": elemente }))
        .unwrap_or_else(|_| "{\"elements\":[]}".into());
    teile.push(format!(
        "{MARKE}\n```json\n{}\n```\n",
        ohne_doppelklammern(&json)
    ));
    teile.join("\n")
}

/// Zwei Fassungen eines Boards zusammenfuehren. `None`, wenn eine der
/// beiden kein lesbares Board ist -- dann bleibt es bei der Konfliktkopie.
pub(crate) fn zusammenfuehren(
    hier: &str,
    drueben: &str,
    titel: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let (h, d) = (elemente(hier)?, elemente(drueben)?);
    Some(text(&je_element(h, d), titel))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(elemente: Value) -> String {
        text(elemente.as_array().unwrap(), &|_| None)
    }

    #[test]
    fn je_element_die_neuere_fassung_und_was_nur_eine_seite_hat() {
        let hier = board(json!([
            { "id": "a", "version": 3, "type": "rectangle" },
            { "id": "b", "version": 1, "type": "ellipse" },
        ]));
        let drueben = board(json!([
            { "id": "a", "version": 2, "type": "rectangle" },
            { "id": "b", "version": 2, "isDeleted": true },
            { "id": "c", "version": 1, "type": "text", "text": "Neu von drueben" },
        ]));
        let aus = zusammenfuehren(&hier, &drueben, &|_| None).unwrap();
        let e = elemente(&aus).unwrap();
        let version = |id: &str| {
            e.iter()
                .find(|x| x["id"] == id)
                .map(|x| x["version"].as_i64().unwrap())
        };
        assert_eq!(
            (version("a"), version("b"), version("c")),
            (Some(3), Some(2), Some(1))
        );
        assert!(e.iter().find(|x| x["id"] == "b").unwrap()["isDeleted"]
            .as_bool()
            .unwrap());
        assert!(aus.contains("Neu von drueben"));
    }

    #[test]
    fn verweise_ueber_die_kennung_mit_aktuellem_titel() {
        let karte = |id: &str, uuid: &str| json!({ "id": id, "version": 1, "customData": { "verweis": { "art": "notiz", "uuid": uuid, "name": "Alt" } } });
        let hier = board(json!([karte("k1", "20261203101500")]));
        let drueben = board(json!([karte("k2", "20261203101600")]));
        let aus = zusammenfuehren(&hier, &drueben, &|id| {
            (id == "20261203101600").then(|| "Neu".to_string())
        })
        .unwrap();
        assert!(aus.contains("[[20261203101500 Alt]]"));
        assert!(aus.contains("[[20261203101600 Neu]]"));
    }

    #[test]
    fn kein_doppelklammer_im_json_und_liest_zurueck() {
        let el = json!([{ "id": "l", "version": 1, "points": [[0, 0]], "text": "[[x]]" }]);
        let t = board(el.clone());
        let block = &t[t.find("```json").unwrap()..];
        assert!(!block.contains("[[") && !block.contains("]]"));
        assert_eq!(elemente(&t).unwrap(), el.as_array().unwrap().clone());
    }

    #[test]
    fn ohne_board_kein_zusammenfuehren() {
        assert!(zusammenfuehren("# Notiz", &board(json!([])), &|_| None).is_none());
        assert!(zusammenfuehren(&board(json!([])), "# Notiz", &|_| None).is_none());
    }

    /// Dasselbe Format wie boardnotiz.js -- ein Text von dort wird gelesen.
    #[test]
    fn liest_den_text_aus_der_oberflaeche() {
        let von_dort = "---\nopenany: board\n---\n\n[[20261203101500 Einkauf]]\n\n%% openany-board\n```json\n{\"elements\":[{\"id\":\"a\",\"points\":[ [0,0] ],\"text\":\"\\u005bx\\u005d\"}]}\n```\n";
        let e = elemente(von_dort).unwrap();
        assert_eq!(e[0]["text"], "[x]");
        assert_eq!(e[0]["points"], json!([[0, 0]]));
    }
}
