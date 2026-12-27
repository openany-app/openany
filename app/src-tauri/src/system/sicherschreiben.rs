//! Absturzsicher schreiben: erst daneben, dann an die Stelle.
//!
//! Bricht die App mitten im Schreiben ab, liegt die bisherige Fassung noch
//! da. Eine halbe Datei läse sich als leer -- und eine leere Liste heißt für
//! gekoppelte Geräte „alles gelöscht“ (geheimnisstand.rs).

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Zwei zugleich schrieben sonst in dieselbe Nebendatei.
static SPERRE: Mutex<()> = Mutex::new(());

/// Die Nebendatei zu `pfad`: derselbe Name mit `.neu` am Ende.
pub(crate) fn nebendatei(pfad: &Path) -> PathBuf {
    let mut n = pfad.as_os_str().to_owned();
    n.push(".neu");
    n.into()
}

pub(crate) fn schreiben(pfad: &Path, inhalt: impl AsRef<[u8]>) -> io::Result<()> {
    let _sperre = SPERRE.lock().unwrap_or_else(|e| e.into_inner());
    let neu = nebendatei(pfad);
    let ergebnis = (|| {
        let mut f = std::fs::File::create(&neu)?;
        f.write_all(inhalt.as_ref())?;
        // Erst der Inhalt, dann der Name: Sonst könnte nach einem
        // Stromausfall der neue Name auf eine leere Datei zeigen.
        f.sync_all()?;
        std::fs::rename(&neu, pfad)
    })();
    if ergebnis.is_err() {
        let _ = std::fs::remove_file(&neu);
    }
    ergebnis
}

/// Einen Wert als JSON. Lässt er sich nicht umwandeln, bleibt die bisherige
/// Fassung.
pub(crate) fn json<T: serde::Serialize>(pfad: &Path, wert: &T) -> io::Result<()> {
    schreiben(pfad, serde_json::to_vec_pretty(wert)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ersetzt_und_laesst_nichts_daneben() {
        let o = tempfile::tempdir().unwrap();
        let p = o.path().join("x.json");
        json(&p, &1).unwrap();
        json(&p, &2).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "2");
        assert!(!nebendatei(&p).exists());
    }

    #[test]
    fn misslingt_es_bleibt_die_bisherige_fassung() {
        let o = tempfile::tempdir().unwrap();
        let p = o.path().join("x.json");
        json(&p, &1).unwrap();
        // Die Nebendatei lässt sich nicht anlegen: Dort liegt ein Ordner.
        std::fs::create_dir(nebendatei(&p)).unwrap();
        assert!(json(&p, &2).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "1");
    }
}
