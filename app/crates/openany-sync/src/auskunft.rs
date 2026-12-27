//! Die andere Haelfte: was ein Geraet einem gepaarten Geraet anbietet.
//!
//! Das Gegenstueck zu openanys `DeltaController` und `SyncApply` -- nur dass
//! hier kein Server antwortet, sondern das Telefon oder das Tablet selbst.
//! Das andere Geraet spricht mit dieser Auskunft ueber seinen ganz normalen
//! [`crate::Laeufer`]; fuer ihn ist sie eine [`crate::Gegenstelle`] wie jede
//! andere.
//!
//! **Kein Netz, kein HTTP.** Wie die Anfragen hereinkommen, entscheidet
//! `openany-nahbereich`. Hier stehen nur die Regeln -- und die sind dieselben
//! wie beim Ziehen im Laeufer, damit es gleichgueltig ist, welches der beiden
//! Geraete gerade auf "Jetzt abgleichen" getippt hat.
//!
//! **Ein Unterschied zum Server, und er ist gewollt:** Neben dem `base_hash`
//! im Eintrag zaehlt auch der eigene Ursprung fuer das anrufende Geraet. Ein
//! Server kennt keinen; ein Geraet schon, denn es hat selbst schon von dem
//! anderen gezogen. Welcher der beiden der frische ist, klaert
//! [`crate::ursprung_waehlen`].

use crate::annehmen::{
    bleibt_geloescht, drueben_bekannt, foto_fehlt_merken, geht_hinaus, stand_nach_fortnehmen,
    ueberlebt_loeschung, ueberlebt_papierkorb, Angenommen, Annahme,
};
use crate::hinaus::{
    anhang_aus_eintrag, auf_server_uebernehmen, ausserhalb_behaelter, geprueft_von, hinausbringen,
    mappenangaben_aus_eintrag, mappenangaben_gleich, wege_von,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use openany_client::{Art, Delta, Eintrag, Ergebnis, Was};
use openany_store::{
    fotoabdruck, Kalender, Kontakt, Protokoll, Speicher, SpeicherFehler, EINGESPIELT, FRUEHER,
};
use serde_json::Value;

/// Wie der Server es nennt.
fn aktion(getan: Angenommen) -> &'static str {
    match getan {
        Angenommen::Gleich => "unchanged",
        Angenommen::Neu => "created",
        Angenommen::Geaendert => "updated",
        Angenommen::Konflikt => "conflict",
    }
}

/// Die Auskunft fuer genau ein anrufendes Geraet.
pub struct Auskunft<'a> {
    speicher: &'a Speicher,
    /// Wie das anrufende Geraet HIER heisst -- dieselbe Basis, unter der
    /// dieses Geraet es selbst anspricht (`nah:<fingerabdruck>`). Nur so
    /// teilen sich beide Richtungen Marken und Urspruenge.
    basis: String,
    /// Wie DIESES Geraet heisst.
    herkunft: String,
}

impl<'a> Auskunft<'a> {
    pub fn neu(
        speicher: &'a Speicher,
        basis: impl Into<String>,
        herkunft: impl Into<String>,
    ) -> Self {
        Self {
            speicher,
            basis: basis.into(),
            herkunft: herkunft.into(),
        }
    }

