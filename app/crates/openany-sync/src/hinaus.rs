//! Was beide Richtungen teilen: der [`crate::Laeufer`], der schiebt, und die
//! [`crate::Auskunft`], die einem anderen Geraet antwortet.
//!
//! **Eine Hand fuer beide Wege.** Ein Termin, der beim Schieben neun Felder
//! traegt und in der Auskunft acht, waere die Stelle, an der zwei Geraete
//! bei jedem Lauf dieselbe Aenderung meldeten und keine anwendeten.

use crate::annehmen::{beiwerk_ursprung, foto_fehlt, geht_hinaus, BASIS_BEIWERK};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::{Local, Utc};
use openany_client::{notizabdruck, Art, Eintrag, Was, VORFAHREN};
use openany_store::{Aenderung, FotoHinaus, Geprueft, Speicher, SpeicherFehler, Weg};
use serde_json::Value;

/// Eine Sache als Eintrag, wie der Laeufer sie schicken wuerde -- fuer den
/// Kopf einer verschluesselt hochgeladenen Datei (docs/plan-dateien-e2e.md,
/// 7b). Dieselbe Hand wie beim Schieben, damit Kopf und Lauf nicht
/// auseinanderlaufen.
pub fn sache_als_eintrag(
    speicher: &Speicher,
    art: &Art,
    key: &str,
) -> Result<Option<Eintrag>, SpeicherFehler> {
    let aenderung = Aenderung {
        id: 0,
        art: art.clone(),
        schluessel: key.to_string(),
        was: Was::Da,
        at: String::new(),
        herkunft: None,
    };
    let mut eintrag = hinausbringen(speicher, "", "", &aenderung, false)?;
    // Der gemeinsame Stand geht nur die beiden an, die sich abgleichen.
    if let (Art::Datei, Some(e)) = (art, &mut eintrag) {
        for feld in ["base_hash", BASIS_BEIWERK, "origin"] {
            e.felder.remove(feld);
        }
        geht_hinaus(speicher, e)?;
    }
    Ok(eintrag)
}

