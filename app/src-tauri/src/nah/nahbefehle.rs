//! Geraete in der Naehe: finden, paaren, abgleichen, und die Einladung vor Ort.

use crate::abgleich::serverabgleich::Abgleichanzeige;
use crate::dateien::dateibefehle;
use crate::konto::{geraetebestaetigung, tresor};
use crate::nachrichten::direktbefehle;
use crate::projekte::serverpruefer;
use crate::{Zustand, GETEILT};
use openany_sync::Laeufer;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;

mod einladung;
mod gastgeber;
mod koppeln;
mod mitreisen;

pub(crate) use einladung::*;
pub(crate) use gastgeber::*;
pub(crate) use koppeln::*;
use mitreisen::*;

/// Den laufenden Nahbereich beenden und mit dem aktuellen Namen neu starten.
///
/// Der alte gibt seinen Port erst frei, wenn sein Server wirklich steht --
/// deshalb ein paar Versuche statt eines "Adresse belegt".
pub(crate) async fn nah_neu_starten(zustand: Arc<Zustand>) {
    zustand.nah.lock().await.take();
    *zustand.nah_fehler.lock().await = None;

    for _ in 0..10 {
        nah_starten(zustand.clone()).await;
        if zustand.nah.lock().await.is_some() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
}

/// Den Nahbereich und den Dienst starten, soweit sie nicht schon laufen --
/// beim Programmstart und, solange etwas fehlt, aus dem Takt (nahtakt.rs):
/// Ist der Anschluss belegt (laeuft openany ein zweites Mal?), kommt die
/// Naehe von selbst, sobald er frei ist (docs/plan-geheimnisse-laufend.md,
/// K6-6).
pub(crate) async fn nah_starten(zustand: Arc<Zustand>) {
    let name = zustand.einstellungen.lock().await.name();

    // Die Person hinter diesem Geraet: beim ersten Start angelegt, danach
    // mit dem Geraetenamen nachgefuehrt (person.rs).
    if let Ok(ident) = geraet_identitaet(&zustand) {
        zustand.gastgeber.person_anlegen(&ident, &name);
    }

    let mut fehler = None;

    if zustand.nah.lock().await.is_none() {
        let ergebnis = match geraet_identitaet(&zustand) {
            Ok(ident) => openany_nahbereich::Nahbereich::starten(&ident, &name)
                .await
                .map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        match ergebnis {
            Ok(nah) => *zustand.nah.lock().await = Some(nah),
            Err(f) => fehler = Some(f),
        }
    }

    // Der Dienst haengt nicht am Namen; einmal gestartet, laeuft er weiter.
    if zustand.nah_dienst.lock().await.is_none() {
        match geraet_identitaet(&zustand) {
            Ok(ident) => match openany_nahbereich::Dienst::starten(
                &ident,
                openany_nahbereich::DIENST_PORT,
                zustand.kopplungen.clone(),
                zustand.gastgeber.clone(),
            )
            .await
            {
                Ok(dienst) => *zustand.nah_dienst.lock().await = Some(dienst),
                Err(f) => fehler = fehler.or(Some(f)),
            },
            Err(e) => fehler = fehler.or(Some(e.to_string())),
        }
    }

    *zustand.nah_fehler.lock().await = fehler.map(|f| startfehler_einordnen(&f));
}

/// Belegter Anschluss als Kennung, die die Oberflaeche uebersetzt; alles
/// andere bleibt, wie es kam.
pub(crate) const PORT_BELEGT: &str = "grund:port_belegt";
/// Ein Abgleich in der Naehe, waehrend sie auf diesem Geraet aus ist.
pub(crate) const NAH_AUS: &str = "grund:nah_aus";

fn startfehler_einordnen(fehler: &str) -> String {
    let belegt = [
        "Address already in use",
        "address already in use",
        "AddrInUse",
        "os error 48",
        "os error 98",
        "os error 10048",
    ];
    if belegt.iter().any(|b| fehler.contains(b)) {
        PORT_BELEGT.into()
    } else {
        fehler.into()
    }
}

#[derive(Serialize)]
pub struct GeraetAnzeige {
    #[serde(flatten)]
    geraet: openany_nahbereich::GeraetInDerNaehe,
    gepaart: bool,
}

#[derive(Serialize)]
pub struct GepaartAnzeige {
    fingerabdruck: String,
    name: String,
    /// Gerade in der Naehe?
    da: bool,
    /// Wann zuletzt abgeglichen, und ob es scheiterte. `None`, solange noch
    /// nie -- oder solange gerade ein Lauf den Speicher haelt.
    letzter_lauf: Option<String>,
    letzter_fehler: Option<String>,
    /// Seit wann gepaart -- `None` bei Paaren von vor dem Vermerk.
    seit: Option<String>,
}

#[derive(Serialize)]
pub struct NahLage {
    laeuft: bool,
    fehler: Option<String>,
    name: String,
    fingerabdruck: Option<String>,
    geraete: Vec<GeraetAnzeige>,
    gepaarte: Vec<GepaartAnzeige>,
    /// Offene Kopplungen, in beide Richtungen (docs/plan-koppeln.md, K4).
    kopplungen: Vec<openany_nahbereich::koppeln::KopplungAnzeige>,
    /// Nimmt dieses Geraet nach drei Fehlschlaegen gerade keine an?
    koppeln_gesperrt: bool,
    /// Was nach einer Kopplung dazukam, nach Fingerabdruck (geheimnisse.rs).
    uebernommen: std::collections::BTreeMap<String, crate::konto::geheimnisse::Uebernommen>,
    /// Das Konto über die Nähe, je gekoppeltem Gerät (kontonah.rs).
    konto: std::collections::BTreeMap<String, crate::konto::kontonah::KontoNah>,
    /// Zaehler: Hat ein anderes Geraet hier etwas geaendert?
    angenommen: u64,
    /// Die Person hinter diesem Geraet und ihre Geraete.
    person: Option<PersonAnzeige>,
    /// Offene Einladungen in lokale Projekte, in beide Richtungen.
    einladungen: Vec<openany_nahbereich::einladen::OffeneEinladung>,
    /// Zaehler: neue Chat-Nachrichten.
    chat: u64,
    /// Zaehler: Direktnachrichten angekommen oder aus dem Postausgang hinaus.
    direkt: u64,
}

pub(crate) async fn ident_laden(
    zustand: &Zustand,
) -> Result<openany_nahbereich::Identitaet, String> {
    geraet_identitaet(zustand)
}

/*
 * DIE IDENTITAET DIESES GERAETS IM TRESOR. Ihr Schluessel macht
 * aus dem Geraet ein gepaartes Geraet und unterschreibt fuer die Person
 * (person.rs) -- er gehoert also genauso verschlossen wie die drei Ausweise
 * (tresor.rs). Eine alte Klartext-Datei liest die Tresorablage einmal und
 * verschliesst sie gleich: Paarungen bleiben erhalten.
 *
 * Laesst sich der Tresor nicht mehr oeffnen (Schluessel fort), entsteht eine
 * neue Identitaet -- fuer andere Geraete ein neues Geraet, das sich neu paart.
 * Ein FEHLER beim Lesen dagegen erzeugt nichts: Er ueberschriebe sonst eine
 * Identitaet, die beim naechsten Versuch wieder lesbar waere.
 */
pub(crate) fn geraet_identitaet(
    zustand: &Zustand,
) -> Result<openany_nahbereich::Identitaet, String> {
    if let Some(i) = zustand.identitaet.get() {
        return Ok(i.clone());
    }
    let ablage = tresor::ablage(zustand.ordner.join("nah").join("identitaet.json"));
    let ident = match ablage.lesen().map_err(|e| e.to_string())? {
        Some(json) => serde_json::from_str(&json).map_err(|e| e.to_string())?,
        None => {
            let neu = openany_nahbereich::Identitaet::erzeugen().map_err(|e| e.to_string())?;
            ablage
                .schreiben(&serde_json::to_string(&neu).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            neu
        }
    };
    Ok(zustand.identitaet.get_or_init(|| ident).clone())
}

/// Wer dieses Geraet ist -- als Person (person.rs).
#[derive(Serialize)]
pub struct PersonAnzeige {
    /// Die ersten acht Zeichen, zum Wiedererkennen.
    personen_id: String,
    name: String,
    geraete: Vec<openany_nahbereich::Geraet>,
}

/// Mit einem gepaarten eigenen Geraet die Person austauschen. Fehler sind
/// hier kein Grund, etwas anderes scheitern zu lassen: Beim naechsten
/// Abgleich wird es wieder versucht.
async fn person_tauschen(zustand: &Zustand, adresse: &str, fp: &str) {
    let Ok(ident) = geraet_identitaet(zustand) else {
        return;
    };
    if let Err(e) = openany_nahbereich::anruf::person_tauschen(
        &ident,
        zustand.gastgeber.as_ref(),
        adresse,
        openany_nahbereich::DIENST_PORT,
        fp,
    )
    .await
    {
        eprintln!("Person not exchanged with {fp}: {e}");
    }
}

/*
 * ORIGINALE FUER MITGLIEDER BESORGEN. Fragt ein Mitglied eines
 * lokalen Projekts nach einem Original, das hier nur „bei Bedarf" liegt,
 * holt dieses Geraet es auf demselben Weg wie beim eigenen Oeffnen -- vom
 * Server oder einem gepaarten Geraet (`dateibefehle::von_geraeten_holen`).
 * Je Abdruck nur einmal gleichzeitig: Das Mitglied fragt alle drei Sekunden
 * nach, bis es da ist.
 */
struct Besorgen;

static BESORGT_GERADE: std::sync::Mutex<std::collections::BTreeSet<String>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

#[async_trait::async_trait]
impl openany_nahbereich::dienst::Besorger for Besorgen {
    async fn besorgen(&self, abdruck: String, groesse: u64) -> Result<(), String> {
        // Vorschaubilder (Groesse unbekannt) reisen ohnehin immer mit.
        if groesse == u64::MAX {
            return Err("Unknown size.".into());
        }
        let zustand = GETEILT.get().cloned().ok_or("Not started yet.")?;
        if !BESORGT_GERADE
            .lock()
            .map_err(|_| "gesperrt".to_string())?
            .insert(abdruck.clone())
        {
            return Ok(());
        }
        let ergebnis = dateibefehle::von_geraeten_holen(&zustand, &abdruck, groesse).await;
        if let Ok(mut l) = BESORGT_GERADE.lock() {
            l.remove(&abdruck);
        }
        ergebnis
    }
}

/* ── Einladung vor Ort (lokale Mitgliedschaften, Schritt 3) ─────────────── */

/// Die Mitgliederliste eines LOKALEN Projekts aus dem Speicher.
async fn lokale_liste(
    zustand: &Zustand,
    projekt: &str,
) -> Result<(openany_store::Projekt, openany_nahbereich::Mitgliederliste), String> {
    let p = zustand
        .speicher
        .lock()
        .await
        .projekt(projekt)
        .map_err(|e| e.to_string())?
        .ok_or("This project does not exist here.")?;
    // Vor Ort einladen geht (noch) nur in Projekte ohne openany.de -- dort
    // laedt man ueber das Konto ein (E2/E3, docs/plan-projekte-eine-art.md).
    let json = p
        .mitgliederliste
        .clone()
        .filter(|_| !p.auf_server)
        .ok_or("Only projects that are not on openany.de take invitations nearby.")?;
    let liste = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    Ok((p, liste))
}

/// Wie diese Person heisst -- fuer spaetere Einladungen (gilt auf allen
/// eigenen Geraeten, sobald sie sich abgleichen).
#[tauri::command]
pub async fn nah_person_name(
    zustand: tauri::State<'_, Arc<Zustand>>,
    name: String,
) -> Result<(), String> {
    zustand.gastgeber.person_name(name.trim());
    Ok(())
}

/// Fuer die Projektbefehle: wo ist dieses Geraet gerade (auch die letzte
/// bekannte Adresse)?
pub(crate) async fn adresse_von_geraet(zustand: &Zustand, fp: &str) -> Result<String, String> {
    match adresse_von(zustand, fp).await {
        Ok(a) => Ok(a),
        Err(_) => adresse_zum_abgleichen(zustand, fp).await,
    }
}

/// Wo ist dieses Geraet gerade? Aus der Liste der Gefundenen.
pub(crate) async fn adresse_von(zustand: &Zustand, fp: &str) -> Result<String, String> {
    zustand
        .nah
        .lock()
        .await
        .as_ref()
        .and_then(|n| n.geraete().into_iter().find(|g| g.fingerabdruck == fp))
        .map(|g| g.adresse)
        .ok_or_else(|| "This device is not nearby right now.".to_string())
}

/// Fuer den Abgleich: auch die letzte bekannte Adresse, wenn das Geraet aus
/// der Liste gefallen ist. Ist gar keine bekannt, wird gesucht und kurz
/// gewartet.
pub(crate) async fn adresse_zum_abgleichen(zustand: &Zustand, fp: &str) -> Result<String, String> {
    if let Some(a) = zustand
        .nah
        .lock()
        .await
        .as_ref()
        .and_then(|n| n.letzte_adresse(fp))
    {
        return Ok(a);
    }
    if let Some(n) = zustand.nah.lock().await.as_ref() {
        n.suchen();
    }
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    zustand
        .nah
        .lock()
        .await
        .as_ref()
        .and_then(|n| n.letzte_adresse(fp))
        // Die Oberflaeche erkennt diesen Satz (shared/verbindungFehler.js).
        .ok_or_else(|| "Not found. Is openany open there and the device unlocked?".to_string())
}

#[tauri::command]
pub async fn nah_lage(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<NahLage, String> {
    let name = zustand.einstellungen.lock().await.name();
    konto_auffrischen(&zustand);
    let nah = zustand.nah.lock().await;
    let ident = geraet_identitaet(&zustand).ok();
    let fingerabdruck = ident.as_ref().map(|i| i.kurz());

    let mut gefunden = nah.as_ref().map(|n| n.geraete()).unwrap_or_default();
    // Feste Reihenfolge: Die Suche liefert die Geraete mal so, mal so herum,
    // und die Liste sprang alle drei Sekunden -- ein Tipp auf „Koppeln“
    // traf dann leicht das falsche Geraet.
    gefunden.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.fingerabdruck.cmp(&b.fingerabdruck))
    });
    drop(nah);
    // Wartende Direktnachrichten, deren Geraet jetzt da ist (direktbefehle.rs).
    direktbefehle::postausgang_leeren(
        zustand.inner().clone(),
        gefunden.iter().filter(|d| d.openany).cloned().collect(),
    );
    let g = &zustand.gastgeber;

    // Wer die Ziffern zeigt, schaut nach, ob drueben getippt ist -- bei
    // jedem Blick der Oberflaeche, also alle paar Sekunden.
    let wartend = zustand
        .kopplungen
        .lock()
        .map(|mut k| k.wartet_auf_drueben())
        .unwrap_or_default();
    if let Ok(ident) = ident_laden(&zustand).await {
        for fp in wartend {
            if let Some(ziel) = gefunden.iter().find(|x| x.fingerabdruck == fp) {
                let fertig = openany_nahbereich::anruf::koppeln_nachsehen(
                    &ident,
                    &zustand.kopplungen,
                    g.as_ref(),
                    &ziel.adresse,
                    openany_nahbereich::DIENST_PORT,
                    &fp,
                )
                .await;
                if fertig == Ok(true) {
                    person_tauschen(&zustand, &ziel.adresse, &fp).await;
                }
            }
        }
    }

    geheimnisse_tauschen(&zustand, &gefunden).await;
    konto_versuchen(&zustand, &gefunden).await;

    // Einladungen, die hier bestaetigt sind und auf das andere Geraet warten:
    // nachsehen und, wenn es soweit ist, abschliessen (einladen.rs).
    let wartende: Vec<String> = g
        .einladungen
        .lock()
        .map(|mut e| {
            e.alle()
                .into_iter()
                .filter(|o| {
                    o.rolle == openany_nahbereich::paaren::Rolle::Anfragend && o.hier_bestaetigt
                })
                .map(|o| o.fingerabdruck)
                .collect()
        })
        .unwrap_or_default();
    for fp in wartende {
        if let Err(e) = einladung_abschliessen(&zustand, &fp).await {
            eprintln!("Einladung an {fp}: {e}");
        }
    }

    use openany_nahbereich::Gastgeber;
    // `try_lock` und nicht warten: Diese Frage kommt alle drei Sekunden, und
    // ein laufender Abgleich haelt den Speicher womoeglich eine Minute.
    let marken: std::collections::BTreeMap<String, openany_store::Marke> =
        match zustand.speicher.try_lock() {
            Ok(speicher) => g
                .gepaarte()
                .into_iter()
                .filter_map(|(fp, _)| {
                    speicher
                        .marke(&openany_nahbereich::basis_fuer(&fp))
                        .ok()
                        .map(|m| (fp, m))
                })
                .collect(),
            Err(_) => Default::default(),
        };
    Ok(NahLage {
        laeuft: zustand.nah.lock().await.is_some(),
        fehler: zustand.nah_fehler.lock().await.clone(),
        name,
        fingerabdruck,
        gepaarte: g
            .gepaarte()
            .into_iter()
            .map(|(fp, n)| GepaartAnzeige {
                da: gefunden.iter().any(|x| x.fingerabdruck == fp),
                letzter_lauf: marken.get(&fp).and_then(|m| m.letzter_lauf.clone()),
                letzter_fehler: marken.get(&fp).and_then(|m| m.letzter_fehler.clone()),
                seit: g.gepaart_seit(&fp),
                fingerabdruck: fp,
                name: n,
            })
            .collect(),
        geraete: gefunden
            .into_iter()
            .map(|geraet| GeraetAnzeige {
                gepaart: g.ist_gepaart(&geraet.fingerabdruck),
                geraet,
            })
            .collect(),
        kopplungen: zustand
            .kopplungen
            .lock()
            .map(|mut k| k.alle())
            .unwrap_or_default(),
        koppeln_gesperrt: zustand
            .kopplungen
            .lock()
            .map(|mut k| k.gesperrt())
            .unwrap_or(false),
        uebernommen: g.uebernommen.lock().map(|u| u.clone()).unwrap_or_default(),
        konto: crate::konto::kontonah::lage(),
        angenommen: g.angenommen.load(std::sync::atomic::Ordering::Relaxed),
        einladungen: g
            .einladungen
            .lock()
            .map(|mut e| e.alle())
            .unwrap_or_default(),
        chat: g.chat.load(std::sync::atomic::Ordering::Relaxed),
        direkt: g.direkt.zaehler.load(std::sync::atomic::Ordering::Relaxed),
        person: g.person().map(|p| PersonAnzeige {
            personen_id: p.personen_id.chars().take(8).collect(),
            name: p.name.clone(),
            geraete: ident
                .as_ref()
                .map(|i| p.geraete(&[&i.fingerabdruck]))
                .unwrap_or_default(),
        }),
    })
}

/// Mit einem gepaarten Geraet abgleichen -- APK 0.1, Schritt 5.
///
/// Derselbe Laeufer wie gegen openany; die Gegenstelle ist das andere Geraet.
/// Es muss gerade in der Naehe sein und die App offen haben.
#[tauri::command]
pub async fn nah_abgleichen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<Abgleichanzeige, String> {
    nah_lauf(zustand.inner(), &fingerabdruck).await
}

/// Ein Abgleich mit einem gepaarten Gerät -- von Hand oder aus `nahtakt.rs`.
pub(crate) async fn nah_lauf(
    zustand: &Arc<Zustand>,
    fingerabdruck: &str,
) -> Result<Abgleichanzeige, String> {
    use openany_nahbereich::Gastgeber;
    let g = &zustand.gastgeber;
    let Some((_, name)) = g.gepaarte().into_iter().find(|(fp, _)| fp == fingerabdruck) else {
        return Err("This device is not paired.".into());
    };
    // Ohne Naehe hier fände die Suche nichts -- das sagen, statt nach vier
    // Sekunden „nicht gefunden“ zu melden.
    if zustand.nah.lock().await.is_none() {
        return Err(NAH_AUS.into());
    }

    let ident = ident_laden(zustand).await?;
    let adresse = adresse_zum_abgleichen(zustand, fingerabdruck).await?;
    // Die Person gleich mit: neue Geraete, ein neuer Name.
    person_tauschen(zustand, &adresse, fingerabdruck).await;
    let gegenstelle = openany_nahbereich::NahGegenstelle::neu(
        &ident,
        &adresse,
        openany_nahbereich::DIENST_PORT,
        fingerabdruck,
        &name,
    )?;

    let bericht = Laeufer::neu(&*zustand.speicher, &gegenstelle, g.mein_name())
        .lauf()
        .await;

    // Erst NACH dem Lauf, ohne gesperrten Speicher: Inhalte koennen dauern.
    let inhalte = if bericht.durchgelaufen() {
        Some(dateibefehle::fehlende_holen(zustand, &gegenstelle).await)
    } else {
        None
    };

    // Zugänge und Einstellungen gleich mit (K6). Still: Ein Fehler hier hält
    // den Abgleich nicht auf, und ein Gerät ohne diese Route ist kein Fehler.
    if let Err(e) = geheimnisse_holen_und_aufnehmen(zustand, &ident, &adresse, fingerabdruck).await
    {
        eprintln!("Geheimnisse von {fingerabdruck}: {e}");
    }

    Ok(Abgleichanzeige {
        gezogen: bericht.gezogen,
        geschoben: bericht.geschoben,
        uebersprungen: bericht.uebersprungen,
        uebersprungen_weil: bericht.gruende,
        konflikte: bericht.konflikte,
        ohne_platz: bericht.ohne_platz,
        fehler: bericht.fehler,
        belegt: None,
        grenze: None,
        inhalte,
    })
}

/// Eine Paarung vergessen -- nur hier. Das andere Geraet merkt es erst, wenn
/// es beim naechsten Abgleich abgewiesen wird.
#[tauri::command]
pub async fn nah_vergessen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    fingerabdruck: String,
) -> Result<(), String> {
    zustand.gastgeber.vergessen(&fingerabdruck);
    crate::nachrichten::nachrichtenbefehle::fremde_vergessen(&zustand.ordner, &fingerabdruck);
    Ok(())
}

