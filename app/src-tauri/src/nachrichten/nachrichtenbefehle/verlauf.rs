//! Unterhaltungen und ihr Verlauf: lesen, schreiben, suchen.

use super::*;

/// Der Verlauf -- **beide Wege in einer Liste**, nach Zeit sortiert.
///
/// **Warum zusammen und nicht in zwei Reitern.** Es ist ein Postfach. Wer
/// nachsieht, ob jemand geschrieben hat, will nicht erst waehlen, WOMIT
/// jemand geschrieben haben koennte. Die Zeile sagt den Weg, und die beiden
/// unterscheiden sich in dem, was sie zusagen: Matrix liegt nur hier,
/// openany liegt auf dem Server.
///
/// **Der Serverteil darf fehlen.** Der Matrix-Verlauf steht auch ohne Netz;
/// daran die ganze Liste scheitern zu lassen hiesse, im Zug gar nichts mehr
/// zu zeigen. Was fehlt, sagt `serverfehler`.
/// FILTER UND SUCHE, wie die Ansicht sie schickt. `mit`
/// nennt eine Unterhaltung als `weg:wert` (`matrix:@x:y`, `email:a@b`,
/// `openany:name`).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct FilterArg {
    pub(super) wege: Vec<String>,
    pub(super) ungelesen: bool,
    pub(super) anhang: bool,
    pub(super) q: String,
    pub(super) mit: Vec<String>,
}

/// Der Filter, zerlegt in die drei Quellen. `None` heißt: diese Quelle
/// gar nicht erst fragen (Weg abgewählt, oder die Unterhaltung kennt ihn
/// nicht).
pub(super) struct Teile {
    matrix: Option<openany_store::Verlaufsfilter>,
    email: Option<openany_store::Verlaufsfilter>,
    /// Direktnachrichten vor Ort (direktbefehle.rs).
    nah: Option<openany_store::Verlaufsfilter>,
    openany: Option<Vec<(String, String)>>,
}

impl FilterArg {
    fn teile(&self, speicher: &openany_store::Speicher) -> Teile {
        let mit_von = |weg: &str| -> Vec<String> {
            self.mit
                .iter()
                .filter_map(|m| m.split_once(':'))
                .filter(|(w, _)| *w == weg)
                .map(|(_, wert)| wert.to_string())
                .collect()
        };
        // Wer im Adressbuch auf die Suche passt: Dessen Nachrichten treffen
        // auch, wenn im Text nichts davon steht.
        let suche = self.q.trim().to_lowercase();
        let passende: Vec<openany_store::Kontakt> = if suche.is_empty() {
            Vec::new()
        } else {
            speicher
                .kontakte()
                .unwrap_or_default()
                .into_iter()
                .filter(|k| {
                    k.papierkorb_at.is_none() && k.anzeigename.to_lowercase().contains(&suche)
                })
                .collect()
        };
        let kennungen = |art: &str| -> Vec<String> {
            passende
                .iter()
                .flat_map(|k| k.wege.iter())
                .filter(|w| w.art == art && !w.wert.trim().is_empty())
                .map(|w| {
                    if art == "email" {
                        w.wert.trim().to_lowercase()
                    } else {
                        w.wert.trim().to_string()
                    }
                })
                .collect()
        };
        let teil = |weg: &str| -> Option<openany_store::Verlaufsfilter> {
            if !self.wege.is_empty() && !self.wege.iter().any(|w| w == weg) {
                return None;
            }
            let mit = mit_von(weg);
            if !self.mit.is_empty() && mit.is_empty() {
                return None;
            }
            Some(openany_store::Verlaufsfilter {
                ungelesen: self.ungelesen,
                anhang: self.anhang,
                suche: self.q.clone(),
                suche_gegenueber: kennungen(weg),
                mit,
                nur_konto: None,
                ohne_konto: None,
            })
        };
        // Matrix und „Vor Ort" teilen sich die Tabelle; das Konto trennt sie.
        let matrix = teil("matrix").map(|mut f| {
            f.ohne_konto = Some(openany_nahbereich::direkt::KONTO.into());
            f
        });
        let nah = teil("nah").map(|mut f| {
            f.nur_konto = Some(openany_nahbereich::direkt::KONTO.into());
            f
        });
        let email = teil("email");
        // Der Server liefert hier nur den internen Weg: Matrix steht schon
        // entschlüsselt im eigenen Speicher (siehe `server_zeile`).
        let openany = teil("openany").map(|f| {
            let mut p = vec![
                ("wege[]".to_string(), "openany".to_string()),
                crate::nachrichten::anfragen::ohne_anfragen(),
            ];
            if f.ungelesen {
                p.push(("ungelesen".into(), "1".into()));
            }
            if f.anhang {
                p.push(("anhang".into(), "1".into()));
            }
            if !f.suche.trim().is_empty() {
                p.push(("q".into(), f.suche.trim().to_string()));
            }
            for m in f.mit {
                p.push(("mit[]".into(), format!("openany:{m}")));
            }
            p
        });
        Teile {
            matrix,
            email,
            nah,
            openany,
        }
    }
}

