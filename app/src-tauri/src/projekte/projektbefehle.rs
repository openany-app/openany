//! Projekte im Programm -- die Verdrahtung.
//!
//! Ein Projekt ist eine weitere Gegenstelle (`<basis>#projekt:<uuid>`), und
//! der Laeufer dafuer steht in `openany-sync`. Hier steht nur, wie ein Klick
//! dorthin kommt und was die Oberflaeche zu sehen bekommt.
//!
//! **Welche Projekte es gibt, sagt der persoenliche Strom.** Der Laeufer
//! traegt sie als Art `project` ein; endet eine Mitgliedschaft, raeumt er sie
//! weg.
//!
//! **Lokale Projekte (docs/konzept-lokale-mitgliedschaften.md)**
//! entstehen dagegen HIER, ohne Konto: mit einer unterschriebenen
//! Mitgliederliste (`openany_nahbereich::Mitgliederliste`) und ohne Weg zum
//! Server. Eingeladen wird spaeter vor Ort.

use crate::{fehler, Zustand};
use openany_client::{Delta, Eintrag, Ergebnis, OpenanyClient, OpenanyError};
use openany_store::Projekt;
use openany_sync::{projekt_lauf, Projektbericht, Projektgegenstelle};
use serde::Serialize;
use std::sync::Arc;

mod chat;
mod freigaben;
mod lokal;
mod mitglieder;
mod notizen;

pub(crate) use chat::*;
pub(crate) use freigaben::*;
pub(crate) use lokal::*;
pub(crate) use mitglieder::*;
pub(crate) use notizen::*;

/// Der Strom eines Projekts auf openany.de.
pub struct ProjektGegenstelle {
    client: OpenanyClient,
    projekt: String,
    basis: String,
}

impl ProjektGegenstelle {
    pub fn neu(client: OpenanyClient, projekt: &str) -> Self {
        let basis = Projekt::gegenstelle(client.basis(), projekt);

        Self {
            client,
            projekt: projekt.to_string(),
            basis,
        }
    }
}

#[async_trait::async_trait]
impl Projektgegenstelle for ProjektGegenstelle {
    fn basis(&self) -> &str {
        &self.basis
    }

    fn projekt(&self) -> &str {
        &self.projekt
    }

    async fn delta(&self, seit: i64) -> Result<Delta, OpenanyError> {
        self.client.projekt_delta(&self.projekt, seit).await
    }

    async fn anwenden(&self, eintraege: &[Eintrag]) -> Result<Vec<Ergebnis>, OpenanyError> {
        self.client.projekt_anwenden(&self.projekt, eintraege).await
    }
}

/* ── Was die Oberflaeche sieht ─────────────────────────────────────────── */

#[derive(Serialize)]
pub struct ProjektAnzeige {
    id: String,
    name: String,
    /// `owner` oder `member` -- die Rolle kommt aus dem persoenlichen Strom.
    rolle: String,
    /// Auf diesem Geraet entstanden, ohne Server (lokales Projekt).
    lokal: bool,
}

#[derive(Serialize)]
pub struct Projektlauf {
    projekt: String,
    name: String,
    gezogen: usize,
    geschoben: usize,
    uebersprungen: usize,
    fehler: Vec<String>,
}

fn lauf_anzeige(projekt: &Projekt, bericht: Projektbericht) -> Projektlauf {
    Projektlauf {
        projekt: projekt.uuid.clone(),
        name: projekt.name.clone(),
        gezogen: bericht.gezogen,
        geschoben: bericht.geschoben,
        uebersprungen: bericht.uebersprungen,
        fehler: bericht.fehler,
    }
}

/* ── Befehle ───────────────────────────────────────────────────────────── */

