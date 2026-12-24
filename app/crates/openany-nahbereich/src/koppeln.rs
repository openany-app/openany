//! Koppeln in der Naehe -- die Zustandsmaschine, ohne Netz
//! (docs/plan-koppeln.md, K4).
//!
//! **Derselbe Ablauf wie ueber openany.de.** Das Geraet, auf dem „Koppeln“
//! getippt wird, wuerfelt 6 Ziffern und zeigt sie an ([`Rolle::Zeigt`]). Das
//! andere tippt sie ein ([`Rolle::Tippt`]). Beide fuehren damit einen SPAKE2,
//! die Ziffern sind das Passwort und gehen nie ueber die Leitung.
//!
//! **Warum nicht mehr der Vergleichscode.** Dort rechneten beide Geraete aus
//! beiden Fingerabdruecken und zwei Zufallszahlen 6 Ziffern, der Mensch
//! verglich. Die gefragte Seite waehlte ihre Zufallszahl aber erst, nachdem
//! sie die der anfragenden gesehen hatte. Wer im WLAN dazwischensass, konnte
//! seine also so lange neu waehlen, bis beide Geraete dieselben Ziffern
//! zeigten -- eine Million Versuche, Sekunden. Beim SPAKE2 muss er die Ziffern
//! raten, bevor er etwas sieht, und hat je Anfrage EINEN Versuch.
//!
//! **Gebunden an beide Fingerabdruecke.** Sie stehen in den Kennungen des
//! SPAKE2, jede Seite nimmt den des anderen aus dem TLS-Handschlag. Wer
//! dazwischensitzt, hat eigene Zertifikate und muesste mit jeder Seite einen
//! eigenen SPAKE2 fuehren -- mit Ziffern, die er nicht kennt.
//!
//! Der Ablauf, drei Nachrichten (wie `openany_direktpost::freischalten`):
//!
//! 1. zeigt → tippt (`/koppeln`): SPAKE2-Nachricht A. Drueben erscheint die
//!    Anfrage.
//! 2. Der Mensch tippt die Ziffern ein. Das zeigende Geraet holt sich
//!    (`/koppeln/stand`) SPAKE2-Nachricht B und den Beweis, dass drueben
//!    dieselben Ziffern stehen.
//! 3. zeigt → tippt (`/koppeln/beweis`): der eigene Beweis. Erst dann merkt
//!    sich das tippende Geraet das andere, und das zeigende danach.
//!
//! **Nur Geraete desselben Kontos.** Mit den Beweisen sagt jede Seite, zu
//! welchem Konto sie gehoert -- das oeffentliche Kontosiegel, gebunden in
//! den Beweis und damit nicht zu faelschen. Gehoeren beide zu verschiedenen
//! Konten, koppelt sich keine ([`Schritt::FremdesKonto`]): Gekoppelte
//! Geraete gleichen alles ab, und ab K5 reisen auch Schluessel und
//! Passwoerter mit. Ein Geraet ohne Konto darf koppeln -- so kommt ein neues
//! Geraet zu seinem.
//!
//! **Drei Fehlschlaege, eine Stunde Pause.** Das tippende Geraet zaehlt jede
//! Anfrage, die nach dem Eintippen nicht mit einem gueltigen Beweis endet --
//! falsche Ziffern, Abbruch, Ablauf. Nach dem dritten in einer Stunde nimmt es
//! eine Stunde lang keine Anfragen an. Gezaehlt wird fuer das ganze Geraet,
//! nicht je Anrufer: Ein Angreifer kann sich Zertifikate beliebig erzeugen.
//! Der Zaehler lebt im Speicher; ein Neustart des Programms setzt ihn zurueck,
//! den kann aber nur der Mensch am Geraet ausloesen.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Wie lange eine offene Kopplung gilt.
pub const KOPPLUNG_GILT: Duration = Duration::from_secs(120);
/// Fehlschlaege, nach denen das tippende Geraet pausiert ...
pub const FEHLVERSUCHE: usize = 3;
/// ... und wie lange.
pub const SPERRE: Duration = Duration::from_secs(3600);

/// Die Fassung der Nachrichten. Eine andere wird abgewiesen.
pub const FASSUNG: u32 = 1;
const VORWORT: &[u8] = b"openany-koppeln-v1";

type HmacSha256 = Hmac<Sha256>;

