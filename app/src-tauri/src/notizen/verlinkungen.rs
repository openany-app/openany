//! Was die Notizen einer Mappe verlinken -- der Abschnitt „Verlinkt“ unter
//! den Notizen (docs/plan-verlinkungen-in-mappen.md, V2).
//!
//! **Zwei Herkuenfte, eine Liste.** Ein Anhang gilt als verlinkt, wenn er es
//! ausdruecklich ist (`Anhang::verlinkt`, die PDF- oder Markdown-Fassung einer
//! Notiz), oder wenn sein Pfad in einer Notiz DIESER Mappe als Bild- oder
//! Linkziel steht. Untermappen zaehlen nicht mit.
//!
//! **Je Ziel einmal.** Dasselbe Bild an zwei Stellen ist ein Eintrag. Gibt es
//! das Ziel nicht mehr (geloescht, im Papierkorb), faellt der Eintrag weg --
//! eine Verlinkung ins Leere zeigte nur, dass etwas fehlt.

use crate::Zustand;
use openany_store::{Anhang, Notiz, Speicher};
use serde::Serialize;
use std::collections::HashSet;
use std::sync::Arc;

/// Ein Eintrag im Abschnitt „Verlinkt“.
#[derive(Debug, Serialize, PartialEq)]
pub struct Verlinkung {
    /// Die uuid der Datei -- damit oeffnet die Oberflaeche sie (`datei_inhalt`).
    pub id: String,
    pub name: String,
    pub mime: String,
    pub groesse: u64,
    /// `image`, `pdf`, ... wie `Datei::anzeigetyp`.
    pub art: String,
    /// Der Pfad des Anhangs in der Mappe -- der Schluessel zum Entfernen.
    pub pfad: String,
    /// Ausdruecklich verlinkt (PDF/Markdown-Fassung)? Nur die lassen sich
    /// entfernen; die anderen verschwinden mit dem Text.
    pub verlinkt: bool,
}

/// Steht `pfad` in `text` als Ziel eines Bilds oder Links?
///
/// Der Editor schreibt `![](pfad)` oder `[Name](pfad)`. Mit Leerzeichen kann
/// daraus `](<pfad>)` oder `](pfad%20...)` werden, Klammern im Namen werden
/// mit `\` geschuetzt -- alle Schreibweisen zaehlen.
fn steht_im_text(text: &str, pfad: &str) -> bool {
    let geschuetzt = pfad.replace('(', "\\(").replace(')', "\\)");
    let kodiert = geschuetzt.replace(' ', "%20");
    [
        format!("](<{pfad}>"),
        format!("]({geschuetzt})"),
        format!("]({geschuetzt} "),
        format!("]({kodiert})"),
        format!("]({kodiert} "),
    ]
    .iter()
    .any(|form| text.contains(form.as_str()))
}

/// Die Verlinkungen der Mappe `mappe` (Pfad, leer = oberste Ebene).
pub(crate) fn verlinkungen(
    speicher: &Speicher,
    mappe: &str,
    anhaenge: Vec<Anhang>,
    notizen: &[Notiz],
) -> Result<Vec<Verlinkung>, String> {
    let texte: Vec<&str> = notizen
        .iter()
        .filter(|n| n.mappe.as_deref().unwrap_or("") == mappe && !n.im_papierkorb())
        .map(|n| n.inhalt.as_str())
        .collect();

    let mut gesehen = HashSet::new();
    let mut liste = Vec::new();

    for a in anhaenge {
        if !a.verlinkt && !texte.iter().any(|t| steht_im_text(t, &a.pfad)) {
            continue;
        }
        let Some(d) = speicher.datei(&a.ziel_uuid).map_err(|e| e.to_string())? else {
            continue;
        };
        if d.papierkorb_at.is_some() || !gesehen.insert(d.uuid.clone()) {
            continue;
        }
        liste.push(Verlinkung {
            art: d.anzeigetyp().to_string(),
            id: d.uuid,
            name: d.name,
            mime: d.mime,
            groesse: d.groesse,
            pfad: a.pfad,
            verlinkt: a.verlinkt,
        });
    }

    liste.sort_by_key(|v| v.name.to_lowercase());
    Ok(liste)
}

#[tauri::command]
pub async fn notizbuch_verlinkungen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mappe: Option<u32>,
) -> Result<Vec<Verlinkung>, String> {
    let speicher = zustand.speicher.lock().await;
    let pfad = crate::notizen::notizbefehle::pfad_zu(&speicher, mappe)?.unwrap_or_default();
    let anhaenge = speicher
        .anhaenge_der_mappe(&pfad)
        .map_err(|e| e.to_string())?;
    if anhaenge.is_empty() {
        return Ok(Vec::new());
    }
    let notizen = speicher.notizen().map_err(|e| e.to_string())?;
    verlinkungen(&speicher, &pfad, anhaenge, &notizen)
}

