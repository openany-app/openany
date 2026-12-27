//! Der eigene Dienst jedes Geraets: HTTPS mit gegenseitiger
//! Zertifikatspruefung, fuer Koppeln und Abgleich.
//!
//! **Ein eigener Port neben LocalSend** ([`DIENST_PORT`]). LocalSends Server
//! kennt nur seine eigenen Wege und laesst keine weiteren zu. Gefunden wird
//! weiter ueber LocalSend; gesprochen wird hier.
//!
//! **Wer anruft, steht im Zertifikat.** Jede Anfrage traegt den Fingerabdruck
//! des Anrufers aus dem TLS-Handschlag, nicht aus dem Inhalt -- er laesst sich
//! also nicht behaupten.

mod einladung;
mod konto;
mod kopplung;
mod nachricht;
mod projekt;

use crate::einlass::{Verbindungen, Zutritt};
use crate::koppeln::{self, Kopplungen};
use crate::tls::{dienst_konfiguration, fingerabdruck};
use crate::Identitaet;
use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio_rustls::TlsAcceptor;

/// Der Port des Dienstes -- einer neben LocalSends 53317.
pub const DIENST_PORT: u16 = 53318;

/// Besorgt ein Original, das hier nur „bei Bedarf" liegt -- vom Server oder
/// einem eigenen gepaarten Geraet. Damit kann ein Geraet auch weitergeben,
/// was es selbst noch nicht heruntergeladen hat.
#[async_trait::async_trait]
pub trait Besorger: Send + Sync {
    async fn besorgen(&self, abdruck: String, groesse: u64) -> Result<(), String>;
}

/// Die Antwort auf jeden Weg fuer gekoppelte Geraete (einlass.rs), solange
/// dieses Geraet den Anrufer nicht als gekoppelt kennt -- gleich nach dem
/// Koppeln kann das einen Augenblick dauern.
pub const NICHT_GEKOPPELT: &str = "Not linked.";

/// So lange darf der TLS-Handschlag dauern.
const HANDSCHLAG: Duration = Duration::from_secs(15);
/// So lange darf eine Verbindung ohne Anfrage offen bleiben. Laenger, als
/// `anruf.rs` seine vorhaelt (90 s): Schloesse der Dienst zuerst, traefe
/// womoeglich eine Anfrage auf eine tote Verbindung.
const RUHT: Duration = Duration::from_secs(120);
/// Pause, wenn das System gerade keine Verbindung hergibt.
const ATEM: Duration = Duration::from_millis(200);

/// Der Anmeldename eines Kontos (`/openany/v1/konto`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kontoname {
    pub name: String,
}

/// Was ein gekoppeltes Geraet zum Freischalten schickt
/// (`/openany/v1/konto/freischalten`): die Anfrage bei anyid und die Ziffern,
/// die es sonst angezeigt haette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Freischaltwunsch {
    pub anfrage: String,
    pub ziffern: String,
}

