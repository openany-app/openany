//! Wer darf was, und wie viel -- an einer Stelle, bevor eine Anfrage ihren
//! Weg nimmt (dienst.rs).
//!
//! Den Dienst erreicht jedes Geraet im selben WLAN. Zwei Dinge haengen daran:
//!
//! - **Die Berechtigung.** [`zutritt`] nennt zu jedem Weg, wer ihn gehen
//!   darf. Ein Weg, der dort fehlt, wird nicht beantwortet: Wer einen neuen
//!   anlegt, muss sich entscheiden, und vergessen heisst zu, nicht offen.
//!   Fuer [`Zutritt::Mitglied`] prueft der Weg selbst nach -- in welchem
//!   Projekt jemand Mitglied sein muss, steht erst im Inhalt der Anfrage.
//! - **Die Menge.** Ein fremdes Geraet soll weder den Arbeitsspeicher fuellen
//!   noch Verbindungen offenhalten, bis nichts mehr geht. Deshalb hat jede
//!   Anfrage eine Grenze, grosse von nicht gekoppelten Geraeten nehmen sich
//!   Plaetze ([`GROSSE`]), und Verbindungen sind gezaehlt ([`Verbindungen`]).

use bytes::Bytes;
use http_body_util::BodyExt;
use hyper::body::{Body, Incoming};
use hyper::Request;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Semaphore;

/// Wer einen Weg gehen darf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Zutritt {
    /// Jedes Geraet im lokalen Netz: koppeln, einladen, anschreiben. Was es
    /// damit darf, entscheidet der Ablauf dahinter.
    Jeder,
    /// Ein Geraet eines Projektmitglieds. Geprueft wird im Weg selbst.
    Mitglied,
    /// Nur eigene, gekoppelte Geraete.
    Gekoppelt,
}

const MIB: usize = 1024 * 1024;

impl Zutritt {
    /// So gross darf der Inhalt einer Anfrage hoechstens sein.
    fn grenze(self) -> usize {
        match self {
            Zutritt::Jeder => MIB,
            // Ganze Notizen, Whiteboards und Stapel von Chat-Nachrichten.
            Zutritt::Mitglied => 64 * MIB,
            // 500 Eintraege samt Notiztexten in einem Stueck.
            Zutritt::Gekoppelt => 256 * MIB,
        }
    }
}

/// Wer `pfad` gehen darf. `None`: Diesen Weg gibt es nicht.
pub(crate) fn zutritt(pfad: &str) -> Option<Zutritt> {
    use Zutritt::*;
    let rest = pfad.strip_prefix("/openany/v1/")?;
    Some(match rest {
        "koppeln" | "koppeln/stand" | "koppeln/beweis" | "koppeln/abbrechen" => Jeder,
        "einladung" | "einladung/aufdecken" | "einladung/stand" | "einladung/abbrechen" => Jeder,
        "wer" | "nachricht" => Jeder,
        // Die ganze Mitgliederliste reist mit; angenommen wird sie nur nach
        // einer hier bestaetigten Einladung.
        "einladung/aufnahme" | "kontakt/aufnahme" => Mitglied,
        "projekt/stand" | "projekt/inhalt" | "projekt/liste" | "projekt/chat" => Mitglied,
        "projekt/notiz/sperren" | "projekt/notiz/speichern" | "projekt/notiz/entsperren" => {
            Mitglied
        }
        _ if rest.starts_with("projekt/notiz/sitzung/") => Mitglied,
        "person" | "geheimnisse" | "konto" | "konto/freischalten" => Gekoppelt,
        _ if rest.starts_with("abgleich/") => Gekoppelt,
        _ => return None,
    })
}

/// Wie lange ein Inhalt zwischen zwei Stuecken stocken darf ...
const STOCKT: Duration = Duration::from_secs(30);
/// ... und wie lange er von einem nicht gekoppelten Geraet insgesamt braucht.
const INSGESAMT: Duration = Duration::from_secs(180);

/// Plaetze fuer Inhalte ueber 1 MiB von nicht gekoppelten Geraeten. Mit der
/// Grenze zusammen steht damit fest, wie viel Speicher sie hoechstens
/// belegen.
static GROSSE: Semaphore = Semaphore::const_new(2);

/// Den Inhalt einer Anfrage lesen, hoechstens so viel, wie ihr Weg erlaubt.
/// `None`: zu gross, abgebrochen oder zu langsam.
pub(crate) async fn koerper(anfrage: Request<Incoming>) -> Option<Bytes> {
    let zutritt = zutritt(anfrage.uri().path())?;
    lesen(anfrage.into_body(), zutritt).await
}

