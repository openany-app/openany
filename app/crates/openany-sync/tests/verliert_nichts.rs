//! Was ein Mensch auf einem Geraet tut, kommt auf dem anderen an -- und
//! nichts, was nur ein Geraet kennt, geht dabei verloren.

mod gemeinsam;
use gemeinsam::*;
use openany_client::{Art, Delta, Eintrag, Ergebnis, OpenanyError};
use openany_store::{Kontakt, Notiz, Protokoll, Termin};
use openany_sync::{Gegenstelle, Laeufer};
use std::sync::Mutex;

const ZK: &str = "20260101000000";

async fn ruhe(a: &Geraet, b: &Geraet) {
    for _ in 0..3 {
        abgleichen(a, b).await;
        abgleichen(b, a).await;
    }
}

fn holen(g: &Geraet) -> Notiz {
    g.speicher.notiz(ZK).unwrap().unwrap()
}

fn aendern(g: &Geraet, tun: impl FnOnce(&mut Notiz)) {
    let mut n = holen(g);
    tun(&mut n);
    n.geaendert_at = String::new();
    g.speicher.notiz_schreiben(&n, Protokoll::Merken).unwrap();
}

async fn zwei_mit_notiz() -> (Geraet, Geraet) {
    let (a, b) = (Geraet::neu("A"), Geraet::neu("B"));
    notiz(&a, ZK, "Text");
    ruhe(&a, &b).await;
    (a, b)
}

/// Beide zeigen dasselbe, es gibt genau eine Notiz, und ein weiterer Lauf
/// hat nichts mehr zu tun.
async fn einig(a: &Geraet, b: &Geraet) -> Notiz {
    let (x, y) = (holen(a), holen(b));
    assert_eq!(
        (&x.titel, &x.inhalt, &x.mappe, x.im_papierkorb()),
        (&y.titel, &y.inhalt, &y.mappe, y.im_papierkorb())
    );
    assert_eq!(a.speicher.notizen().unwrap().len(), 1);
    assert_eq!(b.speicher.notizen().unwrap().len(), 1);
    for (ich, dort) in [(a, b), (b, a)] {
        let r = abgleichen(ich, dort).await;
        assert_eq!((r.gezogen, r.geschoben), (0, 0), "{r:?}");
    }
    x
}

#[tokio::test]
async fn umbenennen_und_verschieben_kommen_an() {
    let (a, b) = zwei_mit_notiz().await;
    aendern(&a, |n| n.titel = "Neuer Titel".into());
    ruhe(&a, &b).await;
    assert_eq!(einig(&a, &b).await.titel, "Neuer Titel");

    aendern(&b, |n| n.mappe = Some("Reise".into()));
    ruhe(&a, &b).await;
    assert_eq!(einig(&a, &b).await.mappe.as_deref(), Some("Reise"));
}

#[tokio::test]
async fn hier_umbenannt_und_drueben_weitergeschrieben_bleibt_beides() {
    for a_zuerst in [true, false] {
        let (a, b) = zwei_mit_notiz().await;
        aendern(&a, |n| n.titel = "Neuer Titel".into());
        aendern(&b, |n| n.inhalt = "Text, weitergeschrieben".into());
        if a_zuerst {
            ruhe(&a, &b).await;
        } else {
            ruhe(&b, &a).await;
        }
        let n = einig(&a, &b).await;
        assert_eq!(n.titel, "Neuer Titel");
        assert_eq!(n.inhalt, "Text, weitergeschrieben");
    }
}

#[tokio::test]
async fn beide_umbenannt_einigen_sie_sich_ohne_kopie() {
    let (a, b) = zwei_mit_notiz().await;
    aendern(&a, |n| n.titel = "Von A".into());
    aendern(&b, |n| n.titel = "Von B".into());
    ruhe(&a, &b).await;
    einig(&a, &b).await;
}

