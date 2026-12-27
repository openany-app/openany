//! Kalender und Termine Ende-zu-Ende (docs/plan-kalender-e2e.md, Schritt 4b).
//! Die Regeln stehen in `openany_hub::kalender`; hier die Methoden am
//! Adressbuch, mit denen der Abgleich sie aufruft.
//!
//! Dasselbe Muster wie [`crate::kontakte::adressbuch`]: **Uebersetzt wird an der
//! Grenze zum Server, sonst nirgends.** Speicher, Laeufer und der Abgleich
//! vor Ort kennen Kalender und Termine im Klartext; erst die
//! [`ServerGegenstelle`](crate::abgleich::servergegenstelle::ServerGegenstelle)
//! verschliesst beim Schieben und oeffnet beim Ziehen. Verschluesselt wird an
//! den Konto-Schluessel -- jedes freigegebene eigene Geraet liest.
//!
//! **Der Abdruck.** Der Server entscheidet bei Terminen weiter dreiseitig,
//! sieht aber nur einen verdeckten Abdruck
//! ([`Kontoschluessel::abdruck_verdecken`](openany_direktpost::Kontoschluessel::abdruck_verdecken)).
//! Hinaus geht der verdeckte, herein kommt -- nach dem Oeffnen -- wieder der
//! Klartext-Abdruck, mit dem der Laeufer rechnet.
//!
//! **Geteilte Kalender** (docs/plan-kalender-bearbeiten.md) sind eine
//! Freigabe der Art `kalender`: Kalender und Termine gehen dann mit deren
//! Schluessel hinaus (`freigabe` im Eintrag), und der Abdruck ist damit
//! verdeckt -- so rechnen Besitzer und Mitglieder denselben. Was ein
//! Mitglied schrieb, hat dessen Geraet unterschrieben.

use openany_client::Eintrag;
use serde_json::Value;

use crate::kontakte::adressbuch::Adressbuch;
use crate::projekte::mappenteilen::Freigabe;

use openany_hub::kalender::Ich;
pub(crate) use openany_hub::kalender::{
    ist_verschluesselt, kalender_oeffnen_mit, termin_oeffnen_mit, termin_zu,
};

impl Adressbuch {
    fn als_ich(&self) -> Ich<'_> {
        Ich {
            schluessel: &self.ich,
            konto: &self.konto,
            geraet: self.geraet,
        }
    }

    /// Einen Kalender zum Hinausschicken verschliessen -- in einer eigenen
    /// Kalender-Freigabe (`f`) mit deren Schluessel.
    pub fn kalender_verschliessen(
        &self,
        e: &Eintrag,
        f: Option<&Freigabe>,
    ) -> Result<Eintrag, String> {
        openany_hub::kalender::kalender_verschliessen(&self.als_ich(), e, f)
    }

    /// Einen gezogenen eigenen Kalender oeffnen -- `None`, wenn er nicht aufgeht.
    pub fn kalender_oeffnen(&self, e: &Eintrag) -> Option<Eintrag> {
        let von = e.felder.get("geraet").and_then(Value::as_i64)?;
        kalender_oeffnen_mit(&self.konto, self.geraete.get(&von)?, e)
    }

    /// Einen Termin verschliessen -- in einer eigenen Kalender-Freigabe
    /// (`f`) mit deren Schluessel.
    pub fn termin_verschliessen(
        &self,
        e: &Eintrag,
        f: Option<&Freigabe>,
        base_alt: Value,
    ) -> Result<Eintrag, String> {
        openany_hub::kalender::termin_verschliessen(&self.als_ich(), e, f, base_alt)
    }

    /// Einen gezogenen eigenen Termin oeffnen -- mit dem Klartext-Abdruck als `hash`.
    pub fn termin_oeffnen(&self, e: &Eintrag) -> Option<Eintrag> {
        let von = e.felder.get("geraet").and_then(Value::as_i64)?;
        termin_oeffnen_mit(&self.konto, self.geraete.get(&von)?, e)
    }
}