/// Kennungen fuer Fehler, die die Oberflaeche uebersetzt.
pub mod grund {
    /// Drueben nach drei Fehlschlaegen gesperrt.
    pub const GESPERRT: &str = "koppeln_gesperrt";
    /// Drueben laeuft eine Fassung, die das Koppeln noch nicht kennt.
    pub const AELTER: &str = "koppeln_aelter";
    /// Die Ziffern passen nicht (oder jemand dazwischen hat geraten).
    pub const FALSCH: &str = "koppeln_falsch";
    /// Drueben abgelehnt oder abgebrochen.
    pub const ABGELEHNT: &str = "koppeln_abgelehnt";
    /// Keine offene Kopplung (mehr).
    pub const ABGELAUFEN: &str = "koppeln_abgelaufen";
    /// Eingetippt wurden nicht genau 6 Ziffern.
    pub const ZIFFERN: &str = "koppeln_ziffern";
    /// Die Ziffern passten, aber das andere Geraet gehoert zu einem anderen
    /// Konto.
    pub const FREMDES_KONTO: &str = "koppeln_fremdes_konto";
}

/// Welche Seite einer Kopplung dieses Geraet ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rolle {
    /// Hat „Koppeln“ getippt und zeigt die Ziffern -- das neue Geraet.
    Zeigt,
    /// Wurde gefragt und tippt die Ziffern ein.
    Tippt,
}

/// Wo eine Kopplung steht -- fuer die Oberflaeche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Schritt {
    /// Zeigt: wartet, dass drueben getippt wird. Tippt: wartet auf die Ziffern.
    Wartet,
    /// Tippt: eingetippt, wartet auf den Beweis von drueben.
    Eingetippt,
    /// Beide haben sich gemerkt.
    Fertig,
    /// Die Ziffern passten nicht.
    Falsch,
    /// Zeigt: drueben abgelehnt oder abgebrochen.
    Abgelehnt,
    /// Die Ziffern passten, aber das andere Geraet gehoert zu einem anderen
    /// Konto -- nicht gekoppelt.
    FremdesKonto,
}

/// Was die Oberflaeche von einer Kopplung sieht.
#[derive(Debug, Clone, Serialize)]
pub struct KopplungAnzeige {
    pub fingerabdruck: String,
    pub name: String,
    pub rolle: Rolle,
    pub schritt: Schritt,
    /// Nur auf der zeigenden Seite, als `"123 456"`.
    pub ziffern: Option<String>,
}

/// Nachricht 1: die Anfrage.
#[derive(Serialize, Deserialize)]
pub struct Anfrage {
    pub v: u32,
    pub name: String,
    pub pake: String,
}

/// Antwort auf Nachricht 1.
#[derive(Serialize, Deserialize)]
pub struct Antwort {
    pub name: String,
}

/// Nachricht 2, abgeholt: Stand der Kopplung drueben.
#[derive(Serialize, Deserialize, Default)]
pub struct Stand {
    /// Drueben gibt es diese Kopplung (noch).
    pub bekannt: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pake: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beweis: Option<String>,
    /// Das Konto der tippenden Seite (ihr oeffentliches Kontosiegel), im
    /// Beweis gebunden. `None`: ohne Konto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub konto: Option<String>,
}

/// Nachricht 3: der Beweis der zeigenden Seite.
#[derive(Serialize, Deserialize)]
pub struct Beweis {
    pub beweis: String,
    /// Das Konto der zeigenden Seite, im Beweis gebunden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub konto: Option<String>,
}

/// Was die zeigende Seite nach Nachricht 2 weiss.
pub struct Pruefung {
    /// Nachricht 3 -- geht auch bei fremdem Konto hinueber, damit drueben
    /// dasselbe angezeigt wird.
    pub beweis: Beweis,
    /// Die beiden Geraete gehoeren zu verschiedenen Konten.
    pub fremd: bool,
}

/// Gehoeren zwei Geraete zu verschiedenen Konten? Nur, wenn beide eins
/// nennen.
fn fremd(a: Option<&str>, b: Option<&str>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if a != b)
}

/// 6 Ziffern, gleichverteilt, zum Anzeigen: `"123 456"`.
pub fn ziffern_wuerfeln() -> String {
    // Unterhalb eines Vielfachen von 1 000 000, sonst kaemen kleine Zahlen
    // ein wenig haeufiger vor.
    const GRENZE: u32 = 4_294_000_000;
    loop {
        let mut b = [0u8; 4];
        getrandom::fill(&mut b).expect("Zufall des Systems");
        let z = u32::from_be_bytes(b);
        if z < GRENZE {
            let z = z % 1_000_000;
            return format!("{:03} {:03}", z / 1000, z % 1000);
        }
    }
}

/// Getippte Ziffern auf die 6 Ziffern selbst bringen. Leerzeichen und
/// Bindestriche duerfen dabei sein, sonst nichts.
fn ziffern_lesen(eingabe: &str) -> Result<String, &'static str> {
    let mut ziffern = String::new();
    for c in eingabe.chars() {
        match c {
            '0'..='9' => ziffern.push(c),
            ' ' | '-' | '\u{a0}' => {}
            _ => return Err(grund::ZIFFERN),
        }
    }
    if ziffern.len() == 6 {
        Ok(ziffern)
    } else {
        Err(grund::ZIFFERN)
    }
}