/// Was der Dienst von der Anwendung wissen und ihr sagen muss.
pub trait Gastgeber: Send + Sync + 'static {
    fn mein_name(&self) -> String;
    /// Eine Kopplung ist fertig: das andere Geraet dauerhaft merken.
    fn gepaart(&self, fingerabdruck: &str, name: &str);
    /// Ist dieses Geraet schon gepaart?
    fn ist_gepaart(&self, fingerabdruck: &str) -> bool;
    /// Beim Koppeln hat sich gezeigt: `fingerabdruck` gehoert zu einem
    /// anderen Konto (koppeln.rs). Steht es in der eigenen Person -- etwa nach
    /// einem frueheren Paaren --, gehoert es dort heraus.
    fn fremdes_geraet(&self, _fingerabdruck: &str) {}
    /// Zu welchem Konto dieses Geraet gehoert -- sein oeffentliches
    /// Kontosiegel. Koppeln geht nur zwischen Geraeten desselben Kontos
    /// (koppeln.rs). `None`: ohne Konto, oder es kennt sein Siegel noch nicht.
    fn konto(&self) -> Option<String> {
        None
    }
    /// Der Geheimnis-Stand dieses Geraets fuer ein GEKOPPELTES Geraet
    /// (docs/plan-geraetepaket.md im openany-Repo): Postfaecher, Matrix,
    /// bestaetigte Kontakte. Die Form gehoert der Anwendung; der Dienst gibt
    /// ihn nur weiter. `None`: Dieses Geraet teilt keine.
    fn geheimnisse(&self) -> Option<serde_json::Value> {
        None
    }
    /// Der Anmeldename des Kontos dieses Geraets -- fuer ein GEKOPPELTES
    /// Geraet ohne Konto, das sich ueber dieses anmelden will
    /// (docs/plan-geraetepaket.md, K5-6). `None`: ohne Konto.
    fn kontoname(&self) -> Option<String> {
        None
    }
    /// Ein gekoppeltes Geraet bittet, seine Anmeldung bei anyid mit diesen
    /// Ziffern freizuschalten -- dieselbe Freischaltung wie per Hand, nur
    /// tippt niemand: Die Ziffern kommen ueber die bewiesene Verbindung.
    /// `true`: angenommen (die Anwendung schaltet im Hintergrund frei).
    fn freischalten(&self, _anrufer: &str, _wunsch: Freischaltwunsch) -> bool {
        false
    }
    /// Der Speicher fuer den Abgleich. `None`: Dieses Geraet paart nur.
    fn speicher(&self) -> Option<crate::abgleich::GemeinsamerSpeicher> {
        None
    }
    /// Die Inhaltsablage -- ohne sie liefert dieses Geraet keine Dateiinhalte.
    fn inhalte(&self) -> Option<std::sync::Arc<openany_store::Inhalte>> {
        None
    }
    /// Ein anderes Geraet hat hier etwas geaendert -- die Oberflaeche soll
    /// neu lesen, auch wenn hier niemand getippt hat.
    fn angenommen(&self) {}
    /// Die Person hinter diesem Geraet (person.rs). `None`: noch keine --
    /// dann tauscht dieses Geraet keine aus.
    fn person(&self) -> Option<crate::Person> {
        None
    }
    fn person_merken(&self, _person: crate::Person) {}
    /// Offene Einladungen in lokale Projekte (einladen.rs). `None`: Dieses
    /// Geraet nimmt keine an.
    fn einladungen(&self) -> Option<crate::einladen::GemeinsameEinladungen> {
        None
    }
    /// Die Person eines ANDEREN Menschen merken (Mitglied eines Projekts) --
    /// fuer seine weiteren Geraete.
    fn person_fremd_merken(&self, _person: crate::Person) {}
    /// Ein lokales Projekt wurde hier aufgenommen -- die Oberflaeche liest neu.
    fn projekt_aufgenommen(&self) {}
    /// Ein Kontakt ist vor Ort per 6 Ziffern bestaetigt (einladen.rs,
    /// `KONTAKT`): die Person, gebunden an das Geraet `geraet`.
    fn kontakt_bestaetigt(&self, _person: crate::Person, _geraet: &str) {}
    /// Neue Chat-Nachrichten sind angekommen -- die Oberflaeche zeigt sie.
    fn chat_angekommen(&self) {}
    /// Darf diese Direktnachricht hier ankommen (direkt.rs)? Sie ist schon
    /// geprueft: echt und vom Geraet `anrufer`. Der Gastgeber entscheidet den
    /// Rest -- an diese Person? blockiert? gibt sich jemand als Bekannter
    /// aus? Anfragen erlaubt, Grenze erreicht? -- und merkt sich, ueber
    /// welches Geraet die Person erreichbar ist. Der Fehler ist eine Kennung
    /// aus `direkt::grund`.
    fn direkt_annehmen(
        &self,
        _n: &crate::direkt::DirektNachricht,
        _anrufer: &str,
    ) -> Result<(), String> {
        Err(crate::direkt::grund::NICHT_ANGENOMMEN.into())
    }
    /// Eine Direktnachricht ist abgelegt (fuer den Zaehler der Oberflaeche).
    fn direkt_angekommen(&self) {}
    /// Die Sperren fuer Notizen, die dieses Geraet zum Bearbeiten freigibt.
    /// `None`: Hier wird nichts gesperrt -- und also nichts bearbeitet.
    fn sperren(&self) -> Option<crate::sperren::GemeinsameSperren> {
        None
    }
    /// Die Sitzungen zum gemeinsamen Schreiben (sitzungen.rs). `None`: Hier
    /// schreibt niemand mit.
    fn sitzungen(&self) -> Option<crate::sitzungen::GemeinsameSitzungen> {
        None
    }
    /// Wer fehlende Originale besorgt. `None`: Was hier fehlt, fehlt.
    fn besorger(&self) -> Option<Arc<dyn Besorger>> {
        None
    }
    /// Wer Mitglieder von SERVER-Projekten erkennt (sitzungen.rs,
    /// docs/plan-whiteboard.md W3a). `None`: Sitzungen nur in lokalen
    /// Projekten und zwischen eigenen Geraeten.
    fn server_pruefer(&self) -> Option<Arc<dyn crate::sitzungen::ServerPruefer>> {
        None
    }
    /// Gehoert die Person `id` nachweislich zum Konto `konto` -- und nennt
    /// kein anderes Konto dieselbe? Nur dann darf ihr Konto einer schon
    /// bekannten Person ein weiteres Geraet geben (projektnah.rs).
    fn person_ist_konto(&self, _id: &str, _konto: &str) -> bool {
        false
    }
    /// Eine bekannte Person -- die eigene oder die eines Mitglieds, auch
    /// unter einer frueheren Id.
    fn person_von(&self, id: &str) -> Option<crate::Person> {
        self.person()
            .filter(|p| p.personen_id == id || p.frueher.iter().any(|f| f == id))
    }
}