/// Der Pfad einer ausdruecklichen Verlinkung in ihrer Mappe. Ein Dateiname
/// enthaelt nie `/` (`name_saeubern`), ein eingefuegtes Element also nie
/// diesen Pfad -- die beiden kommen sich nicht in die Quere.
pub(crate) fn fassungspfad(name: &str) -> String {
    format!("fassung/{name}")
}

/// Die vorige Fassung unter diesem Namen in dieser Mappe -- die Datei, auf
/// die die ausdrueckliche Verlinkung bisher zeigt, solange sie lebt.
pub(crate) fn vorige_fassung(speicher: &Speicher, mappe: &str, name: &str) -> Option<String> {
    let a = speicher.anhang(mappe, &fassungspfad(name)).ok()??;
    if !a.verlinkt {
        return None;
    }
    let d = speicher.datei(&a.ziel_uuid).ok()??;
    d.papierkorb_at.is_none().then_some(d.uuid)
}

/// Eine eben abgelegte Fassung in ihrer Mappe verlinken.
pub(crate) fn fassung_verlinken(
    speicher: &Speicher,
    mappe: &str,
    name: &str,
    datei: &openany_store::Datei,
) -> Result<(), String> {
    speicher
        .anhang_schreiben(
            &Anhang {
                mappe: mappe.to_string(),
                pfad: fassungspfad(name),
                ziel_art: "file".into(),
                ziel_uuid: datei.uuid.clone(),
                groesse: datei.groesse,
                abdruck: datei.abdruck.clone(),
                vorschau: None,
                verlinkt: true,
            },
            openany_store::Protokoll::Merken,
        )
        .map_err(|e| e.to_string())
}

/// Eine ausdrueckliche Verlinkung entfernen -- mit `loeschen` auch die Datei
/// (in den Papierkorb). Verlinkungen aus dem Text lassen sich so nicht
/// entfernen: Sie verschwinden mit dem Text.
#[tauri::command]
pub async fn notizbuch_verlinkung_entfernen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mappe: Option<u32>,
    pfad: String,
    loeschen: bool,
) -> Result<(), String> {
    let speicher = zustand.speicher.lock().await;
    let mappenpfad = crate::notizen::notizbefehle::pfad_zu(&speicher, mappe)?.unwrap_or_default();
    entfernen(&speicher, &mappenpfad, &pfad, loeschen)
}

