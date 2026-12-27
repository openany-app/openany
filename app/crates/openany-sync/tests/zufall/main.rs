//! Zufaellige Folgen: Zwei oder drei Geraete, mal mit Server, schreiben,
//! benennen um, legen weg, holen zurueck, loeschen und gleichen ab -- mit
//! Abrissen und mit Schreiben mitten im Lauf.
//!
//! Danach gleichen sich alle in Ruhe ab, und es muss gelten:
//!
//! 1. **Ruhe.** Nach wenigen Runden hat kein Lauf mehr etwas zu tun.
//! 2. **Einigkeit.** Alle zeigen dasselbe.
//! 3. **Nichts verloren.** Jeder Text, den niemand wissentlich ueberschrieben
//!    oder geloescht hat, ist noch da.
//! 4. **Keine Kopie ohne Not.** Schrieb nur ein Geraet, gibt es keine
//!    Konfliktkopie.
//! 5. **Das Letzte gilt.** Schrieb nur ein Geraet und lief alles ueber den
//!    Server, zeigen am Ende alle, was dort zuletzt zu sehen war. Treffen sich
//!    Geraete auch unmittelbar, kann ein Umweg Aelteres zurueckbringen: einen
//!    alten Namen oder etwas Weggelegtes.
//!
//! Eine Folge haengt nur an ihrer Zahl. Scheitert sie, kuerzt der Test sie
//! auf die Schritte, die es braucht, und druckt sie.
//!
//! Mehr Folgen: `ZUFALL_AB=1000 ZUFALL_ANZAHL=20000 cargo test --release -p
//! openany-sync --test zufall`. Mehrere Prozesse sind schneller als mehrere
//! Faeden: SQLite zaehlt seinen Speicher unter einer gemeinsamen Sperre.

#[path = "../gemeinsam/mod.rs"]
mod gemeinsam;
mod geschehen;
mod server;

use geschehen::{ausfuehren, folge, folge_ueber_server, kuerzen, Folge};

fn zahl(name: &str, sonst: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|w| w.parse().ok())
        .unwrap_or(sonst)
}

/// Folgen, die einmal scheiterten und unter den ersten nicht vorkommen.
const GEFUNDEN: [u64; 9] = [
    101283, 104604, 106786, 200276, 206310, 211825, 221829, 425055, 450899,
];

#[test]
fn zufaellige_folgen_enden_einig_und_ohne_verlust() {
    let (ab, anzahl) = (zahl("ZUFALL_AB", 0), zahl("ZUFALL_ANZAHL", 400));
    let nummern = GEFUNDEN.into_iter().chain(ab..ab + anzahl);
    pruefen(folge, nummern);
}

#[test]
fn ueber_den_server_gilt_was_zuletzt_zu_sehen_war() {
    let (ab, anzahl) = (zahl("ZUFALL_AB", 0), zahl("ZUFALL_ANZAHL", 400));
    pruefen(
        folge_ueber_server,
        [438, 3486].into_iter().chain(ab..ab + anzahl),
    );
}

/// Der Server gibt zurueck, was eben erst von hier kam. Was seither geschah,
/// darf er damit nicht ungeschehen machen.
#[test]
fn das_eigene_echo_macht_nichts_ungeschehen() {
    use geschehen::{Schritt, Sorte, Tat};
    let abgleich = || Schritt::Abgleichen {
        wer: 0,
        mit: None,
        stoerung: None,
    };
    for sorte in [
        Sorte::Notiz,
        Sorte::Board,
        Sorte::Termin,
        Sorte::Kontakt,
        Sorte::Kalender,
    ] {
        let tun = |tat| Schritt::Tun(0, tat);
        let zurueckgeholt = vec![
            tun(Tat::Neu(sorte)),
            abgleich(),
            tun(Tat::Weglegen(sorte, 0)),
            abgleich(),
            tun(Tat::Zurueckholen(sorte, 0)),
        ];
        let geloescht = vec![
            tun(Tat::Neu(sorte)),
            abgleich(),
            tun(Tat::Weglegen(sorte, 0)),
            tun(Tat::Loeschen(sorte, 0)),
        ];
        for schritte in [zurueckgeholt, geloescht] {
            let f = Folge {
                geraete: 2,
                server: true,
                nur_einer: true,
                nah: false,
                schritte,
            };
            if let Err(grund) = ausfuehren(&f) {
                panic!("{grund}\n{f}");
            }
        }
    }
}

fn pruefen(folge: fn(u64) -> Folge, nummern: impl Iterator<Item = u64>) {
    let gescheitert: Vec<u64> = nummern
        .filter(|s| ausfuehren(&folge(*s)).is_err())
        .collect();
    if gescheitert.is_empty() {
        return;
    }
    // Die ersten paar gekuerzt: Oft ist es dieselbe Ursache.
    let mut aus = String::new();
    for nummer in gescheitert.iter().take(zahl("ZUFALL_ZEIGEN", 3) as usize) {
        let (kurz, grund) = kuerzen(folge(*nummer));
        aus += &format!("\n--- Folge {nummer}: {grund}\n{kurz}");
    }
    panic!("{} Folgen gescheitert\n{aus}", gescheitert.len());
}