#[tauri::command]
pub async fn nachrichten_liste(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    seite: Option<usize>,
    filter: Option<FilterArg>,
) -> Result<NachrichtenSeite, String> {
    let seite = seite.unwrap_or(1).max(1);
    let filter = filter.unwrap_or_default();

    let mut items: Vec<NachrichtAnzeige> = Vec::new();
    let mut mehr_da = false;

    // Matrix und E-Mail aus dem eigenen Speicher, unter EINER Sperre. Die
    // Gegenstelle einer Mail mit dem Namen aus dem Adressbuch, sonst mit
    // ihrer Adresse.
    let teile = {
        let speicher = zustand.speicher.lock().await;
        let teile = filter.teile(&speicher);
        if let Some(f) = &teile.matrix {
            let (liste, mehr) = speicher.nachrichten_gefiltert(seite, f).map_err(fehler)?;
            items.extend(liste.into_iter().map(anzeige));
            mehr_da = mehr_da || mehr;
        }
        if let Some(f) = &teile.nah {
            let (liste, mehr) = speicher.nachrichten_gefiltert(seite, f).map_err(fehler)?;
            items.extend(
                liste
                    .into_iter()
                    .map(|n| nah_anzeige(n, &zustand.gastgeber))
                    // Anfragen liegen im eigenen Ordner, nicht im Verlauf.
                    .filter(|a| !a.anfrage),
            );
            mehr_da = mehr_da || mehr;
        }
        if let Some(f) = &teile.email {
            let (mails, mehr) = speicher.mails_gefiltert(seite, f).map_err(fehler)?;
            let namen = email_namen(&speicher);
            items.extend(mails.into_iter().map(|m| mail_anzeige(m, &namen)));
            mehr_da = mehr_da || mehr;
        }
        teile
    };
    let mut serverfehler = None;

    if let Some(p) = &teile.openany {
        // Was wartet, im Hintergrund hinaus -- ohne Netz soll die Liste nicht
        // auf eine Zeitueberschreitung warten. Ging etwas hinaus, laedt die
        // Ansicht neu (`openany-nachrichten`).
        {
            let zustand = zustand.inner().clone();
            tauri::async_runtime::spawn(async move {
                if crate::nachrichten::postausgang::leeren(&zustand).await > 0 {
                    melden(&app);
                }
            });
        }
        if seite == 1 {
            items.extend(
                crate::nachrichten::postausgang::alle(&zustand)
                    .into_iter()
                    .filter(|w| wartend_passt(w, &filter))
                    .map(wartend_anzeige),
            );
        }
        if let Some(client) = crate::abgleich::serverabgleich::server_client(&zustand).await {
            // SUCHE AUF DEM GERAET (Ende-zu-Ende): Der Server kennt den Text
            // verschluesselter Nachrichten nicht. Die Suche geht deshalb nicht
            // mit hinaus, sondern prueft hier, nach dem Entschluesseln.
            let suche = p
                .iter()
                .find(|(k, _)| k == "q")
                .map(|(_, v)| v.to_lowercase());
            let ohne_suche: Vec<(String, String)> =
                p.iter().filter(|(k, _)| k != "q").cloned().collect();
            match client.nachrichten_gefiltert(seite, &ohne_suche).await {
                Ok(mut roh) => {
                    if let Some(zeilen) = roh.get_mut("items").and_then(|w| w.as_array_mut()) {
                        crate::nachrichten::direktpost::entschluesseln(
                            &zustand,
                            &client,
                            zeilen.iter_mut().collect(),
                        )
                        .await;
                    }
                    let (server_items, server_mehr) = server_seite(&roh);
                    items.extend(server_items.into_iter().filter(|n| {
                        match &suche {
                            Some(q) => {
                                n.body.to_lowercase().contains(q)
                                    || n.peer
                                        .as_deref()
                                        .unwrap_or_default()
                                        .to_lowercase()
                                        .contains(q)
                            }
                            None => true,
                        }
                    }));
                    mehr_da = mehr_da || server_mehr;
                }
                Err(e) => serverfehler = Some(format!("{e}")),
            }
        }
    }

    // Absteigend nach Zeit. Die Zeitangaben sind beide ISO-8601 in UTC, und
    // dafuer ist die Zeichenfolge dieselbe Ordnung wie das Datum -- deshalb
    // hier kein Parsen, das bei einer krummen Angabe stolpern koennte.
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    projektnamen_einsetzen(&zustand, items.iter_mut()).await;

    Ok(NachrichtenSeite {
        items,
        next_page: mehr_da.then_some(seite + 1),
        serverfehler,
    })
}