/// Einen eigenen Protokolleintrag versandfertig machen.
///
/// **Der Zustand kommt aus der Sache, nicht aus dem Protokoll.** Das
/// Protokoll sagt, DASS sich etwas geaendert hat; wie es jetzt dasteht,
/// weiss nur die Sache selbst. Eine Notiz, die geloescht und wieder
/// hergestellt wurde, ist da -- ganz gleich, welche Zeile zuletzt
/// geschrieben wurde. So kann kein ueberholter Eintrag eine falsche
/// Auskunft geben.
///
/// * `basis` -- die Gegenstelle, deren Ursprung als `base_hash` mitgeht.
/// * `herkunft` -- wie dieses Geraet heisst, falls drueben eine
///   Konfliktkopie entsteht.
/// * `fotos_immer` -- Kontaktfotos auch dann als Bytes mitschicken, wenn sie
///   nicht hier gesetzt wurden (siehe [`crate::Gegenstelle::fotos_mitschicken`]).
pub(crate) fn hinausbringen(
    speicher: &Speicher,
    basis: &str,
    herkunft: &str,
    aenderung: &Aenderung,
    fotos_immer: bool,
) -> Result<Option<Eintrag>, SpeicherFehler> {
    let art = aenderung.art.clone();
    let key = aenderung.schluessel.clone();

    match art {
        Art::Notiz => {
            let Some(notiz) = speicher.notiz(&key)? else {
                return Ok(Some(Eintrag::neu(art, key, Was::Fort)));
            };

            if let Some(seit) = &notiz.papierkorb_at {
                return Ok(Some(
                    Eintrag::neu(art, key, Was::Papierkorb).mit("deleted_at", seit.clone()),
                ));
            }

            let hash = notizabdruck(&notiz.inhalt);
            let ursprung = mitzuschickender_ursprung(speicher, basis, &art, &key, &hash)?;
            let beiwerk = beiwerk_ursprung(speicher, basis, &art, &key)?;

            mit_vorfahren(
                speicher,
                Eintrag::neu(art, key, Was::Da)
                    .mit("title", notiz.titel)
                    .mit("folder", nullbar(notiz.mappe))
                    .mit("content", notiz.inhalt.clone())
                    .mit("hash", hash.clone())
                    .mit("size", notiz.inhalt.len() as u64)
                    .mit("updated_at", notiz.geaendert_at)
                    .mit("base_hash", nullbar(ursprung))
                    .mit(BASIS_BEIWERK, nullbar(beiwerk))
                    .mit("origin", herkunft),
                &hash,
            )
            .map(Some)
        }
        Art::Termin => {
            let Some(termin) = speicher.termin(&key)? else {
                return Ok(Some(Eintrag::neu(art, key, Was::Fort)));
            };

            if let Some(seit) = &termin.papierkorb_at {
                return Ok(Some(
                    Eintrag::neu(art, key, Was::Papierkorb).mit("deleted_at", seit.clone()),
                ));
            }

            let hash = termin.felder.abdruck();
            let ursprung = mitzuschickender_ursprung(speicher, basis, &art, &key, &hash)?;
            let beiwerk = beiwerk_ursprung(speicher, basis, &art, &key)?;
            let mut eintrag = Eintrag::neu(art, key, Was::Da);

            // Die neun Felder aus EINER Hand -- sie hier von Hand
            // abzuschreiben waere die Stelle, an der ein Feld zwar in den
            // Abdruck eingeht, aber nie hinausgeht.
            eintrag.felder = termin.felder.als_eintrag();

            mit_vorfahren(
                speicher,
                eintrag
                    .mit("calendar", termin.kalender_uuid)
                    .mit("hash", hash.clone())
                    .mit("updated_at", termin.geaendert_at)
                    .mit("base_hash", nullbar(ursprung))
                    .mit(BASIS_BEIWERK, nullbar(beiwerk))
                    .mit("origin", herkunft),
                &hash,
            )
            .map(Some)
        }
        Art::Kalender => {
            let Some(kalender) = speicher.kalender(&key)? else {
                return Ok(Some(Eintrag::neu(art, key, Was::Fort)));
            };

            if let Some(seit) = &kalender.papierkorb_at {
                return Ok(Some(
                    Eintrag::neu(art, key, Was::Papierkorb).mit("deleted_at", seit.clone()),
                ));
            }

            Ok(Some(
                Eintrag::neu(art, key, Was::Da)
                    .mit("name", kalender.name)
                    .mit("color", kalender.farbe)
                    // Die Abo-Adresse reist mit, der INHALT des Abos nicht:
                    // Die Termine daraus stehen mit `Protokoll::Still` im
                    // Speicher und kommen hier nie vorbei. Damit traegt man
                    // einen Feed einmal ein und hat ihn auf allen Geraeten --
                    // jedes holt ihn dann selbst.
                    //
                    // `null` heisst ausdruecklich "kein Abo" und ist etwas
                    // anderes als ein fehlendes Feld. Die Gegenseite
                    // unterscheidet beides (`SyncApply::aboAdresse`).
                    .mit("sync_url", nullbar(kalender.abo_url))
                    .mit("updated_at", kalender.geaendert_at),
            ))
        }
        Art::Kontakt => {
            let Some(kontakt) = speicher.kontakt(&key)? else {
                return Ok(Some(Eintrag::neu(art, key, Was::Fort)));
            };

            if let Some(seit) = &kontakt.papierkorb_at {
                return Ok(Some(
                    Eintrag::neu(art, key, Was::Papierkorb).mit("deleted_at", seit.clone()),
                ));
            }

            // `channels` UND die beiden alten Felder: Ein Server vor den
            // Wegen liest nur diese beiden, ein neuer nimmt `channels` und
            // uebergeht sie. So verliert keine Gegenstelle etwas.
            let mut hinaus = Eintrag::neu(art, key.clone(), Was::Da)
                .mit("display_name", kontakt.anzeigename.clone())
                .mit(
                    "channels",
                    serde_json::to_value(&kontakt.wege).unwrap_or(Value::Array(vec![])),
                )
                .mit(
                    "matrix_id",
                    nullbar(kontakt.kennung("matrix").map(str::to_string)),
                )
                .mit(
                    "meshtastic_id",
                    nullbar(kontakt.kennung("meshtastic").map(str::to_string)),
                )
                .mit("photo", nullbar(kontakt.foto.clone()))
                .mit(
                    "geprueft",
                    serde_json::to_value(&kontakt.geprueft).unwrap_or(Value::Array(vec![])),
                )
                .mit("updated_at", kontakt.geaendert_at);

            // Fehlt `photo_bytes`, laesst die Gegenstelle das Bild in Ruhe.
            // Mit `fotos_immer` geht der ganze Stand hinaus, auch "keines":
            // Was drueben war, hat das Ziehen davor schon uebernommen.
            match speicher.kontaktfoto_hinaus(&key)? {
                Some(FotoHinaus::Setzen(bytes)) => {
                    hinaus = hinaus.mit("photo_bytes", BASE64.encode(bytes));
                }
                Some(FotoHinaus::Entfernen) => {
                    hinaus = hinaus.mit("photo_bytes", Value::Null);
                }
                None if kontakt.foto.is_none() => {
                    if let Some(abdruck) = foto_fehlt(speicher, &key)? {
                        hinaus = hinaus.mit("photo", abdruck);
                    } else if fotos_immer {
                        hinaus = hinaus.mit("photo_bytes", Value::Null);
                    }
                }
                None if fotos_immer => {
                    if let Some(bytes) = speicher.kontaktfoto(&key)? {
                        hinaus = hinaus.mit("photo_bytes", BASE64.encode(bytes));
                    }
                }
                None => {}
            }

            Ok(Some(hinaus))
        }
        Art::Datei => {
            let Some(d) = speicher.datei(&key)? else {
                return Ok(Some(Eintrag::neu(art, key, Was::Fort)));
            };

            if let Some(seit) = &d.papierkorb_at {
                return Ok(Some(
                    Eintrag::neu(art, key, Was::Papierkorb).mit("deleted_at", seit.clone()),
                ));
            }

            // Dieselben Namen wie drueben im DeltaFeed, dazu `hash` und
            // `mime_type`: Ein Geraet holt den Inhalt nach Abdruck.
            let auf_server = speicher.auf_server(&key)?;
            let hash = d.abdruck.clone().unwrap_or_default();
            let ursprung = mitzuschickender_ursprung(speicher, basis, &art, &key, &hash)?;
            let beiwerk = beiwerk_ursprung(speicher, basis, &art, &key)?;
            mit_vorfahren(
                speicher,
                Eintrag::neu(art, key, Was::Da)
                    .mit("auf_server", auf_server)
                    .mit("name", d.name)
                    .mit("zone", d.zone)
                    .mit("is_folder", d.ist_ordner)
                    .mit("parent", nullbar(d.eltern))
                    .mit("size", d.groesse)
                    .mit("mime_type", d.mime)
                    .mit("hash", nullbar(d.abdruck))
                    .mit("thumb_hash", nullbar(d.vorschau))
                    .mit("exif", exif_wert(&d.exif))
                    .mit("updated_at", d.geaendert_at)
                    .mit("base_hash", nullbar(ursprung))
                    .mit(BASIS_BEIWERK, nullbar(beiwerk))
                    .mit("origin", herkunft),
                &hash,
            )
            .map(Some)
        }
        Art::Notizanhang => {
            // Der Schluessel ist zweiteilig (Mappenpfad|Pfad), wie er ueber
            // die Leitung kommt -- die Tabelle kennt zwei Spalten.
            let (mappe, pfad) = match key.split_once('|') {
                Some((m, p)) => (m.to_string(), p.to_string()),
                None => (String::new(), key.clone()),
            };
            let Some(a) = speicher.anhang(&mappe, &pfad)? else {
                return Ok(Some(Eintrag::neu(art, key, Was::Fort)));
            };

            // Dieselben Namen wie im DeltaFeed drueben, samt BEIDEN
            // Abdruecken des Ziels: Ohne sie kann die Gegenseite die Bytes
            // nicht anfordern.
            Ok(Some(
                Eintrag::neu(art, key, Was::Da)
                    .mit("folder", a.mappe)
                    .mit("path", a.pfad)
                    .mit("target_type", a.ziel_art)
                    .mit("target_uuid", a.ziel_uuid)
                    .mit("size", a.groesse)
                    .mit("hash", nullbar(a.abdruck))
                    .mit("thumb_hash", nullbar(a.vorschau))
                    // Nur im verschluesselten Inhalt; der Server sieht es nie.
                    .mit("linked", a.verlinkt),
            ))
        }
        Art::Mappe => {
            // Druckfassung und Quellenliste einer Mappe (mappenangaben.rs).
            // Kein Grabstein: Eine Mappe vergeht mit ihren Notizen, und
            // drueben bliebe ein `delete` mit einem Pfad ohnehin folgenlos.
            let Some(m) = speicher.mappenangaben(&key)? else {
                return Ok(None);
            };
            let druckfassung = m
                .druckfassung
                .as_deref()
                .and_then(|t| serde_json::from_str::<Value>(t).ok())
                .unwrap_or(Value::Null);
            Ok(Some(
                Eintrag::neu(art, key, Was::Da)
                    .mit("folder", m.pfad)
                    .mit("druckfassung", druckfassung)
                    .mit("library", nullbar(m.bibliothek))
                    .mit("updated_at", m.geaendert_at),
            ))
        }
        // Eine Art, die dieser Stand nicht kennt, kann er auch nicht schieben.
        Art::Unbekannt(_) => Ok(None),
    }
}