    /// Eine Seite aus dem eigenen Protokoll -- in derselben Form, die der
    /// Server ausgibt.
    ///
    /// **Ohne Notiztext und ohne Fotobytes.** Die holt der Laeufer einzeln,
    /// und nur, wenn er sie braucht; eine Seite mit 500 Notizen soll nicht
    /// 500 Texte tragen.
    pub fn delta(&self, seit: i64) -> Result<Delta, SpeicherFehler> {
        if seit == EINGESPIELT {
            self.speicher.herkunft_ist_frueher(&self.basis)?;
        }
        let (aenderungen, cursor, more) = self.speicher.aenderungen_seit(seit)?;
        let mut eintraege = Vec::with_capacity(aenderungen.len());

        for aenderung in &aenderungen {
            // Was vom anrufenden Geraet kam, kennt es schon.
            if aenderung.herkunft.as_deref() == Some(self.basis.as_str()) {
                continue;
            }
            if ausserhalb_behaelter(self.speicher, aenderung)? {
                continue;
            }
            if let Some(mut eintrag) =
                hinausbringen(self.speicher, &self.basis, &self.herkunft, aenderung, false)?
            {
                // Was es frueher selbst geloescht hat, loescht hier niemand
                // ein zweites Mal: Vielleicht hat es die Sicherung gerade
                // deshalb eingespielt.
                let frueher = aenderung
                    .herkunft
                    .as_deref()
                    .is_some_and(|h| h.strip_suffix(FRUEHER) == Some(self.basis.as_str()));
                if frueher && eintrag.was != Was::Da {
                    continue;
                }
                geht_hinaus(self.speicher, &eintrag)?;
                eintrag.felder.remove("content");
                eintrag.felder.remove("photo_bytes");
                eintraege.push(eintrag);
            }
        }

        Ok(Delta {
            cursor,
            more,
            eintraege,
            speicher: None,
        })
    }

    pub fn notiztext(&self, zk_id: &str) -> Result<Option<String>, SpeicherFehler> {
        Ok(self.speicher.notiz(zk_id)?.map(|n| n.inhalt))
    }

    pub fn kontaktfoto(&self, uuid: &str) -> Result<Option<Vec<u8>>, SpeicherFehler> {
        self.speicher.kontaktfoto(uuid)
    }

    /// Das andere Geraet meldet, wie weit beide sind (siehe
    /// [`crate::Gegenstelle::marken_melden`]) -- aus seiner Sicht, also
    /// ueber Kreuz.
    ///
    /// **Nur vorwaerts.** Eine Meldung, die aelter ist als der eigene Stand,
    /// holte Erledigtes zurueck. Und nie ueber das eigene Protokoll hinaus:
    /// Eine Marke, die es hier gar nicht gibt, uebersprange kuenftige
    /// Aenderungen.
    pub fn marken_gemeldet(&self, eigene: i64, fremde: i64) -> Result<(), SpeicherFehler> {
        let marke = self.speicher.marke(&self.basis)?;

        // Was das andere Geraet von sich hierher geschoben hat, braucht
        // dieses Geraet nicht mehr bei ihm zu holen -- ausser nach dem
        // Einspielen einer Sicherung: Dann fehlt hier auch Aelteres.
        if eigene > marke.fremde && marke.fremde != EINGESPIELT {
            self.speicher.fremde_marke_setzen(&self.basis, eigene)?;
        }

        // Was es von hier geholt hat, braucht nicht mehr hinueber.
        let fremde = fremde.min(self.speicher.eigene_marke_jetzt()?);
        if fremde > marke.eigene {
            self.speicher.am_stueck(|| {
                self.geholtes_merken(marke.eigene, fremde)?;
                self.speicher.eigene_marke_setzen(&self.basis, fremde)
            })?;
        }

        Ok(())
    }

    /// Was das andere Geraet geholt hat, ist ab jetzt beidseitig bekannt.
    ///
    /// Es hat sich das beim Holen gemerkt; dieses Geraet, das nur
    /// ausgeliefert hat, erfaehrt es erst mit der Meldung. Ohne diesen
    /// Schritt hielte es die Fassung von frueher fuer die gemeinsame.
    fn geholtes_merken(&self, ab: i64, bis: i64) -> Result<(), SpeicherFehler> {
        for a in self.speicher.unveraendert_seit(ab, bis)? {
            if !matches!(a.art, Art::Notiz | Art::Termin | Art::Datei)
                || ausserhalb_behaelter(self.speicher, &a)?
            {
                continue;
            }
            if let Some(e) = hinausbringen(self.speicher, &self.basis, &self.herkunft, &a, false)? {
                drueben_bekannt(self.speicher, &self.basis, &e)?;
            }
        }
        Ok(())
    }

