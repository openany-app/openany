//! Den Stand eines Editors in eine Notiz schreiben.
//!
//! **Ein offener Editor weiss nicht, was der Abgleich seither gebracht hat.**
//! Schriebe er seinen Text einfach hin, waere die Fassung des anderen Geraets
//! fort -- und zwar ueberall, denn danach saehe es aus wie eine gewoehnliche
//! Weiterarbeit. Der Editor nennt deshalb den Stand, von dem er ausging.

use crate::hinaus::{freie_zk_id, konflikttitel};
use openany_client::{notizabdruck, Art};
use openany_store::{Notiz, Protokoll, Speicher, SpeicherFehler};

/// Woran ein Editor erkennt, von welchem Stand er ausging: Text und Titel,
/// jeder fuer sich.
pub fn notizstand(titel: &str, inhalt: &str) -> String {
    format!("{}.{}", notizabdruck(inhalt), notizabdruck(titel))
}

/// Speichern, ohne eine fremde Fassung zu verlieren.
///
/// * `titel` -- `None`: nicht anfassen.
/// * `ausgang` -- der [`notizstand`], von dem der Editor ausging; `None`
///   (ein Aufrufer, der keinen kennt): ohne Pruefung schreiben.
///
/// Hat inzwischen jemand anders geschrieben, bleibt der Text des Editors in
/// der Notiz -- er wird gerade bearbeitet -- und die andere Fassung kommt als
/// eigene Notiz daneben. Was der Editor selbst nicht geaendert hat, laesst er
/// stehen.
///
/// Gibt den Stand zurueck, von dem der Editor ab jetzt ausgeht: das, was ER
/// zeigt, nicht was in der Notiz steht. `None`: Die Notiz gibt es hier nicht
/// (mehr).
pub fn notiz_speichern(
    s: &Speicher,
    zk_id: &str,
    titel: Option<&str>,
    inhalt: &str,
    ausgang: Option<&str>,
) -> Result<Option<String>, SpeicherFehler> {
    s.am_stueck(|| {
        let Some(da) = s.notiz(zk_id)?.filter(|n| !n.im_papierkorb()) else {
            return Ok(None);
        };
        let ausgang = ausgang.and_then(|a| a.split_once('.'));
        let mut soll = Notiz {
            titel: titel.unwrap_or(&da.titel).to_string(),
            inhalt: inhalt.to_string(),
            ..da.clone()
        };
        let mut stand = notizstand(&soll.titel, inhalt);

        if let Some((text, titel_alt)) = ausgang {
            if titel.is_none() {
                stand = format!("{}.{titel_alt}", notizabdruck(inhalt));
            }
            let hier = notizabdruck(&da.inhalt);
            if hier != text && da.inhalt != inhalt {
                if notizabdruck(inhalt) == text {
                    soll.inhalt = da.inhalt.clone();
                } else {
                    andere_fassung_behalten(s, &da, &mut soll)?;
                }
            }
            if notizabdruck(&soll.titel) == titel_alt {
                soll.titel = da.titel.clone();
            }
        }

        soll.geaendert_at = String::new();
        s.notiz_schreiben(&soll, Protokoll::Merken)?;
        Ok(Some(stand))
    })
}