/// Eine Umbenennung reist ueber drei Geraete im Kreis und kommt zur Ruhe.
#[tokio::test]
async fn drei_geraete_kommen_nach_einer_umbenennung_zur_ruhe() {
    let (a, b, c) = (Geraet::neu("A"), Geraet::neu("B"), Geraet::neu("C"));
    let kreis = [(&a, &b), (&b, &c), (&c, &a), (&b, &a), (&c, &b), (&a, &c)];
    notiz(&a, ZK, "Text");
    for _ in 0..2 {
        for (x, y) in kreis {
            abgleichen(x, y).await;
        }
    }
    aendern(&b, |n| n.titel = "Neuer Titel".into());
    aendern(&c, |n| n.inhalt = "Mehr Text".into());
    for _ in 0..3 {
        for (x, y) in kreis {
            abgleichen(x, y).await;
        }
    }
    for g in [&a, &b, &c] {
        assert_eq!(holen(g).titel, "Neuer Titel", "{}", g.name);
        assert_eq!(holen(g).inhalt, "Mehr Text", "{}", g.name);
        assert_eq!(g.speicher.notizen().unwrap().len(), 1, "{}", g.name);
    }
    for (x, y) in kreis {
        let r = abgleichen(x, y).await;
        assert_eq!((r.gezogen, r.geschoben), (0, 0), "{r:?}");
    }
}

#[tokio::test]
async fn aus_dem_papierkorb_zurueck_kommt_an() {
    let (a, b) = zwei_mit_notiz().await;
    a.speicher
        .papierkorb(&Art::Notiz, ZK, Protokoll::Merken)
        .unwrap();
    ruhe(&a, &b).await;
    assert!(holen(&b).im_papierkorb());
    a.speicher
        .wiederherstellen(&Art::Notiz, ZK, Protokoll::Merken)
        .unwrap();
    ruhe(&a, &b).await;
    assert!(!einig(&a, &b).await.im_papierkorb());
}

/// Zurueckgeholt und gleich weitergeschrieben: kein Konflikt.
#[tokio::test]
async fn zurueckgeholt_und_weitergeschrieben_ergibt_keine_kopie() {
    let (a, b) = zwei_mit_notiz().await;
    a.speicher
        .papierkorb(&Art::Notiz, ZK, Protokoll::Merken)
        .unwrap();
    ruhe(&a, &b).await;
    a.speicher
        .wiederherstellen(&Art::Notiz, ZK, Protokoll::Merken)
        .unwrap();
    aendern(&a, |n| n.inhalt = "Text und mehr".into());
    ruhe(&a, &b).await;
    assert_eq!(einig(&a, &b).await.inhalt, "Text und mehr");
}

/// Weggelegt, waehrend das andere Geraet nichts tat: bleibt weggelegt.
#[tokio::test]
async fn weggelegtes_kommt_nicht_von_selbst_zurueck() {
    let (a, b) = zwei_mit_notiz().await;
    b.speicher
        .papierkorb(&Art::Notiz, ZK, Protokoll::Merken)
        .unwrap();
    ruhe(&a, &b).await;
    assert!(holen(&a).im_papierkorb() && holen(&b).im_papierkorb());
}

#[tokio::test]
async fn ein_termin_wechselt_den_kalender_und_kommt_aus_dem_papierkorb() {
    let (a, b) = (Geraet::neu("A"), Geraet::neu("B"));
    let mut t = Termin {
        uuid: "t".into(),
        kalender_uuid: "k1".into(),
        ..Default::default()
    };
    t.felder.titel = "Probe".into();
    t.felder.beginn = "2026-12-26T10:00:00".into();
    a.speicher.termin_schreiben(&t, Protokoll::Merken).unwrap();
    ruhe(&a, &b).await;

    t.kalender_uuid = "k2".into();
    a.speicher.termin_schreiben(&t, Protokoll::Merken).unwrap();
    ruhe(&a, &b).await;
    let da = || b.speicher.termin("t").unwrap().unwrap();
    assert_eq!(da().kalender_uuid, "k2");

    a.speicher
        .papierkorb(&Art::Termin, "t", Protokoll::Merken)
        .unwrap();
    ruhe(&a, &b).await;
    assert!(da().papierkorb_at.is_some());
    a.speicher
        .wiederherstellen(&Art::Termin, "t", Protokoll::Merken)
        .unwrap();
    ruhe(&a, &b).await;
    assert!(da().papierkorb_at.is_none());
}

/// Drueben endgueltig geloescht, hier ohne Netz weitergeschrieben -- gleich,
/// wer zuerst abgleicht: Das Geschriebene bleibt, auf beiden.
#[tokio::test]
async fn eine_loeschung_nimmt_ungesendetes_nicht_mit() {
    for a_zuerst in [true, false] {
        let (a, b) = zwei_mit_notiz().await;
        aendern(&b, |n| n.inhalt = "Text, weitergeschrieben".into());
        a.speicher
            .loeschen(&Art::Notiz, ZK, Protokoll::Merken)
            .unwrap();
        if a_zuerst {
            ruhe(&a, &b).await;
        } else {
            ruhe(&b, &a).await;
        }
        assert_eq!(einig(&a, &b).await.inhalt, "Text, weitergeschrieben");
    }
}