async fn lesen<B>(koerper: B, zutritt: Zutritt) -> Option<Bytes>
where
    B: Body<Data = Bytes> + Unpin,
{
    if zutritt == Zutritt::Gekoppelt {
        return stueckweise(koerper, zutritt).await;
    }
    tokio::time::timeout(INSGESAMT, stueckweise(koerper, zutritt))
        .await
        .ok()?
}

async fn stueckweise<B>(mut koerper: B, zutritt: Zutritt) -> Option<Bytes>
where
    B: Body<Data = Bytes> + Unpin,
{
    let grenze = zutritt.grenze();
    let mut platz = None;
    let mut aus = Vec::new();
    while let Some(stueck) = tokio::time::timeout(STOCKT, koerper.frame()).await.ok()? {
        let Ok(daten) = stueck.ok()?.into_data() else {
            continue;
        };
        let danach = aus.len() + daten.len();
        if danach > grenze {
            return None;
        }
        if danach > MIB && zutritt != Zutritt::Gekoppelt && platz.is_none() {
            platz = Some(GROSSE.acquire().await.ok()?);
        }
        aus.extend_from_slice(&daten);
    }
    Some(aus.into())
}

/// Offene Verbindungen, insgesamt und je Adresse.
#[derive(Clone, Default)]
pub(crate) struct Verbindungen(Arc<Mutex<HashMap<IpAddr, usize>>>);

/// So viele Verbindungen nimmt der Dienst zugleich an ...
const VERBINDUNGEN: usize = 256;
/// ... und so viele von einer Adresse.
const JE_ADRESSE: usize = 32;

/// Eine gezaehlte Verbindung; mit ihr geht ihr Platz.
pub(crate) struct Platz {
    alle: Verbindungen,
    adresse: IpAddr,
}

impl Verbindungen {
    pub(crate) fn nehmen(&self, adresse: IpAddr) -> Option<Platz> {
        let mut z = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if z.values().sum::<usize>() >= VERBINDUNGEN {
            return None;
        }
        let n = z.entry(adresse).or_default();
        if *n >= JE_ADRESSE {
            return None;
        }
        *n += 1;
        Some(Platz {
            alle: self.clone(),
            adresse,
        })
    }
}

impl Drop for Platz {
    fn drop(&mut self) {
        let mut z = self.alle.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = z.get_mut(&self.adresse) {
            *n -= 1;
            if *n == 0 {
                z.remove(&self.adresse);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::Full;

    #[test]
    fn jeder_weg_des_dienstes_hat_einen_zutritt() {
        for quelle in [
            include_str!("dienst.rs"),
            include_str!("abgleich.rs"),
            include_str!("anruf.rs"),
        ] {
            for teil in quelle.split("\"/openany/v1/").skip(1) {
                let rest = teil.split('"').next().unwrap();
                let pfad = format!("/openany/v1/{}", rest.replace("{was}", "x"));
                // Reine Anfaenge (`starts_with`) stehen nicht fuer einen Weg.
                if !pfad.ends_with('/') {
                    assert!(zutritt(&pfad).is_some(), "{pfad} fehlt in zutritt()");
                }
            }
        }
        assert_eq!(zutritt("/openany/v1/gibt-es-nicht"), None);
        assert_eq!(zutritt("/anderes"), None);
        assert_eq!(zutritt("/openany/v1/geheimnisse"), Some(Zutritt::Gekoppelt));
    }

    #[tokio::test]
    async fn die_grenze_haengt_am_zutritt() {
        let inhalt = |n: usize| Full::new(Bytes::from(vec![b'x'; n]));
        let l = |n, z| async move { lesen(inhalt(n), z).await.map(|b| b.len()) };
        assert_eq!(l(MIB, Zutritt::Jeder).await, Some(MIB));
        assert_eq!(l(MIB + 1, Zutritt::Jeder).await, None);
        assert_eq!(l(MIB + 1, Zutritt::Mitglied).await, Some(MIB + 1));
        assert_eq!(l(64 * MIB + 1, Zutritt::Mitglied).await, None);
        assert_eq!(
            l(64 * MIB + 1, Zutritt::Gekoppelt).await,
            Some(64 * MIB + 1)
        );
        assert_eq!(GROSSE.available_permits(), 2, "Plaetze wieder frei");
    }

    #[test]
    fn eine_adresse_belegt_nicht_alles() {
        let v = Verbindungen::default();
        let (a, b) = (IpAddr::from([10, 0, 0, 1]), IpAddr::from([10, 0, 0, 2]));
        let mut plaetze: Vec<_> = (0..JE_ADRESSE).map(|_| v.nehmen(a).unwrap()).collect();
        assert!(v.nehmen(a).is_none());
        assert!(v.nehmen(b).is_some(), "andere kommen noch durch");
        plaetze.pop();
        assert!(v.nehmen(a).is_some());
    }
}
