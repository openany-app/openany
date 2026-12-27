//! Die Verbindung zu openany.de: wie es um sie steht, sie herstellen (ueber
//! den Browser) und wieder vergessen.

use crate::abgleich::serverabgleich::server_client;
use crate::nah::nahbefehle::{geraet_identitaet, nah_neu_starten};
use crate::system::einstellungen;
use crate::Zustand;
use openany_anmeldung::{Kopplung, Kopplungsstand};
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize)]
pub struct Lage {
    /// Mit openany.de verbunden (die Adresse steht)? Sagt nichts ueber die
    /// Ausweise -- das ist `gekoppelt`.
    verbunden: bool,
    /// Liegen beide Ausweise? **Beide** -- mit dem einen allein laesst sich
    /// nichts abgleichen, mit dem anderen nichts erneuern.
    gekoppelt: bool,
    geraetename: String,
    /// Wie das Geraet heisst, solange `geraetename` leer ist -- grau im Feld.
    geraetename_vorgabe: String,
    /// Der Name des verbundenen Kontos; leer, solange er nicht bekannt ist.
    kontoname: String,
    ordner: String,
    /// Womit Ausweise und Geraeteschluessel verschlossen sind (tresor.rs):
    /// `keystore`, `schluesselbund` oder `offen`.
    tresor: &'static str,
    /// Was der letzte Lauf gemeldet hat -- `None`, wenn er durchlief.
    ///
    /// **Damit bekommt das pulsierende Logo eine Bedeutung.** In der Webapp
    /// ist es Zierde; hier heisst es "die Verbindung steht". Ein Programm,
    /// das offline arbeiten kann, muss den Unterschied zeigen koennen --
    /// sonst sieht ein drei Stunden alter Stand aus wie ein frischer.
    letzter_fehler: Option<String>,
    letzter_lauf: Option<String>,
    /// Laeuft gerade ein Abgleich mit openany.de -- vom Knopf oder vom
    /// Auffrischer im Hintergrund? Dann ist ein fehlender letzter Lauf kein
    /// „offline", sondern „noch nicht fertig" (ein langer Erstlauf mit grossen
    /// Videos stuende sonst stundenlang als offline da).
    abgleich_laeuft: bool,
    kontingent_voll: bool,
    /// openany.de hat den Geraeteschluessel abgewiesen, und dieses Geraet hat
    /// daraufhin seine Ausweise vergessen (`zurueckgezogen_vergessen`). Statt
    /// „offline" heisst es dann: neu koppeln -- Warten hilft nicht.
    zurueckgezogen: bool,
}

/// Was ein Lauf meldet, wenn openany.de den Geraeteschluessel nicht mehr
/// annimmt (`OpenanyError::SchluesselUngueltig`).
fn schluessel_abgewiesen(fehler: &str) -> bool {
    fehler.contains(&openany_client::OpenanyError::SchluesselUngueltig.to_string())
}

/// Hat openany.de den Schluessel abgewiesen, ist dieses Geraet zurueckgezogen
/// worden (oder ein neuerer Zugang desselben Geraets hat ihn abgeloest).
/// Wiederholen macht ihn nicht wieder gueltig. Also beide Ausweise
/// vergessen -- wie nach dem Abmelden: Dann bietet die Abgleich-Kachel das
/// Koppeln ueber ein anderes Geraet an, und ein Koppeln in der Naehe holt
/// das Konto (kontonah.rs), statt an der toten Datei zu scheitern. Die
/// Inhalte auf dem Geraet bleiben.
///
/// Vorher fragen, ob der Server einen Abschied dazu hat: Er gibt ihn nur
/// gegen diesen Schluessel heraus. Kommt keine Antwort, bleibt der
/// Schluessel bis zum naechsten Lauf.
pub(crate) async fn zurueckgezogen_vergessen(
    zustand: &Arc<Zustand>,
    bericht: &openany_sync::Bericht,
) {
    if !bericht.fehler.iter().any(|f| schluessel_abgewiesen(f)) {
        return;
    }
    if let Some(client) = server_client(zustand).await {
        let gemerkt = match client.konto_abschied().await {
            Ok(abschied) => {
                crate::konto::kontoanlage::abschied_merken(&zustand.ordner, abschied.as_ref())
            }
            Err(e) => Err(std::io::Error::other(e.to_string())),
        };
        if let Err(e) = gemerkt {
            eprintln!("Abgleich: Abschied nicht gelesen: {e}");
            return;
        }
    }
    if let Ok(anmeldung) = zustand.anmeldung().await {
        if let Err(e) = anmeldung.abmelden() {
            eprintln!("Abgleich: Ausweise nicht vergessen: {e}");
        }
    }
}

