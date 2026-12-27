//! Eine Notiz, einen Termin oder eine Datei von einer Gegenstelle annehmen.
//!
//! **Eine Hand fuer beide Richtungen**: der [`crate::Laeufer`], der zieht, und
//! die [`crate::Auskunft`], der ein anderes Geraet schickt. Entschieden sie
//! verschieden, haenge das Ergebnis daran, wer zuerst abgeglichen hat.
//!
//! Verglichen wird in zwei Teilen, jeder fuer sich dreiseitig:
//!
//! * der INHALT -- der Text einer Notiz, die Felder eines Termins, die Bytes
//!   einer Datei ([`entscheiden`]); beidseitig geaendert gibt es eine
//!   Konfliktkopie.
//! * das BEIWERK -- Titel und Mappe einer Notiz, der Kalender eines Termins,
//!   Name und Ordner einer Datei.
//!   Wird hier umbenannt und drueben weitergeschrieben, bleibt beides.
//!   Beidseitig geaendert gilt eine Seite: Eine Kopie wegen eines Titels
//!   waere mehr Unordnung, als sie rettet.

use crate::entscheidung::{entscheiden, ursprung_waehlen, Entscheidung};
use crate::hinaus::{datei_aus_eintrag, exif_wert, freie_zk_id, konflikttitel};
use openany_client::{
    abdruck_von_eintrag, notizabdruck, Art, Eintrag, Terminfelder, Was, VORFAHREN,
};
use openany_store::{konfliktname, Datei, Notiz, Protokoll, Speicher, SpeicherFehler, Termin};

/// Das Feld, mit dem ein Geraet dem anderen den gemeinsamen Stand des
/// Beiwerks nennt -- wie `base_hash` fuer den Inhalt. Einem Server wird es
/// nie geschickt.
pub(crate) const BASIS_BEIWERK: &str = "base_beiwerk";

fn genannte_vorfahren(eintrag: &Eintrag) -> impl DoubleEndedIterator<Item = &str> {
    let liste = eintrag.felder.get(VORFAHREN).and_then(|v| v.as_array());
    liste.into_iter().flatten().filter_map(|a| a.as_str())
}

/// Dieser Stand verlaesst jetzt das Geraet. Gemerkt wird er VORHER: Kommt er
/// an und nur die Antwort nicht, kennt ihn drueben trotzdem jemand.
pub(crate) fn geht_hinaus(s: &Speicher, eintrag: &Eintrag) -> Result<(), SpeicherFehler> {
    match (&eintrag.art, eintrag.text("hash")) {
        (Art::Notiz | Art::Termin | Art::Datei, Some(hash)) => {
            s.vorfahren_merken(&eintrag.art, &eintrag.key, [hash])
        }
        _ => Ok(()),
    }
}

/// Der angekommene Stand und alles, wovon er abstammt, liegt hinter dem
/// hiesigen: Er wurde uebernommen, war der aeltere oder liegt als Kopie
/// daneben.
fn angekommen(s: &Speicher, eintrag: &Eintrag, abdruck: &str) -> Result<(), SpeicherFehler> {
    let alle = genannte_vorfahren(eintrag).rev().chain([abdruck]);
    s.vorfahren_merken(&eintrag.art, &eintrag.key, alle)
}

/// Zwei verschiedene Staende: Stammt einer vom anderen ab? Dann gilt der
/// juengere, und niemand hat gleichzeitig geschrieben.
///
/// Gefragt wird auch, wenn nach dem gemeinsamen Stand drueben die neuere
/// liegt (`sonst` ist dann [`Entscheidung::Uebernehmen`]). Ein drittes Geraet
/// kann eine Fassung zurueckgebracht haben, ohne die hiesige zu kennen: Der
/// Server nimmt sie, solange seine eigene im Papierkorb liegt.
///
/// Stammt jeder vom anderen ab, kehrte jemand zu einem frueheren Text zurueck.
/// Dann weiss es nur der gemeinsame Stand.
fn nach_abstammung(
    s: &Speicher,
    eintrag: &Eintrag,
    hier: &str,
    drueben: &str,
    sonst: Entscheidung,
) -> Result<Entscheidung, SpeicherFehler> {
    // Ohne Liste (aeltere Fassungen der App, Freigaben) oder mit einer vollen,
    // aus der Aelteres schon herausfiel, widerlegt sie nichts.
    let vollstaendig = eintrag
        .felder
        .get(VORFAHREN)
        .and_then(|v| v.as_array())
        .is_some_and(|l| l.len() + 1 < openany_store::VORFAHREN);
    if sonst == Entscheidung::Uebernehmen && !vollstaendig {
        return Ok(sonst);
    }
    let hier_aelter = genannte_vorfahren(eintrag).any(|a| a == hier);
    let drueben_aelter = s
        .vorfahren(&eintrag.art, &eintrag.key)?
        .iter()
        .any(|a| a == drueben);
    Ok(match (hier_aelter, drueben_aelter) {
        (true, false) => Entscheidung::Uebernehmen,
        (false, true) => Entscheidung::HierBleibt,
        (true, true) => sonst,
        (false, false) => Entscheidung::Konflikt,
    })
}