fn kennungen(fp_zeigt: &str, fp_tippt: &str) -> (Identity, Identity) {
    let kennung = |fp: &str| {
        let mut k = VORWORT.to_vec();
        k.push(b' ');
        k.extend_from_slice(fp.as_bytes());
        Identity::new(&k)
    };
    (kennung(fp_zeigt), kennung(fp_tippt))
}

/// Die beiden Schluessel fuer die Beweise und das Protokoll, an dem sie
/// haengen.
struct Sitzung {
    zeigt: [u8; 32],
    tippt: [u8; 32],
    protokoll: [u8; 32],
}

impl Sitzung {
    fn ableiten(geheim: &[u8], fp_zeigt: &str, fp_tippt: &str, a: &[u8], b: &[u8]) -> Self {
        let hk = Hkdf::<Sha256>::new(Some(VORWORT), geheim);
        let mut zeigt = [0u8; 32];
        let mut tippt = [0u8; 32];
        hk.expand(b"beweis-zeigt", &mut zeigt)
            .expect("32 Bytes passen immer");
        hk.expand(b"beweis-tippt", &mut tippt)
            .expect("32 Bytes passen immer");

        let mut h = Sha256::new();
        h.update(VORWORT);
        for teil in [fp_zeigt.as_bytes(), fp_tippt.as_bytes(), a, b] {
            h.update((teil.len() as u64).to_be_bytes());
            h.update(teil);
        }
        Self {
            zeigt,
            tippt,
            protokoll: h.finalize().into(),
        }
    }

    fn beweis(schluessel: &[u8; 32], protokoll: &[u8; 32], konto: Option<&str>) -> HmacSha256 {
        let mut m = HmacSha256::new_from_slice(schluessel).expect("HMAC nimmt jede Laenge");
        m.update(protokoll);
        match konto {
            Some(k) => {
                m.update(b"konto");
                m.update(&(k.len() as u64).to_be_bytes());
                m.update(k.as_bytes());
            }
            None => m.update(b"ohne-konto"),
        }
        m
    }

    fn beweis_zeigt(&self, konto: Option<&str>) -> HmacSha256 {
        Self::beweis(&self.zeigt, &self.protokoll, konto)
    }

    fn beweis_tippt(&self, konto: Option<&str>) -> HmacSha256 {
        Self::beweis(&self.tippt, &self.protokoll, konto)
    }
}

/// Der innere Zustand einer Seite.
enum Innen {
    Zeigt {
        ziffern: String,
        /// Bis Nachricht 2 da ist; `finish` verbraucht ihn.
        pake: Option<Spake2<Ed25519Group>>,
        a: Vec<u8>,
    },
    Tippt {
        a: Vec<u8>,
        /// Nach dem Eintippen.
        antwort: Option<Eingetippt>,
    },
}

/// Was die tippende Seite nach dem Eintippen hat.
struct Eingetippt {
    /// Nachricht B.
    b: Vec<u8>,
    /// Der eigene Beweis.
    beweis: Vec<u8>,
    /// Gegen sie wird der Beweis von drueben geprueft.
    sitzung: Sitzung,
    /// Das eigene Konto, das im Beweis steckt.
    konto: Option<String>,
}

struct Kopplung {
    name: String,
    schritt: Schritt,
    seit: Instant,
    innen: Innen,
}

impl Kopplung {
    fn anzeige(&self, fp: &str) -> KopplungAnzeige {
        let (rolle, ziffern) = match &self.innen {
            Innen::Zeigt { ziffern, .. } => (Rolle::Zeigt, Some(ziffern.clone())),
            Innen::Tippt { .. } => (Rolle::Tippt, None),
        };
        KopplungAnzeige {
            fingerabdruck: fp.to_string(),
            name: self.name.clone(),
            rolle,
            schritt: self.schritt,
            ziffern,
        }
    }

    fn eingetippt(&self) -> bool {
        self.schritt == Schritt::Eingetippt
    }
}

/// Die zeigende Seite, bevor die Anfrage hinausgeht.
pub struct Beginn {
    ziffern: String,
    pake: Spake2<Ed25519Group>,
    a: Vec<u8>,
}