/// Eine freigegebene Notiz bearbeiten (sperren.rs).
#[derive(Serialize, Deserialize)]
pub struct NotizPost {
    pub projekt: String,
    /// Die zk_id der Notiz (auf dem fuehrenden Geraet).
    pub notiz: String,
    #[serde(default)]
    pub titel: Option<String>,
    #[serde(default)]
    pub inhalt: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NotizInhalt {
    pub titel: String,
    pub inhalt: String,
    pub geaendert_at: String,
}

#[derive(Serialize, Deserialize)]
pub struct ChatPost {
    pub projekt: String,
    pub nachrichten: Vec<crate::chat::Nachricht>,
    /// Anheften, Loesen, Loeschen (E4). Aeltere Geraete schicken keine.
    #[serde(default)]
    pub aktionen: Vec<crate::chat::Aktion>,
}

/// Was ein Weg zurueckgibt.
pub(crate) type Antwort = Response<Full<Bytes>>;

pub type GemeinsameKopplungen = Arc<Mutex<Kopplungen>>;

pub struct Dienst {
    pub port: u16,
    _halt: oneshot::Sender<()>,
}

impl Dienst {
    pub async fn starten(
        ident: &Identitaet,
        port: u16,
        kopplungen: GemeinsameKopplungen,
        gastgeber: Arc<dyn Gastgeber>,
    ) -> Result<Self, String> {
        let konfiguration = dienst_konfiguration(&ident.zertifikat_pem, &ident.schluessel_pem)
            .map_err(|e| e.to_string())?;
        let annehmer = TlsAcceptor::from(Arc::new(konfiguration));
        let lauscher = TcpListener::bind(("0.0.0.0", port))
            .await
            .map_err(|e| e.to_string())?;
        let port = lauscher.local_addr().map_err(|e| e.to_string())?.port();
        let ich = ident.fingerabdruck.clone();
        let ident = Arc::new(ident.clone());
        let (halt, mut halt_rx) = oneshot::channel::<()>();

        let verbindungen = Verbindungen::default();
        tokio::spawn(async move {
            loop {
                let (tcp, von) = tokio::select! {
                    angenommen = lauscher.accept() => match angenommen {
                        Ok(v) => v,
                        Err(_) => {
                            tokio::time::sleep(ATEM).await;
                            continue;
                        }
                    },
                    _ = &mut halt_rx => return,
                };
                let Some(platz) = verbindungen.nehmen(von.ip()) else {
                    continue;
                };
                let annehmer = annehmer.clone();
                let kopplungen = kopplungen.clone();
                let gastgeber = gastgeber.clone();
                let ich = ich.clone();
                let ident = ident.clone();
                tokio::spawn(async move {
                    let _platz = platz;
                    let Ok(Ok(tls)) = tokio::time::timeout(HANDSCHLAG, annehmer.accept(tcp)).await
                    else {
                        return;
                    };
                    let Some(anrufer) = tls
                        .get_ref()
                        .1
                        .peer_certificates()
                        .and_then(|k| k.first())
                        .map(fingerabdruck)
                    else {
                        return;
                    };
                    let dienst = hyper::service::service_fn(move |anfrage| {
                        let kopplungen = kopplungen.clone();
                        let gastgeber = gastgeber.clone();
                        let anrufer = anrufer.clone();
                        let ich = ich.clone();
                        let ident = ident.clone();
                        async move {
                            Ok::<_, std::convert::Infallible>(
                                beantworten(
                                    anfrage,
                                    &anrufer,
                                    &ich,
                                    &ident,
                                    &kopplungen,
                                    gastgeber.as_ref(),
                                )
                                .await,
                            )
                        }
                    });
                    let _ = hyper::server::conn::http1::Builder::new()
                        .timer(TokioTimer::new())
                        .header_read_timeout(RUHT)
                        .serve_connection(TokioIo::new(tls), dienst)
                        .await;
                });
            }
        });

        Ok(Self { port, _halt: halt })
    }
}

pub(crate) fn json<T: Serialize>(status: StatusCode, wert: &T) -> Antwort {
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from(
            serde_json::to_vec(wert).unwrap_or_default(),
        )))
        .unwrap_or_default()
}

pub(crate) fn fehler(status: StatusCode, meldung: &str) -> Antwort {
    json(status, &serde_json::json!({ "message": meldung }))
}

pub(crate) async fn lesen<T: for<'a> Deserialize<'a>>(anfrage: Request<Incoming>) -> Option<T> {
    let bytes = crate::einlass::koerper(anfrage).await?;
    serde_json::from_slice(&bytes).ok()
}