/// Der `base_hash` fuer eine Gegenstelle: der gemeinsame Stand mit ihr, sonst
/// der juengste mit irgendeiner (siehe `Speicher::juengster_ursprung`).
///
/// **Der juengste nie, wenn er der jetzige Stand ist** (`jetzt`). Er sagte
/// dann nur, dass ein Dritter ihn kennt. Die Gegenstelle laese aber: "Diesen
/// Stand hatten wir beide, geaendert hast nur du" -- und behielte ihren
/// aelteren, der danach den neuen ueberschriebe.
fn mitzuschickender_ursprung(
    speicher: &Speicher,
    basis: &str,
    art: &Art,
    key: &str,
    jetzt: &str,
) -> Result<Option<String>, SpeicherFehler> {
    match speicher.ursprung(basis, art, key)? {
        Some(u) => Ok(Some(u)),
        None => Ok(speicher
            .juengster_ursprung(art, key)?
            .filter(|u| u != jetzt)),
    }
}

/// Nennt die frueheren Fassungen, von denen dieser Stand abstammt.
fn mit_vorfahren(
    speicher: &Speicher,
    eintrag: Eintrag,
    jetzt: &str,
) -> Result<Eintrag, SpeicherFehler> {
    let mut alle = speicher.vorfahren(&eintrag.art, &eintrag.key)?;
    alle.retain(|a| a != jetzt);
    // Auch leer: Das sagt, dass es keine gibt. Fehlt sie, weiss man es nicht.
    Ok(eintrag.mit(VORFAHREN, alle))
}