/// Unter dieser Art steht der gemeinsame Stand des Beiwerks bei den
/// Urspruengen, neben dem des Inhalts.
fn beiwerkart(art: &Art) -> Art {
    Art::Unbekannt(format!("{}#beiwerk", art.ueber_die_leitung()))
}

pub(crate) fn notizbeiwerk(titel: &str, mappe: Option<&str>) -> String {
    notizabdruck(&format!("{titel}\n{}", mappe.unwrap_or_default()))
}

fn dateibeiwerk(d: &Datei) -> String {
    let ordner = d.eltern.as_deref().unwrap_or_default();
    notizabdruck(&format!("{}\n{}\n{ordner}", d.name, d.zone))
}

/// Diese Datei -- mit diesem Inhalt, Namen und Ordner -- hat die Gegenstelle
/// jetzt: nach dem Hochladen, oder weil sie den Eintrag angenommen hat.
pub fn datei_liegt_dort(
    s: &Speicher,
    basis: &str,
    eintrag: &Eintrag,
) -> Result<(), SpeicherFehler> {
    let Some(d) = datei_aus_eintrag(eintrag) else {
        return Ok(());
    };
    stand_merken(
        s,
        basis,
        &Art::Datei,
        &d.uuid,
        d.abdruck.as_deref().unwrap_or_default(),
        &dateibeiwerk(&d),
    )
}

/// Das Beiwerk eines Eintrags; `None` bei Arten ohne eines -- und bei einer
/// Datei: Ob drueben schon alles so steht, sagt es dort nicht (der Wunsch
/// „auf den Server“, Vorschau und EXIF reisen auch mit).
pub(crate) fn beiwerk_von(eintrag: &Eintrag) -> Option<String> {
    match eintrag.art {
        Art::Notiz => Some(notizbeiwerk(
            eintrag.text("title").unwrap_or_default(),
            eintrag.text("folder"),
        )),
        Art::Termin => eintrag.text("calendar").map(str::to_string),
        _ => None,
    }
}

pub(crate) fn beiwerk_ursprung(
    s: &Speicher,
    basis: &str,
    art: &Art,
    key: &str,
) -> Result<Option<String>, SpeicherFehler> {
    s.ursprung(basis, &beiwerkart(art), key)
}

/// Inhalt und Beiwerk sind ab jetzt beidseitig bekannt.
pub(crate) fn stand_merken(
    s: &Speicher,
    basis: &str,
    art: &Art,
    key: &str,
    abdruck: &str,
    beiwerk: &str,
) -> Result<(), SpeicherFehler> {
    s.ursprung_merken(basis, art, key, abdruck)?;
    s.ursprung_merken(basis, &beiwerkart(art), key, beiwerk)
}

/// Unter dieser Art steht der Abdruck eines Kontaktfotos, das es anderswo
/// gibt, das sich aber nicht holen liess -- fuer alle Gegenstellen gemeinsam.
fn fehlfotoart() -> Art {
    Art::Unbekannt("contact#foto".into())
}

/// Dieses Foto gibt es, nur hier nicht. Ohne den Vermerk meldete der Kontakt
/// beim naechsten Hinausgehen "kein Foto", und es verschwaende ueberall.
pub(crate) fn foto_fehlt_merken(
    s: &Speicher,
    key: &str,
    abdruck: Option<&str>,
) -> Result<(), SpeicherFehler> {
    match abdruck {
        Some(a) => s.ursprung_merken("", &fehlfotoart(), key, a),
        None => s.ursprung_vergessen("", &fehlfotoart(), key),
    }
}

pub(crate) fn foto_fehlt(s: &Speicher, key: &str) -> Result<Option<String>, SpeicherFehler> {
    s.ursprung("", &fehlfotoart(), key)
}

/// Bis wohin gezogen ist, wenn der ganze Bestand mit `cursor` ankam.
///
/// Der Bestand nennt nicht, was im Papierkorb liegt. Brach ein frueherer
/// Versuch ab, steht hier schon etwas daraus, und was seither weggelegt
/// wurde, bliebe fuer immer stehen. Deshalb gilt der Stand des ERSTEN
/// Versuchs; was danach geschah, kommt noch einmal einzeln.
pub(crate) fn bestand_ab(s: &Speicher, basis: &str, cursor: i64) -> Result<i64, SpeicherFehler> {
    let art = Art::Unbekannt("#bestand".into());
    if let Some(erster) = s.ursprung(basis, &art, "")?.and_then(|c| c.parse().ok()) {
        return Ok(cursor.min(erster));
    }
    s.ursprung_merken(basis, &art, "", &cursor.to_string())?;
    Ok(cursor)
}

/// Der Bestand ist ganz da.
pub(crate) fn bestand_fertig(s: &Speicher, basis: &str) -> Result<(), SpeicherFehler> {
    s.ursprung_vergessen(basis, &Art::Unbekannt("#bestand".into()), "")
}