/// Eine Zeile in „Nach Kontakt".
#[derive(Serialize)]
pub struct UnterhaltungAnzeige {
    name: String,
    /// Alle Wege dieses Gegenübers, als `weg:wert` -- so gehen sie als
    /// `mit` in den Filter zurück.
    mit: Vec<String>,
    ungelesen: usize,
    zuletzt: NachrichtAnzeige,
}

#[derive(Serialize)]
pub struct Unterhaltungen {
    items: Vec<UnterhaltungAnzeige>,
    #[serde(skip_serializing_if = "Option::is_none")]
    serverfehler: Option<String>,
}

/// NACH KONTAKT: je Gegenüber eine Zeile, über alle drei
/// Wege. Steht jemand im Adressbuch, wird aus Kennung, Adresse und Konto
/// EINE Zeile -- ein Tipp darauf zeigt dann den ganzen Verlauf mit ihm.
#[tauri::command]
pub async fn nachrichten_unterhaltungen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    filter: Option<FilterArg>,
) -> Result<Unterhaltungen, String> {
    let filter = filter.unwrap_or_default();
    // (weg:wert) -> Kontakt, damit Zeilen eines Menschen zusammenfallen.
    let mut roh: Vec<(String, String, usize, NachrichtAnzeige)> = Vec::new(); // (weg, wert, offen, letzte)
    let (teile, kontakte) = {
        let speicher = zustand.speicher.lock().await;
        let teile = filter.teile(&speicher);
        if let Some(f) = &teile.matrix {
            for (n, offen) in speicher.nachrichten_unterhaltungen(f).map_err(fehler)? {
                let wert = n.gegenueber.clone().unwrap_or_default();
                roh.push(("matrix".into(), wert, offen, anzeige(n)));
            }
        }
        if let Some(f) = &teile.nah {
            for (n, offen) in speicher.nachrichten_unterhaltungen(f).map_err(fehler)? {
                // Anfragen liegen im eigenen Ordner (direktbefehle.rs).
                if crate::nachrichten::direktbefehle::ist_anfrage(&zustand.gastgeber, &n.raum) {
                    continue;
                }
                let wert = n.gegenueber.clone().unwrap_or_default();
                roh.push((
                    "nah".into(),
                    wert,
                    offen,
                    nah_anzeige(n, &zustand.gastgeber),
                ));
            }
        }
        if let Some(f) = &teile.email {
            let namen = email_namen(&speicher);
            for (m, offen) in speicher.mails_unterhaltungen(f).map_err(fehler)? {
                let wert = m.gegenueber.clone();
                roh.push(("email".into(), wert, offen, mail_anzeige(m, &namen)));
            }
        }
        let kontakte: Vec<openany_store::Kontakt> = speicher
            .kontakte()
            .unwrap_or_default()
            .into_iter()
            .filter(|k| k.papierkorb_at.is_none())
            .collect();
        (teile, kontakte)
    };

    let mut serverfehler = None;
    if let Some(p) = &teile.openany {
        if let Some(client) = crate::abgleich::serverabgleich::server_client(&zustand).await {
            match client.unterhaltungen(p).await {
                Ok(mut antwort) => {
                    if let Some(zeilen) = antwort.get_mut("items").and_then(|w| w.as_array_mut()) {
                        let letzte: Vec<&mut serde_json::Value> = zeilen
                            .iter_mut()
                            .filter_map(|z| z.get_mut("zuletzt"))
                            .collect();
                        crate::nachrichten::direktpost::entschluesseln(&zustand, &client, letzte)
                            .await;
                    }
                    for z in antwort
                        .get("items")
                        .and_then(|w| w.as_array())
                        .into_iter()
                        .flatten()
                    {
                        let Some(letzte) = z.get("zuletzt").and_then(server_zeile) else {
                            continue;
                        };
                        let offen =
                            z.get("ungelesen").and_then(|w| w.as_u64()).unwrap_or(0) as usize;
                        let name = letzte.peer.clone().unwrap_or_default();
                        roh.push(("openany".into(), name, offen, letzte));
                    }
                }
                Err(e) => serverfehler = Some(format!("{e}")),
            }
        }
    }

    let kontakt_von = |weg: &str, wert: &str| -> Option<&openany_store::Kontakt> {
        let wert = wert.trim().to_lowercase();
        kontakte.iter().find(|k| {
            k.wege
                .iter()
                .any(|w| w.art == weg && w.wert.trim().to_lowercase() == wert)
        })
    };

    let mut zeilen: Vec<(String, UnterhaltungAnzeige)> = Vec::new();
    for (weg, wert, offen, letzte) in roh {
        let kontakt = kontakt_von(&weg, &wert);
        let schluessel = kontakt
            .map(|k| format!("k:{}", k.uuid))
            .unwrap_or_else(|| format!("{weg}:{wert}"));
        let name = kontakt
            .map(|k| k.anzeigename.clone())
            .filter(|n| !n.trim().is_empty())
            .or_else(|| letzte.peer.clone())
            .unwrap_or_else(|| wert.clone());
        let mit = format!("{weg}:{wert}");
        match zeilen.iter_mut().find(|(s, _)| *s == schluessel) {
            Some((_, z)) => {
                z.mit.push(mit);
                z.ungelesen += offen;
                if letzte.created_at > z.zuletzt.created_at {
                    z.zuletzt = letzte;
                }
            }
            None => zeilen.push((
                schluessel,
                UnterhaltungAnzeige {
                    name,
                    mit: vec![mit],
                    ungelesen: offen,
                    zuletzt: letzte,
                },
            )),
        }
    }
    let mut items: Vec<UnterhaltungAnzeige> = zeilen.into_iter().map(|(_, z)| z).collect();
    items.sort_by(|a, b| b.zuletzt.created_at.cmp(&a.zuletzt.created_at));
    projektnamen_einsetzen(&zustand, items.iter_mut().map(|u| &mut u.zuletzt)).await;
    Ok(Unterhaltungen {
        items,
        serverfehler,
    })
}

