//! Die unterschriebene Mitgliederliste fuer Hubs auf openany.de -- die Regeln
//! stehen in `openany_hub::serverkette`; hier, was die App dazu bereitstellt
//! (Identitaet, Gastgeber, Ablage der Liste im Speicher).

use std::sync::Arc;

use openany_client::OpenanyClient;
use openany_nahbereich::{Gastgeber, Identitaet, Mitglied, Mitgliederliste};

use crate::Zustand;

pub(crate) use openany_hub::serverkette::fort_belegt;

#[async_trait::async_trait]
impl openany_hub::Hubgeraet for Zustand {
    fn identitaet(&self) -> Result<Identitaet, String> {
        crate::nah::nahbefehle::geraet_identitaet(self)
    }
    fn gastgeber(&self) -> &dyn Gastgeber {
        self.gastgeber.as_ref()
    }
    async fn kette_lesen(&self, projekt: &str) -> Result<Option<String>, String> {
        self.speicher
            .lock()
            .await
            .projekt_server_kette(projekt)
            .map_err(|e| e.to_string())
    }
    async fn kette_merken(&self, projekt: &str, liste: &str) -> Result<(), String> {
        self.speicher
            .lock()
            .await
            .projekt_server_kette_schreiben(projekt, liste)
            .map_err(|e| e.to_string())
    }
}

/// Die Mitglieder einer Liste -- mit den Personen, die dieses Geraet kennt.
pub(crate) fn mitglieder(
    zustand: &Zustand,
    liste: &Mitgliederliste,
) -> Result<Vec<Mitglied>, String> {
    openany_hub::serverkette::mitglieder(zustand, liste)
}

/// Die Liste vom Server holen, pruefen und merken. `None`: Der Hub hat
/// (noch) keine.
pub(crate) async fn holen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
) -> Result<Option<Mitgliederliste>, String> {
    openany_hub::serverkette::holen(zustand.as_ref(), client, projekt).await
}

/// Hochladen und merken. `Ok(false)`: Jemand war schneller (409).
pub(crate) async fn hochladen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    liste: &Mitgliederliste,
) -> Result<bool, String> {
    openany_hub::serverkette::hochladen(zustand.as_ref(), client, liste).await
}

/// Den Hub aufloesen: der letzte Eintrag der Liste. ERST danach loescht der
/// Aufrufer beim Server.
pub(crate) async fn aufloesen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
) -> Result<(), String> {
    openany_hub::serverkette::aufloesen(zustand.as_ref(), client, projekt).await
}

/// Ein Konto aus der Ferne aufnehmen.
pub(crate) async fn einladen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    name: &str,
) -> Result<(), String> {
    openany_hub::serverkette::einladen(zustand.as_ref(), client, projekt, name).await
}

/// Ein Konto aus der Liste nehmen (Entfernen durch eine Eigentuemerin).
pub(crate) async fn entfernen(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    name: &str,
) -> Result<(), String> {
    openany_hub::serverkette::entfernen(zustand.as_ref(), client, projekt, name).await
}

/// Den eigenen Austritt unterschreiben -- fuer das Verlassen eines Hubs.
pub(crate) async fn eigener_austritt(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
) -> Result<Option<openany_nahbereich::mitglieder::Mitgliedereintrag>, String> {
    openany_hub::serverkette::eigener_austritt(zustand.as_ref(), client, projekt).await
}

/// Die Rolle eines Kontos setzen.
pub(crate) async fn rolle(
    zustand: &Arc<Zustand>,
    client: &OpenanyClient,
    projekt: &str,
    name: &str,
    rolle: &str,
) -> Result<(), String> {
    openany_hub::serverkette::rolle(zustand.as_ref(), client, projekt, name, rolle).await
}

/// Nach dem Abgleich: Wer auf dem Server nicht mehr Mitglied ist, wird auch
/// aus der Liste ausgetragen.
pub(crate) async fn nachziehen(zustand: &Arc<Zustand>, client: &OpenanyClient, projekt: &str) {
    openany_hub::serverkette::nachziehen(zustand.as_ref(), client, projekt).await
}

/// Mitglieder dieses Hubs, deren Konto neue Schluessel hat, die hier noch
/// niemand gelten liess: Was sie schreiben, fehlt, bis das geschieht
/// (`direktpost::uebernehmen`). Ohne Anfrage -- den Stand bringt der
/// Abgleich des Hubs mit.
#[tauri::command]
pub async fn projekt_neue_schluessel(
    zustand: tauri::State<'_, Arc<Zustand>>,
    projekt: String,
) -> Result<Vec<String>, String> {
    neue_schluessel(&zustand, &projekt).await
}

pub(crate) async fn neue_schluessel(
    zustand: &Zustand,
    projekt: &str,
) -> Result<Vec<String>, String> {
    let offen = openany_konto::unbestaetigte_konten(zustand);
    if offen.is_empty() {
        return Ok(Vec::new());
    }
    let Some(liste) = openany_hub::Hubgeraet::kette_lesen(zustand, projekt)
        .await?
        .and_then(|t| serde_json::from_str::<Mitgliederliste>(&t).ok())
    else {
        return Ok(Vec::new());
    };
    let mut namen: Vec<String> = mitglieder(zustand, &liste)?
        .into_iter()
        .map(|m| m.name)
        .filter(|n| offen.contains(&n.trim().to_lowercase()))
        .collect();
    namen.sort();
    namen.dedup();
    Ok(namen)
}