/// Zu jedem Weg seine Antwort. Wer ihn gehen darf, sagt einlass.rs; ein Weg,
/// der dort fehlt, kommt hier nicht an.
async fn beantworten(
    anfrage: Request<Incoming>,
    anrufer: &str,
    ich: &str,
    ident: &Identitaet,
    kopplungen: &GemeinsameKopplungen,
    gastgeber: &dyn Gastgeber,
) -> Antwort {
    match crate::einlass::zutritt(anfrage.uri().path()) {
        None => return fehler(StatusCode::NOT_FOUND, "Unbekannt."),
        Some(Zutritt::Gekoppelt) if !gastgeber.ist_gepaart(anrufer) => {
            return fehler(StatusCode::FORBIDDEN, NICHT_GEKOPPELT);
        }
        Some(_) => {}
    }
    if crate::abgleich::ist_abgleich(anfrage.uri().path()) {
        return crate::abgleich::beantworten(anfrage, anrufer, gastgeber).await;
    }

    match (
        anfrage.method().clone(),
        anfrage.uri().path().to_string().as_str(),
    ) {
        // Fuer jedes Geraet im Netz.
        (Method::POST, "/openany/v1/koppeln") => {
            kopplung::anfragen(anfrage, anrufer, kopplungen, gastgeber).await
        }
        (Method::GET, "/openany/v1/koppeln/stand") => kopplung::stand(anrufer, kopplungen),
        (Method::POST, "/openany/v1/koppeln/beweis") => {
            kopplung::beweis(anfrage, anrufer, kopplungen, gastgeber).await
        }
        (Method::POST, "/openany/v1/koppeln/abbrechen") => {
            kopplung::abbrechen(anrufer, kopplungen, gastgeber)
        }
        (Method::POST, "/openany/v1/einladung") => {
            einladung::anfragen(anfrage, anrufer, gastgeber).await
        }
        (Method::POST, "/openany/v1/einladung/aufdecken") => {
            einladung::aufdecken(anfrage, anrufer, ich, gastgeber).await
        }
        (Method::GET, "/openany/v1/einladung/stand") => einladung::stand(anrufer, gastgeber),
        (Method::POST, "/openany/v1/einladung/abbrechen") => {
            einladung::abbrechen(anrufer, gastgeber)
        }
        (Method::GET, "/openany/v1/wer") => nachricht::wer(gastgeber),
        (Method::POST, "/openany/v1/nachricht") => {
            nachricht::annehmen(anfrage, anrufer, gastgeber).await
        }

        // Nach einer hier bestaetigten Einladung.
        (Method::POST, "/openany/v1/einladung/aufnahme") => {
            einladung::aufnahme(anfrage, anrufer, ich, gastgeber).await
        }
        (Method::POST, "/openany/v1/kontakt/aufnahme") => {
            einladung::kontakt_aufnehmen(anfrage, anrufer, gastgeber).await
        }

        // Fuer Geraete von Projektmitgliedern; das prueft jeder Weg selbst.
        (Method::POST, "/openany/v1/projekt/stand") => {
            projekt::stand(anfrage, anrufer, gastgeber).await
        }
        (Method::GET, "/openany/v1/projekt/inhalt") => {
            projekt::inhalt(anfrage, anrufer, gastgeber).await
        }
        (Method::POST, "/openany/v1/projekt/liste") => {
            projekt::liste(anfrage, anrufer, gastgeber).await
        }
        (Method::POST, "/openany/v1/projekt/chat") => {
            projekt::chat(anfrage, anrufer, gastgeber).await
        }
        (Method::POST, "/openany/v1/projekt/notiz/sperren")
        | (Method::POST, "/openany/v1/projekt/notiz/speichern")
        | (Method::POST, "/openany/v1/projekt/notiz/entsperren") => {
            let pfad = anfrage.uri().path().to_string();
            projekt::notiz_bearbeiten(&pfad, anfrage, anrufer, gastgeber).await
        }
        (Method::POST, p) if p.starts_with("/openany/v1/projekt/notiz/sitzung/") => {
            let pfad = p.to_string();
            crate::sitzungen::http::beantworten(&pfad, anfrage, anrufer, gastgeber).await
        }

        // Nur fuer gekoppelte Geraete.
        (Method::POST, "/openany/v1/person") => {
            konto::person(anfrage, anrufer, ident, gastgeber).await
        }
        (Method::GET, "/openany/v1/geheimnisse") => konto::geheimnisse(gastgeber),
        (Method::GET, "/openany/v1/konto") => konto::name(gastgeber),
        (Method::POST, "/openany/v1/konto/freischalten") => {
            konto::freischalten(anfrage, anrufer, gastgeber).await
        }

        _ => fehler(StatusCode::NOT_FOUND, "Unbekannt."),
    }
}
