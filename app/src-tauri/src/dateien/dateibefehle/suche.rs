//! Suchen im Speicher und der Text, der dafür gelesen wird.

use super::*;

/// Ein Treffer der Suche über den ganzen Speicher.
#[derive(Serialize)]
pub struct Fund {
    /// `files`, `gallery` oder `documents` -- wie die Reiter.
    pub(super) bereich: &'static str,
    pub(super) id: String,
    pub(super) name: String,
    /// Wie in der Dateiliste: `folder` (auch für Akten und Alben), `image`,
    /// `pdf` …
    #[serde(rename = "type")]
    pub(super) typ: &'static str,
    pub(super) size: String,
    /// Der Ordner oder das Album, in dem er liegt.
    pub(super) parent_id: Option<String>,
    /// Die Ordner oder Alben von oben bis zu ihm.
    pub(super) pfad: Vec<String>,
    /// Im Inhalt gefunden: ein Stück um die Fundstelle.
    pub(super) ausschnitt: Option<String>,
}

#[derive(Serialize)]
pub struct Suchergebnis {
    results: Vec<Fund>,
}

/// Höchstens so viele Treffer, über alle Bereiche zusammen.
pub(super) const HOECHSTENS: usize = 50;

/// Passt der Name auf die Suche? Ohne Ruecksicht auf Gross und klein --
/// auch bei Umlauten.
pub(super) fn name_passt(name: &str, q: &str) -> bool {
    name.to_lowercase().contains(&q.to_lowercase())
}

/// Ein Stueck Text um die erste Fundstelle, auf eine Zeile gebracht -- wie
/// drueben (FileNodeController::ausschnitt).
pub(super) fn ausschnitt(text: &str, q: &str) -> Option<String> {
    let zeichen: Vec<char> = text.chars().collect();
    let klein: Vec<char> = text.to_lowercase().chars().collect();
    let such: Vec<char> = q.to_lowercase().chars().collect();
    // Faellt die Kleinschreibung laenger aus als das Original (selten),
    // stimmen die Stellen nicht mehr -- dann lieber ohne Ausschnitt.
    if klein.len() != zeichen.len() || such.is_empty() {
        return None;
    }
    let pos = klein
        .windows(such.len())
        .position(|w| w == such.as_slice())?;
    let von = pos.saturating_sub(60);
    let bis = (pos + such.len() + 60).min(zeichen.len());
    let stueck: String = zeichen[von..bis].iter().collect();
    let stueck = stueck.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(format!(
        "{}{}{}",
        if von > 0 { "…" } else { "" },
        stueck,
        if bis < zeichen.len() { "…" } else { "" }
    ))
}

/// Suche über den ganzen Speicher -- Dateien, Medien, Dokumente, in dieser
/// Reihenfolge --, im eigenen Speicher, also auch ohne Netz. Dateien und
/// Dokumente nach Namen und im Inhalt (soweit der Inhaltsleser ihn hier
/// gelesen hat), Medien und Alben nach Namen. Was unter einem Ordner oder
/// Album im Papierkorb liegt, fällt heraus, ebenso, was dieses Gerät nicht
/// zeigt (Speicherregel „ausgewählt").
#[tauri::command]
pub async fn speicher_suchen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    q: String,
) -> Result<Suchergebnis, String> {
    let q = q.trim().to_string();
    if q.chars().count() < 2 {
        return Ok(Suchergebnis {
            results: Vec::new(),
        });
    }
    let sichtbar = {
        let speicher = zustand.speicher.lock().await;
        sichtbare_bereiche(&*zustand.einstellungen.lock().await, &speicher)
    };
    let zeigt = |behaelter: Option<&str>| match (&sichtbar, behaelter) {
        (Some(b), Some(id)) => b.contains(id),
        _ => true,
    };

    let speicher = zustand.speicher.lock().await;
    let mut funde = in_dateien(&speicher, "files", &q)?;
    funde.extend(in_dateien(
        &speicher,
        crate::dateien::galeriebefehle::GALERIE,
        &q,
    )?);
    funde.extend(in_dateien(&speicher, "documents", &q)?);
    funde.retain(|f| zeigt(f.parent_id.as_deref()));
    funde.truncate(HOECHSTENS);
    Ok(Suchergebnis { results: funde })
}

