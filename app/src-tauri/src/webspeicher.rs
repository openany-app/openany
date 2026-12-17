//! Der Webspeicher im Geheimnis-Stand (docs/plan-geraetepaket.md, K5-5).
//!
//! Aussehen, Farbe, Sprache, Brief-Absender, Kalenderansicht und
//! ausgeblendete Kalender liegen im localStorage der Oberfläche -- die Schale
//! sieht ihn nicht. Deshalb:
//!
//! - **Melden:** Die Oberfläche schickt die Werte der Erlaubnisliste, wenn
//!   sie sich geändert haben (`webspeicher-gemeldet.json`). Daraus bildet die Schale
//!   ihren Teil des Stands.
//! - **Abholen:** Was ein gekoppeltes Gerät mitbringt und hier fehlt, legt die
//!   Schale in einen Eingangskorb (`webspeicher-mitgebracht.json`). Die Oberfläche
//!   holt ihn ab, setzt nur, was sie noch nicht hat, und lädt einmal neu --
//!   die Werte werden beim Laden gelesen.
//!
//! **Eine Erlaubnisliste:** Ein neuer Schlüssel reist erst mit, wenn er unten
//! steht. Merker wie „Hier lassen“ gehören einem Gerät.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::Zustand;

/// Was mitreist -- dieselbe Liste wie in `app/src/webspeicher.js`.
pub(crate) const ERLAUBT: &[&str] = &[
    "openany_theme",
    "openany_design",
    "openany_farbe",
    "openany_locale",
    "openany_brief_absender",
    "openany_calendar_view",
    "openany_hidden_calendars",
    "openany_visible_calendars",
];

/// Hell/Dunkel und Kalenderansicht gehören dem Bildschirm: Sie reisen beim
/// Koppeln mit (ergänzen), werden laufend aber nicht ersetzt oder gelöscht
/// (docs/plan-geheimnisse-laufend.md).
pub(crate) const NUR_BEIM_KOPPELN: &[&str] = &["openany_theme", "openany_calendar_view"];

/// Mehr nimmt ein Wert nicht mit (der Brief-Absender ist der längste).
const GRENZE: usize = 4096;

/// Eigene Namen, nicht zu verwechseln mit dem Webspeicher einer
/// eingespielten Sicherung (`webspeicher-einspielen.json`), der den hiesigen
/// ersetzt statt ergänzt (sicherungsbefehle.rs).
const GEMELDET: &str = "webspeicher-gemeldet.json";
const EINGANG: &str = "webspeicher-mitgebracht.json";

type Werte = BTreeMap<String, String>;

/// Was die Oberfläche abholt: Fehlendes setzen, Geändertes ersetzen,
/// Gelöschtes entfernen.
#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Korb {
    #[serde(default)]
    setzen: Werte,
    #[serde(default)]
    ersetzen: Werte,
    #[serde(default)]
    entfernen: std::collections::BTreeSet<String>,
}

impl Korb {
    #[cfg(test)]
    fn ist_leer(&self) -> bool {
        self.setzen.is_empty() && self.ersetzen.is_empty() && self.entfernen.is_empty()
    }
}

