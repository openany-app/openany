//! Ordner, die nur noch Medien bzw. nur noch Dokumente enthalten (S5,
//! docs/plan-medien-als-dateien.md).
//!
//! Ein Ordner oben in „Dateien“, in dem nur Bilder, Videos und Ton liegen,
//! gehoert eigentlich zu den Medien; einer mit nur PDFs und Office-Dateien zu
//! den Dokumenten. Die App fragt einmal und verschiebt nie still. Der Wechsel
//! ist ein Zonenwechsel des Ordners samt allem darin; der Server sieht davon
//! nichts, die Zone steht im verschluesselten Kopf.
//!
//! Gefragt wird nur bei Ordnern oben in „Dateien“: Ein Unterordner bliebe
//! sonst nicht bei seinem Elternordner. Geteilte Ordner -- er selbst oder
//! einer darin -- fragen nicht; ihre Freigabe soll sich nicht unter den
//! Mitgliedern verschieben. Was „Hier lassen“ heisst, merkt sich die
//! Oberflaeche auf diesem Geraet.

use std::collections::HashSet;
use std::sync::Arc;

use openany_store::{Datei, Protokoll, Speicher};
use serde::Serialize;

use crate::Zustand;

const DATEIEN: &str = "files";
const MEDIEN: &str = "galerie";
const DOKUMENTE: &str = "documents";

/// Wie `bereichFuer` in packages/oberflaeche/speicher/einordnen.js.
const DOKUMENT_ENDUNGEN: [&str; 11] = [
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf",
];

/// Wohin eine Datei gehoert: `galerie`, `documents` oder `files`.
pub(crate) fn bereich_fuer(mime: &str, name: &str) -> &'static str {
    let m = mime.to_lowercase();
    if m.starts_with("image/") || m.starts_with("video/") || m.starts_with("audio/") {
        return MEDIEN;
    }
    let endung = name.rsplit('.').next().unwrap_or("").to_lowercase();
    if m == "application/pdf"
        || m.contains("msword")
        || m.contains("officedocument")
        || m.contains("opendocument")
        || m.contains("ms-excel")
        || m.contains("ms-powerpoint")
        || m == "application/rtf"
        || (name.contains('.') && DOKUMENT_ENDUNGEN.contains(&endung.as_str()))
    {
        return DOKUMENTE;
    }
    DATEIEN
}

fn fehler(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Der Ordner und alles darin, Ordner vor ihrem Inhalt.
fn teilbaum(speicher: &Speicher, zone: &str, wurzel: &Datei) -> Result<Vec<Datei>, String> {
    let mut alle = vec![wurzel.clone()];
    let mut i = 0;
    while i < alle.len() {
        if alle[i].ist_ordner {
            let kinder = speicher
                .dateien_im_ordner(zone, Some(&alle[i].uuid))
                .map_err(fehler)?;
            alle.extend(kinder);
        }
        i += 1;
    }
    Ok(alle)
}

/// Wohin dieser Ordner wechseln koennte -- `None`, wenn er gemischt, leer
/// oder geteilt ist.
fn ziel_fuer(
    speicher: &Speicher,
    ordner: &Datei,
    geteilt: &HashSet<String>,
) -> Result<Option<&'static str>, String> {
    let baum = teilbaum(speicher, DATEIEN, ordner)?;
    if baum
        .iter()
        .any(|d| d.ist_ordner && geteilt.contains(&d.uuid))
    {
        return Ok(None);
    }
    let bereiche: HashSet<&'static str> = baum
        .iter()
        .filter(|d| !d.ist_ordner)
        .map(|d| bereich_fuer(&d.mime, &d.name))
        .collect();
    Ok(match bereiche.iter().next() {
        Some(&b) if bereiche.len() == 1 && b != DATEIEN => Some(b),
        _ => None,
    })
}