/// Treffer unter den Dateien einer Zone.
pub(super) fn in_dateien(
    speicher: &Speicher,
    zone: &'static str,
    q: &str,
) -> Result<Vec<Fund>, String> {
    let texte = speicher.dateitexte_der_zone(zone).map_err(fehler)?;
    let mut funde = Vec::new();
    for d in speicher.dateien_der_zone(zone).map_err(fehler)? {
        let ausschnitt = if name_passt(&d.name, q) {
            None
        } else {
            match texte.get(&d.uuid).and_then(|t| ausschnitt(t, q)) {
                Some(a) => Some(a),
                None => continue,
            }
        };
        let weg = speicher.ordnerweg(d.eltern.as_deref()).map_err(fehler)?;
        if weg.iter().any(|o| o.papierkorb_at.is_some()) {
            continue;
        }
        funde.push(Fund {
            // Wie die Reiter: Die Zone der Medien heißt dort `gallery`.
            bereich: if zone == crate::dateien::galeriebefehle::GALERIE {
                "gallery"
            } else {
                zone
            },
            typ: d.anzeigetyp(),
            size: groesse_text(&d),
            id: d.uuid,
            name: d.name,
            parent_id: d.eltern,
            pfad: weg.into_iter().map(|o| o.name).collect(),
            ausschnitt,
        });
        if funde.len() == HOECHSTENS {
            break;
        }
    }
    Ok(funde)
}

/// Eine Datei, deren Text der Inhaltsleser holen soll.
#[derive(Serialize)]
pub struct Ungelesen {
    id: String,
    name: String,
    mime: String,
    bytes: u64,
    abdruck: String,
}

#[derive(Serialize)]
pub struct TextOffen {
    offen: usize,
    files: Vec<Ungelesen>,
}

/// Was der Inhaltsleser noch lesen kann -- nur, was HIER liegt: Eine Datei
/// eigens dafuer herunterzuladen, hiesse den ganzen Speicher aufs Geraet zu
/// holen. Hoechstens 20 auf einmal.
#[tauri::command]
pub async fn dateien_text_offen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    zone: String,
    version: Option<i64>,
) -> Result<TextOffen, String> {
    let zone = zone_pruefen(&zone)?;
    let liste = zustand
        .speicher
        .lock()
        .await
        .dateien_ohne_text(zone, version.unwrap_or(1))
        .map_err(fehler)?;
    let hier: Vec<Ungelesen> = liste
        .into_iter()
        .filter_map(|d| {
            let abdruck = d.abdruck.clone()?;
            zustand.inhalte.hat(&abdruck).then_some(Ungelesen {
                id: d.uuid,
                name: d.name,
                mime: d.mime,
                bytes: d.groesse,
                abdruck,
            })
        })
        .collect();
    Ok(TextOffen {
        offen: hier.len(),
        files: hier.into_iter().take(20).collect(),
    })
}

/// Den gelesenen Text ablegen (stand: ok | keinText | unlesbar | zuLang |
/// format | zuGross).
#[tauri::command]
pub async fn datei_text_setzen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    abdruck: String,
    stand: String,
    text: Option<String>,
    version: Option<i64>,
) -> Result<(), String> {
    if !["ok", "keinText", "unlesbar", "zuLang", "format", "zuGross"].contains(&stand.as_str()) {
        return Err(format!("Unknown state: {stand}"));
    }
    let text: Option<String> = text
        .filter(|_| stand == "ok")
        .map(|t| t.chars().take(200_000).collect());
    let gesetzt = zustand
        .speicher
        .lock()
        .await
        .dateitext_setzen(&id, &abdruck, &stand, text.as_deref(), version.unwrap_or(1))
        .map_err(fehler)?;
    if gesetzt {
        Ok(())
    } else {
        Err("The file has changed in the meantime.".into())
    }
}