/// `{projekt}` in Hinweisen durch den Namen aus dem Speicher ersetzen -- er
/// ist dort schon entschluesselt (servergegenstelle.rs).
pub(super) async fn projektnamen_einsetzen<'a>(
    zustand: &Zustand,
    items: impl Iterator<Item = &'a mut NachrichtAnzeige>,
) {
    let speicher = zustand.speicher.lock().await;
    for n in items {
        let Some(uuid) = &n.projekt else { continue };
        if !n.body.contains("{projekt}") {
            continue;
        }
        let name = speicher
            .projekt(uuid)
            .ok()
            .flatten()
            .map(|p| p.name)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "…".into());
        n.body = n.body.replace("{projekt}", &name);
    }
}

/// Adresse (klein) -> Name, aus den E-Mail-Wegen des Adressbuchs.
pub(super) fn email_namen(
    speicher: &openany_store::Speicher,
) -> std::collections::HashMap<String, String> {
    let mut namen = std::collections::HashMap::new();
    for k in speicher.kontakte().unwrap_or_default() {
        if k.papierkorb_at.is_some() || k.anzeigename.trim().is_empty() {
            continue;
        }
        for w in k.wege.iter().filter(|w| w.art == "email") {
            namen
                .entry(w.wert.trim().to_lowercase())
                .or_insert_with(|| k.anzeigename.clone());
        }
    }
    namen
}

pub(super) fn mail_anzeige(
    m: openany_store::Mail,
    namen: &std::collections::HashMap<String, String>,
) -> NachrichtAnzeige {
    let anhaenge: Vec<AnhangAnzeige> = serde_json::from_str::<Vec<AnhangGespeichert>>(&m.anhaenge)
        .unwrap_or_default()
        .into_iter()
        .map(|a| AnhangAnzeige {
            name: a.name,
            mime: a.mime,
            groesse: a.groesse,
        })
        .collect();
    let ohne_kontakt = !m.von_mir && !m.gegenueber.is_empty() && !namen.contains_key(&m.gegenueber);
    let peer = namen
        .get(&m.gegenueber)
        .cloned()
        .unwrap_or_else(|| m.gegenueber.clone());
    NachrichtAnzeige {
        id: m.id,
        // Unlesbar: In `text` steht die verschlüsselte Nachricht -- die
        // gehört nicht in den Verlauf; die Ansicht sagt, was fehlt.
        body: if m.pgp.as_deref() == Some("unlesbar") {
            String::new()
        } else {
            m.text
        },
        transport: "email",
        created_at: m.zeit,
        read_at: m.gelesen_at,
        von_mir: m.von_mir,
        peer: Some(peer),
        anhang: None,
        anhaenge,
        betreff: Some(m.betreff),
        antwort_an: Some(m.gegenueber),
        konto: Some(m.postfach),
        pgp: m.pgp,
        e2e: None,
        e2e_geprueft: None,
        projekt: None,
        signatur: m.signatur,
        unbekannt: false,
        ohne_kontakt,
        anfrage: false,
        wartet: false,
        fehler: None,
    }
}