fn andere_fassung_behalten(
    s: &Speicher,
    da: &Notiz,
    soll: &mut Notiz,
) -> Result<(), SpeicherFehler> {
    // Ein Board wird je Element zusammengefuehrt (board.rs).
    if crate::board::ist_board(&da.inhalt) {
        let titel = |id: &str| s.notiz(id).ok().flatten().map(|n| n.titel);
        if let Some(z) = crate::board::zusammenfuehren(&da.inhalt, &soll.inhalt, &titel) {
            soll.inhalt = z;
            return Ok(());
        }
    }
    let wer = s
        .letzte_herkunft(&Art::Notiz, &da.zk_id)?
        .and_then(|h| h.strip_prefix("https://").map(str::to_string))
        .unwrap_or_else(|| "Abgleich".into());
    s.notiz_schreiben(
        &Notiz {
            zk_id: freie_zk_id(s)?,
            titel: konflikttitel(&da.titel, &wer),
            geaendert_at: String::new(),
            ..da.clone()
        },
        Protokoll::Merken,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZK: &str = "20260101000000";

    fn speicher(titel: &str, inhalt: &str) -> Speicher {
        let s = Speicher::im_arbeitsspeicher().unwrap();
        schreiben(&s, titel, inhalt);
        s
    }

    fn schreiben(s: &Speicher, titel: &str, inhalt: &str) {
        s.notiz_schreiben(
            &Notiz {
                zk_id: ZK.into(),
                titel: titel.into(),
                inhalt: inhalt.into(),
                ..Default::default()
            },
            Protokoll::Von("https://openany.de"),
        )
        .unwrap();
    }

    fn alle(s: &Speicher) -> Vec<(String, String)> {
        let mut l: Vec<_> = s
            .notizen()
            .unwrap()
            .into_iter()
            .map(|n| (n.titel, n.inhalt))
            .collect();
        l.sort_by_key(|(titel, _)| titel.len());
        l
    }

    #[test]
    fn nacheinander_gespeichert_entsteht_keine_kopie() {
        let s = speicher("Liste", "a");
        let mut stand = notizstand("Liste", "a");
        for text in ["ab", "abc", "abcd"] {
            stand = notiz_speichern(&s, ZK, Some("Liste"), text, Some(&stand))
                .unwrap()
                .unwrap();
        }
        assert_eq!(alle(&s), [("Liste".to_string(), "abcd".to_string())]);
    }

    #[test]
    fn die_fassung_des_anderen_geraets_bleibt_als_kopie() {
        let s = speicher("Liste", "a");
        let stand = notizstand("Liste", "a");
        schreiben(&s, "Liste", "a vom Telefon");

        let stand = notiz_speichern(&s, ZK, Some("Liste"), "a vom Mac", Some(&stand))
            .unwrap()
            .unwrap();
        let l = alle(&s);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0], ("Liste".into(), "a vom Mac".into()));
        assert!(l[1].0.starts_with("Liste (Konflikt openany.de "));
        assert_eq!(l[1].1, "a vom Telefon");

        // Weiterschreiben legt keine zweite an.
        notiz_speichern(&s, ZK, Some("Liste"), "a vom Mac.", Some(&stand)).unwrap();
        assert_eq!(alle(&s).len(), 2);
    }

    /// Nur den Titel geaendert: Der neue Text von drueben bleibt, und der
    /// Editor gilt weiter als auf dem alten Stand.
    #[test]
    fn wer_nur_den_titel_aendert_laesst_den_neuen_text_stehen() {
        let s = speicher("Liste", "a");
        let stand = notizstand("Liste", "a");
        schreiben(&s, "Liste", "a vom Telefon");

        let stand = notiz_speichern(&s, ZK, Some("Einkauf"), "a", Some(&stand))
            .unwrap()
            .unwrap();
        assert_eq!(alle(&s), [("Einkauf".into(), "a vom Telefon".into())]);

        notiz_speichern(&s, ZK, Some("Einkauf"), "a und mehr", Some(&stand)).unwrap();
        let l = alle(&s);
        assert_eq!(l.len(), 2, "{l:?}");
        assert_eq!(l[0].1, "a und mehr");
    }

    #[test]
    fn eine_umbenennung_von_drueben_wird_nicht_zurueckgenommen() {
        let s = speicher("Liste", "a");
        let stand = notizstand("Liste", "a");
        schreiben(&s, "Einkauf", "a");

        let stand = notiz_speichern(&s, ZK, Some("Liste"), "ab", Some(&stand))
            .unwrap()
            .unwrap();
        notiz_speichern(&s, ZK, Some("Liste"), "abc", Some(&stand)).unwrap();
        assert_eq!(alle(&s), [("Einkauf".into(), "abc".into())]);
    }

    #[test]
    fn im_papierkorb_wird_nicht_gespeichert() {
        let s = speicher("Liste", "a");
        s.papierkorb(&Art::Notiz, ZK, Protokoll::Merken).unwrap();
        assert!(notiz_speichern(&s, ZK, None, "b", None).unwrap().is_none());
    }
}