/// Ohne eigene Aenderung gilt die Loeschung.
#[tokio::test]
async fn eine_loeschung_kommt_an() {
    let (a, b) = zwei_mit_notiz().await;
    a.speicher
        .loeschen(&Art::Notiz, ZK, Protokoll::Merken)
        .unwrap();
    ruhe(&a, &b).await;
    assert!(a.speicher.notiz(ZK).unwrap().is_none());
    assert!(b.speicher.notiz(ZK).unwrap().is_none());
}

#[tokio::test]
async fn ein_geloeschter_kontakt_mit_neuer_nummer_behaelt_sein_foto() {
    let (a, b) = (Geraet::neu("A"), Geraet::neu("B"));
    let k = Kontakt {
        uuid: "c".into(),
        anzeigename: "Anna".into(),
        ..Default::default()
    };
    a.speicher.kontakt_schreiben(&k, Protokoll::Merken).unwrap();
    a.speicher.kontaktfoto_setzen("c", b"bild").unwrap();
    ruhe(&a, &b).await;

    let mut hier = b.speicher.kontakt("c").unwrap().unwrap();
    hier.anzeigename = "Anna Beispiel".into();
    hier.geaendert_at = String::new();
    b.speicher
        .kontakt_schreiben(&hier, Protokoll::Merken)
        .unwrap();
    a.speicher
        .loeschen(&Art::Kontakt, "c", Protokoll::Merken)
        .unwrap();
    a.speicher
        .mit_verbindung(|db| db.execute("DELETE FROM kontaktfotos", []))
        .unwrap();
    ruhe(&b, &a).await;
    for g in [&a, &b] {
        let k = g.speicher.kontakt("c").unwrap().expect(g.name);
        assert_eq!(k.anzeigename, "Anna Beispiel");
        assert!(g.speicher.kontaktfoto("c").unwrap().is_some(), "{}", g.name);
    }
}

/// Eine Gegenstelle, die beim ersten Holen eines Textes ausfaellt, keinen
/// Platz hat oder (noch) nichts annimmt.
struct Wackelig<G> {
    g: G,
    text: Mutex<Option<OpenanyError>>,
    voll: Mutex<bool>,
    zu: bool,
}

#[async_trait::async_trait]
impl<G: Gegenstelle + Sync + Send> Gegenstelle for Wackelig<G> {
    fn basis(&self) -> &str {
        self.g.basis()
    }
    fn nimmt_an(&self) -> bool {
        !self.zu
    }
    async fn delta(&self, seit: i64) -> Result<Delta, OpenanyError> {
        self.g.delta(seit).await
    }
    async fn notiztext(&self, k: &str) -> Result<String, OpenanyError> {
        let aus = self.text.lock().unwrap().take();
        match aus {
            Some(e) => Err(e),
            None => self.g.notiztext(k).await,
        }
    }
    async fn anwenden(&self, e: &[Eintrag]) -> Result<Vec<Ergebnis>, OpenanyError> {
        if *self.voll.lock().unwrap() {
            return Ok(e
                .iter()
                .map(|e| Ergebnis {
                    art: e.art.ueber_die_leitung().into(),
                    key: e.key.clone(),
                    action: "over_quota".into(),
                    conflict: false,
                })
                .collect());
        }
        self.g.anwenden(e).await
    }
}

#[tokio::test]
async fn ein_aussetzer_beim_text_holt_der_naechste_lauf_nach() {
    let (a, b) = (Geraet::neu("A"), Geraet::neu("B"));
    notiz(&a, ZK, "Text");
    let w = Wackelig {
        g: gegenueber(&b, &a),
        text: Mutex::new(Some(OpenanyError::Gebremst { sekunden: 1 })),
        voll: Mutex::new(false),
        zu: false,
    };
    let r = Laeufer::neu(&b.speicher, &w, "B").lauf().await;
    assert!(!r.durchgelaufen());
    abgleichen(&b, &a).await;
    assert_eq!(holen(&b).inhalt, "Text");
}