    /// Geschobene Eintraege annehmen -- je Eintrag ein Ergebnis, in der
    /// Reihenfolge der Eintraege.
    ///
    /// **Angenommenes mit Herkunft ins Protokoll** (`Protokoll::Von`), damit
    /// es an weitere eigene Geraete weitergeht -- aber nie an das anrufende
    /// zurueck. Konfliktkopien ohne Herkunft: Die kennt drueben niemand.
    pub fn anwenden(&self, eintraege: &[Eintrag]) -> Result<Vec<Ergebnis>, SpeicherFehler> {
        eintraege
            .iter()
            .map(|e| self.speicher.am_stueck(|| self.eines(e)))
            .collect()
    }

    fn eines(&self, eintrag: &Eintrag) -> Result<Ergebnis, SpeicherFehler> {
        auf_server_uebernehmen(self.speicher, eintrag, Protokoll::Von(&self.basis))?;
        let aktion = match eintrag.was {
            Was::Papierkorb | Was::Fort => self.fortnehmen(eintrag)?,
            Was::Da if bleibt_geloescht(self.speicher, &self.basis, eintrag)? => "unchanged",
            Was::Da => match eintrag.art {
                Art::Notiz => self.notiz(eintrag)?,
                Art::Termin => self.termin(eintrag)?,
                Art::Kalender => self.kalender(eintrag)?,
                Art::Kontakt => self.kontakt(eintrag)?,
                Art::Datei => self.datei(eintrag)?,
                Art::Notizanhang => self.anhang(eintrag)?,
                Art::Mappe => self.mappe(eintrag)?,
                Art::Unbekannt(_) => "ignored",
            },
        };

        Ok(Ergebnis {
            art: eintrag.art.ueber_die_leitung().to_string(),
            key: eintrag.key.clone(),
            action: aktion.to_string(),
            conflict: aktion == "conflict",
        })
    }

    fn fortnehmen(&self, eintrag: &Eintrag) -> Result<&'static str, SpeicherFehler> {
        if eintrag.was == Was::Fort && ueberlebt_loeschung(self.speicher, eintrag)? {
            stand_nach_fortnehmen(self.speicher, &self.basis, eintrag)?;
            return Ok("unchanged");
        }
        if eintrag.was == Was::Papierkorb
            && ueberlebt_papierkorb(self.speicher, &self.basis, eintrag)?
        {
            stand_nach_fortnehmen(self.speicher, &self.basis, eintrag)?;
            return Ok("unchanged");
        }
        let getan = if eintrag.was == Was::Papierkorb {
            self.speicher.papierkorb_seit(
                &eintrag.art,
                &eintrag.key,
                eintrag.text("deleted_at"),
                Protokoll::Von(&self.basis),
            )?
        } else {
            self.speicher
                .loeschen(&eintrag.art, &eintrag.key, Protokoll::Von(&self.basis))?
        };

        stand_nach_fortnehmen(self.speicher, &self.basis, eintrag)?;