/// Diesen Eintrag kennt die Gegenstelle jetzt genauso -- weil sie ihn annahm
/// oder weil sie ihn holte.
pub(crate) fn drueben_bekannt(
    s: &Speicher,
    basis: &str,
    eintrag: &Eintrag,
) -> Result<(), SpeicherFehler> {
    // Nur fuer die Arten, die dreiseitig entschieden werden.
    if !matches!(eintrag.art, Art::Notiz | Art::Termin | Art::Datei) {
        return Ok(());
    }
    if eintrag.was != Was::Da {
        return stand_nach_fortnehmen(s, basis, eintrag);
    }
    if eintrag.art == Art::Datei {
        return datei_liegt_dort(s, basis, eintrag);
    }
    if let (Some(hash), Some(beiwerk)) = (eintrag.text("hash"), beiwerk_von(eintrag)) {
        // Der Abdruck steht schon im Eintrag -- ihn hier neu zu rechnen
        // waere dieselbe Rechnung zweimal.
        stand_merken(s, basis, &eintrag.art, &eintrag.key, hash, &beiwerk)?;
    }
    Ok(())
}

/// Die Sache liegt drueben im Papierkorb oder ist fort.
///
/// Im PAPIERKORB bleibt der Stand des Inhalts bekannt: Kommt sie zurueck und
/// wurde auf einer Seite weitergeschrieben, ist das sonst nicht von einem
/// Konflikt zu unterscheiden. Das Beiwerk wird vergessen -- damit gilt sie
/// nicht mehr als "steht drueben genauso" ([`schon_drueben`]).
///
/// Ist sie FORT, gibt es keinen gemeinsamen Stand mehr.
pub(crate) fn stand_nach_fortnehmen(
    s: &Speicher,
    basis: &str,
    eintrag: &Eintrag,
) -> Result<(), SpeicherFehler> {
    if eintrag.was == Was::Fort {
        s.ursprung_vergessen(basis, &eintrag.art, &eintrag.key)?;
    }
    s.ursprung_vergessen(basis, &beiwerkart(&eintrag.art), &eintrag.key)
}

/// Kennt die Gegenstelle genau diesen Stand schon? Dann muss
/// Weitergereichtes nicht noch einmal hin -- und eine Umbenennung, die dort
/// inzwischen ankam, wird nicht vom aelteren Stand ueberschrieben.
pub(crate) fn schon_drueben(
    s: &Speicher,
    basis: &str,
    eintrag: &Eintrag,
) -> Result<bool, SpeicherFehler> {
    let (Was::Da, Some(beiwerk), Some(abdruck)) =
        (eintrag.was, beiwerk_von(eintrag), eintrag.text("hash"))
    else {
        return Ok(false);
    };
    Ok(
        s.ursprung(basis, &eintrag.art, &eintrag.key)?.as_deref() == Some(abdruck)
            && beiwerk_ursprung(s, basis, &eintrag.art, &eintrag.key)?.as_deref()
                == Some(beiwerk.as_str()),
    )
}

/// Bleibt diese Sache hier, obwohl sie drueben im Papierkorb liegt?
///
/// Ja, wenn sie hier lebt und das noch hinaus muss: Die Loeschung von drueben
/// kann die eigene sein, die der Server zurueckgibt, nachdem die Sache hier
/// schon wieder aus dem Papierkorb kam. Was dieses Geraet bloss weiterreicht,
/// kann dagegen laengst ueberholt sein; es bleibt nur, wenn es juenger ist.
pub(crate) fn ueberlebt_papierkorb(
    s: &Speicher,
    basis: &str,
    eintrag: &Eintrag,
) -> Result<bool, SpeicherFehler> {
    let Some((hier, false)) = s.zuletzt(&eintrag.art, &eintrag.key)? else {
        return Ok(false);
    };
    if s.eigenes_steht_aus(basis, &eintrag.art, &eintrag.key)? {
        return Ok(true);
    }
    if !s.steht_aus(basis, &eintrag.art, &eintrag.key)? {
        return Ok(false);
    }
    let zeit = |t: &str| chrono::DateTime::parse_from_rfc3339(t).ok();
    Ok(
        match (eintrag.text("deleted_at").and_then(zeit), zeit(&hier)) {
            (Some(drueben), Some(hier)) => hier > drueben,
            _ => false,
        },
    )
}

/// Hier endgueltig geloescht, und von drueben kommt nur zurueck, was dort
/// schon bekannt war? Dann bleibt sie fort; die Loeschung geht noch hinaus.
/// Wurde drueben inzwischen weitergeschrieben, gilt das.
pub(crate) fn bleibt_geloescht(
    s: &Speicher,
    basis: &str,
    eintrag: &Eintrag,
) -> Result<bool, SpeicherFehler> {
    Ok(eintrag.was == Was::Da
        && s.zuletzt(&eintrag.art, &eintrag.key)?.is_none()
        && eintrag.text("hash").is_some()
        && s.ursprung(basis, &eintrag.art, &eintrag.key)?.as_deref() == eintrag.text("hash")
        && s.eigenes_steht_aus(basis, &eintrag.art, &eintrag.key)?)
}

