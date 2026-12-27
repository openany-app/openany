//! Die Schale.
//!
//! **Hier steht nur die Verdrahtung.** Abgleich, Speicher, Konfliktentscheidung
//! und Kopplung liegen in den Crates von anyx-hub -- ohne Webview und ohne
//! Emulator pruefbar. Hier liegt der Weg von einem Klick zu einem Aufruf und
//! zurueck, nach Themen in Ordnern; der Start steht in `start.rs`, der
//! gemeinsame Zustand in `zustand.rs`.
//!
//! ## Die Kernregel dieses Programms
//!
//! **Es funktioniert ohne Anmeldung.** Notizen, Kalender und Kontakte liegen
//! in der lokalen SQLite; wer nie eine Instanz eintraegt, hat trotzdem ein
//! vollstaendiges Programm. Der Abgleich ist ein Zusatz, kein Fundament.
//!
//! Das ist der Unterschied zu `anytail-app`, dessen Schale ohne Kopplung
//! nichts zeigt -- dort sagt der Server, welche Apps es gibt. Die beiden
//! Saetze passen nicht in ein Programm; deshalb sind es zwei Programme, und
//! deshalb faengt hier keine Ansicht mit einer Anmeldung an.
//!
//! ## Wo die Dateien liegen
//!
//! Alles im App-Datenordner, den Tauri je Plattform kennt:
//!
//! ```text
//!   openany.sqlite          Notizen, Kalender, Termine, Kontakte, Marken
//!   einstellungen.json      Adressen der Instanz
//!   ausweise/anyid-ausweis      unter Android verschlossen (Keystore)
//!   ausweise/openany-schluessel unter Android verschlossen (Keystore)
//!   ausweise/matrix-sitzung     unter Android verschlossen (Keystore)
//! ```
//!
//! Die Ausweise liegen hinter `anyid_client::Tokenspeicher`, verschlossen
//! mit einem Schluessel aus dem Keystore bzw. Schluesselbund (`tresor.rs`).

// Die Futures von matrix-sdk sind so tief verschachtelt, dass die Pruefung
// auf `Send` beim Spawnen die Vorgabe (128) sprengt.
#![recursion_limit = "256"]

mod abgleich;
mod dateien;
mod kalender;
mod kontakte;
mod konto;
mod nachrichten;
mod nah;
mod notizen;
mod papierkorbbefehle;
mod projekte;
mod sicherung;
mod start;
mod startuebersicht;
mod system;
mod zustand;

pub(crate) use zustand::{Zustand, GETEILT};

/// Der Einstiegspunkt.
///
/// **Die Anmerkung ist auf Android keine Zierde, sondern der Einstieg
/// selbst.** Dort startet kein Binaerprogramm, sondern das System laedt
/// `libopenany_app_lib.so` und ruft eine Funktion darin. Ohne
/// `mobile_entry_point` entsteht sie nicht -- der Bau laeuft durch, und erst
/// das Zusammensetzen des APK bricht ab mit "does not include required
/// runtime symbols". Auf dem Schreibtisch faellt das nie auf, weil dort
/// `main()` ruft.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn starten() {
    start::starten();
}

/* ── Kleine Helfer für alle Module ────────────────────────────────────── */

/// Ein Fehler als Text, wie ihn die Oberflaeche bekommt: `.map_err(fehler)`.
pub(crate) fn fehler(e: impl ToString) -> String {
    e.to_string()
}

/// Jetzt, als RFC-3339-Zeit.
pub(crate) fn jetzt() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// Jetzt, in Sekunden seit 1970.
pub(crate) fn jetzt_sekunden() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Bytes als Hex, klein geschrieben.
pub(crate) fn hex(d: impl AsRef<[u8]>) -> String {
    d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}