        Ok(match (getan, eintrag.was) {
            (false, _) => "gone",
            (true, Was::Papierkorb) => "trashed",
            (true, _) => "deleted",
        })
    }

    /// Notiz, Termin und Datei -- die Regeln stehen in `annehmen.rs`.
    fn annahme(&self, eintrag: &Eintrag) -> Annahme<'_> {
        Annahme {
            s: self.speicher,
            basis: &self.basis,
            wer: eintrag.text("origin").unwrap_or("Abgleich").to_string(),
            ich: &self.herkunft,
            geschickt: true,
        }
    }

    fn notiz(&self, eintrag: &Eintrag) -> Result<&'static str, SpeicherFehler> {
        let inhalt = eintrag.text("content").unwrap_or_default().to_string();
        self.annahme(eintrag).notiz(eintrag, inhalt).map(aktion)
    }

    fn termin(&self, eintrag: &Eintrag) -> Result<&'static str, SpeicherFehler> {
        Ok(self
            .annahme(eintrag)
            .termin(eintrag)?
            .map_or("skipped", aktion))
    }

    fn datei(&self, eintrag: &Eintrag) -> Result<&'static str, SpeicherFehler> {
        Ok(self
            .annahme(eintrag)
            .datei(eintrag)?
            .map_or("skipped", aktion))
    }

    /// Ein Notiz-Anhang -- eine Zuordnung, keine Bytes. Sie wird auch
    /// angenommen, wenn das Ziel hier (noch) fehlt: Die Bytes holt sich
    /// dieses Geraet nach seiner Regel, und eine Zuordnung ohne Bild ist
    /// besser als ein Bild, dem beim naechsten Lauf die Zuordnung fehlt.
    fn anhang(&self, eintrag: &Eintrag) -> Result<&'static str, SpeicherFehler> {
        let Some(neu) = anhang_aus_eintrag(eintrag) else {
            return Ok("skipped");
        };
        let da = self.speicher.anhang(&neu.mappe, &neu.pfad)?;
        if da.as_ref() == Some(&neu) {
            return Ok("unchanged");
        }
        self.speicher
            .anhang_schreiben(&neu, Protokoll::Von(&self.basis))?;
        Ok(if da.is_none() { "created" } else { "updated" })
    }

    /// Druckfassung und Quellenliste einer Mappe -- das letzte Schreiben gewinnt.
    fn mappe(&self, eintrag: &Eintrag) -> Result<&'static str, SpeicherFehler> {
        let Some(neu) = mappenangaben_aus_eintrag(eintrag) else {
            return Ok("skipped");
        };
        let da = self.speicher.mappenangaben(&neu.pfad)?;
        if da.as_ref().is_some_and(|d| mappenangaben_gleich(d, &neu)) {
            return Ok("unchanged");
        }
        self.speicher
            .mappenangaben_schreiben(&neu, Protokoll::Von(&self.basis))?;
        Ok(if da.is_none() { "created" } else { "updated" })
    }

    /// Ein Kalender -- das letzte Schreiben gewinnt.
    fn kalender(&self, eintrag: &Eintrag) -> Result<&'static str, SpeicherFehler> {
        let da = self.speicher.kalender(&eintrag.key)?;
        let name = eintrag
            .text("name")
            .map(str::to_string)
            .or_else(|| da.as_ref().map(|k| k.name.clone()))
            .unwrap_or_else(|| "Kalender".into());
        let farbe = eintrag
            .text("color")
            .map(str::to_string)
            .or_else(|| da.as_ref().map(|k| k.farbe.clone()))
            .unwrap_or_default();

        // Die Abo-Adresse reist mit, der Inhalt nicht -- die Begruendung
        // steht ausfuehrlich an `Laeufer::kalender_ziehen`.
        let abo_url = match eintrag.hat("sync_url") {
            true => eintrag.text("sync_url").map(str::to_string),
            false => da.as_ref().and_then(|k| k.abo_url.clone()),
        };

        if let Some(k) = &da {
            if k.name == name
                && k.farbe == farbe
                && k.abo_url == abo_url
                && k.papierkorb_at.is_none()
            {
                return Ok("unchanged");
            }
        }

        self.speicher.kalender_schreiben(
            &Kalender {
                uuid: eintrag.key.clone(),
                name,
                farbe,
                // Eine neue Adresse heisst: noch nie geholt.
                zuletzt_geholt: da
                    .as_ref()
                    .filter(|k| k.abo_url == abo_url)
                    .and_then(|k| k.zuletzt_geholt.clone()),
                abo_url,
                papierkorb_at: None,
                geaendert_at: eintrag.text("updated_at").unwrap_or_default().to_string(),
            },
            Protokoll::Von(&self.basis),
        )?;

        Ok(if da.is_none() { "created" } else { "updated" })
    }

    /// Ein Kontakt -- das letzte Schreiben gewinnt, keine Konfliktkopie
    /// (Begruendung am Laeufer und an `SyncApply::kontakt`).
    ///
    /// Das Foto kommt hier als Bytes: abwesend heisst "unveraendert", `null`
    /// heisst "entfernt".
    fn kontakt(&self, eintrag: &Eintrag) -> Result<&'static str, SpeicherFehler> {
        let da = self.speicher.kontakt(&eintrag.key)?;
        let wege = wege_von(
            eintrag,
            da.as_ref().map(|k| k.wege.clone()).unwrap_or_default(),
        );
        let anzeigename = eintrag
            .text("display_name")
            .unwrap_or("Kontakt")
            .to_string();
        let geprueft = geprueft_von(
            eintrag,
            da.as_ref().map(|k| k.geprueft.clone()).unwrap_or_default(),
        );

        // Ein hier gewaehltes Foto, das das andere Geraet noch nicht hat.
        let foto_steht_aus = self.speicher.kontaktfoto_hinaus(&eintrag.key)?.is_some()
            && self
                .speicher
                .steht_aus(&self.basis, &Art::Kontakt, &eintrag.key)?;

        let gleich = da.as_ref().is_some_and(|k| {
            k.anzeigename == anzeigename
                && k.wege == wege
                && k.geprueft == geprueft
                && k.papierkorb_at.is_none()
        });

        if !gleich {
            self.speicher.kontakt_schreiben(
                &Kontakt {
                    uuid: eintrag.key.clone(),
                    anzeigename,
                    wege,
                    foto: da.as_ref().and_then(|k| k.foto.clone()),
                    papierkorb_at: None,
                    geaendert_at: eintrag.text("updated_at").unwrap_or_default().to_string(),
                    geprueft,
                },
                Protokoll::Von(&self.basis),
            )?;
        }

        if eintrag.hat("photo_bytes") {
            foto_fehlt_merken(self.speicher, &eintrag.key, None)?;
        }
        let foto_neu = match eintrag.felder.get("photo_bytes") {
            // Das andere Geraet weiss von einem Foto, hat es aber selbst nicht.
            None => {
                let hier = da.as_ref().and_then(|k| k.foto.as_ref());
                if let (None, Some(a)) = (hier, eintrag.text("photo")) {
                    foto_fehlt_merken(self.speicher, &eintrag.key, Some(a))?;
                }
                false
            }
            Some(Value::String(roh)) if !roh.is_empty() => match BASE64.decode(roh) {
                // Ein unlesbares Bild reisst den Kontakt nicht mit.
                Err(_) => false,
                Ok(bytes) => {
                    let abdruck = fotoabdruck(&bytes);
                    let vorher = da.as_ref().and_then(|k| k.foto.as_deref());
                    if vorher == Some(abdruck.as_str()) {
                        false
                    } else {
                        self.speicher.kontaktfoto_uebernehmen(
                            &eintrag.key,
                            Some(&abdruck),
                            Some(&bytes),
                            Protokoll::Von(&self.basis),
                        )?;
                        true
                    }
                }
            },
            // Drueben ist keines, und es weiss von dem hiesigen nichts: Das
            // hiesige bleibt und geht beim naechsten Mal mit.
            Some(_) if foto_steht_aus => {
                self.speicher.merken(&Art::Kontakt, &eintrag.key, Was::Da)?;
                false
            }
            Some(_) => {
                let hatte = da.as_ref().is_some_and(|k| k.foto.is_some());
                if hatte {
                    self.speicher.kontaktfoto_uebernehmen(
                        &eintrag.key,
                        None,
                        None,
                        Protokoll::Von(&self.basis),
                    )?;
                }
                hatte
            }
        };

        Ok(match (da.is_some(), gleich && !foto_neu) {
            (false, _) => "created",
            (true, true) => "unchanged",
            (true, false) => "updated",
        })
    }
}