/// Bleibt diese Sache hier, obwohl sie drueben endgueltig geloescht wurde?
///
/// Ja, wenn hier etwas geschrieben wurde, das noch kein anderes Geraet und
/// kein Server hat: Die Loeschung galt einem aelteren Stand. Die Sache geht beim naechsten
/// Schieben wieder hinaus.
pub(crate) fn ueberlebt_loeschung(s: &Speicher, eintrag: &Eintrag) -> Result<bool, SpeicherFehler> {
    let lebt = match eintrag.art {
        Art::Notiz => s
            .notiz(&eintrag.key)?
            .is_some_and(|n| n.papierkorb_at.is_none()),
        Art::Termin => s
            .termin(&eintrag.key)?
            .is_some_and(|t| t.papierkorb_at.is_none()),
        Art::Kontakt => s
            .kontakt(&eintrag.key)?
            .is_some_and(|k| k.papierkorb_at.is_none()),
        Art::Datei => s
            .datei(&eintrag.key)?
            .is_some_and(|d| !d.ist_ordner && d.papierkorb_at.is_none()),
        _ => false,
    };
    if !lebt || !s.nur_hier_bekannt(&eintrag.art, &eintrag.key)? {
        return Ok(false);
    }
    // Drueben ist auch das Foto fort; ohne diesen Schritt kaeme der Kontakt
    // ohne Bild an, und das naechste Ziehen naehme es hier ebenfalls weg.
    if eintrag.art == Art::Kontakt && s.kontaktfoto_hinaus(&eintrag.key)?.is_none() {
        if let Some(bytes) = s.kontaktfoto(&eintrag.key)? {
            s.kontaktfoto_setzen(&eintrag.key, &bytes)?;
        }
    }
    Ok(true)
}

/// Was mit einem angenommenen Eintrag geschah.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Angenommen {
    Gleich,
    Neu,
    Geaendert,
    /// Die fremde Fassung liegt als eigene Sache daneben.
    Konflikt,
}

pub(crate) struct Annahme<'a> {
    pub s: &'a Speicher,
    pub basis: &'a str,
    /// Wie die Gegenseite im Titel einer Konfliktkopie heisst.
    pub wer: String,
    /// Wie dieses Geraet heisst -- fuer eine Kopie der hiesigen Fassung.
    pub ich: &'a str,
    /// Hat die Gegenseite von sich aus geschickt? Dann ist der gemeinsame
    /// Stand, den SIE nennt, der frischere.
    pub geschickt: bool,
}

