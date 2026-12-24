//! Absturzsicher schreiben: erst daneben, dann an die Stelle. Bricht das
//! Programm mittendrin ab, liegt die bisherige Fassung noch da -- eine halbe
//! laese sich, als haette dieses Geraet nie etwas gewusst.

use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// Zwei zugleich schrieben sonst in dieselbe Nebendatei.
static SPERRE: Mutex<()> = Mutex::new(());

pub(crate) fn json<T: serde::Serialize>(pfad: &Path, wert: &T) -> std::io::Result<()> {
    let _sperre = SPERRE.lock().unwrap_or_else(|e| e.into_inner());
    let mut neu = pfad.as_os_str().to_owned();
    // Diesen Namen raeumt das Leeren der App mit fort (openany,
    // datenordner.rs).
    neu.push(".neu");
    let mut f = std::fs::File::create(&neu)?;
    f.write_all(&serde_json::to_vec(wert)?)?;
    f.sync_all()?;
    std::fs::rename(&neu, pfad)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ersetzt_und_laesst_nichts_daneben() {
        let o = tempfile::tempdir().unwrap();
        let p = o.path().join("x.json");
        super::json(&p, &1).unwrap();
        super::json(&p, &2).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "2");
        assert_eq!(std::fs::read_dir(o.path()).unwrap().count(), 1);
    }
}
