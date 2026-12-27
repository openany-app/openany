//! Person am Konto -- die Regeln stehen in `openany_konto::personenbindung`;
//! hier, woher die App Person und Fingerabdruck nimmt.

use std::sync::Arc;

use openany_client::OpenanyClient;
use openany_nahbereich::Gastgeber;

pub(crate) use openany_konto::personenbindung::FernePerson;

use crate::nachrichten::direktpost;
use crate::Zustand;

/// Die Person hinter dem Konto `name`, geprueft gegen das Verzeichnis.
/// `None`, wenn keines ihrer Geraete eine gueltige Bindung hat (die App dort
/// noch nie mit openany.de abgeglichen).
pub(crate) async fn pruefen(
    zustand: &Zustand,
    client: &OpenanyClient,
    name: &str,
) -> Result<Option<FernePerson>, String> {
    openany_konto::personenbindung::pruefen(zustand, client, name)
        .await
        .map_err(crate::fehler)
}

/// Nach dem Abgleich: die Personen-Id an die der eigenen Geraete angleichen
/// und die eigene Bindung melden. Still -- ein Fehler hier haelt keinen
/// Abgleich auf, beim naechsten Lauf geht es wieder.
pub(crate) async fn melden(zustand: &Arc<Zustand>, client: &OpenanyClient) {
    if let Err(e) = melden_oder_fehler(zustand, client).await {
        eprintln!("Personenbindung nicht gemeldet: {e}");
    }
}

async fn melden_oder_fehler(zustand: &Arc<Zustand>, client: &OpenanyClient) -> Result<(), String> {
    // Ohne Eintrag im Verzeichnis (Direktpost noch nicht bereit) und ohne
    // Person (Nahbereich nie gestartet) gibt es nichts zu binden.
    if direktpost::mein_geraet(zustand).is_none() {
        return Ok(());
    }
    let Some(mut person) = zustand.gastgeber.person() else {
        return Ok(());
    };
    let ident = crate::nah::nahbefehle::geraet_identitaet(zustand)?;
    let meldung = openany_konto::personenbindung::melden(
        zustand.as_ref(),
        client,
        &person.personen_id,
        &ident.fingerabdruck,
    )
    .await?;
    // Eine kleinere Id der eigenen Geraete -- oder, gehoerte die bisherige
    // einem anderen Konto, die des eigenen (openany-konto, „Eine Person, ein
    // Konto“).
    if let Some(neu) = meldung.neue_id {
        neu.anwenden(&mut person.personen_id, &mut person.frueher);
        zustand.gastgeber.person_merken(person);
    }
    // Ein eigenes Geraet, das irgendwo zurueckgezogen wurde, ist auch hier
    // nicht mehr gekoppelt -- sonst gliche es in der Naehe weiter ab und
    // bekaeme das Konto von hier zurueck.
    for fp in zustand
        .gastgeber
        .eigene_geraete_merken(&meldung.eigene, &meldung.zurueckgezogen)
    {
        crate::nachrichten::nachrichtenbefehle::fremde_vergessen(&zustand.ordner, &fp);
    }
    Ok(())
}
