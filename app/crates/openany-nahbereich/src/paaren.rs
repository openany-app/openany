//! Der Vergleichscode -- fuer Einladungen und Kontakte vor Ort (einladen.rs).
//!
//! Beide Geraete rechnen aus BEIDEN Fingerabdruecken und zwei Zufallszahlen
//! 6 Ziffern, beide Menschen vergleichen. Eigene Geraete koppeln sich nicht
//! mehr so, sondern per SPAKE2 (koppeln.rs).

use sha2::{Digest, Sha256};

/// Der Vergleichscode aus beiden Fingerabdruecken und beiden Zufallszahlen.
///
/// Die Fingerabdruecke gehen SORTIERT hinein, damit beide Seiten dasselbe
/// rechnen, ohne sich zu einigen, wer "erster" ist. Die Zufallszahlen in fester
/// Rolle: erst die des Anfragenden, dann die des Gefragten.
pub fn vergleichscode(
    fp_a: &str,
    fp_b: &str,
    zufall_anfrage: &str,
    zufall_antwort: &str,
) -> String {
    let (klein, gross) = if fp_a <= fp_b {
        (fp_a, fp_b)
    } else {
        (fp_b, fp_a)
    };
    let mut h = Sha256::new();
    for teil in [klein, gross, zufall_anfrage, zufall_antwort] {
        h.update(teil.as_bytes());
        h.update([0x1f]);
    }
    let d = h.finalize();
    let zahl = u32::from_be_bytes([d[0], d[1], d[2], d[3]]) % 1_000_000;
    format!("{zahl:06}")
}

/// Welche Seite eine Paarung angestossen hat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rolle {
    Anfragend,
    Gefragt,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beide_seiten_rechnen_denselben_code() {
        let a = vergleichscode("AAAA", "BBBB", "za", "zb");
        let b = vergleichscode("BBBB", "AAAA", "za", "zb");
        assert_eq!(a, b);
        assert_eq!(a.len(), 6);
    }

    #[test]
    fn ein_dritter_dazwischen_ergibt_einen_anderen_code() {
        // A spricht mit M (glaubt, es sei B), M spricht mit B.
        let bei_a = vergleichscode("AAAA", "MMMM", "za", "zm");
        let bei_b = vergleichscode("MMMM", "BBBB", "zm2", "zb");
        assert_ne!(bei_a, bei_b);
    }
}