impl Beginn {
    /// Ziffern wuerfeln und Nachricht A rechnen -- `fp_tippt` ist der
    /// Fingerabdruck, den der TLS-Handschlag gleich erzwingt.
    pub fn neu(fp_ich: &str, fp_tippt: &str) -> Self {
        let ziffern = ziffern_wuerfeln();
        let passwort = Password::new(ziffern_lesen(&ziffern).expect("gewuerfelt sind es 6"));
        let (zeigt, tippt) = kennungen(fp_ich, fp_tippt);
        let (pake, a) = Spake2::<Ed25519Group>::start_a(&passwort, &zeigt, &tippt);
        Self { ziffern, pake, a }
    }

    pub fn anfrage(&self, mein_name: &str) -> Anfrage {
        Anfrage {
            v: FASSUNG,
            name: mein_name.to_string(),
            pake: B64.encode(&self.a),
        }
    }
}

/// Alle offenen Kopplungen dieses Geraets, nach Fingerabdruck des anderen.
#[derive(Default)]
pub struct Kopplungen {
    offen: HashMap<String, Kopplung>,
    /// Wann Kopplungen nach dem Eintippen gescheitert sind.
    fehlschlaege: Vec<Instant>,
}

impl Kopplungen {
    // --- Zeigt -------------------------------------------------------------

    /// Die Anfrage ist drueben angekommen: merken und Ziffern zeigen.
    pub fn zeigt(&mut self, fp_tippt: &str, name: &str, beginn: Beginn) -> String {
        let ziffern = beginn.ziffern.clone();
        self.offen.insert(
            fp_tippt.to_string(),
            Kopplung {
                name: name.to_string(),
                schritt: Schritt::Wartet,
                seit: Instant::now(),
                innen: Innen::Zeigt {
                    ziffern: beginn.ziffern,
                    pake: Some(beginn.pake),
                    a: beginn.a,
                },
            },
        );
        ziffern
    }

