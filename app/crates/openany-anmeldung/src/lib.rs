//! Wie dieses Programm zu einem Zugang kommt -- vier Schritte ueber zwei
//! Server.
//!
//! ```text
//!   1  anyid     Kopplung beginnen        -> Code fuer den Menschen
//!   ~  Browser   der Mensch bestaetigt        (hier passiert das Eigentliche)
//!   2  anyid     abholen, mit dem Verifier -> Geraetetoken
//!   3  anyid     Ticket erbitten           -> Ticket, 60 Sekunden gueltig
//!   4  openany   Ticket einloesen          -> Geraeteschluessel
//! ```
//!
//! ## Warum es so herum laeuft und nicht andersherum
//!
//! Der naheliegende Weg waere eine Rueckrufadresse: `openany://auth?ticket=…`.
//! **Er ist bewusst nicht gebaut.** Unter Android kann sich jede beliebige App
//! fuer ein URL-Schema registrieren und das Ticket abfangen. Der gebaute Weg
//! hat gar keine Adresse, die sich entfuehren liesse: Das Programm faengt an,
//! der Mensch bestaetigt im Browser, das Programm **holt** ab -- und weist
//! sich dabei mit einem `verifier` aus, den nur es kennt.
//!
//! **Das Geheimnis liegt offen.** Dieses Programm soll quelloffen werden; was
//! im Binary steht, steht auch im Repo. Es bringt deshalb keinen
//! Anwendungsschluessel fuer anyid mit -- genau dafuer der PKCE-Beweis und der
//! Schluessel je Geraet. Taucht hier je ein festes Geheimnis auf, ist an
//! dieser Stelle etwas falsch.
//!
//! ## Zwei Ausweise, zwei Ablagen, zwei Widerrufswege
//!
//! Am Ende haelt das Programm **zwei** Dinge, und sie sind nicht dasselbe:
//!
//! | | wer stellt aus | wo widerrufen | was es kann |
//! |---|---|---|---|
//! | **Geraetetoken** | anyid | anyids Geraeteliste | Tickets erbitten, sonst nichts |
//! | **Geraeteschluessel** | openany | openanys App-Passwoerter | der Abgleich |
//!
//! Sie in eine Ablage zu legen waere der Fehler, der spaeter teuer wird: Wird
//! der openany-Schluessel widerrufen, ist das **kein** Grund, neu zu koppeln
//! -- solange das Geraetetoken lebt, holt [`Anmeldung::schluessel_erneuern`]
//! einen neuen, ohne dass ein Mensch etwas tun muss. Erst wenn **anyid**
//! widerruft, ist wirklich Schluss; dann werden beide vergessen.
//!
//! ## Wo der Ausweis liegt
//!
//! Hinter [`anyid_client::Tokenspeicher`] -- demselben Trait, an dem auch
//! anytail-app haengt. Die mitgelieferte Dateifassung ist **ausdruecklich
//! keine sichere Ablage**; ausgeliefert gehoeren beide Ausweise in den
//! Android-Keystore beziehungsweise in den Schluesselbund.

mod stellen;

pub use anyid_client::{
    loesen, Anfrage, Dateispeicher, Raetsel, Raetselfehler, Raetselstand, Tokenspeicher,
};
pub use stellen::{Ausweisstelle, OpenanySchalter, Schluesselstelle};

use anyid_client::{Abholung, AnyidError, Kopplungsstart};
use openany_client::OpenanyError;
use std::io;
use thiserror::Error;

/// Wie dieses Programm bei anyid heisst. Muss in `config/anyid.php` unter
/// `apps` stehen, sonst weist anyid die Kopplung ab.
pub const ANWENDUNG: &str = "openany";