/// Was der Server schickt, in die Form der Ansicht.
///
/// Der Server nennt das Gegenueber beim internen Weg nicht als Kennung,
/// sondern als Konto: `sender`/`recipient` mit `name`. Welcher von beiden das
/// Gegenueber ist, haengt daran, wer geschrieben hat.
pub(super) fn server_seite(roh: &serde_json::Value) -> (Vec<NachrichtAnzeige>, bool) {
    let mehr = roh.get("next_page").map(|w| !w.is_null()).unwrap_or(false);

    let items = roh
        .get("items")
        .and_then(|w| w.as_array())
        .map(|zeilen| zeilen.iter().filter_map(server_zeile).collect())
        .unwrap_or_default();

    (items, mehr)
}

pub(super) fn server_zeile(z: &serde_json::Value) -> Option<NachrichtAnzeige> {
    let text = |feld: &str| z.get(feld).and_then(|w| w.as_str()).map(str::to_string);

    // Matrix-Zeilen kommen vom Server auch mit -- die stehen hier aber schon
    // aus dem eigenen Speicher, und zwar entschluesselt. Zweimal dieselbe
    // Nachricht waere das Gegenteil von hilfreich.
    if text("transport").as_deref() == Some("matrix") {
        return None;
    }

    let von_mir = z.get("von_mir").and_then(|w| w.as_bool()).unwrap_or(false);
    let name = |feld: &str| {
        z.get(feld)
            .and_then(|w| w.get("name"))
            .and_then(|w| w.as_str())
            .map(str::to_string)
    };

    Some(NachrichtAnzeige {
        id: z
            .get("id")
            .map(|w| w.to_string())?
            .trim_matches('"')
            .to_string(),
        body: text("body").unwrap_or_default(),
        transport: "openany",
        created_at: text("created_at").unwrap_or_default(),
        read_at: text("read_at"),
        von_mir,
        peer: if von_mir {
            name("recipient")
        } else {
            name("sender")
        },
        // Ende-zu-Ende: Name, Typ, Groesse stehen nur im entschluesselten
        // Inhalt (direktpost::entschluesseln traegt sie hier ein).
        anhang: z
            .get("e2e_anhang")
            .and_then(|a| serde_json::from_value(a.clone()).ok()),
        anhaenge: Vec::new(),
        betreff: None,
        antwort_an: None,
        konto: None,
        pgp: None,
        e2e: text("e2e"),
        e2e_geprueft: text("e2e_geprueft"),
        projekt: text("projekt"),
        signatur: None,
        unbekannt: false,
        ohne_kontakt: false,
        anfrage: false,
        wartet: false,
        fehler: None,
    })
}

/// Was nur am fehlenden Netz lag, noch einmal versuchen -- der Minutentakt
/// der offenen App (App.vue).
#[tauri::command]
pub async fn nachrichten_nachsenden(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<(), String> {
    if crate::nachrichten::postausgang::netz_nachsenden(&zustand).await > 0 {
        melden(&app);
    }
    Ok(())
}

/// Eine Nachricht -- ueber Matrix oder intern ueber openany.
///
/// **Zwei Wege, ein Befehl, und der Weg steht dabei.** Am Ziel zu erraten,
/// was gemeint ist, waere falsch: Ein openany-Konto darf „@tiffy:matrix.org"
/// heissen. Dieselbe Entscheidung wie drueben im `MessageController`.
///
/// Ueber Matrix sendet dieses Geraet SELBST, mit eigenen Schluesseln; intern
/// legt der Server die Zeile an. Deshalb landet nur die Matrix-Zeile hier im
/// Speicher -- die interne holt die Liste beim naechsten Laden vom Server.
#[tauri::command]
pub async fn nachricht_senden(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    ziel: String,
    text: String,
    weg: Option<String>,
    von: Option<String>,
) -> Result<NachrichtAnzeige, String> {
    let ziel = ziel.trim().to_string();
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Please enter a message.".into());
    }

    // Vor Ort, ohne Server (direktbefehle.rs).
    if weg.as_deref() == Some("nah") {
        let (n, name) = crate::nachrichten::direktbefehle::senden(&zustand, &ziel, &text).await?;
        let speicher = zustand.speicher.lock().await;
        let gespeichert = speicher
            .nachricht(openany_nahbereich::direkt::KONTO, &n.id)
            .map_err(fehler)?
            .ok_or("The message has not been stored.")?;
        drop(speicher);
        let mut a = nah_anzeige(gespeichert, &zustand.gastgeber);
        a.peer = Some(name);
        return Ok(a);
    }

    if weg.as_deref() == Some("openany") {
        if ziel.is_empty() {
            return Err("Please enter an openany name.".into());
        }
        let client = crate::abgleich::serverabgleich::server_client(&zustand)
            .await
            .ok_or("Not connected to openany.de.")?;

        // Ohne Netz: in den Postausgang statt eines Fehlers (postausgang.rs).
        // Ebenso, solange dem Empfaenger der bestaetigte Schluessel fehlt.
        let roh =
            match crate::nachrichten::direktpost::senden(&zustand, &client, &ziel, &text, None)
                .await
            {
                Ok(roh) => roh,
                Err(e) if crate::nachrichten::postausgang::spaeter_nochmal(&e) => {
                    let w =
                        crate::nachrichten::postausgang::einreihen(&zustand, &ziel, &text, None);
                    return Ok(wartend_anzeige(w));
                }
                Err(e) if crate::nachrichten::postausgang::schluessel_fehlt(&e) => {
                    let grund = Some(e.to_string());
                    let w =
                        crate::nachrichten::postausgang::einreihen(&zustand, &ziel, &text, grund);
                    return Ok(wartend_anzeige(w));
                }
                Err(e) => return Err(format!("{e}")),
            };

        melden(&app);

        return server_zeile(&roh)
            .ok_or_else(|| "Unexpected response from the server.".to_string());
    }

    if !(ziel.starts_with('@') && ziel.contains(':')) {
        return Err("A Matrix ID looks like this: @name:server.org".into());
    }

    let (client, mxid) = laufender_client(&zustand, von.as_deref()).await?;

    let event_id = matrix::senden(&client, &ziel, &text)
        .await
        .map_err(|e| format!("{e:#}"))?;

    let jetzt = chrono::Utc::now().to_rfc3339();
    let n = Nachricht {
        konto: mxid.clone(),
        event_id: event_id.to_string(),
        raum: String::new(),
        gegenueber: Some(ziel),
        absender: mxid,
        von_mir: true,
        text,
        zeit: jetzt.clone(),
        gelesen_at: Some(jetzt),
        anhang: None,
    };
    zustand
        .speicher
        .lock()
        .await
        .nachricht_ablegen(&n)
        .map_err(fehler)?;
    melden(&app);
    Ok(anzeige(n))
}