impl Annahme<'_> {
    pub fn notiz(&self, eintrag: &Eintrag, inhalt: String) -> Result<Angenommen, SpeicherFehler> {
        self.s.am_stueck(|| self.notiz_schritt(eintrag, inhalt))
    }

    pub fn termin(&self, eintrag: &Eintrag) -> Result<Option<Angenommen>, SpeicherFehler> {
        // Ohne Kalender-uuid ist er nicht zuzuordnen -- das waere ein
        // kaputter Eintrag, kein fehlender Kalender.
        let Some(kalender) = eintrag.text("calendar") else {
            return Ok(None);
        };
        self.s
            .am_stueck(|| self.termin_schritt(eintrag, kalender))
            .map(Some)
    }

    pub fn datei(&self, eintrag: &Eintrag) -> Result<Option<Angenommen>, SpeicherFehler> {
        let Some(neu) = datei_aus_eintrag(eintrag) else {
            return Ok(None);
        };
        self.s
            .am_stueck(|| self.datei_schritt(eintrag, neu))
            .map(Some)
    }

    /// Dreiseitig ueber den Abdruck des Inhalts. Zwei Dinge sind anders als
    /// bei einer Notiz:
    ///
    /// * **Die Kopie ist die hiesige Fassung**, und unter der alten uuid steht
    ///   danach die fremde. Mit dem Eintrag kamen keine Bytes; die hiesige
    ///   Fassung aber liegt hier, und nur hier.
    /// * Ohne gemeinsamen Stand gilt die fremde, solange hier nichts aussteht:
    ///   Dann hat an der hiesigen niemand etwas geaendert, das sonst keiner
    ///   haette.
    fn datei_schritt(&self, eintrag: &Eintrag, neu: Datei) -> Result<Angenommen, SpeicherFehler> {
        let s = self.s;
        let beiwerk = dateibeiwerk(&neu);
        let getan = match s.datei(&eintrag.key)? {
            None => {
                s.datei_schreiben(&neu, Protokoll::Von(self.basis))?;
                Angenommen::Neu
            }
            Some(da) => {
                let aussteht = s.steht_aus(self.basis, &Art::Datei, &eintrag.key)?;
                let mut soll = da.clone();
                let mut kopie = false;

                let entscheidung = self.dateientscheidung(eintrag, &da, &neu, aussteht)?;
                // Bleibt die hiesige Fassung, obwohl sie laengst drueben war,
                // muss sie noch einmal hin.
                let nochmal =
                    entscheidung == Entscheidung::HierBleibt && !aussteht && neu.abdruck.is_some();
                match entscheidung {
                    // Derselbe Inhalt; was nur eine Seite dazu weiss, wissen
                    // danach beide.
                    Entscheidung::Unveraendert => {
                        let gilt = |hier: bool, dort: bool| dort && (!hier || !aussteht);
                        if gilt(da.vorschau.is_some(), neu.vorschau.is_some()) {
                            soll.vorschau = neu.vorschau.clone();
                        }
                        if gilt(!da.exif.is_empty(), !neu.exif.is_empty())
                            && exif_wert(&da.exif) != exif_wert(&neu.exif)
                        {
                            soll.exif = neu.exif.clone();
                        }
                        if gilt(!da.mime.is_empty(), !neu.mime.is_empty()) {
                            soll.mime = neu.mime.clone();
                        }
                        if gilt(da.groesse > 0, neu.groesse > 0) {
                            soll.groesse = neu.groesse;
                        }
                    }
                    Entscheidung::HierBleibt => {}
                    wie => {
                        if wie == Entscheidung::Konflikt {
                            self.datei_danebenlegen(&da)?;
                            kopie = true;
                        }
                        soll = Datei {
                            zone: da.zone.clone(),
                            eltern: da.eltern.clone(),
                            name: da.name.clone(),
                            ..neu.clone()
                        };
                    }
                }

                // Drueben lebt sie: wie bei einer Notiz.
                if !aussteht {
                    soll.papierkorb_at = None;
                }
                if soll.papierkorb_at.is_none()
                    && self.beiwerk_gilt(
                        eintrag,
                        &dateibeiwerk(&da),
                        &beiwerk,
                        &da.geaendert_at,
                        aussteht,
                    )?
                {
                    soll.zone = neu.zone.clone();
                    soll.eltern = neu.eltern.clone();
                    soll.name = neu.name.clone();
                }

                // Der Zeitpunkt allein ist keine Aenderung.
                soll.geaendert_at = da.geaendert_at.clone();
                let geaendert = soll != da || nochmal;
                if geaendert {
                    let gemischt = soll.abdruck != neu.abdruck
                        || soll.vorschau != neu.vorschau
                        || exif_wert(&soll.exif) != exif_wert(&neu.exif)
                        || dateibeiwerk(&soll) != beiwerk;
                    soll.geaendert_at = if gemischt {
                        String::new()
                    } else {
                        neu.geaendert_at.clone()
                    };
                    s.datei_schreiben(&soll, self.protokoll(gemischt))?;
                }
                ausgang(kopie, geaendert)
            }
        };
        datei_liegt_dort(s, self.basis, eintrag)?;
        if let Some(abdruck) = &neu.abdruck {
            angekommen(s, eintrag, abdruck)?;
        }
        Ok(getan)
    }

    fn dateientscheidung(
        &self,
        eintrag: &Eintrag,
        da: &Datei,
        neu: &Datei,
        aussteht: bool,
    ) -> Result<Entscheidung, SpeicherFehler> {
        let (hier, drueben) = match (da.abdruck.as_deref(), neu.abdruck.as_deref()) {
            (Some(h), Some(d)) => (h, d),
            // Ein Ordner -- oder eine Seite kennt den Inhalt noch gar nicht.
            (None, Some(_)) => return Ok(Entscheidung::Uebernehmen),
            (Some(_), None) => return Ok(Entscheidung::HierBleibt),
            (None, None) => return Ok(Entscheidung::Unveraendert),
        };
        let eigener = self.s.ursprung(self.basis, &Art::Datei, &eintrag.key)?;
        let ursprung = self
            .waehlen(eigener, eintrag.text("base_hash"), Some(hier), drueben)
            .filter(|u| u == hier || u == drueben);
        // Beim Server ist auch vermerkt, welcher Inhalt zuletzt hinaufging.
        let ursprung = match ursprung {
            Some(u) => Some(u),
            None => self.s.sachen_dort(self.basis)?.remove(&eintrag.key),
        };
        let e = match entscheiden(ursprung.as_deref(), Some(hier), drueben) {
            e @ (Entscheidung::Konflikt | Entscheidung::Uebernehmen) => {
                nach_abstammung(self.s, eintrag, hier, drueben, e)?
            }
            e => e,
        };
        Ok(match e {
            // Im Papierkorb ging nur gemeldet hinaus, DASS sie dort liegt. Ihre
            // Fassung kennt sonst niemand.
            Entscheidung::Konflikt if !aussteht && da.papierkorb_at.is_none() => {
                Entscheidung::Uebernehmen
            }
            e => e,
        })
    }

    /// Die hiesige Fassung als eigene Datei daneben -- auch in den
    /// Papierkorb, wenn sie dort lag.
    fn datei_danebenlegen(&self, da: &Datei) -> Result<(), SpeicherFehler> {
        let kopie = Datei {
            uuid: uuid::Uuid::new_v4().to_string(),
            name: konfliktname(&da.name, self.ich, chrono::Local::now()),
            geaendert_at: String::new(),
            ..da.clone()
        };
        self.s.datei_schreiben(&kopie, Protokoll::Merken)?;
        if self.s.auf_server(&da.uuid)? {
            self.s
                .auf_server_setzen(&Art::Datei, &kopie.uuid, true, Protokoll::Merken)?;
        }
        Ok(())
    }

    fn notiz_schritt(
        &self,
        eintrag: &Eintrag,
        inhalt: String,
    ) -> Result<Angenommen, SpeicherFehler> {
        let s = self.s;
        let drueben = notizabdruck(&inhalt);
        let neu = Notiz {
            zk_id: eintrag.key.clone(),
            titel: eintrag.text("title").unwrap_or_default().to_string(),
            inhalt,
            mappe: eintrag.text("folder").map(str::to_string),
            papierkorb_at: None,
            geaendert_at: eintrag.text("updated_at").unwrap_or_default().to_string(),
        };
        let beiwerk = notizbeiwerk(&neu.titel, neu.mappe.as_deref());
        let da = s.notiz(&eintrag.key)?;
        let hier = da.as_ref().map(|n| notizabdruck(&n.inhalt));
        let entscheidung = self.entscheidung(eintrag, hier.as_deref(), &drueben)?;

        let getan = match da {
            None => {
                s.notiz_schreiben(&neu, Protokoll::Von(self.basis))?;
                Angenommen::Neu
            }
            Some(da) => {
                let aussteht = s.steht_aus(self.basis, &Art::Notiz, &eintrag.key)?;
                let mut soll = da.clone();
                let mut kopie = false;

                match entscheidung {
                    Entscheidung::Uebernehmen | Entscheidung::Anlegen => {
                        soll.inhalt = neu.inhalt.clone();
                        soll.papierkorb_at = None;
                    }
                    // Ein Board (board.rs) wird je Element zusammengefuehrt --
                    // dort gibt es nichts zu raten.
                    Entscheidung::Konflikt => {
                        let titel = |id: &str| s.notiz(id).ok().flatten().map(|n| n.titel);
                        match crate::board::ist_board(&da.inhalt)
                            .then(|| crate::board::zusammenfuehren(&da.inhalt, &neu.inhalt, &titel))
                            .flatten()
                        {
                            Some(z) => soll.inhalt = z,
                            // **Der hiesige Stand bleibt unangetastet** -- die
                            // fremde Fassung kommt als eigene Notiz daneben,
                            // mit EIGENER zk_id und im Protokoll: Drueben
                            // kennt sie niemand. Zusammenfuehren hiesse raten,
                            // und geratener Text ist verlorener Text.
                            None => {
                                s.notiz_schreiben(
                                    &Notiz {
                                        zk_id: freie_zk_id(s)?,
                                        titel: konflikttitel(&neu.titel, &self.wer),
                                        geaendert_at: String::new(),
                                        ..neu.clone()
                                    },
                                    Protokoll::Merken,
                                )?;
                                kopie = true;
                            }
                        }
                    }
                    Entscheidung::Unveraendert | Entscheidung::HierBleibt => {}
                }

                // Drueben lebt sie. Liegt sie hier im Papierkorb, ohne dass
                // dieses Geraet das noch zu melden haette, wurde sie drueben
                // zurueckgeholt.
                if !aussteht {
                    soll.papierkorb_at = None;
                }
                // Was hier im Papierkorb bleibt, geht gleich so hinaus.
                if soll.papierkorb_at.is_none()
                    && self.beiwerk_gilt(
                        eintrag,
                        &notizbeiwerk(&da.titel, da.mappe.as_deref()),
                        &beiwerk,
                        &da.geaendert_at,
                        aussteht,
                    )?
                {
                    soll.titel = neu.titel.clone();
                    soll.mappe = neu.mappe.clone();
                }

                // Bleibt die hiesige Fassung, obwohl sie laengst drueben war,
                // muss sie noch einmal hin.
                let nochmal = entscheidung == Entscheidung::HierBleibt && !aussteht;
                let geaendert = soll != da || nochmal;
                if geaendert {
                    // Steht hier danach genau, was drueben steht, ist es
                    // keine hiesige Aenderung. Ist es aus beiden gemischt,
                    // muss es wieder hinaus.
                    let gemischt = soll.inhalt != neu.inhalt
                        || notizbeiwerk(&soll.titel, soll.mappe.as_deref()) != beiwerk;
                    soll.geaendert_at = if gemischt {
                        String::new()
                    } else {
                        neu.geaendert_at.clone()
                    };
                    s.notiz_schreiben(&soll, self.protokoll(gemischt))?;
                }
                ausgang(kopie, geaendert)
            }
        };

        // **Der gemeinsame Stand ist IMMER der fremde**, auch nach einem
        // Konflikt: Damit ist der Streit beigelegt, und der naechste Lauf
        // schiebt die hiesige Fassung als die neuere hinueber.
        stand_merken(s, self.basis, &Art::Notiz, &eintrag.key, &drueben, &beiwerk)?;
        angekommen(s, eintrag, &drueben)?;
        Ok(getan)
    }

    /// Dreiseitig wie eine Notiz, ueber den Abdruck der Felder.
    ///
    /// **Fehlt der Kalender hier noch, wird der Termin trotzdem
    /// aufgenommen**, mit seiner echten Kalender-uuid -- anders als beim
    /// Server. Das ist kein Raten, sondern ein Verweis auf etwas, das noch
    /// kommt; uebergangen waere er verloren, weil die Marke weiterrueckt.
    fn termin_schritt(
        &self,
        eintrag: &Eintrag,
        kalender: &str,
    ) -> Result<Angenommen, SpeicherFehler> {
        let s = self.s;
        let drueben = abdruck_von_eintrag(&eintrag.felder);
        let neu = Termin {
            uuid: eintrag.key.clone(),
            kalender_uuid: kalender.to_string(),
            felder: Terminfelder::aus_eintrag(&eintrag.felder),
            papierkorb_at: None,
            geaendert_at: eintrag.text("updated_at").unwrap_or_default().to_string(),
        };
        let da = s.termin(&eintrag.key)?;
        let hier = da.as_ref().map(Termin::abdruck);
        let entscheidung = self.entscheidung(eintrag, hier.as_deref(), &drueben)?;

        let getan = match da {
            None => {
                s.termin_schreiben(&neu, Protokoll::Von(self.basis))?;
                Angenommen::Neu
            }
            Some(da) => {
                let aussteht = s.steht_aus(self.basis, &Art::Termin, &eintrag.key)?;
                let mut soll = da.clone();
                let mut kopie = false;

                match entscheidung {
                    Entscheidung::Uebernehmen | Entscheidung::Anlegen => {
                        soll.felder = neu.felder.clone();
                        soll.papierkorb_at = None;
                    }
                    Entscheidung::Konflikt => {
                        let mut felder = neu.felder.clone();
                        felder.titel = konflikttitel(&felder.titel, &self.wer);
                        s.termin_schreiben(
                            &Termin {
                                // EIGENE uuid: Zwei Zeilen mit derselben
                                // Identitaet koennte kein Abgleich mehr
                                // auseinanderhalten.
                                uuid: uuid::Uuid::new_v4().to_string(),
                                felder,
                                geaendert_at: String::new(),
                                ..neu.clone()
                            },
                            Protokoll::Merken,
                        )?;
                        kopie = true;
                    }
                    Entscheidung::Unveraendert | Entscheidung::HierBleibt => {}
                }

                if !aussteht {
                    soll.papierkorb_at = None;
                }
                if soll.papierkorb_at.is_none()
                    && self.beiwerk_gilt(
                        eintrag,
                        &da.kalender_uuid,
                        kalender,
                        &da.geaendert_at,
                        aussteht,
                    )?
                {
                    soll.kalender_uuid = kalender.to_string();
                }

                // Bleibt die hiesige Fassung, obwohl sie laengst drueben war,
                // muss sie noch einmal hin.
                let nochmal = entscheidung == Entscheidung::HierBleibt && !aussteht;
                let geaendert = soll != da || nochmal;
                if geaendert {
                    let gemischt =
                        soll.felder.abdruck() != drueben || soll.kalender_uuid != kalender;
                    soll.geaendert_at = if gemischt {
                        String::new()
                    } else {
                        neu.geaendert_at.clone()
                    };
                    s.termin_schreiben(&soll, self.protokoll(gemischt))?;
                }
                ausgang(kopie, geaendert)
            }
        };

        stand_merken(
            s,
            self.basis,
            &Art::Termin,
            &eintrag.key,
            &drueben,
            kalender,
        )?;
        angekommen(s, eintrag, &drueben)?;
        Ok(getan)
    }

    fn protokoll(&self, gemischt: bool) -> Protokoll<'_> {
        if gemischt {
            Protokoll::Merken
        } else {
            Protokoll::Von(self.basis)
        }
    }

    /// Der Inhalt, dreiseitig. Der gemeinsame Stand kommt aus dem eigenen
    /// Gedaechtnis und dem `base_hash` im Eintrag ([`ursprung_waehlen`]).
    ///
    /// **Ein Server schickt keinen `base_hash`, ein Geraet schon.** Hat das
    /// Tablet eine Notiz vom Telefon geholt und dann geaendert, kennt das
    /// Telefon keinen Ursprung dafuer -- es hat ja nur ausgeliefert. Ohne den
    /// genannten saehe es einen Konflikt, obwohl nur eine Seite schrieb.
    fn entscheidung(
        &self,
        eintrag: &Eintrag,
        hier: Option<&str>,
        drueben: &str,
    ) -> Result<Entscheidung, SpeicherFehler> {
        let eigener = self.s.ursprung(self.basis, &eintrag.art, &eintrag.key)?;
        let ursprung = self.waehlen(eigener, eintrag.text("base_hash"), hier, drueben);
        match (entscheiden(ursprung.as_deref(), hier, drueben), hier) {
            (e @ (Entscheidung::Konflikt | Entscheidung::Uebernehmen), Some(hier)) => {
                nach_abstammung(self.s, eintrag, hier, drueben, e)
            }
            (e, _) => Ok(e),
        }
    }

    /// Gilt das Beiwerk von drueben?
    fn beiwerk_gilt(
        &self,
        eintrag: &Eintrag,
        hier: &str,
        drueben: &str,
        hier_at: &str,
        aussteht: bool,
    ) -> Result<bool, SpeicherFehler> {
        if hier == drueben {
            return Ok(false);
        }
        let eigener = beiwerk_ursprung(self.s, self.basis, &eintrag.art, &eintrag.key)?;
        let ursprung = self.waehlen(eigener, eintrag.text(BASIS_BEIWERK), Some(hier), drueben);
        Ok(match ursprung.as_deref() {
            Some(u) if u == hier => true,
            Some(u) if u == drueben => false,
            // Beidseitig geaendert, oder kein gemeinsamer Stand bekannt (zwei
            // Geraete, die alles ueber ein drittes haben): das juengere. Das
            // hiesige kann nur gewinnen, wenn es auch hinausgeht.
            _ => !aussteht || juenger(eintrag, hier_at),
        })
    }

    fn waehlen(
        &self,
        eigener: Option<String>,
        genannt: Option<&str>,
        hier: Option<&str>,
        drueben: &str,
    ) -> Option<String> {
        let genannt = genannt.filter(|g| !g.is_empty()).map(str::to_string);
        let kandidaten = if self.geschickt {
            [genannt, eigener]
        } else {
            [eigener, genannt]
        };
        ursprung_waehlen(&kandidaten, hier, drueben)
    }
}

