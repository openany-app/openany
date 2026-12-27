//! Das Konto und seine Geheimnisse: anlegen, verbinden, Geräte freischalten,
//! der Tresor und was beim Koppeln mitreist.

pub(crate) mod freischalten;
pub(crate) mod geheimnisse;
pub(crate) mod geheimnisstand;
pub(crate) mod geraetebestaetigung;
pub(crate) mod kontoanlage;
pub(crate) mod kontonah;
pub(crate) mod meldungsbefehle;
pub(crate) mod personenbindung;
#[cfg(test)]
pub(crate) mod serververtrauen;
pub(crate) mod tresor;
pub(crate) mod verbindung;
pub(crate) mod webspeicher;