#[derive(Debug, Error)]
pub enum Anmeldefehler {
    #[error(transparent)]
    Anyid(#[from] AnyidError),

    #[error(transparent)]
    Openany(#[from] OpenanyError),

    #[error("The credentials could not be stored: {0}")]
    Ablage(#[from] io::Error),

    /// Es gibt kein Geraetetoken -- dieses Geraet war nie gekoppelt oder ist
    /// abgemeldet worden. Ein Erneuern hilft dann nicht; es muss gekoppelt
    /// werden, und dafuer braucht es einen Menschen vor einem Browser.
    #[error("This device is not paired.")]
    NichtGekoppelt,
}

/// Was dem Menschen zu zeigen ist, waehrend das Programm wartet.
#[derive(Debug, Clone)]
pub struct Kopplung {
    /// Der kurze Code zum Abtippen. **Anzeigen, nicht verschicken** --
    /// abgeholt wird nie mit ihm.
    pub code: String,
    /// Wohin der Mensch gehen soll.
    pub browserziel: String,
    /// Wie oft nachgefragt werden darf, in Sekunden.
    pub intervall: u64,
    /// Wie lange der Code gilt.
    pub ablauf_in: u64,
    /// Bei einer Anfrage an andere Geraete (Z4) ihre Kennung -- sie bindet
    /// den PAKE an genau diese Anfrage.
    pub anfrage: Option<String>,
    /// Der Rest -- unter anderem der Verifier. Er verlaesst das Programm
    /// nicht; nach aussen ging nur sein Hash.
    start: Kopplungsstart,
}

/// Wie weit die Kopplung ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kopplungsstand {
    /// Der Mensch hat noch nicht bestaetigt. Nach `intervall` erneut fragen.
    Wartet { intervall: u64 },
    /// Fertig -- beide Ausweise liegen. `name` ist, wem das Konto gehoert.
    Gekoppelt { name: String },
    /// Abgelaufen, erfunden, falscher Verifier oder schon abgeholt.
    ///
    /// **Die vier sind nicht zu unterscheiden, und das ist Absicht** -- wer
    /// raet, soll aus der Antwort nicht lernen, wie nah er war. Fuer den
    /// Menschen heisst es in allen vier Faellen dasselbe: noch einmal von
    /// vorn.
    Ungueltig,
}

/// Der Zugang dieses Geraets.
pub struct Anmeldung<A: Ausweisstelle, S: Schluesselstelle> {
    anyid: A,
    openany: S,
    geraetename: String,
    /// Wohin der Mensch geschickt wird, um zu bestaetigen -- anyids
    /// Geraeteliste. Oeffentlich, denn hier geht der Browser hin.
    browserziel: String,
    ausweis: Box<dyn Tokenspeicher + Send + Sync>,
    schluesselablage: Box<dyn Tokenspeicher + Send + Sync>,
    /// Der Ausweis, um den gerade gefragt wird ([`Vormerkung`]).
    vormerkung: Option<Box<dyn Tokenspeicher + Send + Sync>>,
}

/// Ein selbst erzeugter Ausweis, dessen Zusage noch aussteht. Er liegt in
/// der Ablage, BEVOR anyid gefragt wird: Kommt die Antwort nicht an, gilt er
/// dort womoeglich schon, und ohne ihn waere das Konto nicht mehr zu
/// erreichen.
#[derive(Debug, PartialEq, Eq)]
enum Vormerkung {
    /// Ein Konto wird angelegt.
    Konto(String),
    /// Der Ausweis mit dem Abdruck `alt` wird getauscht.
    Tausch { alt: String, neu: String },
}

impl Vormerkung {
    fn schreiben(&self) -> String {
        match self {
            Self::Konto(neu) => format!("konto:{neu}"),
            Self::Tausch { alt, neu } => format!("tausch:{alt}:{neu}"),
        }
    }

    fn lesen(text: &str) -> Option<Self> {
        let (art, rest) = text.split_once(':')?;
        match art {
            "konto" => Some(Self::Konto(rest.into())),
            "tausch" => rest.split_once(':').map(|(alt, neu)| Self::Tausch {
                alt: alt.into(),
                neu: neu.into(),
            }),
            _ => None,
        }
    }
}

/// Zu viele Anfragen: Das sagt nichts ueber den Ausweis.
fn gebremst(e: &AnyidError) -> bool {
    matches!(e, AnyidError::Abgelehnt { status, .. } if status.as_u16() == 429)
}

/// Hat der Server ausdruecklich Nein gesagt? Alles andere -- Netz, Zeit
/// abgelaufen, Fehler auf der anderen Seite -- laesst offen, ob es gilt.
fn abgelehnt(e: &AnyidError) -> bool {
    match e {
        AnyidError::Abgelehnt { status, .. } => status.is_client_error(),
        AnyidError::GeraetWiderrufen | AnyidError::KontoGesperrt => true,
        _ => false,
    }
}

impl<A: Ausweisstelle, S: Schluesselstelle> Anmeldung<A, S> {
    pub fn neu(
        anyid: A,
        openany: S,
        geraetename: impl Into<String>,
        browserziel: impl Into<String>,
        ausweis: Box<dyn Tokenspeicher + Send + Sync>,
        schluesselablage: Box<dyn Tokenspeicher + Send + Sync>,
    ) -> Self {
        Self {
            anyid,
            openany,
            geraetename: geraetename.into(),
            browserziel: browserziel.into(),
            ausweis,
            schluesselablage,
            vormerkung: None,
        }
    }

    /// Wo ein Ausweis wartet, dessen Zusage noch aussteht. So geschuetzt
    /// ablegen wie den Ausweis selbst. Ohne diese Ablage geht er verloren,
    /// wenn die Antwort nicht ankommt.
    pub fn mit_vormerkung(mut self, ablage: Box<dyn Tokenspeicher + Send + Sync>) -> Self {
        self.vormerkung = Some(ablage);
        self
    }

    fn vorgemerkt(&self) -> io::Result<Option<Vormerkung>> {
        let Some(ablage) = &self.vormerkung else {
            return Ok(None);
        };
        Ok(ablage.lesen()?.as_deref().and_then(Vormerkung::lesen))
    }

    fn vormerken(&self, v: &Vormerkung) -> io::Result<()> {
        self.vormerkung
            .as_ref()
            .map_or(Ok(()), |a| a.schreiben(&v.schreiben()))
    }

    fn vormerkung_vergessen(&self) -> io::Result<()> {
        self.vormerkung.as_ref().map_or(Ok(()), |a| a.vergessen())
    }

    /// Der Geraeteschluessel fuer den Abgleich -- oder `None`.
    pub fn schluessel(&self) -> io::Result<Option<String>> {
        self.schluesselablage.lesen()
    }

    /// Ist dieses Geraet einsatzbereit?
    ///
    /// **Beide** Ausweise, nicht einer: Mit dem Geraetetoken allein laesst sich
    /// nichts abgleichen, mit dem Schluessel allein nichts erneuern.
    pub fn einsatzbereit(&self) -> io::Result<bool> {
        Ok(self.ausweis.lesen()?.is_some() && self.schluesselablage.lesen()?.is_some())
    }

    /// Schritt 1: eine Kopplung beginnen.
    pub async fn koppeln_beginnen(&self) -> Result<Kopplung, Anmeldefehler> {
        let start = self
            .anyid
            .kopplung_beginnen(ANWENDUNG, &self.geraetename)
            .await?;

        Ok(self.kopplung_aus(start))
    }

    fn kopplung_aus(&self, start: Kopplungsstart) -> Kopplung {
        Kopplung {
            code: start.code.clone(),
            browserziel: self.browserziel.clone(),
            intervall: start.intervall,
            ablauf_in: start.ablauf_in,
            anfrage: start.anfrage.clone(),
            start,
        }
    }

    // ─── Z4: ein Geraet schaltet ein Geraet frei ──────────────────────────
    //
    // docs/plan-zero-knowledge.md. Was in den Briefkasten geht, sind die
    // Nachrichten aus `openany_direktpost::freischalten`; dieses Crate reicht
    // sie nur durch.

    /// Ein neues Geraet: als Anfrage an die Geraete des Kontos `name`
    /// koppeln. Abgeholt wird danach wie immer mit [`Self::koppeln_abholen`].
    pub async fn koppeln_ueber_geraet(&self, name: &str) -> Result<Kopplung, Anmeldefehler> {
        let start = self
            .anyid
            .kopplung_beginnen_fuer(ANWENDUNG, &self.geraetename, Some(name), None)
            .await?;

        Ok(self.kopplung_aus(start))
    }

    /// Ein schon angemeldetes Geraet erbittet nur den Kontoschluessel von
    /// den eigenen. Diese Kopplung wird nie abgeholt.
    pub async fn schluessel_erbitten(&self) -> Result<Kopplung, Anmeldefehler> {
        let token = self.token()?;
        let start = self
            .anyid
            .kopplung_beginnen_fuer(ANWENDUNG, &self.geraetename, None, Some(&token))
            .await?;

        Ok(self.kopplung_aus(start))
    }

    /// Der Briefkasten einer eigenen Anfrage. `None`: sie ist fort.
    pub async fn briefkasten(
        &self,
        kopplung: &Kopplung,
        inhalt: Option<&str>,
    ) -> Result<Option<Vec<String>>, Anmeldefehler> {
        Ok(self.anyid.briefkasten_neu(&kopplung.start, inhalt).await?)
    }

    /// Die offenen Anfragen an das Konto dieses Geraets, nur von openany.
    pub async fn anfragen(&self) -> Result<Vec<Anfrage>, Anmeldefehler> {
        Ok(self.anyid.anfragen(&self.token()?, &[]).await?)
    }

    /// Dazu die Anmeldungen anderer Anwendungen (etwa anyitem), die dieses
    /// Geraet bestaetigen darf. Sie tragen `anwendung` und `code`; der Mensch
    /// vergleicht den Code, einen PAKE gibt es dabei nicht, weil kein
    /// Schluessel weitergeht.
    pub async fn alle_anfragen(&self) -> Result<Vec<Anfrage>, Anmeldefehler> {
        Ok(self
            .anyid
            .anfragen(&self.token()?, &[anyid_client::ALLE])
            .await?)
    }

    /// Der Briefkasten einer fremden Anfrage (dieses ist das alte Geraet).
    pub async fn anfrage_briefkasten(
        &self,
        anfrage: &str,
        inhalt: Option<&str>,
    ) -> Result<Option<Vec<String>>, Anmeldefehler> {
        Ok(self
            .anyid
            .briefkasten_alt(&self.token()?, anfrage, inhalt)
            .await?)
    }

    /// Das neue Geraet bei anyid anmelden -- erst nach dem PAKE.
    pub async fn anfrage_bestaetigen(&self, anfrage: &str) -> Result<bool, Anmeldefehler> {
        Ok(self
            .anyid
            .anfrage_bestaetigen(&self.token()?, anfrage)
            .await?)
    }

    pub async fn anfrage_verwerfen(&self, anfrage: &str) -> Result<(), Anmeldefehler> {
        Ok(self
            .anyid
            .anfrage_verwerfen(&self.token()?, anfrage)
            .await?)
    }

    fn token(&self) -> Result<String, Anmeldefehler> {
        self.ausweis.lesen()?.ok_or(Anmeldefehler::NichtGekoppelt)
    }

    /// Schritte 2 bis 4 -- einmal nachfragen.
    ///
    /// **Sie liegen zusammen, weil sie zusammengehoeren.** Zwischen dem
    /// Geraetetoken und dem Geraeteschluessel darf kein Zustand liegen, in dem
    /// das Programm haengenbleiben kann: Ein Geraet mit anyid-Ausweis und ohne
    /// openany-Schluessel sieht angemeldet aus und kann nichts. Faellt Schritt
    /// 3 oder 4 aus, wird deshalb auch der eben geholte Ausweis wieder
    /// vergessen und der Mensch faengt von vorn an -- er steht ohnehin noch
    /// davor.
    pub async fn koppeln_abholen(
        &self,
        kopplung: &Kopplung,
    ) -> Result<Kopplungsstand, Anmeldefehler> {
        match self.anyid.kopplung_abholen(&kopplung.start).await? {
            Abholung::Wartet { intervall } => Ok(Kopplungsstand::Wartet { intervall }),
            Abholung::Ungueltig => Ok(Kopplungsstand::Ungueltig),
            Abholung::Fertig { token, .. } => {
                self.ausweis.schreiben(&token)?;

                match self.schluessel_holen(&token).await {
                    Ok(name) => Ok(Kopplungsstand::Gekoppelt { name }),
                    Err(e) => {
                        // Halb gekoppelt ist schlimmer als gar nicht.
                        let _ = self.ausweis.vergessen();

                        Err(e)
                    }
                }
            }
        }
    }

    /// Ein neues Konto: Name pruefen lassen und das Raetsel holen
    /// (docs/plan-registrierung-app.md, A4). Geloest wird mit [`loesen`].
    pub async fn konto_raetsel(&self, name: &str) -> Result<Raetsel, Anmeldefehler> {
        Ok(self.anyid.konto_raetsel(ANWENDUNG, name).await?)
    }

    /// Mit geloestem Raetsel anlegen -- danach ist dieses Geraet gekoppelt
    /// wie nach einer Freischaltung. Gibt den Kontonamen zurueck.
    ///
    /// Reisst es dazwischen ab, bleibt der Ausweis vorgemerkt und
    /// [`Self::konto_fortsetzen`] bringt es zu Ende.
    pub async fn konto_anlegen(
        &self,
        raetsel: &str,
        loesung: &str,
    ) -> Result<String, Anmeldefehler> {
        let neu = anyid_client::ausweis_erzeugen();
        self.vormerken(&Vormerkung::Konto(neu.clone()))?;

        let angelegt = match self
            .anyid
            .konto_anlegen(raetsel, loesung, &self.geraetename, &neu)
            .await
        {
            Ok(a) => a,
            Err(e) => {
                if abgelehnt(&e) {
                    self.vormerkung_vergessen()?;
                }
                return Err(e.into());
            }
        };
        if angelegt.token != neu {
            self.vormerken(&Vormerkung::Konto(angelegt.token.clone()))?;
        }

        self.konto_abschliessen(&angelegt.token).await
    }

    /// Ein Anlegen zu Ende bringen, dessen Antwort nicht ankam. Gibt den
    /// Kontonamen zurueck, wenn das Konto dabei entstanden ist; `None`, wenn
    /// nichts offen war oder es nie zustande kam. Ein Fehler heisst: noch
    /// offen, spaeter wieder fragen.
    pub async fn konto_fortsetzen(&self) -> Result<Option<String>, Anmeldefehler> {
        let Some(Vormerkung::Konto(token)) = self.vorgemerkt()? else {
            return Ok(None);
        };
        // Inzwischen anders angemeldet: Das angefangene gilt nicht mehr.
        if self.einsatzbereit()? {
            self.vormerkung_vergessen()?;
            return Ok(None);
        }

        match self.konto_abschliessen(&token).await {
            Ok(name) => Ok(Some(name)),
            Err(Anmeldefehler::Anyid(AnyidError::GeraetWiderrufen)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Erst der openany-Schluessel, dann der Ausweis, zuletzt die Vormerkung
    /// fort: Bricht es ab, ist das Geraet nie halb gekoppelt.
    async fn konto_abschliessen(&self, token: &str) -> Result<String, Anmeldefehler> {
        match self.schluessel_holen(token).await {
            Ok(name) => {
                self.ausweis.schreiben(token)?;
                self.vormerkung_vergessen()?;
                Ok(name)
            }
            Err(e) => {
                let nein = match &e {
                    Anmeldefehler::Anyid(a) => abgelehnt(a) && !gebremst(a),
                    // openany kennt die Anmeldung und legt kein Konto dazu an.
                    Anmeldefehler::Openany(OpenanyError::NichtErlaubt(_)) => true,
                    _ => false,
                };
                if nein {
                    self.vormerkung_vergessen()?;
                }
                Err(e)
            }
        }
    }

    /// Den Ausweis aus einer eingespielten Sicherungsdatei tauschen
    /// (docs/plan-registrierung-app.md, A2): Der alte gilt danach nicht
    /// mehr, auch nicht auf dem Geraet, von dem die Datei stammt. Danach
    /// einen frischen openany-Schluessel holen.
    ///
    /// Kommt die Antwort nicht an, noch einmal rufen: Der neue Ausweis ist
    /// vorgemerkt, und anyid sagt demselben Paar dasselbe zu.
    pub async fn ausweis_tauschen(&self) -> Result<String, Anmeldefehler> {
        let Some(alt) = self.ausweis.lesen()? else {
            return Err(Anmeldefehler::NichtGekoppelt);
        };
        let abdruck = anyid_client::ausweis_abdruck(&alt);
        let neu = match self.vorgemerkt()? {
            // Getauscht und abgelegt, nur die Vormerkung blieb liegen.
            Some(Vormerkung::Tausch { neu, .. }) if neu == alt => {
                self.vormerkung_vergessen()?;
                return self.schluessel_erneuern().await;
            }
            Some(Vormerkung::Tausch { alt, neu }) if alt == abdruck => neu,
            _ => {
                let neu = anyid_client::ausweis_erzeugen();
                self.vormerken(&Vormerkung::Tausch {
                    alt: abdruck,
                    neu: neu.clone(),
                })?;
                neu
            }
        };

        let getauscht = match self
            .anyid
            .ausweis_tauschen(&alt, &self.geraetename, &neu)
            .await
        {
            Ok(g) => g,
            Err(AnyidError::GeraetWiderrufen) => {
                self.vormerkung_vergessen()?;
                self.abmelden()?;
                return Err(AnyidError::GeraetWiderrufen.into());
            }
            Err(e) => return Err(e.into()),
        };
        self.ausweis.schreiben(&getauscht.token)?;
        self.vormerkung_vergessen()?;

        self.schluessel_erneuern().await
    }

    /// Einen neuen Geraeteschluessel holen, **ohne neu zu koppeln**.
    ///
    /// Der Fall: openany hat den Schluessel widerrufen -- oder er ist beim
    /// Ablegen verlorengegangen --, aber anyid kennt das Geraet noch. Dann
    /// braucht es keinen Menschen vor einem Browser; ein Ticket genuegt.
    ///
    /// Widerruft dagegen **anyid**, hilft nichts mehr: Beide Ausweise werden
    /// vergessen, und der Aufrufer bekommt [`AnyidError::GeraetWiderrufen`]
    /// -- der eine Fehler, auf den anders zu reagieren ist als mit "spaeter
    /// nochmal".
    pub async fn schluessel_erneuern(&self) -> Result<String, Anmeldefehler> {
        let Some(token) = self.ausweis.lesen()? else {
            return Err(Anmeldefehler::NichtGekoppelt);
        };

        match self.schluessel_holen(&token).await {
            Ok(name) => Ok(name),
            Err(e) => {
                if matches!(
                    e,
                    Anmeldefehler::Anyid(AnyidError::GeraetWiderrufen | AnyidError::KontoGesperrt)
                ) {
                    self.abmelden()?;
                }

                Err(e)
            }
        }
    }

    /// Schritte 3 und 4: Ticket erbitten, Schluessel loesen, ablegen.
    async fn schluessel_holen(&self, geraetetoken: &str) -> Result<String, Anmeldefehler> {
        let ticket = self.anyid.ticket(geraetetoken).await?;

        let schluessel = self
            .openany
            .schluessel_loesen(&ticket.ticket, &self.geraetename)
            .await?;

        // Genau einmal sichtbar -- danach steht drueben nur noch sein Hash.
        // Wer ihn hier nicht ablegt, muss neu koppeln.
        self.schluesselablage.schreiben(&schluessel.schluessel)?;

        Ok(schluessel.name)
    }

    /// Beide Ausweise vergessen.
    ///
    /// **Das ist kein Widerruf.** Drueben leben beide weiter, bis sie dort
    /// widerrufen werden -- in anyids Geraeteliste und in openanys
    /// App-Passwoertern. Ein Programm, das "abgemeldet" mit "widerrufen"
    /// verwechselt, laesst nach einem Geraeteverlust einen Zugang offen, von
    /// dem der Mensch glaubt, er sei zu.
    pub fn abmelden(&self) -> Result<(), Anmeldefehler> {
        self.ausweis.vergessen()?;
        self.schluesselablage.vergessen()?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyid_client::{Anfrage, Angelegt, Argonwerte, Geraet, Getauscht, Konto, Ticket, Verifier};
    use async_trait::async_trait;
    use openany_client::Geraeteschluessel;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    /// Was anyid auf ein Ticket-Erbitten antwortet.
    ///
    /// Als Aufzaehlung und nicht als vorbereiteter `Result`, weil
    /// `AnyidError` nicht `Clone` ist -- und weil so beim Lesen dasteht,
    /// welche drei Faelle es ueberhaupt gibt.
    enum Ticketantwort {
        Gibt,
        Widerrufen,
        Gesperrt,
    }

    struct FakeAnyid {
        /// Womit gekoppelt wurde -- damit sich pruefen laesst, dass es
        /// "openany" ist und nicht versehentlich "anytail".
        gefragt: Mutex<Vec<(String, String)>>,
        abholungen: Mutex<VecDeque<Abholung>>,
        ticket: Mutex<Ticketantwort>,
        tickets_ausgegeben: Mutex<usize>,
        anfrage_mit: Mutex<Option<(Option<String>, Option<String>)>>,
        post_neu: Mutex<Vec<String>>,
        post_alt: Mutex<Vec<String>>,
        token_gesehen: Mutex<Vec<String>>,
        /// Die naechste Antwort geht verloren; der Server hat gehandelt.
        reisst_ab: Mutex<bool>,
        getauscht: Mutex<Option<(String, String)>>,
    }

    fn weg() -> AnyidError {
        AnyidError::Abgelehnt {
            status: reqwest::StatusCode::BAD_GATEWAY,
            meldung: "weg".into(),
        }
    }

    impl FakeAnyid {
        fn neu() -> Self {
            Self {
                gefragt: Mutex::new(Vec::new()),
                abholungen: Mutex::new(VecDeque::new()),
                ticket: Mutex::new(Ticketantwort::Gibt),
                tickets_ausgegeben: Mutex::new(0),
                anfrage_mit: Mutex::new(None),
                post_neu: Mutex::new(Vec::new()),
                post_alt: Mutex::new(Vec::new()),
                token_gesehen: Mutex::new(Vec::new()),
                reisst_ab: Mutex::new(false),
                getauscht: Mutex::new(None),
            }
        }

        fn dann(self, abholung: Abholung) -> Self {
            self.abholungen.lock().unwrap().push_back(abholung);
            self
        }

        fn fertig() -> Abholung {
            Abholung::Fertig {
                token: "anyid-geraetetoken".into(),
                geraet: Geraet {
                    id: "g-1".into(),
                    name: "Hannahs Telefon".into(),
                    anwendung: "openany".into(),
                },
            }
        }
    }

    #[async_trait]
    impl Ausweisstelle for FakeAnyid {
        async fn kopplung_beginnen(
            &self,
            anwendung: &str,
            geraetename: &str,
        ) -> Result<Kopplungsstart, AnyidError> {
            self.gefragt
                .lock()
                .unwrap()
                .push((anwendung.into(), geraetename.into()));

            Ok(Kopplungsstart {
                code: "ABCD-1234".into(),
                geraetecode: "langer-code".into(),
                verifier: Verifier::aus("bleibt-im-programm"),
                intervall: 5,
                ablauf_in: 600,
                anfrage: None,
            })
        }

        async fn kopplung_beginnen_fuer(
            &self,
            anwendung: &str,
            geraetename: &str,
            name: Option<&str>,
            geraetetoken: Option<&str>,
        ) -> Result<Kopplungsstart, AnyidError> {
            let mut start = self.kopplung_beginnen(anwendung, geraetename).await?;
            *self.anfrage_mit.lock().unwrap() =
                Some((name.map(str::to_string), geraetetoken.map(str::to_string)));
            start.anfrage = Some("anfrage-1".into());
            Ok(start)
        }

        async fn briefkasten_neu(
            &self,
            _start: &Kopplungsstart,
            inhalt: Option<&str>,
        ) -> Result<Option<Vec<String>>, AnyidError> {
            if let Some(i) = inhalt {
                self.post_neu.lock().unwrap().push(i.into());
            }
            Ok(Some(self.post_alt.lock().unwrap().clone()))
        }

        async fn anfragen(
            &self,
            geraetetoken: &str,
            auch: &[&str],
        ) -> Result<Vec<Anfrage>, AnyidError> {
            self.token_gesehen.lock().unwrap().push(geraetetoken.into());
            let mut liste = vec![Anfrage {
                anfrage: "anfrage-1".into(),
                geraet: "Telefon".into(),
                art: "anmelden".into(),
                seit: "2026-10-21T10:00:00+00:00".into(),
                anwendung: Some("openany".into()),
                code: None,
            }];
            if auch.contains(&anyid_client::ALLE) {
                liste.push(Anfrage {
                    anfrage: "anfrage-2".into(),
                    geraet: "MacBook".into(),
                    art: "anmelden".into(),
                    seit: "2026-10-21T10:01:00+00:00".into(),
                    anwendung: Some("anyitem".into()),
                    code: Some("KXRT-MWAP".into()),
                });
            }
            Ok(liste)
        }

        async fn briefkasten_alt(
            &self,
            geraetetoken: &str,
            _anfrage: &str,
            inhalt: Option<&str>,
        ) -> Result<Option<Vec<String>>, AnyidError> {
            self.token_gesehen.lock().unwrap().push(geraetetoken.into());
            if let Some(i) = inhalt {
                self.post_alt.lock().unwrap().push(i.into());
            }
            Ok(Some(self.post_neu.lock().unwrap().clone()))
        }

        async fn anfrage_bestaetigen(
            &self,
            geraetetoken: &str,
            _anfrage: &str,
        ) -> Result<bool, AnyidError> {
            self.token_gesehen.lock().unwrap().push(geraetetoken.into());
            Ok(true)
        }

        async fn anfrage_verwerfen(
            &self,
            geraetetoken: &str,
            _anfrage: &str,
        ) -> Result<(), AnyidError> {
            self.token_gesehen.lock().unwrap().push(geraetetoken.into());
            Ok(())
        }

        async fn konto_raetsel(&self, anwendung: &str, name: &str) -> Result<Raetsel, AnyidError> {
            self.gefragt
                .lock()
                .unwrap()
                .push((anwendung.into(), name.into()));
            if name == "Vergeben" {
                return Err(AnyidError::Abgelehnt {
                    status: reqwest::StatusCode::UNPROCESSABLE_ENTITY,
                    meldung: "name_vergeben".into(),
                });
            }
            Ok(Raetsel {
                raetsel: "r-1".into(),
                salz: "AQEBAQEBAQEBAQEBAQEBAQ==".into(),
                bits: 1,
                argon: Argonwerte {
                    kib: 1024,
                    durchgaenge: 1,
                },
                gueltig: 600,
            })
        }

        async fn konto_anlegen(
            &self,
            _raetsel: &str,
            _loesung: &str,
            geraetename: &str,
            ausweis: &str,
        ) -> Result<Angelegt, AnyidError> {
            self.token_gesehen.lock().unwrap().push(ausweis.into());
            if std::mem::take(&mut *self.reisst_ab.lock().unwrap()) {
                return Err(weg());
            }
            Ok(Angelegt {
                token: ausweis.into(),
                geraet: Geraet {
                    id: "g-9".into(),
                    name: geraetename.into(),
                    anwendung: "openany".into(),
                },
                konto: Konto {
                    sub: "s-9".into(),
                    name: "Hannah".into(),
                },
            })
        }

        async fn ausweis_tauschen(
            &self,
            geraetetoken: &str,
            geraetename: &str,
            neu: &str,
        ) -> Result<Getauscht, AnyidError> {
            self.token_gesehen.lock().unwrap().push(geraetetoken.into());
            // Wie anyid: einmal getauscht, gilt nur noch dasselbe Paar.
            let mut getauscht = self.getauscht.lock().unwrap();
            let paar = (geraetetoken.to_string(), neu.to_string());
            if geraetetoken == "schon-getauscht" || getauscht.as_ref().is_some_and(|g| *g != paar) {
                return Err(AnyidError::GeraetWiderrufen);
            }
            *getauscht = Some(paar);
            if std::mem::take(&mut *self.reisst_ab.lock().unwrap()) {
                return Err(weg());
            }
            Ok(Getauscht {
                token: neu.into(),
                geraet: Geraet {
                    id: "g-10".into(),
                    name: geraetename.into(),
                    anwendung: "openany".into(),
                },
            })
        }

        async fn kopplung_abholen(&self, _start: &Kopplungsstart) -> Result<Abholung, AnyidError> {
            Ok(self
                .abholungen
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Abholung::Ungueltig))
        }

        async fn ticket(&self, _geraetetoken: &str) -> Result<Ticket, AnyidError> {
            match *self.ticket.lock().unwrap() {
                Ticketantwort::Widerrufen => Err(AnyidError::GeraetWiderrufen),
                Ticketantwort::Gesperrt => Err(AnyidError::KontoGesperrt),
                Ticketantwort::Gibt => {
                    let mut n = self.tickets_ausgegeben.lock().unwrap();
                    *n += 1;

                    Ok(Ticket {
                        ticket: format!("ticket-{n}"),
                        anwendung: "openany".into(),
                    })
                }
            }
        }
    }

    struct FakeOpenany {
        eingeloest: Mutex<Vec<String>>,
        faellt_aus: Mutex<bool>,
        naechster: Mutex<usize>,
    }

    impl FakeOpenany {
        fn neu() -> Self {
            Self {
                eingeloest: Mutex::new(Vec::new()),
                faellt_aus: Mutex::new(false),
                naechster: Mutex::new(0),
            }
        }
    }

    #[async_trait]
    impl Schluesselstelle for FakeOpenany {
        async fn schluessel_loesen(
            &self,
            ticket: &str,
            geraetename: &str,
        ) -> Result<Geraeteschluessel, OpenanyError> {
            self.eingeloest.lock().unwrap().push(ticket.into());

            if *self.faellt_aus.lock().unwrap() {
                return Err(OpenanyError::SchluesselUngueltig);
            }

            let mut n = self.naechster.lock().unwrap();
            *n += 1;

            Ok(Geraeteschluessel {
                schluessel: format!("15|schluessel-{n}"),
                geraet: geraetename.into(),
                name: "Hannah".into(),
            })
        }
    }

    struct Aufbau {
        _ordner: tempfile::TempDir,
        anmeldung: Anmeldung<FakeAnyid, FakeOpenany>,
    }

    fn aufbauen(anyid: FakeAnyid, openany: FakeOpenany) -> Aufbau {
        let ordner = tempfile::tempdir().unwrap();

        Aufbau {
            anmeldung: Anmeldung::neu(
                anyid,
                openany,
                "Hannahs Telefon",
                "https://id.openany.de/einstellungen/geraete",
                // Die echte Dateifassung und keine dritte Attrappe: Dass zwei
                // getrennte Ablagen wirklich zwei getrennte Dateien sind, ist
                // genau das, was hier zu pruefen ist.
                Box::new(Dateispeicher::neu(ordner.path().join("anyid-ausweis"))),
                Box::new(Dateispeicher::neu(ordner.path().join("openany-schluessel"))),
            )
            .mit_vormerkung(Box::new(Dateispeicher::neu(
                ordner.path().join("vorgemerkt"),
            ))),
            _ordner: ordner,
        }
    }

    #[tokio::test]
    async fn der_ganze_weg_von_vorn_bis_hinten() {
        let a = aufbauen(
            FakeAnyid::neu()
                .dann(Abholung::Wartet { intervall: 5 })
                .dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );

        assert!(!a.anmeldung.einsatzbereit().unwrap());

        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();

        assert_eq!(kopplung.code, "ABCD-1234");
        assert!(kopplung.browserziel.contains("/einstellungen/geraete"));

        // Der Mensch hat noch nicht bestaetigt.
        assert_eq!(
            a.anmeldung.koppeln_abholen(&kopplung).await.unwrap(),
            Kopplungsstand::Wartet { intervall: 5 }
        );
        assert!(!a.anmeldung.einsatzbereit().unwrap());

        // Jetzt hat er.
        assert_eq!(
            a.anmeldung.koppeln_abholen(&kopplung).await.unwrap(),
            Kopplungsstand::Gekoppelt {
                name: "Hannah".into()
            }
        );

        assert!(a.anmeldung.einsatzbereit().unwrap());
        assert_eq!(
            a.anmeldung.schluessel().unwrap().as_deref(),
            Some("15|schluessel-1")
        );
    }

    #[tokio::test]
    async fn gekoppelt_wird_fuer_openany_und_nicht_fuer_irgendetwas() {
        // Dieselbe Schale koennte fuer anytail koppeln; anyid prueft die
        // Anwendung gegen seine Liste. Ein falscher Name hier ergaebe ein
        // Geraet, das Tickets fuer die falsche Anwendung erbittet.
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());

        a.anmeldung.koppeln_beginnen().await.unwrap();

        let gefragt = a.anmeldung.anyid.gefragt.lock().unwrap();

        assert_eq!(gefragt[0], ("openany".into(), "Hannahs Telefon".into()));
        assert_eq!(ANWENDUNG, "openany");
    }

    #[tokio::test]
    async fn ein_ungueltiger_code_legt_nichts_ab() {
        let a = aufbauen(
            FakeAnyid::neu().dann(Abholung::Ungueltig),
            FakeOpenany::neu(),
        );

        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();

        assert_eq!(
            a.anmeldung.koppeln_abholen(&kopplung).await.unwrap(),
            Kopplungsstand::Ungueltig
        );
        assert!(!a.anmeldung.einsatzbereit().unwrap());
        assert_eq!(a.anmeldung.schluessel().unwrap(), None);
    }

    #[tokio::test]
    async fn halb_gekoppelt_bleibt_niemand() {
        // anyid sagt ja, openany faellt aus. Ein Geraet mit anyid-Ausweis und
        // ohne openany-Schluessel saehe angemeldet aus und koennte nichts.
        let openany = FakeOpenany::neu();
        *openany.faellt_aus.lock().unwrap() = true;

        let a = aufbauen(FakeAnyid::neu().dann(FakeAnyid::fertig()), openany);

        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();
        let fehler = a.anmeldung.koppeln_abholen(&kopplung).await.unwrap_err();

        assert!(matches!(fehler, Anmeldefehler::Openany(_)), "{fehler:?}");
        assert!(
            !a.anmeldung.einsatzbereit().unwrap(),
            "der eben geholte Ausweis muss wieder fort sein"
        );
        assert_eq!(a.anmeldung.schluessel().unwrap(), None);
    }

    #[tokio::test]
    async fn ein_widerrufener_schluessel_heisst_nicht_neu_koppeln() {
        // Der Fall, fuer den die zwei getrennten Ablagen da sind: openany hat
        // den Schluessel widerrufen, anyid kennt das Geraet noch. Kein Mensch
        // muss etwas tun.
        let a = aufbauen(
            FakeAnyid::neu().dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );

        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();
        a.anmeldung.koppeln_abholen(&kopplung).await.unwrap();

        let name = a.anmeldung.schluessel_erneuern().await.unwrap();

        assert_eq!(name, "Hannah");
        assert_eq!(
            a.anmeldung.schluessel().unwrap().as_deref(),
            Some("15|schluessel-2"),
            "ein neuer Schluessel"
        );
        assert_eq!(
            *a.anmeldung.anyid.tickets_ausgegeben.lock().unwrap(),
            2,
            "zwei Tickets, eine Kopplung"
        );
    }

    #[tokio::test]
    async fn erneuern_ohne_kopplung_ist_ein_eigener_fehler() {
        // Nicht "Netzwerkfehler" und nicht "unberechtigt": Der Aufrufer muss
        // unterscheiden koennen, ob er es spaeter nochmal versuchen soll oder
        // einen Menschen vor einen Browser holen muss.
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());

        let fehler = a.anmeldung.schluessel_erneuern().await.unwrap_err();

        assert!(
            matches!(fehler, Anmeldefehler::NichtGekoppelt),
            "{fehler:?}"
        );
    }

    #[tokio::test]
    async fn ein_bei_anyid_widerrufenes_geraet_vergisst_beide_ausweise() {
        let a = aufbauen(
            FakeAnyid::neu().dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );

        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();
        a.anmeldung.koppeln_abholen(&kopplung).await.unwrap();
        assert!(a.anmeldung.einsatzbereit().unwrap());

        *a.anmeldung.anyid.ticket.lock().unwrap() = Ticketantwort::Widerrufen;

        let fehler = a.anmeldung.schluessel_erneuern().await.unwrap_err();

        assert!(
            matches!(fehler, Anmeldefehler::Anyid(AnyidError::GeraetWiderrufen)),
            "{fehler:?}"
        );
        assert!(
            !a.anmeldung.einsatzbereit().unwrap(),
            "hier hilft kein Wiederholen -- also darf auch nichts liegenbleiben"
        );
        assert_eq!(a.anmeldung.schluessel().unwrap(), None);
    }

    #[tokio::test]
    async fn ein_gesperrtes_konto_ebenso() {
        let a = aufbauen(
            FakeAnyid::neu().dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );

        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();
        a.anmeldung.koppeln_abholen(&kopplung).await.unwrap();

        *a.anmeldung.anyid.ticket.lock().unwrap() = Ticketantwort::Gesperrt;
        let _ = a.anmeldung.schluessel_erneuern().await;

        assert!(!a.anmeldung.einsatzbereit().unwrap());
    }

    #[tokio::test]
    async fn abmelden_vergisst_beides_und_widerruft_nichts() {
        let a = aufbauen(
            FakeAnyid::neu().dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );

        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();
        a.anmeldung.koppeln_abholen(&kopplung).await.unwrap();

        a.anmeldung.abmelden().unwrap();

        assert!(!a.anmeldung.einsatzbereit().unwrap());
        assert_eq!(a.anmeldung.schluessel().unwrap(), None);
        // Drueben lebt beides weiter. Wer "abgemeldet" mit "widerrufen"
        // verwechselt, laesst nach einem Geraeteverlust einen Zugang offen,
        // von dem der Mensch glaubt, er sei zu.
        assert_eq!(a.anmeldung.openany.eingeloest.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn zweimal_abmelden_beschwert_sich_nicht() {
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());

        a.anmeldung.abmelden().unwrap();
        a.anmeldung.abmelden().unwrap();
    }

    #[tokio::test]
    async fn jedes_ticket_wird_nur_einmal_eingeloest() {
        // Ein Ticket lebt sechzig Sekunden und ist einmal einloesbar. Zweimal
        // dasselbe zu schicken hiesse, beim zweiten Mal eine 401 zu bekommen
        // und sie fuer einen Widerruf zu halten.
        let a = aufbauen(
            FakeAnyid::neu().dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );

        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();
        a.anmeldung.koppeln_abholen(&kopplung).await.unwrap();
        a.anmeldung.schluessel_erneuern().await.unwrap();

        let eingeloest = a.anmeldung.openany.eingeloest.lock().unwrap();

        assert_eq!(*eingeloest, vec!["ticket-1", "ticket-2"]);
    }

    // ─── Z4 ───────────────────────────────────────────────────────────────

    #[tokio::test]
    async fn ein_neues_geraet_koppelt_ueber_ein_altes() {
        let a = aufbauen(
            FakeAnyid::neu()
                .dann(Abholung::Wartet { intervall: 5 })
                .dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );

        let kopplung = a
            .anmeldung
            .koppeln_ueber_geraet("Beispiel Mensch")
            .await
            .unwrap();

        assert_eq!(kopplung.anfrage.as_deref(), Some("anfrage-1"));
        assert_eq!(
            *a.anmeldung.anyid.anfrage_mit.lock().unwrap(),
            Some((Some("Beispiel Mensch".into()), None)),
            "mit Namen, ohne Token -- dieses Geraet hat noch keins"
        );

        a.anmeldung
            .briefkasten(&kopplung, Some("neu-1"))
            .await
            .unwrap();
        assert_eq!(*a.anmeldung.anyid.post_neu.lock().unwrap(), vec!["neu-1"]);

        // Abgeholt wird wie immer.
        assert_eq!(
            a.anmeldung.koppeln_abholen(&kopplung).await.unwrap(),
            Kopplungsstand::Wartet { intervall: 5 }
        );
        assert!(matches!(
            a.anmeldung.koppeln_abholen(&kopplung).await.unwrap(),
            Kopplungsstand::Gekoppelt { .. }
        ));
        assert!(a.anmeldung.einsatzbereit().unwrap());
    }

    #[tokio::test]
    async fn das_alte_geraet_weist_sich_mit_seinem_token_aus() {
        let a = aufbauen(
            FakeAnyid::neu().dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );
        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();
        a.anmeldung.koppeln_abholen(&kopplung).await.unwrap();

        let anfragen = a.anmeldung.anfragen().await.unwrap();
        assert_eq!(anfragen.len(), 1);
        // Mit `alle` dazu die Anmeldung von anyitem, mit Code zum Vergleichen.
        let alle = a.anmeldung.alle_anfragen().await.unwrap();
        assert_eq!(alle.len(), 2);
        assert_eq!(alle[1].anwendung.as_deref(), Some("anyitem"));
        assert_eq!(alle[1].code.as_deref(), Some("KXRT-MWAP"));

        a.anmeldung
            .anfrage_briefkasten("anfrage-1", Some("alt-1"))
            .await
            .unwrap();
        assert!(a.anmeldung.anfrage_bestaetigen("anfrage-1").await.unwrap());
        a.anmeldung.anfrage_verwerfen("anfrage-1").await.unwrap();

        let gesehen = a.anmeldung.anyid.token_gesehen.lock().unwrap();
        assert_eq!(gesehen.len(), 5);
        assert!(gesehen.iter().all(|t| t == "anyid-geraetetoken"));
    }

    #[tokio::test]
    async fn ohne_kopplung_keine_anfragen_und_kein_schluessel_erbitten() {
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());

        assert!(matches!(
            a.anmeldung.anfragen().await,
            Err(Anmeldefehler::NichtGekoppelt)
        ));
        assert!(matches!(
            a.anmeldung.schluessel_erbitten().await,
            Err(Anmeldefehler::NichtGekoppelt)
        ));
    }

    #[tokio::test]
    async fn ein_angemeldetes_geraet_erbittet_den_schluessel_mit_seinem_token() {
        let a = aufbauen(
            FakeAnyid::neu().dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );
        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();
        a.anmeldung.koppeln_abholen(&kopplung).await.unwrap();

        let bitte = a.anmeldung.schluessel_erbitten().await.unwrap();

        assert_eq!(bitte.anfrage.as_deref(), Some("anfrage-1"));
        assert_eq!(
            *a.anmeldung.anyid.anfrage_mit.lock().unwrap(),
            Some((None, Some("anyid-geraetetoken".into())))
        );
    }

    // ─── Konto in der App anlegen, Ausweis tauschen ───────────────────────

    #[tokio::test]
    async fn ein_neues_konto_koppelt_dieses_geraet() {
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());

        let raetsel = a.anmeldung.konto_raetsel("Hannah").await.unwrap();
        let loesung = loesen(&raetsel, &Raetselstand::default()).unwrap();
        let name = a
            .anmeldung
            .konto_anlegen(&raetsel.raetsel, &loesung)
            .await
            .unwrap();

        assert_eq!(name, "Hannah");
        assert!(a.anmeldung.einsatzbereit().unwrap());
        assert_eq!(
            a.anmeldung.token().unwrap(),
            a.anmeldung.anyid.token_gesehen.lock().unwrap()[0]
        );
        assert_eq!(a.anmeldung.vorgemerkt().unwrap(), None);
        assert_eq!(
            a.anmeldung.anyid.gefragt.lock().unwrap()[0],
            ("openany".into(), "Hannah".into())
        );
    }

    #[tokio::test]
    async fn ein_vergebener_name_kommt_als_wort_zurueck() {
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());

        let fehler = a.anmeldung.konto_raetsel("Vergeben").await.unwrap_err();

        assert!(fehler.to_string().contains("name_vergeben"), "{fehler}");
    }

    #[tokio::test]
    async fn ohne_openany_schluessel_bleibt_kein_halbes_konto_auf_dem_geraet() {
        let openany = FakeOpenany::neu();
        *openany.faellt_aus.lock().unwrap() = true;
        let a = aufbauen(FakeAnyid::neu(), openany);

        assert!(a
            .anmeldung
            .konto_anlegen("r-1", "AAAAAAAAAAA=")
            .await
            .is_err());
        assert!(!a.anmeldung.einsatzbereit().unwrap());

        // Beim naechsten Mal geht es mit demselben Konto weiter.
        *a.anmeldung.openany.faellt_aus.lock().unwrap() = false;
        let name = a.anmeldung.konto_fortsetzen().await.unwrap();
        assert_eq!(name.as_deref(), Some("Hannah"));
        assert!(a.anmeldung.einsatzbereit().unwrap());
        assert_eq!(a.anmeldung.konto_fortsetzen().await.unwrap(), None);
    }

    #[tokio::test]
    async fn ein_abgerissenes_anlegen_geht_weiter() {
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());
        *a.anmeldung.anyid.reisst_ab.lock().unwrap() = true;

        assert!(a.anmeldung.konto_anlegen("r-1", "AA==").await.is_err());
        assert!(!a.anmeldung.einsatzbereit().unwrap());

        assert!(a.anmeldung.konto_fortsetzen().await.unwrap().is_some());
        assert_eq!(
            a.anmeldung.token().unwrap(),
            a.anmeldung.anyid.token_gesehen.lock().unwrap()[0]
        );
    }