/// Ist der angekommene Stand juenger als der hiesige? Ohne lesbare Zeit:
/// nein, das Hiesige bleibt.
fn juenger(eintrag: &Eintrag, hier_at: &str) -> bool {
    let zeit = |t: &str| chrono::DateTime::parse_from_rfc3339(t).ok();
    match (eintrag.text("updated_at").and_then(zeit), zeit(hier_at)) {
        (Some(drueben), Some(hier)) => drueben > hier,
        _ => false,
    }
}

fn ausgang(kopie: bool, geaendert: bool) -> Angenommen {
    match (kopie, geaendert) {
        (true, _) => Angenommen::Konflikt,
        (_, true) => Angenommen::Geaendert,
        _ => Angenommen::Gleich,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVER: &str = "https://openany.beispiel.test";

    fn datei(s: &Speicher, abdruck: &str) {
        s.datei_schreiben(
            &Datei {
                uuid: "f".into(),
                zone: "documents".into(),
                eltern: Some("o".into()),
                name: "a.pdf".into(),
                abdruck: Some(abdruck.into()),
                ..Default::default()
            },
            Protokoll::Merken,
        )
        .unwrap();
    }

    fn vom_server(s: &Speicher, abdruck: &str) -> Angenommen {
        let e = Eintrag::neu(Art::Datei, "f", Was::Da)
            .mit("name", "a.pdf")
            .mit("zone", "documents")
            .mit("parent", "o")
            .mit("hash", abdruck);
        Annahme {
            s,
            basis: SERVER,
            wer: "openany".into(),
            ich: "Mac",
            geschickt: false,
        }
        .datei(&e)
        .unwrap()
        .unwrap()
    }

    fn hier(s: &Speicher) -> Datei {
        s.datei("f").unwrap().unwrap()
    }

    /// Hinaufgeladen, dann weitergeschrieben oder weggelegt: Das Echo des
    /// Hochgeladenen aendert daran nichts.
    #[test]
    fn das_echo_des_eigenen_hochladens_aendert_nichts() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        datei(&s, "eins");
        s.sache_dort_merken(SERVER, "f", "eins").unwrap();
        datei(&s, "zwei");
        assert_eq!(vom_server(&s, "eins"), Angenommen::Gleich);
        assert_eq!(hier(&s).abdruck.as_deref(), Some("zwei"));

        datei(&s, "eins");
        s.datei_papierkorb("f", Protokoll::Merken).unwrap();
        assert_eq!(vom_server(&s, "eins"), Angenommen::Gleich);
        assert!(hier(&s).papierkorb_at.is_some());
    }

    #[test]
    fn eine_fremde_fassung_verdraengt_die_ungesendete_nicht() {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        datei(&s, "eins");
        s.sache_dort_merken(SERVER, "f", "eins").unwrap();
        datei(&s, "von hier");
        assert_eq!(vom_server(&s, "vom Tablet"), Angenommen::Konflikt);
        assert_eq!(hier(&s).abdruck.as_deref(), Some("vom Tablet"));
        assert!(s
            .lebendige_dateien()
            .unwrap()
            .iter()
            .any(|d| d.abdruck.as_deref() == Some("von hier") && d.name.contains("Mac")));
    }
}