#[tauri::command]
pub async fn nah_suchen(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<(), String> {
    if let Some(nah) = zustand.nah.lock().await.as_ref() {
        nah.suchen();
    }
    Ok(())
}

#[cfg(test)]
mod startfehler_tests {
    use super::*;

    #[test]
    fn belegter_anschluss_wird_zur_kennung() {
        assert_eq!(
            startfehler_einordnen("Address already in use (os error 48)"),
            PORT_BELEGT
        );
        assert_eq!(
            startfehler_einordnen("Only one usage of each socket address (os error 10048)"),
            PORT_BELEGT
        );
        assert_eq!(startfehler_einordnen("kein Netz"), "kein Netz");
    }
}

#[cfg(test)]
mod eigene_geraete_tests {
    use super::*;
    use openany_nahbereich::Gastgeber;

    fn gastgeber(ordner: &std::path::Path) -> NahGastgeber {
        NahGastgeber::laden(
            &ordner.join("gepaart.json"),
            "Mac".into(),
            Arc::new(tokio::sync::Mutex::new(
                openany_store::Speicher::im_arbeitsspeicher().unwrap(),
            )),
            Arc::new(openany_store::Inhalte::oeffnen(ordner.join("inhalte")).unwrap()),
        )
    }

    fn geraete(alle: &[(i64, &str)]) -> std::collections::BTreeMap<i64, String> {
        alle.iter().map(|(g, f)| (*g, f.to_string())).collect()
    }

    /// Das Telefon wird am Tablet zurueckgezogen: Der Mac vergisst seine
    /// Kopplung beim naechsten Abgleich, auch nach einem Neustart.
    #[test]
    fn ein_zurueckgezogenes_geraet_ist_hier_nicht_mehr_gekoppelt() {
        let o = tempfile::tempdir().unwrap();
        {
            let g = gastgeber(o.path());
            g.gepaart("telefon", "Telefon");
            g.gepaart("tablet", "Tablet");
            let weg = g.eigene_geraete_merken(&geraete(&[(1, "telefon"), (2, "tablet")]), &[]);
            assert!(weg.is_empty());
        }
        let g = gastgeber(o.path());
        // Nur aus der Liste verschwunden: bleibt gekoppelt.
        assert!(g
            .eigene_geraete_merken(&geraete(&[(2, "tablet")]), &[])
            .is_empty());
        assert!(g.ist_gepaart("telefon"));

        assert_eq!(
            g.eigene_geraete_merken(&geraete(&[(2, "tablet")]), &[1]),
            vec!["telefon".to_string()]
        );
        assert!(!g.ist_gepaart("telefon"));
        assert!(g.ist_gepaart("tablet"));
        assert!(!gastgeber(o.path()).ist_gepaart("telefon"));
        // Nichts mehr zu vergessen.
        assert!(g
            .eigene_geraete_merken(&geraete(&[(2, "tablet")]), &[1])
            .is_empty());
    }

    /// Das Tablet weiss vom Zurueckziehen noch nichts und bringt das Telefon
    /// beim Abgleich in der Naehe in die Personenkette zurueck: Beim naechsten
    /// Blick ins Verzeichnis faellt es wieder heraus.
    #[test]
    fn ein_zurueckgezogenes_geraet_bleibt_aus_der_personenkette() {
        let o = tempfile::tempdir().unwrap();
        let g = gastgeber(o.path());
        let mac = openany_nahbereich::Identitaet::erzeugen().unwrap();
        let tel = openany_nahbereich::Identitaet::erzeugen().unwrap();
        g.person_anlegen(&mac, "Mac");
        let mut mit_telefon = g.person().unwrap();
        mit_telefon.eintraege.push(
            openany_nahbereich::person::Geraeteeintrag::buergen(
                &mac,
                &tel.zertifikat_pem,
                "Telefon",
            )
            .unwrap(),
        );
        let fp = tel.fingerabdruck.as_str();
        let kennt = || {
            let p = g.person().unwrap();
            p.eintraege.iter().any(|e| e.fingerabdruck == fp)
        };
        g.eigene_geraete_merken(&geraete(&[(1, fp)]), &[]);
        for _ in 0..2 {
            g.person_merken(mit_telefon.clone());
            assert!(kennt());
            assert_eq!(g.eigene_geraete_merken(&geraete(&[]), &[1]), vec![fp]);
            assert!(!kennt());
        }
        // Dieses Geraet selbst faellt nie heraus.
        let ich = mac.fingerabdruck.as_str();
        g.eigene_geraete_merken(&geraete(&[(7, ich)]), &[]);
        assert!(g.eigene_geraete_merken(&geraete(&[]), &[7]).is_empty());
    }

    #[test]
    fn neu_gekoppelt_bleibt_gekoppelt() {
        let o = tempfile::tempdir().unwrap();
        let g = gastgeber(o.path());
        g.gepaart("telefon", "Telefon");
        g.eigene_geraete_merken(&geraete(&[(1, "telefon")]), &[]);
        // Zurueckgezogen und hier neu gekoppelt, bevor dieses Geraet beim
        // Server nachsah.
        g.gepaart("telefon", "Telefon");
        assert!(g.eigene_geraete_merken(&geraete(&[]), &[1]).is_empty());
        assert!(g.ist_gepaart("telefon"));

        // Mit neuem Eintrag angemeldet, der alte ist zurueckgezogen.
        g.eigene_geraete_merken(&geraete(&[(5, "telefon")]), &[1]);
        assert!(g
            .eigene_geraete_merken(&geraete(&[(6, "telefon")]), &[1, 5])
            .is_empty());
        assert!(g.ist_gepaart("telefon"));
    }
}

#[cfg(test)]
mod ziffern_tests {
    use super::sechs_ziffern;

    #[test]
    fn vor_der_abfrage_nur_sechs_ziffern() {
        assert!(sechs_ziffern("123456"));
        assert!(sechs_ziffern("123 456"));
        assert!(sechs_ziffern("123-456"));
        assert!(!sechs_ziffern("12345"));
        assert!(!sechs_ziffern("1234567"));
        assert!(!sechs_ziffern("12345a"));
        assert!(!sechs_ziffern(""));
    }
}