#[derive(Serialize)]
pub struct Kopplungsanzeige {
    /// Anzeigen, nicht verschicken -- abgeholt wird nie mit ihm.
    code: String,
    bestaetigen_url: String,
    intervall: u64,
    ablauf_in: u64,
}

impl Kopplungsanzeige {
    /// Was die Oberflaeche von einer Kopplung sehen darf.
    ///
    /// Der Verifier bleibt drin: Er ist das Geheimnis, mit dem abgeholt wird,
    /// und er hat in keiner Ansicht etwas zu suchen.
    fn aus(kopplung: &Kopplung) -> Self {
        Self {
            code: kopplung.code.clone(),
            bestaetigen_url: kopplung.browserziel.clone(),
            intervall: kopplung.intervall,
            ablauf_in: kopplung.ablauf_in,
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "stand", rename_all = "snake_case")]
pub enum Abholanzeige {
    Wartet {
        intervall: u64,
    },
    Gekoppelt {
        name: String,
    },
    /// Abgelaufen, erfunden, falscher Verifier oder schon abgeholt. Die vier
    /// sind nicht zu unterscheiden, und das ist Absicht.
    Ungueltig,
}

#[tauri::command]
pub(crate) async fn lage(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<Lage, String> {
    let e = zustand.einstellungen.lock().await.clone();

    // Die Ausweise werden GELESEN und nicht gemerkt: Wer von Hand abmeldet
    // oder die Datei loescht, soll das beim naechsten Blick sehen.
    let gekoppelt = match zustand.anmeldung().await {
        Ok(a) => a.einsatzbereit().unwrap_or(false),
        Err(_) => false,
    };

    // Der Stand gegenueber DIESER Instanz. Ohne eingetragene Adresse gibt es
    // keine Gegenstelle und damit auch nichts zu melden -- das ist kein
    // Fehler, sondern der gewaehlte Zustand "nur auf diesem Geraet".
    let marke = if e.verbunden() {
        zustand.speicher.lock().await.marke(&e.openany_basis).ok()
    } else {
        None
    };

    Ok(Lage {
        verbunden: e.verbunden(),
        gekoppelt,
        geraetename: e.geraetename.clone(),
        geraetename_vorgabe: einstellungen::Einstellungen::vorgabe_name(),
        kontoname: e.kontoname.clone(),
        ordner: zustand.ordner.display().to_string(),
        tresor: crate::konto::tresor::womit(),
        zurueckgezogen: !gekoppelt
            && marke
                .as_ref()
                .and_then(|m| m.letzter_fehler.as_deref())
                .is_some_and(schluessel_abgewiesen),
        letzter_fehler: marke.as_ref().and_then(|m| m.letzter_fehler.clone()),
        letzter_lauf: marke.and_then(|m| m.letzter_lauf),
        abgleich_laeuft: zustand.abgleich.try_lock().is_err(),
        kontingent_voll: e.verbunden() && e.kontingent_voll,
    })
}

/// Den Namen dieses Geraets speichern (Kachel „Geraete in der Naehe").
/// Die Adressen setzt nur `openany_verbinden`.
#[tauri::command]
pub(crate) async fn einstellungen_speichern(
    zustand: tauri::State<'_, Arc<Zustand>>,
    geraetename: String,
) -> Result<(), String> {
    // EINMAL SPERREN: zwei `lock().await` im selben Ausdruck verklemmen sich
    // -- das Speichern hinge, ohne Fehler.
    let neu = zustand.einstellungen.lock().await.mit_namen(&geraetename);

    neu.schreiben(&zustand.einstellungspfad())
        .map_err(|e| e.to_string())?;

    let name_neu = {
        let mut e = zustand.einstellungen.lock().await;
        let anders = e.name() != neu.name();
        *e = neu;
        anders
    };

    // Ein neuer Name gilt SOFORT in der Naehe: Er steht in jeder Ankuendigung,
    // und die wird beim Start des Nahbereichs festgelegt -- Android beendet die
    // App beim Schliessen oft nicht.
    if name_neu {
        let name = zustand.einstellungen.lock().await.name();
        zustand.gastgeber.name_setzen(name.clone());
        if let Ok(ident) = geraet_identitaet(&zustand) {
            zustand.gastgeber.person_anlegen(&ident, &name);
        }
        nah_neu_starten(zustand.inner().clone()).await;
    }

    Ok(())
}

/// Impressum, Datenschutz oder AGB von openany.de, fuer die Seite „Ueber". Auch
/// ohne Kopplung: Diese Texte muss jeder lesen koennen.
/// `sprache`: die der Oberflaeche. Gibt es eine Uebersetzung, kommt sie,
/// sonst der deutsche Text -- maßgeblich ist der deutsche.
#[tauri::command]
pub(crate) async fn rechtstext_holen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    art: String,
    sprache: Option<String>,
) -> Result<String, String> {
    if !["impressum", "datenschutz", "agb"].contains(&art.as_str()) {
        return Err("Unknown text.".into());
    }
    let ca = zustand.einstellungen.lock().await.ca();
    openany_client::rechtstext_der_instanz(
        einstellungen::OPENANY,
        &art,
        sprache.as_deref(),
        ca.as_deref(),
    )
    .await
    .ok_or_else(|| "openany.de is not reachable right now.".into())
}

/// „Mit openany.de verbinden": die feste Adresse setzen, bei
/// der Instanz erfragen, wo ihr anyid liegt, und die Kopplung beginnen. Gibt
/// den Code fuer den Browser zurueck.
///
/// Zu einer Instanz gehoert genau ein anyid; das ist keine Wahl, sondern eine
/// Auskunft. Ist openany.de nicht erreichbar, bleibt alles, wie es war.
#[tauri::command]
pub(crate) async fn openany_verbinden(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Kopplungsanzeige, String> {
    openany_vorbereiten(&zustand).await?;
    kopplung_beginnen(zustand).await
}

/// Ist diese App zu alt fuer openany.de (B37)? Dann die Mindestversion, die
/// neben der Versionsnummer als „Bitte aktualisieren“ erscheint -- sonst
/// nichts, auch wenn die Instanz gerade nicht antwortet.
#[tauri::command]
pub(crate) async fn app_mindestversion(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Option<String>, String> {
    Ok(zu_alt_fuer_openany(&zustand).await)
}

pub(crate) async fn zu_alt_fuer_openany(zustand: &Zustand) -> Option<String> {
    let ca = zustand.einstellungen.lock().await.ca();
    openany_client::mindestversion_der_instanz(einstellungen::OPENANY, ca.as_deref())
        .await
        .filter(|min| openany_client::zu_alt(env!("OPENANY_APP_VERSION"), min))
}

/// Die feste Adresse setzen und bei der Instanz erfragen, wo ihr anyid liegt
/// -- vor jeder Kopplung, ob ueber den Browser oder ueber ein anderes Geraet.
pub(crate) async fn openany_vorbereiten(zustand: &Zustand) -> Result<(), String> {
    let ca = zustand.einstellungen.lock().await.ca();
    let anyid = openany_client::anyid_der_instanz(einstellungen::OPENANY, ca.as_deref())
        .await
        .ok_or("openany.de is not reachable right now. Check the connection and try again.")?;
    let neu = zustand.einstellungen.lock().await.mit_openany(&anyid);
    neu.schreiben(&zustand.einstellungspfad())
        .map_err(|e| e.to_string())?;
    *zustand.einstellungen.lock().await = neu;
    Ok(())
}

async fn kopplung_beginnen(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Kopplungsanzeige, String> {
    let anmeldung = zustand.anmeldung().await?;
    let kopplung = anmeldung
        .koppeln_beginnen()
        .await
        .map_err(|e| e.to_string())?;

    let anzeige = Kopplungsanzeige::aus(&kopplung);

    *zustand.kopplung.lock().await = Some(kopplung);

    Ok(anzeige)
}

/// Laeuft hier noch eine Kopplung? -- gefragt beim Aufbau der Oberflaeche.
///
/// **WARUM ES DAS BRAUCHT.** Die Kopplung geht ueber zwei Programme: Hier
/// steht der Code, bestaetigt wird im Browser. Wer dorthin wechselt, laesst
/// dieses Fenster los -- und Android baut die Webansicht beim Zurueckkommen
/// neu auf. Die Oberflaeche haette den Code dann vergessen, obwohl er im
/// Zustand des Programms unveraendert weiterliegt, und mit ihm den Takt, der
/// nachfragt, ob schon bestaetigt wurde -- die Bestaetigung im Browser kaeme
/// bei niemandem an.
#[tauri::command]
pub(crate) async fn kopplung_laeuft(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Option<Kopplungsanzeige>, String> {
    Ok(zustand
        .kopplung
        .lock()
        .await
        .as_ref()
        .map(Kopplungsanzeige::aus))
}

#[tauri::command]
pub(crate) async fn kopplung_abholen(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Abholanzeige, String> {
    let laufend = zustand.kopplung.lock().await.clone();

    let Some(kopplung) = laufend else {
        return Ok(Abholanzeige::Ungueltig);
    };

    let anmeldung = zustand.anmeldung().await?;

    match anmeldung
        .koppeln_abholen(&kopplung)
        .await
        .map_err(|e| e.to_string())?
    {
        Kopplungsstand::Wartet { intervall } => Ok(Abholanzeige::Wartet { intervall }),
        Kopplungsstand::Gekoppelt { name } => {
            *zustand.kopplung.lock().await = None;
            kontoname_merken(&zustand, &name).await;

            Ok(Abholanzeige::Gekoppelt { name })
        }
        Kopplungsstand::Ungueltig => {
            *zustand.kopplung.lock().await = None;

            Ok(Abholanzeige::Ungueltig)
        }
    }
}

/// Den Kontonamen fuer die Anzeige ablegen. Die Kopplung haengt nicht daran:
/// Scheitert das Schreiben, fehlt nur die Anzeige.
pub(crate) async fn kontoname_merken(zustand: &Zustand, name: &str) {
    let neu = zustand.einstellungen.lock().await.mit_kontoname(name);
    if neu.schreiben(&zustand.einstellungspfad()).is_ok() {
        *zustand.einstellungen.lock().await = neu;
    }
}

/// Beide Ausweise vergessen.
///
/// **Das ist kein Widerruf.** Drueben leben beide weiter, bis sie dort
/// widerrufen werden. Die Oberflaeche sagt das dazu; ein Programm, das
/// "abgemeldet" mit "widerrufen" verwechselt, laesst nach einem
/// Geraeteverlust einen Zugang offen, von dem der Mensch glaubt, er sei zu.
#[tauri::command]
pub(crate) async fn abmelden(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<(), String> {
    verbindung_vergessen(&zustand).await
}

/// Ausweise, laufende Kopplung und Adresse vergessen -- fuer „Verbindung
/// trennen" und nach dem Loeschen des Kontos (crate::nachrichten::direktpost::konto_loeschen).
pub(crate) async fn verbindung_vergessen(zustand: &Zustand) -> Result<(), String> {
    zustand.ausweis().vergessen().map_err(|e| e.to_string())?;
    zustand
        .schluesselablage()
        .vergessen()
        .map_err(|e| e.to_string())?;
    zustand
        .vormerkung()
        .vergessen()
        .map_err(|e| e.to_string())?;
    crate::konto::kontoanlage::abschied_merken(&zustand.ordner, None).map_err(|e| e.to_string())?;
    *zustand.kopplung.lock().await = None;
    // „Verbindung trennen": auch die Adresse fort -- danach ist
    // die App wieder nur auf diesem Geraet. Die Daten hier bleiben.
    let neu = zustand.einstellungen.lock().await.ohne_openany();
    neu.schreiben(&zustand.einstellungspfad())
        .map_err(|e| e.to_string())?;
    *zustand.einstellungen.lock().await = neu;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_der_abgewiesene_schluessel_zaehlt_als_zurueckgezogen() {
        assert!(schluessel_abgewiesen("This device key is no longer valid."));
        assert!(schluessel_abgewiesen(
            "delta: This device key is no longer valid."
        ));
        assert!(!schluessel_abgewiesen(
            "Network error: error sending request for url (https://openany.de/api/delta)"
        ));
        assert!(!schluessel_abgewiesen(
            "This device key may not do that (missing permission)."
        ));
    }
}
