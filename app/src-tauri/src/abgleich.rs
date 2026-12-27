//! Der Abgleich mit openany.de: der Lauf selbst, die Gegenstelle und was ihn
//! von allein anstößt.

// Auf dem Schreibtisch ruft den Auffrischer niemand -- der Weg ist Android.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) mod hintergrund;
pub(crate) mod hintergrunddienste;
pub(crate) mod nahtakt;
pub(crate) mod serverabgleich;
pub(crate) mod servergegenstelle;