/// Die Projekte, von denen dieses Geraet weiss.
#[tauri::command]
pub async fn projekte_liste(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<ProjektAnzeige>, String> {
    let speicher = zustand.speicher.lock().await;
    let mut liste = Vec::new();

    for p in speicher.projekte().map_err(fehler)? {
        // „Lokal" heisst: nicht auf openany.de (docs/plan-projekte-eine-art.md).
        let lokal = !p.auf_server;
        liste.push(ProjektAnzeige {
            lokal,
            id: p.uuid,
            name: p.name,
            rolle: p.rolle,
        });
    }

    Ok(liste)
}

/// Ein Server-Projekt abgleichen: der Strom, wer gegangen ist, Chat,
/// Planung und die eigenen Freigaben.
async fn ein_projekt(zustand: &Arc<Zustand>, client: &OpenanyClient, p: &Projekt) -> Projektlauf {
    let gegenstelle = ProjektGegenstelle::neu(client.clone(), &p.uuid);
    // Der Speicher nur je Schritt (openany_sync::Speicherzugang).
    let bericht = projekt_lauf(&*zustand.speicher, &gegenstelle).await;
    let lauf = lauf_anzeige(p, bericht);

    // Wer auf dem Server gegangen ist, auch aus der Liste austragen
    // (docs/plan-projekte-eine-art.md, E2).
    crate::projekte::serverkette::nachziehen(zustand, client, &p.uuid).await;
    // Der Chat (E4): holen und hochladen, auch fuer Mitglieder ohne Konto.
    if let Err(e) = crate::projekte::chateinheit::server_abgleichen(zustand, client, &p.uuid).await
    {
        eprintln!("Chat nicht abgeglichen ({}): {e}", p.uuid);
    }
    // Die Planung (E5) ebenso.
    if let Err(e) = crate::projekte::planungseinheit::abgleichen(zustand, client, &p.uuid).await {
        eprintln!("Planung nicht abgeglichen ({}): {e}", p.uuid);
    }
    // Die eigenen Freigaben auf beiden Wegen (E6).
    if let Err(e) = crate::projekte::freigabenspiegel::spiegeln(zustand, &p.uuid).await {
        eprintln!("Freigaben nicht gespiegelt ({}): {e}", p.uuid);
    }
    lauf
}

/// Nur EIN Hub, leise: beim Öffnen, im Minutentakt, solange er offen ist,
/// und nach einer eigenen Handlung darin (app/src/hubTakt.js). Ein lokaler
/// Hub oder keine Verbindung ergibt `None` -- kein Fehler.
#[tauri::command]
pub async fn projekt_abgleichen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<Option<Projektlauf>, String> {
    let Some(client) = crate::abgleich::serverabgleich::server_client(&zustand).await else {
        return Ok(None);
    };
    let p = {
        let speicher = zustand.speicher.lock().await;
        speicher
            .projekte()
            .map_err(fehler)?
            .into_iter()
            .find(|p| p.uuid == projekt && p.auf_server)
    };
    let Some(p) = p else { return Ok(None) };
    Ok(Some(ein_projekt(zustand.inner(), &client, &p).await))
}

/// Mit allen bekannten Projekten abgleichen.
///
/// **Ein Lauf je Projekt** -- elf Projekte sind elf Delta-Abfragen. Das
/// traegt die Drossel (`throttle:abgleich`), aber es ist der Grund, warum der
/// Auffrischer im Hintergrund Projekte seltener fragen sollte als den
/// persoenlichen Strom.
#[tauri::command]
pub async fn projekte_abgleichen(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<Projektlauf>, String> {
    let Some(client) = crate::abgleich::serverabgleich::server_client(&zustand).await else {
        return Err("Not connected to openany.de.".into());
    };

    let projekte = {
        let speicher = zustand.speicher.lock().await;
        speicher.projekte().map_err(fehler)?
    };

    let mut laeufe = Vec::new();

    // Lokale Projekte kennt der Server nicht -- sie gleichen sich vor Ort ab.
    for p in projekte.into_iter().filter(|p| p.auf_server) {
        laeufe.push(ein_projekt(zustand.inner(), &client, &p).await);
    }

    // Verschluesselte Namen nachziehen und eigene umstellen
    // (docs/plan-projektchat-e2e.md, 3c) -- wie nach dem persoenlichen Lauf.
    crate::projekte::projektchat::namen_umstellen(zustand.inner(), &client).await;

    // „Behalten“ fuer die alten, lesbaren Freigaben: Die gibt es seit 7d
    // nicht mehr (docs/plan-dateien-e2e.md) -- was dort stand, haelt nichts
    // mehr fest.
    {
        let mut e = zustand.einstellungen.lock().await;
        if !e.projekt_behalten.is_empty() {
            e.projekt_behalten.clear();
            e.schreiben(&zustand.einstellungspfad()).map_err(fehler)?;
        }
    }

    Ok(laeufe)
}

#[derive(Serialize)]
pub struct NahProjektlauf {
    projekt: String,
    name: String,
    mit: String,
    neue_mitglieder: usize,
    notizen: usize,
    /// Dateien -- auch Bilder aus geteilten Alben.
    dateien: usize,
    /// Dieses Geraet wurde aus dem Projekt entfernt -- es ist jetzt fort.
    entfernt: bool,
    /// Neue Chat-Nachrichten.
    chat: usize,
    /// Sachen der Planung, die kamen, sich aenderten oder gingen.
    planung: usize,
    fehler: Option<String>,
}

/// Lokale Projekte mit den Geraeten in der Naehe abgleichen, die zu einem
/// Mitglied gehoeren (projektnah.rs). Vorschaubilder kommen gleich mit.
#[tauri::command]
pub async fn projekte_nah_abgleichen(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Vec<NahProjektlauf>, String> {
    use openany_nahbereich::Gastgeber;
    let g = zustand.gastgeber.clone();
    let ident = crate::nah::nahbefehle::geraet_identitaet(&zustand)?;
    let geraete: Vec<openany_nahbereich::GeraetInDerNaehe> = zustand
        .nah
        .lock()
        .await
        .as_ref()
        .map(|n| n.geraete())
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.openany && d.fingerabdruck != ident.fingerabdruck)
        .collect();
    let lokale: Vec<Projekt> = zustand
        .speicher
        .lock()
        .await
        .projekte()
        .map_err(fehler)?
        .into_iter()
        .filter(|p| p.mitgliederliste.is_some())
        .collect();

    let mut laeufe = Vec::new();
    for p in lokale {
        for d in &geraete {
            // Gehoert das Geraet zu einem Mitglied? Sonst gar nicht fragen.
            let mitglied = {
                let speicher = zustand.speicher.lock().await;
                openany_nahbereich::projektnah::lesen(&speicher, &p.uuid)
                    .ok()
                    .and_then(|(_, liste, _)| liste.mitglieder(&|id| g.person_von(id)).ok())
                    .is_some_and(|m| {
                        openany_nahbereich::freigaben::mitglied_von(&m, &d.fingerabdruck, &|id| {
                            g.person_von(id)
                        })
                        .is_some()
                    })
            };
            if !mitglied {
                continue;
            }
            let ergebnis = match openany_nahbereich::anruf::projekt_stand(
                &ident,
                &d.adresse,
                openany_nahbereich::DIENST_PORT,
                &d.fingerabdruck,
                &p.uuid,
            )
            .await
            {
                Ok(stand) => {
                    let bericht = {
                        let speicher = zustand.speicher.lock().await;
                        openany_nahbereich::projektnah::stand_uebernehmen(
                            &speicher,
                            g.as_ref(),
                            &p.uuid,
                            &d.fingerabdruck,
                            &stand,
                        )
                    };
                    // Vorschaubilder gleich mit: klein, und ohne sie ist ein
                    // Album nur eine Liste von Namen.
                    if bericht.is_ok() {
                        for b in &stand.dateien {
                            if let Some(v) = &b.vorschau {
                                let _ = openany_nahbereich::anruf::projekt_inhalt_holen(
                                    &ident,
                                    &d.adresse,
                                    openany_nahbereich::DIENST_PORT,
                                    &d.fingerabdruck,
                                    &p.uuid,
                                    v,
                                    u64::MAX,
                                    &zustand.inhalte,
                                )
                                .await;
                            }
                        }
                    }
                    bericht
                }
                Err(e) => Err(e),
            };
            laeufe.push(match ergebnis {
                Ok(b) => NahProjektlauf {
                    projekt: p.uuid.clone(),
                    name: p.name.clone(),
                    mit: d.name.clone(),
                    neue_mitglieder: b.neue_mitglieder,
                    notizen: b.notizen,
                    dateien: b.dateien,
                    entfernt: b.nicht_mehr_mitglied,
                    chat: b.chat,
                    planung: b.planung,
                    fehler: None,
                },
                Err(e) => NahProjektlauf {
                    projekt: p.uuid.clone(),
                    name: p.name.clone(),
                    mit: d.name.clone(),
                    neue_mitglieder: 0,
                    notizen: 0,
                    dateien: 0,
                    entfernt: false,
                    chat: 0,
                    planung: 0,
                    fehler: Some(e),
                },
            });
            // Entfernt: Das Projekt ist hier fort (was schon da war, inklusive).
            if laeufe.last().is_some_and(|l| l.entfernt) {
                zustand
                    .speicher
                    .lock()
                    .await
                    .projekt_vergessen("lokal", &p.uuid)
                    .map_err(fehler)?;
                break;
            }
        }
    }
    Ok(laeufe)
}