/// Drueben schon fort: uebergehen, der Abgleich laeuft weiter.
#[tokio::test]
async fn ein_fehlender_text_haelt_den_abgleich_nicht_auf() {
    let (a, b) = (Geraet::neu("A"), Geraet::neu("B"));
    notiz(&a, ZK, "Text");
    notiz(&a, "20260101000001", "Zweite");
    let w = Wackelig {
        g: gegenueber(&b, &a),
        text: Mutex::new(Some(OpenanyError::Unlesbar("fort".into()))),
        voll: Mutex::new(false),
        zu: false,
    };
    let r = Laeufer::neu(&b.speicher, &w, "B").lauf().await;
    assert!(r.durchgelaufen(), "{r:?}");
    assert_eq!(b.speicher.notizen().unwrap().len(), 1);
}

/// Wegen vollen Speichers abgelehnt: Es bleibt vorgemerkt, und eine fremde
/// Aenderung ueberschreibt es nicht.
#[tokio::test]
async fn ohne_platz_abgelehntes_geht_nicht_verloren() {
    let (a, b) = zwei_mit_notiz().await;
    aendern(&b, |n| n.inhalt = "Text von B".into());
    let w = Wackelig {
        g: gegenueber(&b, &a),
        text: Mutex::new(None),
        voll: Mutex::new(true),
        zu: false,
    };
    let r = Laeufer::neu(&b.speicher, &w, "B").lauf().await;
    assert_eq!(r.ohne_platz, 1);
    assert!(b.speicher.steht_aus(&a.basis(), &Art::Notiz, ZK).unwrap());

    aendern(&a, |n| n.inhalt = "Text von A".into());
    ruhe(&b, &a).await;
    for g in [&a, &b] {
        let texte: Vec<String> = g
            .speicher
            .notizen()
            .unwrap()
            .into_iter()
            .map(|n| n.inhalt)
            .collect();
        assert!(
            texte.contains(&"Text von A".to_string()) && texte.contains(&"Text von B".to_string()),
            "{}: {texte:?}",
            g.name
        );
    }
}

/// Geschrieben und ueber C laengst verteilt, dann auf A geloescht. Trifft B
/// danach A zum ersten Mal, kommt die Notiz nicht wieder.
#[tokio::test]
async fn laengst_verteiltes_ueberlebt_eine_loeschung_nicht() {
    let (a, b, c) = (Geraet::neu("A"), Geraet::neu("B"), Geraet::neu("C"));
    notiz(&b, ZK, "Text");
    abgleichen(&b, &c).await;
    abgleichen(&a, &c).await;
    a.speicher
        .loeschen(&Art::Notiz, ZK, Protokoll::Merken)
        .unwrap();
    abgleichen(&b, &a).await;
    assert!(b.speicher.notiz(ZK).unwrap().is_none());
    assert!(a.speicher.notiz(ZK).unwrap().is_none());
}

/// A und B bekommen alles ueber C und treffen sich zum ersten Mal: Der
/// neuere Titel gilt, gleich wer abgleicht.
#[tokio::test]
async fn der_neuere_titel_gilt_auch_beim_ersten_treffen() {
    for a_zuerst in [true, false] {
        let (a, b, c) = (Geraet::neu("A"), Geraet::neu("B"), Geraet::neu("C"));
        notiz(&a, ZK, "Text");
        aendern(&a, |n| n.titel = "Alt".into());
        abgleichen(&a, &c).await;
        abgleichen(&b, &c).await;
        aendern(&b, |n| n.titel = "Neu".into());
        abgleichen(&b, &c).await;
        if a_zuerst {
            ruhe(&a, &b).await;
        } else {
            ruhe(&b, &a).await;
        }
        assert_eq!(einig(&a, &b).await.titel, "Neu");
    }
}

/// Solange nicht geschoben werden darf, bleibt alles vorgemerkt.
#[tokio::test]
async fn ohne_schluessel_bleibt_alles_vorgemerkt() {
    let (a, b) = (Geraet::neu("A"), Geraet::neu("B"));
    notiz(&b, ZK, "Text");
    let w = Wackelig {
        g: gegenueber(&b, &a),
        text: Mutex::new(None),
        voll: Mutex::new(false),
        zu: true,
    };
    let r = Laeufer::neu(&b.speicher, &w, "B").lauf().await;
    assert!(r.durchgelaufen());
    assert!(a.speicher.notiz(ZK).unwrap().is_none());

    abgleichen(&b, &a).await;
    assert_eq!(holen(&a).inhalt, "Text");
}