/// Die Ordner, die die Person selbst in Hubs teilt (Freigaben vor Ort; zu
/// jeder ueber openany.de gibt es auch eine vor Ort, freigabenspiegel.rs).
async fn geteilte_ordner(zustand: &Arc<Zustand>) -> HashSet<String> {
    let projekte = zustand.speicher.lock().await.projekte().unwrap_or_default();
    let mut geteilt = HashSet::new();
    for p in projekte {
        if let Ok(eigene) = crate::freigabenspiegel::eigene_vor_ort(zustand, &p.uuid).await {
            geteilt.extend(
                eigene
                    .into_iter()
                    .filter(|f| f.art == openany_nahbereich::freigaben::ORDNER)
                    .map(|f| f.schluessel),
            );
        }
    }
    geteilt
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Vorschlag {
    pub id: String,
    pub name: String,
    /// `galerie` oder `documents`.
    pub nach: &'static str,
}

fn vorschlaege_aus(
    speicher: &Speicher,
    geteilt: &HashSet<String>,
) -> Result<Vec<Vorschlag>, String> {
    let mut aus = Vec::new();
    for d in speicher
        .dateien_im_ordner(DATEIEN, None)
        .map_err(fehler)?
        .into_iter()
        .filter(|d| d.ist_ordner)
    {
        if let Some(nach) = ziel_fuer(speicher, &d, geteilt)? {
            aus.push(Vorschlag {
                id: d.uuid,
                name: d.name,
                nach,
            });
        }
    }
    Ok(aus)
}

/// Alle Ordner oben in „Dateien“, die wechseln koennten.
#[tauri::command]
pub async fn speicher_wechsel_vorschlaege(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<Vorschlag>, String> {
    let geteilt = geteilte_ordner(&zustand).await;
    vorschlaege_aus(&*zustand.speicher.lock().await, &geteilt)
}

fn wechseln(speicher: &Speicher, ordner: &Datei, nach: &str) -> Result<(), String> {
    let baum = teilbaum(speicher, DATEIEN, ordner)?;
    for (i, mut d) in baum.into_iter().enumerate() {
        d.zone = nach.to_string();
        // Oben im Ziel darf ein Ordner gleichen Namens schon stehen.
        if i == 0 {
            d.name = crate::dateibefehle::freier_name(speicher, nach, None, &d.name)?;
        }
        d.geaendert_at = String::new();
        speicher
            .datei_schreiben(&d, Protokoll::Merken)
            .map_err(fehler)?;
    }
    Ok(())
}

/// Einen Ordner samt Inhalt in die Medien bzw. Dokumente verschieben. Geht
/// nur, wenn er dort wirklich hingehoert (noch einmal geprueft: Zwischen
/// Frage und Antwort kann sich etwas geaendert haben).
#[tauri::command]
pub async fn ordner_bereich_wechseln(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<&'static str, String> {
    let geteilt = geteilte_ordner(&zustand).await;
    let nach = {
        let speicher = zustand.speicher.lock().await;
        let ordner = speicher
            .datei(&id)
            .map_err(fehler)?
            .filter(|d| {
                d.ist_ordner && d.zone == DATEIEN && d.eltern.is_none() && d.papierkorb_at.is_none()
            })
            .ok_or("This folder cannot move.")?;
        let nach =
            ziel_fuer(&speicher, &ordner, &geteilt)?.ok_or("This folder no longer fits there.")?;
        wechseln(&speicher, &ordner, nach)?;
        nach
    };
    // Bilder und Videos brauchen unter Medien eine Vorschau.
    if nach == MEDIEN {
        let z = zustand.inner().clone();
        tauri::async_runtime::spawn(async move {
            crate::galeriebefehle::standbilder_nachziehen(&z).await;
        });
    }
    Ok(nach)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn datei(s: &Speicher, uuid: &str, eltern: Option<&str>, name: &str, mime: &str) {
        s.datei_schreiben(
            &Datei {
                uuid: uuid.into(),
                zone: DATEIEN.into(),
                ist_ordner: mime.is_empty(),
                eltern: eltern.map(Into::into),
                name: name.into(),
                mime: mime.into(),
                ..Default::default()
            },
            Protokoll::Still,
        )
        .unwrap();
    }

    #[test]
    fn einordnen_wie_in_der_oberflaeche() {
        assert_eq!(bereich_fuer("image/jpeg", "a.jpg"), MEDIEN);
        assert_eq!(bereich_fuer("audio/mp4", "a.m4a"), MEDIEN);
        assert_eq!(bereich_fuer("application/pdf", "a.pdf"), DOKUMENTE);
        assert_eq!(
            bereich_fuer("application/octet-stream", "Brief.DOCX"),
            DOKUMENTE
        );
        assert_eq!(bereich_fuer("text/markdown", "notiz.md"), DATEIEN);
        assert_eq!(bereich_fuer("", "pdf"), DATEIEN);
    }

    #[test]
    fn nur_reine_ungeteilte_ordner_oben_werden_vorgeschlagen() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        datei(&s, "urlaub", None, "Urlaub", "");
        datei(&s, "u1", Some("urlaub"), "a.jpg", "image/jpeg");
        datei(&s, "tag2", Some("urlaub"), "Tag 2", "");
        datei(&s, "u2", Some("tag2"), "b.mp4", "video/mp4");
        datei(&s, "briefe", None, "Briefe", "");
        datei(&s, "b1", Some("briefe"), "r.pdf", "application/pdf");
        datei(&s, "gemischt", None, "Gemischt", "");
        datei(&s, "g1", Some("gemischt"), "a.jpg", "image/jpeg");
        datei(&s, "g2", Some("gemischt"), "n.md", "text/markdown");
        datei(&s, "leer", None, "Leer", "");
        datei(&s, "geteilt", None, "Geteilt", "");
        datei(&s, "t1", Some("geteilt"), "a.jpg", "image/jpeg");

        let geteilt: HashSet<String> = ["geteilt".to_string()].into();
        let v = vorschlaege_aus(&s, &geteilt).unwrap();
        let mut paare: Vec<(&str, &str)> = v.iter().map(|x| (x.id.as_str(), x.nach)).collect();
        paare.sort();
        assert_eq!(paare, [("briefe", DOKUMENTE), ("urlaub", MEDIEN)]);
    }

    #[test]
    fn der_wechsel_nimmt_alles_darin_mit_und_meidet_gleiche_namen() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        datei(&s, "briefe", None, "Briefe", "");
        datei(&s, "b1", Some("briefe"), "r.pdf", "application/pdf");
        // Oben in den Dokumenten gibt es schon „Briefe“.
        s.datei_schreiben(
            &Datei {
                uuid: "alt".into(),
                zone: DOKUMENTE.into(),
                ist_ordner: true,
                name: "Briefe".into(),
                ..Default::default()
            },
            Protokoll::Still,
        )
        .unwrap();

        let ordner = s.datei("briefe").unwrap().unwrap();
        wechseln(&s, &ordner, DOKUMENTE).unwrap();
        let o = s.datei("briefe").unwrap().unwrap();
        assert_eq!(
            (o.zone.as_str(), o.name.as_str()),
            (DOKUMENTE, "Briefe (2)")
        );
        assert_eq!(s.datei("b1").unwrap().unwrap().zone, DOKUMENTE);
        assert!(s.dateien_im_ordner(DATEIEN, None).unwrap().is_empty());
    }
}
