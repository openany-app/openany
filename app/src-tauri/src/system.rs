//! Rund um das Programm: Einstellungen, Aktualisierung, Gerätename, Schreiben.

pub(crate) mod aktualisierung;
pub(crate) mod einstellungen;
#[cfg(target_os = "android")]
pub(crate) mod javaklasse;
pub(crate) mod neue_version;
pub(crate) mod sicherschreiben;
pub(crate) mod systemname;