    /// Das Konto entstand nie: Die Vormerkung geht, ein neuer Versuch ist frei.
    #[tokio::test]
    async fn ein_nie_entstandenes_konto_blockiert_nichts() {
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());
        *a.anmeldung.anyid.reisst_ab.lock().unwrap() = true;
        assert!(a.anmeldung.konto_anlegen("r-1", "AA==").await.is_err());
        *a.anmeldung.anyid.ticket.lock().unwrap() = Ticketantwort::Widerrufen;

        assert_eq!(a.anmeldung.konto_fortsetzen().await.unwrap(), None);
        assert_eq!(a.anmeldung.vorgemerkt().unwrap(), None);
    }

    #[tokio::test]
    async fn ein_abgerissener_tausch_laesst_sich_wiederholen() {
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());
        a.anmeldung.ausweis.schreiben("aus-der-sicherung").unwrap();
        *a.anmeldung.anyid.reisst_ab.lock().unwrap() = true;

        assert!(a.anmeldung.ausweis_tauschen().await.is_err());
        assert_eq!(a.anmeldung.token().unwrap(), "aus-der-sicherung");

        a.anmeldung.ausweis_tauschen().await.unwrap();
        assert_eq!(a.anmeldung.token().unwrap().len(), 64);
        assert!(a.anmeldung.einsatzbereit().unwrap());
    }

    /// Abgelegt, aber vor dem Aufraeumen beendet: nicht noch einmal tauschen.
    #[tokio::test]
    async fn ein_abgelegter_tausch_wird_nicht_wiederholt() {
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());
        a.anmeldung.ausweis.schreiben("neu").unwrap();
        a.anmeldung
            .vormerken(&Vormerkung::Tausch {
                alt: "x".into(),
                neu: "neu".into(),
            })
            .unwrap();

        a.anmeldung.ausweis_tauschen().await.unwrap();
        assert!(a.anmeldung.anyid.token_gesehen.lock().unwrap().is_empty());
        assert_eq!(a.anmeldung.token().unwrap(), "neu");
    }

    #[tokio::test]
    async fn der_getauschte_ausweis_ersetzt_den_alten() {
        let a = aufbauen(
            FakeAnyid::neu().dann(FakeAnyid::fertig()),
            FakeOpenany::neu(),
        );
        let kopplung = a.anmeldung.koppeln_beginnen().await.unwrap();
        a.anmeldung.koppeln_abholen(&kopplung).await.unwrap();

        a.anmeldung.ausweis_tauschen().await.unwrap();

        assert_eq!(a.anmeldung.token().unwrap().len(), 64);
        assert_eq!(a.anmeldung.vorgemerkt().unwrap(), None);
        assert_eq!(
            a.anmeldung.anyid.token_gesehen.lock().unwrap()[0],
            "anyid-geraetetoken"
        );
        assert_eq!(
            a.anmeldung.schluessel().unwrap().as_deref(),
            Some("15|schluessel-2")
        );
    }

    #[tokio::test]
    async fn eine_schon_getauschte_datei_meldet_ab() {
        let a = aufbauen(FakeAnyid::neu(), FakeOpenany::neu());
        a.anmeldung.ausweis.schreiben("schon-getauscht").unwrap();

        let fehler = a.anmeldung.ausweis_tauschen().await.unwrap_err();

        assert!(matches!(
            fehler,
            Anmeldefehler::Anyid(AnyidError::GeraetWiderrufen)
        ));
        assert_eq!(a.anmeldung.ausweis.lesen().unwrap(), None);
    }
}
