//! Der Buerge fuer die weiteren Geraete eines Mitglieds -- in
//! `openany_hub::buergen`.

use std::path::Path;

use openany_client::{OpenanyClient, OpenanyError};
use openany_nahbereich::Mitgliederliste;

use crate::Zustand;

/// Beim Oeffnen des Zustands: den gemerkten Stand laden und den Buergen
/// einhaengen.
pub(crate) fn laden(ordner: &Path) {
    openany_hub::buergen::laden(ordner);
}

/// Das Konto zu einer Person, wenn genau eines sie nennt. Belegt ist damit
/// nur, dass kein zweites bekanntes Konto dieselbe Person behauptet.
pub(crate) fn konto_von(personen_id: &str) -> Option<String> {
    openany_hub::buergen::konto_von(personen_id)
}

/// Ist `fp` als Geraet der Person mit diesen Ids gesperrt (zurueckgezogen)?
/// Fuer Nachrichten vor Ort (docs/plan-zurueckziehen-siegel.md, Schritt 3).
pub(crate) fn gesperrt_person(ids: &[&str], fp: &str) -> bool {
    openany_hub::buergen::gesperrt_person(ids, fp)
}

/// Fuer die Konten einer Liste nachfragen, was ihr Verzeichnis buergt. Ein
/// Fehler: Eines liess sich gerade nicht fragen.
pub(crate) async fn auffrischen(
    zustand: &Zustand,
    client: &OpenanyClient,
    liste: &Mitgliederliste,
    immer: bool,
) -> Result<(), OpenanyError> {
    openany_hub::buergen::auffrischen(zustand, client, liste, immer).await
}

/// Vor dem Aufnehmen: die Konten dieser Liste neu fragen. `false`: Eines
/// liess sich gerade nicht fragen.
pub(crate) async fn nachfragen(
    zustand: &Zustand,
    client: &OpenanyClient,
    liste: &Mitgliederliste,
) -> bool {
    openany_hub::buergen::nachfragen(zustand, client, liste).await
}