/// Eine Datei aus einem Eintrag -- `None`, wenn Pflichtfelder fehlen.
pub(crate) fn datei_aus_eintrag(eintrag: &Eintrag) -> Option<openany_store::Datei> {
    Some(openany_store::Datei {
        uuid: eintrag.key.clone(),
        zone: eintrag.text("zone").unwrap_or("files").to_string(),
        ist_ordner: eintrag
            .felder
            .get("is_folder")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        eltern: eintrag.text("parent").map(str::to_string),
        name: eintrag.text("name")?.to_string(),
        groesse: eintrag
            .felder
            .get("size")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        mime: eintrag.text("mime_type").unwrap_or_default().to_string(),
        abdruck: eintrag.text("hash").map(str::to_string),
        vorschau: eintrag.text("thumb_hash").map(str::to_string),
        exif: match eintrag.felder.get("exif") {
            Some(v @ Value::Object(_)) => v.to_string(),
            _ => String::new(),
        },
        papierkorb_at: None,
        geaendert_at: eintrag.text("updated_at").unwrap_or_default().to_string(),
    })
}

/// EXIF als Objekt für die Leitung, leer als `null`.
pub(crate) fn exif_wert(exif: &str) -> Value {
    serde_json::from_str::<Value>(exif)
        .ok()
        .filter(Value::is_object)
        .unwrap_or(Value::Null)
}

