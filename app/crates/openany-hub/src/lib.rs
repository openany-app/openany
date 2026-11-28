//! Ein Geraet als Mitglied in Hubs auf openany.de -- die openany-App ebenso
//! wie ein Betrieb mit eigenem Konto (anyitem docs/plan-neuaufbau.md, N12b).
//!
//! - [`serverkette`]: die unterschriebene Mitgliederliste beim Server --
//!   holen, pruefen, fortsetzen (gruenden, einladen, entfernen, Rolle,
//!   aufloesen) und daraus, welche Konten zum Hub gehoeren.
//! - [`buergen`]: fuer die weiteren Geraete eines Mitglieds buergt das
//!   gesiegelte Verzeichnis seines Kontos.
//! - [`hubschluessel`]: der Schluessel eines Hubs, in Kisten fuer die Konten
//!   der Mitgliederliste.
//! - [`freigaben`]: eigene Freigaben mit eigenem Schluessel, in Kisten fuer
//!   das eigene Konto und je Hub.
//! - [`kalender`]: Kalender und Termine Ende-zu-Ende, mit dem Kontoschluessel
//!   oder dem einer Kalender-Freigabe.
//!
//! Die Liste selbst und ihre Regeln stehen in `openany_nahbereich` (dieselbe
//! Kette wie vor Ort), das Konto in `openany_konto`. Was das Geraet dazu
//! bereitstellt, beschreibt [`Hubgeraet`].

pub mod buergen;
pub mod freigaben;
pub mod hubschluessel;
pub mod kalender;
pub mod serverkette;

use openany_nahbereich::{Gastgeber, Identitaet};

/// Was ein Geraet bereitstellt, damit es in Hubs auf openany.de Mitglied
/// sein kann.
#[async_trait::async_trait]
pub trait Hubgeraet: openany_konto::Geraet {
    /// Die Identitaet im Nahbereich (TLS-Schluessel, Fingerabdruck) -- mit
    /// ihr unterschreibt das Geraet Eintraege der Mitgliederliste.
    fn identitaet(&self) -> Result<Identitaet, String>;
    /// Wen das Geraet kennt: die eigene Person und die der Mitglieder.
    fn gastgeber(&self) -> &dyn Gastgeber;
    /// Die zuletzt gepruefte Mitgliederliste eines Hubs (JSON), falls eine
    /// gemerkt ist.
    async fn kette_lesen(&self, projekt: &str) -> Result<Option<String>, String>;
    async fn kette_merken(&self, projekt: &str, liste: &str) -> Result<(), String>;
}