fn entfernen(speicher: &Speicher, mappe: &str, pfad: &str, loeschen: bool) -> Result<(), String> {
    let Some(a) = speicher.anhang(mappe, pfad).map_err(|e| e.to_string())? else {
        return Ok(());
    };
    if !a.verlinkt {
        return Err("This link comes from a note and disappears with it.".into());
    }
    speicher
        .anhang_entfernen(mappe, pfad, openany_store::Protokoll::Merken)
        .map_err(|e| e.to_string())?;
    if loeschen {
        speicher
            .datei_papierkorb(&a.ziel_uuid, openany_store::Protokoll::Merken)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openany_store::{Datei, Protokoll};

    fn datei(s: &Speicher, uuid: &str, name: &str, mime: &str) {
        s.datei_schreiben(
            &Datei {
                uuid: uuid.into(),
                zone: "dokumente".into(),
                name: name.into(),
                mime: mime.into(),
                groesse: 5,
                ..Default::default()
            },
            Protokoll::Still,
        )
        .unwrap();
    }

    fn anhang(mappe: &str, pfad: &str, ziel: &str, verlinkt: bool) -> Anhang {
        Anhang {
            mappe: mappe.into(),
            pfad: pfad.into(),
            ziel_art: "file".into(),
            ziel_uuid: ziel.into(),
            verlinkt,
            ..Default::default()
        }
    }

    fn notiz(mappe: Option<&str>, inhalt: &str) -> Notiz {
        Notiz {
            zk_id: "n".into(),
            inhalt: inhalt.into(),
            mappe: mappe.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn alle_schreibweisen_des_editors_zaehlen() {
        assert!(steht_im_text("![](strand.jpg)", "strand.jpg"));
        assert!(steht_im_text("[Plan](plan.pdf) weiter", "plan.pdf"));
        assert!(steht_im_text("![](<mein bild.png>)", "mein bild.png"));
        assert!(steht_im_text("![](mein%20bild.png)", "mein bild.png"));
        assert!(steht_im_text(r"![](bild \(2\).png)", "bild (2).png"));
        assert!(steht_im_text(r#"![](a.png "Titel")"#, "a.png"));
        // Nur als Wort im Text ist es keine Verlinkung.
        assert!(!steht_im_text("siehe strand.jpg", "strand.jpg"));
        assert!(!steht_im_text("![](strand.jpg.alt)", "strand.jpg"));
    }

    #[test]
    fn im_text_oder_ausdruecklich_je_ziel_einmal() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        datei(&s, "b-1", "strand.jpg", "image/jpeg");
        datei(&s, "d-1", "Notiz.pdf", "application/pdf");
        datei(&s, "b-2", "alt.png", "image/png");

        let anhaenge = vec![
            anhang("Reise", "strand.jpg", "b-1", false),
            // Dasselbe Bild unter zweitem Pfad -- einmal in der Liste.
            anhang("Reise", "strand (2).jpg", "b-1", false),
            anhang("Reise", "Notiz.pdf", "d-1", true),
            // Steht in keiner Notiz mehr: faellt weg.
            anhang("Reise", "alt.png", "b-2", false),
        ];
        let notizen = vec![
            notiz(Some("Reise"), "![](strand.jpg) und ![](strand \\(2\\).jpg)"),
            // In einer anderen Mappe zaehlt es nicht.
            notiz(Some("Reise/Tag 1"), "![](alt.png)"),
        ];

        let liste = verlinkungen(&s, "Reise", anhaenge, &notizen).unwrap();
        let namen: Vec<_> = liste
            .iter()
            .map(|v| (v.name.as_str(), v.art.as_str(), v.verlinkt))
            .collect();
        assert_eq!(
            namen,
            vec![("Notiz.pdf", "pdf", true), ("strand.jpg", "image", false)]
        );
    }

    #[test]
    fn ein_geloeschtes_ziel_faellt_weg() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        s.datei_schreiben(
            &Datei {
                uuid: "d-1".into(),
                name: "weg.pdf".into(),
                mime: "application/pdf".into(),
                papierkorb_at: Some("2026-12-08T10:00:00Z".into()),
                ..Default::default()
            },
            Protokoll::Still,
        )
        .unwrap();
        let liste = verlinkungen(&s, "", vec![anhang("", "weg.pdf", "d-1", true)], &[]).unwrap();
        assert!(liste.is_empty());
    }

    #[test]
    fn eine_neue_fassung_findet_die_vorige_und_entfernen_raeumt() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        datei(&s, "d-1", "Notiz.pdf", "application/pdf");
        let d1 = s.datei("d-1").unwrap().unwrap();
        assert_eq!(vorige_fassung(&s, "Uni", "Notiz.pdf"), None);

        fassung_verlinken(&s, "Uni", "Notiz.pdf", &d1).unwrap();
        assert_eq!(
            vorige_fassung(&s, "Uni", "Notiz.pdf").as_deref(),
            Some("d-1")
        );
        // In einer anderen Mappe gibt es keine.
        assert_eq!(vorige_fassung(&s, "", "Notiz.pdf"), None);

        let liste = verlinkungen(&s, "Uni", s.anhaenge_der_mappe("Uni").unwrap(), &[]).unwrap();
        assert_eq!(liste.len(), 1);
        assert!(liste[0].verlinkt);

        // Nur die Verlinkung: die Datei bleibt.
        entfernen(&s, "Uni", &fassungspfad("Notiz.pdf"), false).unwrap();
        assert!(s.anhaenge_der_mappe("Uni").unwrap().is_empty());
        assert!(s.datei("d-1").unwrap().unwrap().papierkorb_at.is_none());

        // Mit Loeschen: die Datei in den Papierkorb.
        fassung_verlinken(&s, "Uni", "Notiz.pdf", &d1).unwrap();
        entfernen(&s, "Uni", &fassungspfad("Notiz.pdf"), true).unwrap();
        assert!(s.datei("d-1").unwrap().unwrap().papierkorb_at.is_some());
        assert_eq!(vorige_fassung(&s, "Uni", "Notiz.pdf"), None);
    }

    #[test]
    fn eine_verlinkung_aus_dem_text_laesst_sich_nicht_entfernen() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        s.anhang_schreiben(&anhang("Uni", "bild.png", "b-1", false), Protokoll::Still)
            .unwrap();
        assert!(entfernen(&s, "Uni", "bild.png", false).is_err());
        assert_eq!(s.anhaenge_der_mappe("Uni").unwrap().len(), 1);
    }

    #[test]
    fn oberste_ebene_heisst_leer() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        datei(&s, "b-1", "a.png", "image/png");
        let liste = verlinkungen(
            &s,
            "",
            vec![anhang("", "a.png", "b-1", false)],
            &[notiz(None, "![](a.png)")],
        )
        .unwrap();
        assert_eq!(liste.len(), 1);
    }
}