    /// Nachricht 2 pruefen. Passt der Beweis von drueben, kommt der eigene
    /// zurueck (Nachricht 3), mit `konto`, dem eigenen; sonst steht die
    /// Kopplung auf [`Schritt::Falsch`]. Gehoert drueben zu einem anderen
    /// Konto, steht sie auf [`Schritt::FremdesKonto`].
    pub fn antwort_pruefen(
        &mut self,
        fp_ich: &str,
        fp_tippt: &str,
        stand: &Stand,
        konto: Option<&str>,
    ) -> Result<Pruefung, &'static str> {
        self.aufraeumen();
        let k = self.offen.get_mut(fp_tippt).ok_or(grund::ABGELAUFEN)?;
        let Innen::Zeigt { pake, a, .. } = &mut k.innen else {
            return Err(grund::ABGELAUFEN);
        };
        let (Some(b), Some(beweis)) = (&stand.pake, &stand.beweis) else {
            return Err(grund::ABGELAUFEN);
        };
        let ergebnis = (|| {
            let b = B64.decode(b).map_err(|_| grund::FALSCH)?;
            let beweis = B64.decode(beweis).map_err(|_| grund::FALSCH)?;
            let geheim = pake
                .take()
                .ok_or(grund::ABGELAUFEN)?
                .finish(&b)
                .map_err(|_| grund::FALSCH)?;
            let sitzung = Sitzung::ableiten(&geheim, fp_ich, fp_tippt, a, &b);
            sitzung
                .beweis_tippt(stand.konto.as_deref())
                .verify_slice(&beweis)
                .map_err(|_| grund::FALSCH)?;
            Ok(Pruefung {
                beweis: Beweis {
                    beweis: B64.encode(sitzung.beweis_zeigt(konto).finalize().into_bytes()),
                    konto: konto.map(str::to_string),
                },
                fremd: fremd(konto, stand.konto.as_deref()),
            })
        })();
        match &ergebnis {
            Err(_) => k.schritt = Schritt::Falsch,
            Ok(p) if p.fremd => k.schritt = Schritt::FremdesKonto,
            Ok(_) => {}
        }
        ergebnis
    }

    /// Hat die zeigende Seite noch nichts von drueben?
    pub fn wartet_auf_drueben(&mut self) -> Vec<String> {
        self.aufraeumen();
        self.offen
            .iter()
            .filter(|(_, k)| matches!(k.innen, Innen::Zeigt { .. }) && k.schritt == Schritt::Wartet)
            .map(|(fp, _)| fp.clone())
            .collect()
    }

    // --- Tippt -------------------------------------------------------------

    /// Nimmt dieses Geraet gerade keine Anfragen an?
    pub fn gesperrt(&mut self) -> bool {
        let jetzt = Instant::now();
        self.fehlschlaege
            .retain(|t| jetzt.duration_since(*t) < SPERRE);
        self.fehlschlaege.len() >= FEHLVERSUCHE
    }

    /// Eine Anfrage kam herein.
    pub fn eingang(&mut self, fp_zeigt: &str, anfrage: &Anfrage) -> Result<(), &'static str> {
        self.aufraeumen();
        if self.gesperrt() {
            return Err(grund::GESPERRT);
        }
        if anfrage.v != FASSUNG {
            return Err(grund::AELTER);
        }
        let a = B64.decode(&anfrage.pake).map_err(|_| grund::FALSCH)?;
        // Eine neue Anfrage loest die alte ab. War dort schon eingetippt, ist
        // das ein Fehlschlag wie ein Abbruch -- sonst gaebe jede neue Anfrage
        // dem Anrufer einen weiteren Versuch, der nicht zaehlt.
        self.entfernen(fp_zeigt);
        if self.gesperrt() {
            return Err(grund::GESPERRT);
        }
        self.offen.insert(
            fp_zeigt.to_string(),
            Kopplung {
                name: anfrage.name.clone(),
                schritt: Schritt::Wartet,
                seit: Instant::now(),
                innen: Innen::Tippt { a, antwort: None },
            },
        );
        Ok(())
    }

    /// Der Mensch hat die Ziffern eingetippt. `konto`: das eigene, es geht
    /// mit dem Beweis hinueber.
    pub fn eintippen(
        &mut self,
        fp_ich: &str,
        fp_zeigt: &str,
        getippt: &str,
        konto: Option<&str>,
    ) -> Result<(), &'static str> {
        let passwort = Password::new(ziffern_lesen(getippt)?);
        self.aufraeumen();
        let k = self.offen.get_mut(fp_zeigt).ok_or(grund::ABGELAUFEN)?;
        if k.schritt != Schritt::Wartet {
            return Err(grund::ABGELAUFEN);
        }
        let Innen::Tippt { a, antwort } = &mut k.innen else {
            return Err(grund::ABGELAUFEN);
        };
        let (zeigt, tippt) = kennungen(fp_zeigt, fp_ich);
        let (pake, b) = Spake2::<Ed25519Group>::start_b(&passwort, &zeigt, &tippt);
        // Scheitert `finish`, war A kaputt -- das zaehlt wie falsche Ziffern.
        let Ok(geheim) = pake.finish(a) else {
            k.schritt = Schritt::Falsch;
            self.fehlschlaege.push(Instant::now());
            return Err(grund::FALSCH);
        };
        let sitzung = Sitzung::ableiten(&geheim, fp_zeigt, fp_ich, a, &b);
        let beweis = sitzung.beweis_tippt(konto).finalize().into_bytes().to_vec();
        *antwort = Some(Eingetippt {
            b,
            beweis,
            sitzung,
            konto: konto.map(str::to_string),
        });
        k.schritt = Schritt::Eingetippt;
        Ok(())
    }

    /// Was die zeigende Seite abholt.
    pub fn stand(&mut self, fp_zeigt: &str) -> Stand {
        self.aufraeumen();
        match self.offen.get(fp_zeigt) {
            Some(Kopplung {
                schritt: Schritt::Wartet,
                innen: Innen::Tippt { .. },
                ..
            }) => Stand {
                bekannt: true,
                ..Default::default()
            },
            Some(Kopplung {
                schritt: Schritt::Eingetippt,
                innen:
                    Innen::Tippt {
                        antwort:
                            Some(Eingetippt {
                                b, beweis, konto, ..
                            }),
                        ..
                    },
                ..
            }) => Stand {
                bekannt: true,
                pake: Some(B64.encode(b)),
                beweis: Some(B64.encode(beweis)),
                konto: konto.clone(),
            },
            _ => Stand::default(),
        }
    }

    /// Nachricht 3 pruefen. `Ok(name)`: gekoppelt -- der Aufrufer merkt
    /// sich das Geraet. Ein gueltiger Beweis von einem anderen Konto ist kein
    /// Fehlschlag (die Ziffern stimmten), koppelt aber nicht.
    pub fn beweis_pruefen(
        &mut self,
        fp_zeigt: &str,
        beweis: &Beweis,
    ) -> Result<String, &'static str> {
        self.aufraeumen();
        let k = self.offen.get_mut(fp_zeigt).ok_or(grund::ABGELAUFEN)?;
        let Innen::Tippt {
            antwort:
                Some(Eingetippt {
                    sitzung,
                    konto: mein_konto,
                    ..
                }),
            ..
        } = &k.innen
        else {
            return Err(grund::ABGELAUFEN);
        };
        if k.schritt != Schritt::Eingetippt {
            return Err(grund::ABGELAUFEN);
        }
        let gueltig = B64.decode(&beweis.beweis).ok().is_some_and(|b| {
            sitzung
                .beweis_zeigt(beweis.konto.as_deref())
                .verify_slice(&b)
                .is_ok()
        });
        if gueltig && fremd(mein_konto.as_deref(), beweis.konto.as_deref()) {
            k.schritt = Schritt::FremdesKonto;
            Err(grund::FREMDES_KONTO)
        } else if gueltig {
            k.schritt = Schritt::Fertig;
            Ok(k.name.clone())
        } else {
            k.schritt = Schritt::Falsch;
            self.fehlschlaege.push(Instant::now());
            Err(grund::FALSCH)
        }
    }

    /// Die zeigende Seite bricht ab. Nach dem Eintippen ist das ein
    /// Fehlschlag: So endet auch ein Rateversuch, der daneben lag.
    pub fn abbruch_von_drueben(&mut self, fp_zeigt: &str) {
        self.aufraeumen();
        let Some(k) = self.offen.get_mut(fp_zeigt) else {
            return;
        };
        if !matches!(k.innen, Innen::Tippt { .. }) {
            return;
        }
        if k.eingetippt() {
            k.schritt = Schritt::Falsch;
            self.fehlschlaege.push(Instant::now());
        } else if k.schritt == Schritt::Wartet {
            self.offen.remove(fp_zeigt);
        }
    }

    // --- Beide -------------------------------------------------------------

    /// Den Schritt setzen (die zeigende Seite: fertig, abgelehnt, falsch).
    pub fn setzen(&mut self, fp: &str, schritt: Schritt) {
        if let Some(k) = self.offen.get_mut(fp) {
            k.schritt = schritt;
        }
    }

    /// Den Namen des anderen Geraets, solange die Kopplung offen ist.
    pub fn name(&mut self, fp: &str) -> Option<String> {
        self.aufraeumen();
        self.offen.get(fp).map(|k| k.name.clone())
    }

    pub fn rolle(&mut self, fp: &str) -> Option<Rolle> {
        self.aufraeumen();
        self.offen.get(fp).map(|k| match k.innen {
            Innen::Zeigt { .. } => Rolle::Zeigt,
            Innen::Tippt { .. } => Rolle::Tippt,
        })
    }

    /// Hier abgebrochen, abgelehnt oder geschlossen. Nach dem Eintippen ist
    /// auch das ein Fehlschlag.
    pub fn entfernen(&mut self, fp: &str) {
        if let Some(k) = self.offen.remove(fp) {
            if matches!(k.innen, Innen::Tippt { .. }) && k.eingetippt() {
                self.fehlschlaege.push(Instant::now());
            }
        }
    }

    pub fn alle(&mut self) -> Vec<KopplungAnzeige> {
        self.aufraeumen();
        let mut alle: Vec<_> = self
            .offen
            .iter()
            .map(|(fp, k)| (k.seit, k.anzeige(fp)))
            .collect();
        alle.sort_by_key(|(seit, _)| *seit);
        alle.into_iter().map(|(_, a)| a).collect()
    }

    /// Abgelaufenes entfernen. Lief eine Kopplung nach dem Eintippen ab, ist
    /// das ein Fehlschlag.
    fn aufraeumen(&mut self) {
        let mut fehlschlaege = 0;
        self.offen.retain(|_, k| {
            let gilt = k.seit.elapsed() < KOPPLUNG_GILT;
            if !gilt && matches!(k.innen, Innen::Tippt { .. }) && k.eingetippt() {
                fehlschlaege += 1;
            }
            gilt
        });
        let jetzt = Instant::now();
        for _ in 0..fehlschlaege {
            self.fehlschlaege.push(jetzt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZEIGT: &str = "AAAA";
    const TIPPT: &str = "BBBB";

    /// Ein Durchlauf ohne Netz; `getippt` ist, was am tippenden Geraet
    /// eingegeben wird (`None`: die richtigen Ziffern).
    fn durchlauf(getippt: Option<&str>) -> (Kopplungen, Kopplungen, Result<String, &'static str>) {
        let mut zeigt = Kopplungen::default();
        let mut tippt = Kopplungen::default();
        let beginn = Beginn::neu(ZEIGT, TIPPT);
        tippt.eingang(ZEIGT, &beginn.anfrage("Mac")).unwrap();
        let ziffern = zeigt.zeigt(TIPPT, "Tablet", beginn);
        tippt
            .eintippen(TIPPT, ZEIGT, getippt.unwrap_or(&ziffern), Some("K1"))
            .unwrap();
        let stand = tippt.stand(ZEIGT);
        let ergebnis = zeigt
            .antwort_pruefen(ZEIGT, TIPPT, &stand, Some("K1"))
            .and_then(|p| tippt.beweis_pruefen(ZEIGT, &p.beweis));
        (zeigt, tippt, ergebnis)
    }

    #[test]
    fn mit_den_richtigen_ziffern_koppeln_sich_beide() {
        let (_, mut tippt, ergebnis) = durchlauf(None);
        assert_eq!(ergebnis, Ok("Mac".into()));
        assert_eq!(tippt.alle()[0].schritt, Schritt::Fertig);
        assert!(!tippt.gesperrt());
    }

    #[test]
    fn falsche_ziffern_fallen_auf_der_zeigenden_seite_auf() {
        let (mut zeigt, mut tippt, ergebnis) = durchlauf(Some("000000"));
        // Mit Wahrscheinlichkeit 1:1 000 000 hat der Wuerfel 000 000 gezeigt.
        assert_eq!(ergebnis, Err(grund::FALSCH));
        assert_eq!(zeigt.alle()[0].schritt, Schritt::Falsch);
        // Das zeigende Geraet bricht ab -- drueben zaehlt das.
        tippt.abbruch_von_drueben(ZEIGT);
        assert_eq!(tippt.alle()[0].schritt, Schritt::Falsch);
        assert_eq!(tippt.fehlschlaege.len(), 1);
    }

    #[test]
    fn wer_dazwischensitzt_hat_einen_versuch_und_dann_ist_pause() {
        let mut tippt = Kopplungen::default();
        for versuch in 0..FEHLVERSUCHE {
            assert!(!tippt.gesperrt(), "Versuch {versuch} kommt noch an");
            // Der Angreifer raet Ziffern und rechnet A damit ...
            let falsch = Beginn::neu("MMMM", TIPPT);
            tippt.eingang("MMMM", &falsch.anfrage("Mac")).unwrap();
            // ... der Mensch tippt, was das echte Geraet zeigt ...
            tippt.eintippen(TIPPT, "MMMM", "123 456", None).unwrap();
            // ... und der Angreifer hat keinen gueltigen Beweis.
            let falscher = Beweis {
                beweis: B64.encode([0u8; 32]),
                konto: None,
            };
            assert_eq!(tippt.beweis_pruefen("MMMM", &falscher), Err(grund::FALSCH));
            tippt.entfernen("MMMM");
        }
        assert!(tippt.gesperrt());
        let beginn = Beginn::neu(ZEIGT, TIPPT);
        assert_eq!(
            tippt.eingang(ZEIGT, &beginn.anfrage("Mac")),
            Err(grund::GESPERRT)
        );
    }

    #[test]
    fn eine_neue_anfrage_nach_dem_eintippen_zaehlt_als_fehlschlag() {
        let mut tippt = Kopplungen::default();
        for _ in 0..FEHLVERSUCHE {
            let falsch = Beginn::neu("MMMM", TIPPT);
            tippt.eingang("MMMM", &falsch.anfrage("Mac")).unwrap();
            tippt.eintippen(TIPPT, "MMMM", "123 456", None).unwrap();
        }
        // Statt abzubrechen, fragt der Angreifer einfach neu.
        let noch_eine = Beginn::neu("MMMM", TIPPT).anfrage("Mac");
        assert_eq!(tippt.eingang("MMMM", &noch_eine), Err(grund::GESPERRT));
    }

    #[test]
    fn eine_neue_anfrage_vor_dem_eintippen_zaehlt_nicht() {
        let mut tippt = Kopplungen::default();
        for _ in 0..FEHLVERSUCHE + 2 {
            let a = Beginn::neu(ZEIGT, TIPPT).anfrage("Mac");
            assert_eq!(tippt.eingang(ZEIGT, &a), Ok(()));
        }
    }

    #[test]
    fn ein_fremder_fingerabdruck_im_spake2_passt_nicht() {
        // Das zeigende Geraet glaubt, mit MMMM zu sprechen (dessen Zertifikat
        // es sah); drueben steht TIPPT. Gleiche Ziffern helfen dann nicht.
        let mut zeigt = Kopplungen::default();
        let mut tippt = Kopplungen::default();
        let beginn = Beginn::neu(ZEIGT, "MMMM");
        tippt.eingang(ZEIGT, &beginn.anfrage("Mac")).unwrap();
        let ziffern = zeigt.zeigt("MMMM", "Tablet", beginn);
        tippt.eintippen(TIPPT, ZEIGT, &ziffern, None).unwrap();
        let stand = tippt.stand(ZEIGT);
        assert_eq!(
            zeigt.antwort_pruefen(ZEIGT, "MMMM", &stand, None).err(),
            Some(grund::FALSCH)
        );
    }

    /// Beide Seiten mit eigenem Konto: `zeigt`/`tippt` als Kontosiegel.
    fn mit_konten(
        zeigt_konto: Option<&str>,
        tippt_konto: Option<&str>,
    ) -> (Kopplungen, Kopplungen, bool, Result<String, &'static str>) {
        let mut zeigt = Kopplungen::default();
        let mut tippt = Kopplungen::default();
        let beginn = Beginn::neu(ZEIGT, TIPPT);
        tippt.eingang(ZEIGT, &beginn.anfrage("S7")).unwrap();
        let ziffern = zeigt.zeigt(TIPPT, "Tablet", beginn);
        tippt
            .eintippen(TIPPT, ZEIGT, &ziffern, tippt_konto)
            .unwrap();
        let p = zeigt
            .antwort_pruefen(ZEIGT, TIPPT, &tippt.stand(ZEIGT), zeigt_konto)
            .unwrap();
        let ergebnis = tippt.beweis_pruefen(ZEIGT, &p.beweis);
        (zeigt, tippt, p.fremd, ergebnis)
    }

    #[test]
    fn zwei_konten_koppeln_sich_nicht() {
        let (mut zeigt, mut tippt, fremd, ergebnis) = mit_konten(Some("beispiel"), Some("tiffy"));
        assert!(fremd);
        assert_eq!(ergebnis, Err(grund::FREMDES_KONTO));
        assert_eq!(zeigt.alle()[0].schritt, Schritt::FremdesKonto);
        assert_eq!(tippt.alle()[0].schritt, Schritt::FremdesKonto);
        // Die Ziffern stimmten -- kein Fehlschlag, keine Sperre.
        assert!(tippt.fehlschlaege.is_empty());
    }

    #[test]
    fn ein_geraet_ohne_konto_darf_koppeln() {
        for (a, b) in [(None, Some("tiffy")), (Some("tiffy"), None), (None, None)] {
            let (_, _, fremd, ergebnis) = mit_konten(a, b);
            assert!(!fremd);
            assert_eq!(ergebnis, Ok("S7".into()));
        }
        let (_, _, fremd, ergebnis) = mit_konten(Some("tiffy"), Some("tiffy"));
        assert!(!fremd);
        assert!(ergebnis.is_ok());
    }

    #[test]
    fn ein_untergeschobenes_konto_bricht_den_beweis() {
        // Wer das Konto unterwegs austauscht, um doch zu koppeln, macht den
        // Beweis ungueltig.
        let mut zeigt = Kopplungen::default();
        let mut tippt = Kopplungen::default();
        let beginn = Beginn::neu(ZEIGT, TIPPT);
        tippt.eingang(ZEIGT, &beginn.anfrage("S7")).unwrap();
        let ziffern = zeigt.zeigt(TIPPT, "Tablet", beginn);
        tippt
            .eintippen(TIPPT, ZEIGT, &ziffern, Some("tiffy"))
            .unwrap();
        let mut stand = tippt.stand(ZEIGT);
        stand.konto = Some("beispiel".into());
        assert_eq!(
            zeigt
                .antwort_pruefen(ZEIGT, TIPPT, &stand, Some("beispiel"))
                .err(),
            Some(grund::FALSCH)
        );
    }

    #[test]
    fn vor_dem_eintippen_gibt_es_nichts_abzuholen() {
        let mut tippt = Kopplungen::default();
        let beginn = Beginn::neu(ZEIGT, TIPPT);
        tippt.eingang(ZEIGT, &beginn.anfrage("Mac")).unwrap();
        let s = tippt.stand(ZEIGT);
        assert!(s.bekannt && s.pake.is_none() && s.beweis.is_none());
        // Ein Abbruch vor dem Eintippen zaehlt nicht.
        tippt.abbruch_von_drueben(ZEIGT);
        assert!(tippt.alle().is_empty());
        assert!(tippt.fehlschlaege.is_empty());
    }

    #[test]
    fn eine_andere_fassung_wird_abgewiesen() {
        let mut tippt = Kopplungen::default();
        let mut anfrage = Beginn::neu(ZEIGT, TIPPT).anfrage("Mac");
        anfrage.v = 2;
        assert_eq!(tippt.eingang(ZEIGT, &anfrage), Err(grund::AELTER));
    }

    #[test]
    fn ziffern_sind_sechs_und_gleichverteilt_formatiert() {
        let z = ziffern_wuerfeln();
        assert_eq!(z.len(), 7);
        assert_eq!(ziffern_lesen(&z).unwrap().len(), 6);
        assert_eq!(ziffern_lesen("12a456"), Err(grund::ZIFFERN));
        assert_eq!(ziffern_lesen("12345"), Err(grund::ZIFFERN));
        assert_eq!(ziffern_lesen("123-456"), Ok("123456".into()));
    }
}