/// Der laufende Matrix-Client eines Kontos (`von`, sonst das
/// Standard-Konto) und dessen Kennung -- oder der Grund, warum es keinen
/// gibt.
pub(super) async fn laufender_client(
    zustand: &Zustand,
    von: Option<&str>,
) -> Result<(matrix::Client, String), String> {
    let mxid = match von.filter(|v| !v.is_empty()) {
        Some(v) => v.to_string(),
        None => sitzungen(zustand)
            .first()
            .map(|s| s.mxid.clone())
            .ok_or("No Matrix account connected.")?,
    };
    let laeufe = zustand.matrix.lock().await;
    let l = laeufe
        .get(&mxid)
        .ok_or_else(|| format!("{mxid}: not connected, or the connection is down right now."))?;
    Ok((l.client.clone(), mxid))
}

/// Wie groß ein Anhang über Matrix sein darf, in Bytes: openanys „kleine
/// Dateien", oder weniger, wenn der Homeserver es sagt. Die Ansicht prüft
/// damit, bevor sie die Bytes überhaupt einsammelt.
#[tauri::command]
pub async fn nachrichten_anhang_grenze(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<u64, String> {
    let Ok((client, _)) = laufender_client(&zustand, None).await else {
        return Ok(ANHANG_HOECHSTENS);
    };
    Ok(matrix::hochladegrenze(&client)
        .await
        .map_or(ANHANG_HOECHSTENS, |g| g.min(ANHANG_HOECHSTENS)))
}

/// Eine Datei ueber Matrix senden, optional mit Text (docs/plan-email-pgp.md,
/// Schritt 1). Nur Matrix: Der interne Weg kennt noch keine Anhaenge.
///
/// **In EINEM Stueck, als Base64.** Die Grenze liegt bei 10 MB; das passt
/// durch die Bruecke der Webansicht (Base64 wie beim Hochladen von Dateien,
/// siehe `quellen/dateien.js`). Groesseres gehoert nicht in eine Nachricht.
///
/// **Die Bytes bleiben auf diesem Geraet**, in der Inhaltsablage: So zeigt
/// die eigene Zeile den Anhang sofort, auch ohne Netz, und das Echo traegt
/// nur noch nach, wo er beim Homeserver liegt.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn nachricht_anhang_senden(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    ziel: String,
    name: String,
    mime: String,
    daten: String,
    text: Option<String>,
    von: Option<String>,
    weg: Option<String>,
) -> Result<NachrichtAnzeige, String> {
    use base64::Engine;
    let ziel = ziel.trim().to_string();
    if weg.as_deref() == Some("openany") {
        return openany_anhang_senden(&app, &zustand, ziel, name, mime, daten, text).await;
    }
    if !(ziel.starts_with('@') && ziel.contains(':')) {
        return Err("A Matrix ID looks like this: @name:server.org".into());
    }
    let name = match name.trim() {
        "" => "Anhang".to_string(),
        n => n.to_string(),
    };
    let mime = match mime.trim() {
        "" => "application/octet-stream".to_string(),
        m => m.to_string(),
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(daten.as_bytes())
        .map_err(|_| "The attachment arrived unreadable.".to_string())?;

    let (client, mxid) = laufender_client(&zustand, von.as_deref()).await?;
    let grenze = matrix::hochladegrenze(&client)
        .await
        .map_or(ANHANG_HOECHSTENS, |g| g.min(ANHANG_HOECHSTENS));
    if bytes.len() as u64 > grenze {
        return Err(format!(
            "The attachment is too large: at most {} MB.",
            grenze / (1024 * 1024)
        ));
    }

    // Erst ablegen, dann senden: Scheitert das Senden, liegt nur ein
    // Inhalt herum, den niemand nennt -- das naechste Aufraeumen nimmt ihn.
    let mut ladung = zustand.inhalte.ladung().map_err(fehler)?;
    ladung.schreiben(&bytes).map_err(fehler)?;
    let (abdruck, groesse) = zustand.inhalte.ablegen(ladung).map_err(fehler)?;

    let text = text.map(|t| t.trim().to_string()).unwrap_or_default();
    let event_id = matrix::anhang_senden(
        &client,
        &ziel,
        &name,
        &mime,
        bytes,
        (!text.is_empty()).then_some(text.as_str()),
    )
    .await
    .map_err(|e| format!("{e:#}"))?;

    let jetzt = chrono::Utc::now().to_rfc3339();
    let n = Nachricht {
        konto: mxid.clone(),
        event_id: event_id.to_string(),
        raum: String::new(),
        gegenueber: Some(ziel),
        absender: mxid,
        von_mir: true,
        text,
        zeit: jetzt.clone(),
        gelesen_at: Some(jetzt),
        anhang: serde_json::to_string(&AnhangGespeichert {
            name,
            mime,
            groesse,
            abdruck: Some(abdruck),
            quelle: None,
        })
        .ok(),
    };
    zustand
        .speicher
        .lock()
        .await
        .nachricht_ablegen(&n)
        .map_err(fehler)?;
    melden(&app);
    Ok(anzeige(n))
}

/// Ein Anhang an ein openany-Konto, Ende-zu-Ende (Schritt 4): auf diesem
/// Geraet mit eigenem Schluessel verschluesselt, der Server bekommt nur
/// Bytes. Ohne Netz kein Postausgang -- ein Anhang wartet nicht.
pub(super) async fn openany_anhang_senden(
    app: &tauri::AppHandle,
    zustand: &Arc<Zustand>,
    ziel: String,
    name: String,
    mime: String,
    daten: String,
    text: Option<String>,
) -> Result<NachrichtAnzeige, String> {
    use base64::Engine;
    if ziel.is_empty() {
        return Err("Please enter an openany name.".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(daten.as_bytes())
        .map_err(|_| "The attachment arrived unreadable.".to_string())?;
    if bytes.len() as u64 > ANHANG_OPENANY_HOECHSTENS {
        return Err(format!(
            "The attachment is too large: at most {} MB.",
            ANHANG_OPENANY_HOECHSTENS / (1024 * 1024)
        ));
    }
    let client = crate::abgleich::serverabgleich::server_client(zustand)
        .await
        .ok_or("Not connected to openany.de.")?;
    let datei = crate::nachrichten::direktpost::Datei {
        name: match name.trim() {
            "" => "Anhang".to_string(),
            n => n.to_string(),
        },
        mime: match mime.trim() {
            "" => "application/octet-stream".to_string(),
            m => m.to_string(),
        },
        bytes,
    };
    let text = text.map(|t| t.trim().to_string()).unwrap_or_default();
    let roh = crate::nachrichten::direktpost::senden(zustand, &client, &ziel, &text, Some(datei))
        .await
        .map_err(|e| format!("{e}"))?;
    melden(app);
    server_zeile(&roh).ok_or_else(|| "Unexpected response from the server.".to_string())
}

/// Die Bytes eines Anhangs -- aus der eigenen Ablage, wenn er von hier kam,
/// sonst vom Homeserver (entschluesselt; das SDK haelt ihn danach in seinem
/// verschluesselten Zwischenspeicher).
///
/// **ALS BASE64, NICHT ALS `ipc::Response`.** Auf Android kommt eine
/// Response in der Webansicht als JSON-Zahlenliste an: Aus einem 3,8-MB-Bild
/// werden rund 13 MB Text, und wer die Liste ungewandelt in einen Blob
/// steckt, bekommt „37,80,68,…" statt eines Bildes.
#[tauri::command]
pub async fn nachricht_anhang(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    weg: Option<String>,
    index: Option<usize>,
) -> Result<String, String> {
    use base64::Engine;
    if weg.as_deref() == Some("email") {
        return crate::nachrichten::mailbefehle::anhang(zustand.inner(), &id, index.unwrap_or(0))
            .await;
    }
    let bytes = if weg.as_deref() == Some("openany") {
        let client = crate::abgleich::serverabgleich::server_client(&zustand)
            .await
            .ok_or("Not connected to openany.de.")?;
        crate::nachrichten::direktpost::anhang_laden(&client, interne_id(&id)?).await?
    } else {
        anhang_bytes(&zustand, &id).await?
    };
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

pub(super) async fn anhang_bytes(zustand: &Arc<Zustand>, id: &str) -> Result<Vec<u8>, String> {
    let (konto, ereignis) = teilen(zustand, id);
    let n = zustand
        .speicher
        .lock()
        .await
        .nachricht(&konto, &ereignis)
        .map_err(fehler)?
        .ok_or("This message does not exist here.")?;
    let a = anhang_lesen(n.anhang.as_deref()).ok_or("This message has no attachment.")?;

    if let Some(abdruck) = a.abdruck.as_deref().filter(|d| zustand.inhalte.hat(d)) {
        return zustand
            .inhalte
            .lesen(abdruck, 0, (ANHANG_HOECHSTENS * 2) as usize)
            .map_err(fehler);
    }

    let quelle = a
        .quelle
        .ok_or("The attachment is still on its way -- try again in a moment.")?;
    mit_client(zustand, &konto, |client, _, _| async move {
        Some(
            matrix::anhang_holen(&client, &quelle)
                .await
                .map_err(|e| format!("{e:#}")),
        )
    })
    .await
    .ok_or("The Matrix account of this message is not connected.")?
}

/// Eine interne Id ist eine Zahl -- die von Matrix faengt mit `$` an.
///
/// Der Weg kommt trotzdem aus der Ansicht mit und wird nicht hier geraten:
/// Die Zeile weiss ihn, und an der Form einer Id zu haengen hiesse, sich auf
/// etwas zu verlassen, das drueben jemand aendern darf.
pub(super) fn interne_id(id: &str) -> Result<i64, String> {
    id.parse()
        .map_err(|_| format!("Not an internal message: {id}"))
}

#[tauri::command]
pub async fn nachricht_gelesen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    weg: Option<String>,
) -> Result<(), String> {
    if weg.as_deref() == Some("email") {
        return crate::nachrichten::mailbefehle::gelesen(zustand.inner(), &id).await;
    }
    if weg.as_deref() == Some("openany") {
        let client = crate::abgleich::serverabgleich::server_client(&zustand)
            .await
            .ok_or("Not connected to openany.de.")?;

        client
            .nachricht_gelesen(interne_id(&id)?)
            .await
            .map_err(|e| format!("{e}"))?;
        // Der Zähler fragt beim nächsten Mal neu, statt eine Minute die
        // alte Zahl zu zeigen.
        server_zaehlung_vergessen();
        return Ok(());
    }

    let (konto, ereignis) = teilen(&zustand, &id);
    zustand
        .speicher
        .lock()
        .await
        .nachricht_gelesen(&konto, &ereignis)
        .map_err(fehler)?;
    Ok(())
}

/// Bei Matrix nur auf diesem Geraet -- im Raum bleibt sie stehen. Intern
/// raeumt der Server sie fuer die eigene Seite weg, wie in der Webapp.
#[tauri::command]
pub async fn nachricht_loeschen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    weg: Option<String>,
    auch_server: Option<bool>,
) -> Result<(), String> {
    // E-Mail: ausblenden, und auf Wunsch auch auf dem Mailserver löschen.
    if weg.as_deref() == Some("email") {
        return crate::nachrichten::mailbefehle::loeschen(
            zustand.inner(),
            &id,
            auch_server.unwrap_or(false),
        )
        .await;
    }
    if weg.as_deref() == Some("openany") {
        // Eine wartende: zuruecknehmen, bevor sie hinausgeht.
        if let Some(w) = id.strip_prefix(crate::nachrichten::postausgang::VORSILBE) {
            crate::nachrichten::postausgang::entfernen(&zustand, w);
            return Ok(());
        }
        let client = crate::abgleich::serverabgleich::server_client(&zustand)
            .await
            .ok_or("Not connected to openany.de.")?;

        client
            .nachricht_loeschen(interne_id(&id)?)
            .await
            .map_err(|e| format!("{e}"))?;
        // Sie kann ungelesen gewesen sein.
        server_zaehlung_vergessen();
        return Ok(());
    }

    let (konto, ereignis) = teilen(&zustand, &id);
    zustand
        .speicher
        .lock()
        .await
        .nachricht_loeschen(&konto, &ereignis)
        .map_err(fehler)?;
    Ok(())
}