/// Dateien, auch Bilder und Alben -- was nur zwischen Geraeten reist
/// ([`crate::Gegenstelle::traegt_dateien`]).
/// Ein Anhang aus einem Delta-Eintrag.
///
/// **`target_uuid` darf fehlen** -- drueben steht dort `$sache->target()?->uuid`,
/// und das Ziel kann geloescht sein. Ein Anhang ohne Ziel ist keine
/// Zuordnung, sondern ein Verweis ins Leere; er wird uebergangen.
pub(crate) fn anhang_aus_eintrag(eintrag: &Eintrag) -> Option<openany_store::Anhang> {
    Some(openany_store::Anhang {
        // Die Wurzelmappe heisst drueben leer, nicht `null`.
        mappe: eintrag.text("folder").unwrap_or_default().to_string(),
        pfad: eintrag.text("path")?.to_string(),
        // Ein Anhang auf ein früheres Medium hat kein Ziel mehr (Stand 38 im
        // Speicher): Die Notiz zeigt dort einen Platzhalter.
        ziel_art: eintrag
            .text("target_type")
            .filter(|art| *art != "media")?
            .to_string(),
        ziel_uuid: eintrag.text("target_uuid")?.to_string(),
        groesse: eintrag
            .felder
            .get("size")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        abdruck: eintrag.text("hash").map(str::to_string),
        vorschau: eintrag.text("thumb_hash").map(str::to_string),
        // Fehlt bei allem, was eine aeltere Fassung schrieb: nicht verlinkt.
        verlinkt: eintrag
            .felder
            .get("linked")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// Ein `note_folder` von der Gegenseite. Der Schluessel ist der Mappenpfad;
/// `druckfassung` kommt als Objekt (oder `null`) und wird hier zu Text.
pub(crate) fn mappenangaben_aus_eintrag(eintrag: &Eintrag) -> Option<openany_store::Mappenangaben> {
    let pfad = eintrag.text("folder").unwrap_or(&eintrag.key).to_string();
    if pfad.is_empty() {
        return None;
    }
    let druckfassung = match eintrag.felder.get("druckfassung") {
        Some(Value::Object(o)) => Some(Value::Object(o.clone()).to_string()),
        _ => None,
    };
    Some(openany_store::Mappenangaben {
        pfad,
        druckfassung,
        bibliothek: eintrag.text("library").map(str::to_string),
        geaendert_at: eintrag.text("updated_at").unwrap_or_default().to_string(),
    })
}

/// Haben zwei Fassungen denselben INHALT? Der Zeitpunkt zaehlt nicht mit, und
/// die Angaben werden als JSON verglichen, nicht als Text -- die Reihenfolge
/// der Felder darf sich unterwegs aendern.
pub(crate) fn mappenangaben_gleich(
    a: &openany_store::Mappenangaben,
    b: &openany_store::Mappenangaben,
) -> bool {
    let wert = |t: &Option<String>| {
        t.as_deref()
            .and_then(|t| serde_json::from_str::<Value>(t).ok())
    };
    a.pfad == b.pfad
        && a.bibliothek == b.bibliothek
        && wert(&a.druckfassung) == wert(&b.druckfassung)
}

/// Ein Foto oder eine Datei ausserhalb von Album, Akte und Ordner bleibt auf
/// dem Geraet, auf dem es liegt: Es kommt in keinen Abgleich.
pub(crate) fn ausserhalb_behaelter(
    speicher: &Speicher,
    aenderung: &openany_store::Aenderung,
) -> Result<bool, SpeicherFehler> {
    if aenderung.was != Was::Da {
        return Ok(false);
    }
    let schluessel = &aenderung.schluessel;
    Ok(match aenderung.art {
        Art::Datei => speicher
            .datei(schluessel)?
            .is_some_and(|d| !d.ist_ordner && d.eltern.is_none() && d.papierkorb_at.is_none()),
        _ => false,
    })
}

/// Den Wunsch „auf den Server" aus einem Eintrag uebernehmen. Ein Eintrag ohne
/// das Feld sagt nichts dazu und aendert auch nichts.
pub(crate) fn auf_server_uebernehmen(
    speicher: &Speicher,
    eintrag: &Eintrag,
    protokoll: openany_store::Protokoll,
) -> Result<(), SpeicherFehler> {
    if !ist_speicherart(&eintrag.art) || eintrag.was != Was::Da {
        return Ok(());
    }
    if let Some(an) = eintrag.felder.get("auf_server").and_then(Value::as_bool) {
        speicher.auf_server_setzen(&eintrag.art, &eintrag.key, an, protokoll)?;
    }
    Ok(())
}

pub(crate) fn ist_speicherart(art: &Art) -> bool {
    matches!(art, Art::Datei)
}

/// Der Zusatz im Titel einer Konfliktkopie.
///
/// Fest und nicht uebersetzt -- er steht dauerhaft im Titel, und ein
/// Sprachwechsel darf einen Titel nicht nachtraeglich veraendern.
pub(crate) fn konflikttitel(titel: &str, wer: &str) -> String {
    format!("{titel} (Konflikt {wer} {})", openany_store::konfliktzeit())
        .trim()
        .to_string()
}

/// Eine freie `zk_id` im Zettlr-Format `YYYYMMDDHHMMSS`.
///
/// Bei Kollision je eine Sekunde weiter -- dieselbe Regel wie drueben in
/// `Note::generateZkId()`. Die Sekunde ist grob genug, dass zwei Geraete
/// im selben Moment dieselbe Id vergeben koennen; dann trifft drueben der
/// Drei-Seiten-Vergleich zu und legt eine Konfliktkopie an. Unschoen,
/// aber nichts geht verloren.
pub(crate) fn freie_zk_id(speicher: &Speicher) -> Result<String, SpeicherFehler> {
    let mut moment = Local::now();

    for _ in 0..86_400 {
        let vorschlag = moment.format("%Y%m%d%H%M%S").to_string();

        if speicher.notiz(&vorschlag)?.is_none() {
            return Ok(vorschlag);
        }

        moment += chrono::Duration::seconds(1);
    }

    // Praktisch unerreichbar; ein Zeitstempel mit Zufall ist immer noch
    // besser als ein Abbruch, der eine fremde Fassung verwirft.
    Ok(format!(
        "{}{}",
        Utc::now().format("%Y%m%d%H%M%S"),
        &uuid::Uuid::new_v4().simple().to_string()[..4]
    ))
}

/// Die geprueften Konten eines ankommenden Kontakts (Sicherheitsnummer).
///
/// Abwesend heisst "unbekannt" -- eine Gegenstelle, die das Feld nicht
/// kennt (ein Server im Klartext, ein aelteres Geraet), loescht keine
/// Pruefung. Eine Liste ersetzt.
pub(crate) fn geprueft_von(eintrag: &Eintrag, vorher: Vec<Geprueft>) -> Vec<Geprueft> {
    match eintrag.felder.get("geprueft") {
        Some(Value::Array(_)) => {
            serde_json::from_value(eintrag.felder["geprueft"].clone()).unwrap_or(vorher)
        }
        _ => vorher,
    }
}

/// Die Wege eines ankommenden Kontakts.
///
/// **Abwesend heisst "unbekannt", leer heisst "keine"** -- dieselbe Regel
/// wie drueben in `SyncApply::wege()`. Eine Gegenstelle ohne `channels`
/// (ein alter Server) nennt nur `matrix_id`/`meshtastic_id`;
/// dann werden NUR diese beiden Arten ersetzt und alle anderen Wege
/// bleiben stehen. Ohne diese Unterscheidung loeschte der erste Abgleich
/// mit einer alten Gegenstelle jede Telefonnummer.
pub(crate) fn wege_von(eintrag: &Eintrag, vorhanden: Vec<Weg>) -> Vec<Weg> {
    match eintrag.felder.get("channels") {
        Some(Value::Array(liste)) => liste
            .iter()
            .filter_map(|w| serde_json::from_value::<Weg>(w.clone()).ok())
            .filter(|w| !w.wert.trim().is_empty())
            .collect(),
        _ => alte_kennungen(vorhanden, eintrag),
    }
}

/// `matrix_id`/`meshtastic_id` einer Gegenstelle ohne `channels` in die Wege
/// einsortieren: je genannte Art ersetzen, alles andere stehen lassen.
/// Genannt und leer heisst "geloescht"; gar nicht genannt heisst "unbekannt".
fn alte_kennungen(mut wege: Vec<Weg>, eintrag: &Eintrag) -> Vec<Weg> {
    for (feld, art) in [("matrix_id", "matrix"), ("meshtastic_id", "meshtastic")] {
        let Some(wert) = eintrag.felder.get(feld) else {
            continue;
        };
        let wert = wert.as_str().unwrap_or("").trim().to_string();
        let platz = wege.iter().position(|w| w.art == art);
        wege.retain(|w| w.art != art);

        if !wert.is_empty() {
            let neu = Weg {
                art: art.into(),
                beschriftung: None,
                wert,
                ..Default::default()
            };
            match platz {
                Some(i) => wege.insert(i.min(wege.len()), neu),
                None => wege.push(neu),
            }
        }
    }

    wege
}

/// `Option<String>` als JSON: `null` statt einer leeren Zeichenkette.
///
/// Der Unterschied ist nicht kosmetisch. Drueben heisst `null` bei
/// `base_hash` "es gab nie einen gemeinsamen Stand" -- und das schaltet den
/// Vergleich in den vorsichtigen Modus. Eine leere Zeichenkette waere ein
/// Hash, der zu nichts passt, und ergaebe dasselbe Ergebnis aus dem falschen
/// Grund. Bei `folder` heisst `null` die Wurzel; `""` waere eine Mappe ohne
/// Namen.
pub(crate) fn nullbar(wert: Option<String>) -> Value {
    match wert {
        Some(s) => Value::String(s),
        None => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// EINE AUSDRUECKLICHE VERLINKUNG KOMMT DRUEBEN ALS SOLCHE AN -- und was
    /// eine aeltere Fassung ohne das Feld schickt, ist keine.
    #[test]
    fn verlinkt_reist_hin_und_zurueck() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        let a = openany_store::Anhang {
            mappe: "Uni".into(),
            pfad: "Hausarbeit.pdf".into(),
            ziel_art: "file".into(),
            ziel_uuid: "d-1".into(),
            groesse: 10,
            verlinkt: true,
            ..Default::default()
        };
        s.anhang_schreiben(&a, openany_store::Protokoll::Still)
            .unwrap();

        let e = sache_als_eintrag(&s, &Art::Notizanhang, "Uni|Hausarbeit.pdf")
            .unwrap()
            .unwrap();
        assert_eq!(anhang_aus_eintrag(&e).unwrap(), a);

        let mut alt = e.clone();
        alt.felder.remove("linked");
        assert!(!anhang_aus_eintrag(&alt).unwrap().verlinkt);
    }

    #[test]
    fn mappenangaben_kommen_an_und_die_feldfolge_zaehlt_nicht() {
        let e = Eintrag::neu(Art::Mappe, "Uni/Arbeit", Was::Da)
            .mit("folder", "Uni/Arbeit")
            .mit(
                "druckfassung",
                serde_json::json!({"titel": "T", "name": "N"}),
            )
            .mit("library", "u-1")
            .mit("updated_at", "2026-10-15T10:00:00Z");
        let m = mappenangaben_aus_eintrag(&e).unwrap();
        assert_eq!(m.pfad, "Uni/Arbeit");
        assert_eq!(m.bibliothek.as_deref(), Some("u-1"));

        let anders = openany_store::Mappenangaben {
            druckfassung: Some(r#"{"name":"N","titel":"T"}"#.into()),
            geaendert_at: "spaeter".into(),
            ..m.clone()
        };
        assert!(mappenangaben_gleich(&m, &anders));

        // Ohne Angaben (`null`) ist es keine leere Druckfassung, sondern keine.
        let leer = Eintrag::neu(Art::Mappe, "X", Was::Da).mit("druckfassung", Value::Null);
        assert_eq!(mappenangaben_aus_eintrag(&leer).unwrap().druckfassung, None);
    }

    #[test]
    fn ein_pgp_schluessel_kommt_mit_den_wegen_an() {
        let e = Eintrag::neu(Art::Kontakt, "c-1", Was::Da).mit(
            "channels",
            serde_json::json!([
                { "kind": "email", "value": "max@beispiel.test",
                  "pgp": { "fingerprint": "ABCD", "key": "k", "source": "wkd", "checked": true } },
                { "kind": "phone", "value": "0171" },
            ]),
        );
        let wege = wege_von(&e, vec![]);
        let k = wege[0].pgp.as_ref().unwrap();
        assert_eq!((k.fingerabdruck.as_str(), k.bestaetigt), ("ABCD", true));
        assert_eq!(wege[1].pgp, None);
    }
}