fn korb_lesen(pfad: &Path) -> Korb {
    std::fs::read_to_string(pfad)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn korb_schreiben(pfad: &Path, k: &Korb) {
    if let Ok(t) = serde_json::to_string(k) {
        let _ = std::fs::write(pfad, t);
    }
}

fn erlaubt(name: &str, wert: &str) -> bool {
    ERLAUBT.contains(&name) && wert.len() <= GRENZE
}

fn lesen(pfad: &Path) -> Werte {
    std::fs::read_to_string(pfad)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn schreiben(pfad: &Path, w: &Werte) -> Result<(), String> {
    std::fs::write(pfad, serde_json::to_string(w).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

/// Für den Stand: die gemeldeten Werte dieses Geräts. Noch nichts gemeldet
/// heißt leer; eine Datei, die sich nicht lesen lässt, ist ein Fehler -- eine
/// leere Liste hieße für die anderen Geräte „alles entfernt“.
pub(crate) fn fuer_stand(ordner: &Path) -> Result<Vec<(String, serde_json::Value)>, String> {
    let werte: Werte = match std::fs::read_to_string(ordner.join(GEMELDET)) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Werte::new(),
        Err(e) => return Err(e.to_string()),
    };
    Ok(werte
        .into_iter()
        .filter(|(k, v)| erlaubt(k, v))
        .map(|(k, v)| (k, serde_json::Value::String(v)))
        .collect())
}

/// Werte eines gekoppelten Geräts in den Eingangskorb legen -- nur, was hier
/// weder gemeldet noch schon im Korb ist. Gibt zurück, wie viele dazukamen.
///
/// Wie bei [`ersetzen`] und [`entfernen`] gilt der Wert gleich als gemeldet:
/// Bis die Oberfläche ihn setzt, sähe der Geheimnis-Stand sonst den alten
/// und hielte ihn für eine Änderung hier.
pub(crate) fn ergaenzen(ordner: &Path, werte: &[(String, serde_json::Value)]) -> usize {
    let mut hier = lesen(&ordner.join(GEMELDET));
    let mut korb = korb_lesen(&ordner.join(EINGANG));
    let mut neu = 0;
    for (k, v) in werte {
        let Some(v) = v.as_str() else { continue };
        if !erlaubt(k, v) || hier.contains_key(k) || korb.setzen.contains_key(k) {
            continue;
        }
        korb.setzen.insert(k.clone(), v.to_string());
        hier.insert(k.clone(), v.to_string());
        neu += 1;
    }
    if neu > 0 {
        korb_schreiben(&ordner.join(EINGANG), &korb);
        let _ = schreiben(&ordner.join(GEMELDET), &hier);
    }
    neu
}

/// Werte, die ein gekoppeltes Gerät später geändert hat (K6). Hell/Dunkel
/// und Kalenderansicht bleiben, wie sie hier sind. Gibt zurück, wie viele.
pub(crate) fn ersetzen(ordner: &Path, werte: &[(String, serde_json::Value)]) -> usize {
    let mut hier = lesen(&ordner.join(GEMELDET));
    let mut korb = korb_lesen(&ordner.join(EINGANG));
    let mut n = 0;
    for (k, v) in werte {
        let Some(v) = v.as_str() else { continue };
        if !erlaubt(k, v) || NUR_BEIM_KOPPELN.contains(&k.as_str()) {
            continue;
        }
        korb.setzen.remove(k);
        korb.entfernen.remove(k);
        korb.ersetzen.insert(k.clone(), v.to_string());
        hier.insert(k.clone(), v.to_string());
        n += 1;
    }
    if n > 0 {
        korb_schreiben(&ordner.join(EINGANG), &korb);
        let _ = schreiben(&ordner.join(GEMELDET), &hier);
    }
    n
}

/// Werte, die ein gekoppeltes Gerät gelöscht hat (K6) -- bis auf
/// Hell/Dunkel und Kalenderansicht. Gibt zurück, wie viele.
pub(crate) fn entfernen(ordner: &Path, namen: &[String]) -> usize {
    let mut hier = lesen(&ordner.join(GEMELDET));
    let mut korb = korb_lesen(&ordner.join(EINGANG));
    let mut n = 0;
    for k in namen {
        if !ERLAUBT.contains(&k.as_str()) || NUR_BEIM_KOPPELN.contains(&k.as_str()) {
            continue;
        }
        korb.setzen.remove(k);
        korb.ersetzen.remove(k);
        korb.entfernen.insert(k.clone());
        hier.remove(k);
        n += 1;
    }
    if n > 0 {
        korb_schreiben(&ordner.join(EINGANG), &korb);
        let _ = schreiben(&ordner.join(GEMELDET), &hier);
    }
    n
}

fn melden_in(ordner: &Path, werte: Werte) -> Result<(), String> {
    let w: Werte = werte.into_iter().filter(|(k, v)| erlaubt(k, v)).collect();
    schreiben(&ordner.join(GEMELDET), &w)
}

fn abholen_in(ordner: &Path) -> Korb {
    let pfad = ordner.join(EINGANG);
    let korb = korb_lesen(&pfad);
    let _ = std::fs::remove_file(pfad);
    Korb {
        setzen: korb
            .setzen
            .into_iter()
            .filter(|(k, v)| erlaubt(k, v))
            .collect(),
        ersetzen: korb
            .ersetzen
            .into_iter()
            .filter(|(k, v)| erlaubt(k, v))
            .collect(),
        entfernen: korb
            .entfernen
            .into_iter()
            .filter(|k| ERLAUBT.contains(&k.as_str()))
            .collect(),
    }
}

/// Die Oberfläche meldet ihre Werte der Erlaubnisliste.
#[tauri::command]
pub async fn webspeicher_stand_melden(
    zustand: tauri::State<'_, Arc<Zustand>>,
    werte: Werte,
) -> Result<(), String> {
    melden_in(&zustand.ordner, werte)
}

/// Die Oberfläche holt, was gekoppelte Geräte mitgebracht haben. Danach ist
/// der Korb leer.
#[tauri::command]
pub async fn webspeicher_mitgebracht(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Korb, String> {
    Ok(abholen_in(&zustand.ordner))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(paare: &[(&str, &str)]) -> Vec<(String, serde_json::Value)> {
        paare
            .iter()
            .map(|(k, v)| (k.to_string(), serde_json::Value::String(v.to_string())))
            .collect()
    }

    #[test]
    fn nur_erlaubte_und_fehlende_werte_kommen_in_den_korb() {
        let o = tempfile::tempdir().unwrap();
        melden_in(
            o.path(),
            [
                ("openany_theme".into(), "dark".into()),
                // Gehört diesem Gerät, wird nicht gemeldet.
                ("openany_speicher_hier_lassen".into(), "1".into()),
            ]
            .into(),
        )
        .unwrap();
        assert_eq!(
            fuer_stand(o.path()).unwrap(),
            w(&[("openany_theme", "dark")])
        );

        let drueben = w(&[
            ("openany_theme", "light"),
            ("openany_design", "flieder"),
            ("openany_speicher_hier_lassen", "1"),
        ]);
        // Das Aussehen ist hier schon gewählt; nur das Design fehlt.
        assert_eq!(ergaenzen(o.path(), &drueben), 1);
        assert_eq!(ergaenzen(o.path(), &drueben), 0);

        let korb = abholen_in(o.path());
        assert_eq!(korb.setzen.len(), 1);
        assert_eq!(
            korb.setzen.get("openany_design").map(String::as_str),
            Some("flieder")
        );
        // Abgeholt ist abgeholt.
        assert!(abholen_in(o.path()).ist_leer());
    }

    #[test]
    fn spaeter_geaendertes_ersetzt_ausser_hell_dunkel_und_kalenderansicht() {
        let o = tempfile::tempdir().unwrap();
        melden_in(
            o.path(),
            [
                ("openany_theme".into(), "dark".into()),
                ("openany_design".into(), "flieder".into()),
                ("openany_locale".into(), "de".into()),
            ]
            .into(),
        )
        .unwrap();
        let drueben = w(&[("openany_theme", "light"), ("openany_design", "klar")]);
        assert_eq!(ersetzen(o.path(), &drueben), 1);
        assert_eq!(
            entfernen(o.path(), &["openany_locale".into(), "openany_theme".into()]),
            1
        );
        // Gilt gleich als gemeldet: Der Stand sieht keine Änderung hier.
        let stand: Werte = fuer_stand(o.path())
            .unwrap()
            .into_iter()
            .map(|(k, v)| (k, v.as_str().unwrap().to_string()))
            .collect();
        assert_eq!(
            stand,
            [
                ("openany_design".to_string(), "klar".to_string()),
                ("openany_theme".to_string(), "dark".to_string()),
            ]
            .into()
        );
        let korb = abholen_in(o.path());
        assert_eq!(
            korb.ersetzen.get("openany_design").map(String::as_str),
            Some("klar")
        );
        assert!(korb.entfernen.contains("openany_locale"));
        assert!(korb.setzen.is_empty());
    }

    #[test]
    fn zu_lange_werte_reisen_nicht() {
        let o = tempfile::tempdir().unwrap();
        let lang = "x".repeat(GRENZE + 1);
        assert_eq!(
            ergaenzen(o.path(), &w(&[("openany_brief_absender", &lang)])),
            0
        );
    }
}
