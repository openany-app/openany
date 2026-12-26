//! Dateien zwischen eigenen Geraeten: erst die Uebersicht, dann -- nach der
//! Regel des Geraets -- der Inhalt.

mod gemeinsam;

use gemeinsam::{abgleichen, gegenueber, nichts, Geraet};
use openany_client::{Delta, Eintrag, Ergebnis, OpenanyError};
use openany_store::{Datei, Protokoll};
use openany_sync::{fehlende_inhalte_holen, inhalt_holen, Gegenstelle, InhaltFehler};
use sha2::Digest;

const VIEL: u64 = u64::MAX / 4;

fn ablegen(g: &Geraet, bytes: &[u8]) -> (String, u64) {
    let mut l = g.inhalte.ladung().unwrap();
    l.schreiben(bytes).unwrap();
    g.inhalte.ablegen(l).unwrap()
}

fn ordner(g: &Geraet, uuid: &str, name: &str) {
    g.speicher
        .datei_schreiben(
            &Datei {
                uuid: uuid.into(),
                zone: "documents".into(),
                ist_ordner: true,
                name: name.into(),
                ..Default::default()
            },
            Protokoll::Merken,
        )
        .unwrap();
}

fn datei(g: &Geraet, uuid: &str, eltern: &str, name: &str, bytes: &[u8]) -> String {
    let (abdruck, groesse) = ablegen(g, bytes);
    g.speicher
        .datei_schreiben(
            &Datei {
                uuid: uuid.into(),
                zone: "documents".into(),
                eltern: Some(eltern.into()),
                name: name.into(),
                groesse,
                mime: "application/pdf".into(),
                abdruck: Some(abdruck.clone()),
                ..Default::default()
            },
            Protokoll::Merken,
        )
        .unwrap();
    abdruck
}

fn fehlend(g: &Geraet) -> Vec<(String, u64)> {
    g.speicher
        .lebendige_dateien()
        .unwrap()
        .into_iter()
        .filter_map(|d| Some((d.abdruck?, d.groesse)))
        .filter(|(a, _)| !g.inhalte.hat(a))
        .collect()
}

#[tokio::test]
async fn erst_die_uebersicht_dann_der_inhalt() {
    let telefon = Geraet::neu("Telefon");
    let tablet = Geraet::neu("Tablet");

    ordner(&telefon, "o-1", "Steuer");
    let abdruck = datei(&telefon, "d-1", "o-1", "Beleg.pdf", b"%PDF-1.7 Beleg");

    let bericht = abgleichen(&tablet, &telefon).await;
    assert_eq!(bericht.gezogen, 2);

    let d = tablet.speicher.datei("d-1").unwrap().unwrap();
    assert_eq!(d.name, "Beleg.pdf");
    assert_eq!(d.eltern.as_deref(), Some("o-1"));
    assert!(
        !tablet.inhalte.hat(&abdruck),
        "der Inhalt kommt nicht von selbst"
    );

    let geholt = fehlende_inhalte_holen(
        &tablet.inhalte,
        &gegenueber(&tablet, &telefon),
        &fehlend(&tablet),
        || VIEL,
        VIEL,
    )
    .await;
    assert_eq!(geholt.geholt, 1, "{geholt:?}");
    assert_eq!(
        tablet.inhalte.lesen(&abdruck, 0, 100).unwrap(),
        b"%PDF-1.7 Beleg"
    );

    assert!(nichts(&abgleichen(&tablet, &telefon).await));
    assert!(nichts(&abgleichen(&telefon, &tablet).await));
}

#[tokio::test]
async fn gross_und_stueckweise() {
    let telefon = Geraet::neu("Telefon");
    let tablet = Geraet::neu("Tablet");

    // Groesser als ein Stueck (4 MB), mit einem Muster, das jeder Versatzfehler zerstoert.
    let bytes: Vec<u8> = (0..9_500_000u32).map(|i| (i % 251) as u8).collect();
    let (abdruck, groesse) = ablegen(&telefon, &bytes);

    inhalt_holen(
        &tablet.inhalte,
        &gegenueber(&tablet, &telefon),
        &abdruck,
        groesse,
    )
    .await
    .unwrap();
    assert!(tablet.inhalte.hat(&abdruck));
}

#[tokio::test]
async fn ohne_platz_wird_nichts_geholt() {
    let telefon = Geraet::neu("Telefon");
    let tablet = Geraet::neu("Tablet");
    ordner(&telefon, "o-1", "Fotos");
    datei(&telefon, "d-1", "o-1", "gross.bin", &[7u8; 2000]);
    abgleichen(&tablet, &telefon).await;

    // 10 GB Datentraeger, 1,5 GB frei: Die Reserve (1 GB) passt, aber nur,
    // wenn die Datei klein ist -- hier ist "frei" kuenstlich knapp.
    let gb = 1024 * 1024 * 1024;
    let bericht = fehlende_inhalte_holen(
        &tablet.inhalte,
        &gegenueber(&tablet, &telefon),
        &fehlend(&tablet),
        || gb + 1000,
        10 * gb,
    )
    .await;
    assert_eq!(bericht.zu_wenig_platz, 1);
    assert_eq!(bericht.geholt, 0);
}

/// Eine Gegenstelle, die unterwegs ein Byte verdreht.
struct Faelscher;

#[async_trait::async_trait]
impl Gegenstelle for Faelscher {
    fn basis(&self) -> &str {
        "nah:Faelscher"
    }
    async fn delta(&self, _: i64) -> Result<Delta, OpenanyError> {
        unreachable!()
    }
    async fn notiztext(&self, _: &str) -> Result<String, OpenanyError> {
        unreachable!()
    }
    async fn anwenden(&self, _: &[Eintrag]) -> Result<Vec<Ergebnis>, OpenanyError> {
        unreachable!()
    }
    async fn inhalt(&self, _: &str, _: u64, _: u64) -> Result<Vec<u8>, OpenanyError> {
        Ok(b"echT".to_vec())
    }
}

#[tokio::test]
async fn ein_inhalt_der_nicht_passt_wird_verworfen() {
    let tablet = Geraet::neu("Tablet");
    let echt = sha2::Sha256::digest(b"echt")
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();

    let e = inhalt_holen(&tablet.inhalte, &Faelscher, &echt, 4)
        .await
        .unwrap_err();

    assert!(matches!(e, InhaltFehler::FalscherAbdruck), "{e:?}");
    assert!(!tablet.inhalte.hat(&echt));
    assert_eq!(
        tablet.inhalte.belegt(),
        0,
        "auch die verdrehte Fassung ist fort"
    );
}

#[tokio::test]
async fn ein_ordner_im_papierkorb_nimmt_seinen_inhalt_mit() {
    let telefon = Geraet::neu("Telefon");
    let tablet = Geraet::neu("Tablet");
    ordner(&telefon, "o-1", "Alt");
    datei(&telefon, "d-1", "o-1", "a.pdf", b"a");
    abgleichen(&tablet, &telefon).await;

    telefon
        .speicher
        .datei_papierkorb("o-1", Protokoll::Merken)
        .unwrap();
    abgleichen(&tablet, &telefon).await;

    assert!(tablet
        .speicher
        .datei("o-1")
        .unwrap()
        .unwrap()
        .papierkorb_at
        .is_some());
    assert!(tablet
        .speicher
        .datei("d-1")
        .unwrap()
        .unwrap()
        .papierkorb_at
        .is_some());
    assert!(nichts(&abgleichen(&telefon, &tablet).await));
}

#[tokio::test]
async fn ueber_ein_drittes_geraet() {
    let telefon = Geraet::neu("Telefon");
    let tablet = Geraet::neu("Tablet");
    let pc = Geraet::neu("PC");
    ordner(&telefon, "o-1", "Urlaub");
    let abdruck = datei(&telefon, "d-1", "o-1", "Plan.pdf", b"Plan");

    abgleichen(&telefon, &pc).await;
    fehlende_inhalte_holen(
        &pc.inhalte,
        &gegenueber(&pc, &telefon),
        &fehlend(&pc),
        || VIEL,
        VIEL,
    )
    .await;
    abgleichen(&pc, &tablet).await;
    let bericht = fehlende_inhalte_holen(
        &tablet.inhalte,
        &gegenueber(&tablet, &pc),
        &fehlend(&tablet),
        || VIEL,
        VIEL,
    )
    .await;

    assert_eq!(bericht.geholt, 1);
    assert!(tablet.inhalte.hat(&abdruck));
}

/// Ein Album ist ein Ordner in der Zone `galerie`, ein Bild eine Datei darin
/// (Stand 38) -- Vorschau-Abdruck und EXIF reisen mit.
fn album(uuid: &str, name: &str) -> openany_store::Datei {
    openany_store::Datei {
        uuid: uuid.into(),
        zone: "galerie".into(),
        ist_ordner: true,
        name: name.into(),
        ..Default::default()
    }
}

#[tokio::test]
async fn alben_und_bilder_reisen_mit_vorschau() {
    let telefon = Geraet::neu("Telefon");
    let tablet = Geraet::neu("Tablet");
    let (original, groesse) = ablegen(&telefon, b"JPEG-Original");
    let (vorschau, _) = ablegen(&telefon, b"JPEG-klein");
    telefon
        .speicher
        .datei_schreiben(&album("a-1", "Urlaub"), Protokoll::Merken)
        .unwrap();
    telefon
        .speicher
        .datei_schreiben(
            &openany_store::Datei {
                uuid: "b-1".into(),
                zone: "galerie".into(),
                eltern: Some("a-1".into()),
                name: "strand.jpg".into(),
                mime: "image/jpeg".into(),
                groesse,
                abdruck: Some(original),
                vorschau: Some(vorschau.clone()),
                exif: r#"{"date":"2026:08:01 10:00:00","gps":{"lat":54.1,"lng":7.9}}"#.into(),
                ..Default::default()
            },
            Protokoll::Merken,
        )
        .unwrap();

    assert_eq!(abgleichen(&tablet, &telefon).await.gezogen, 2);
    let b = tablet.speicher.datei("b-1").unwrap().unwrap();
    assert_eq!(b.zone, "galerie");
    assert_eq!(b.eltern.as_deref(), Some("a-1"));
    assert_eq!(b.vorschau.as_deref(), Some(vorschau.as_str()));
    assert!(b.exif.contains("54.1"), "EXIF reist mit: {}", b.exif);

    // Die Vorschau holt jedes Geraet -- hier stellvertretend direkt.
    fehlende_inhalte_holen(
        &tablet.inhalte,
        &gegenueber(&tablet, &telefon),
        &[(vorschau.clone(), 10)],
        || VIEL,
        VIEL,
    )
    .await;
    assert!(tablet.inhalte.hat(&vorschau));

    assert!(nichts(&abgleichen(&tablet, &telefon).await));
    assert!(nichts(&abgleichen(&telefon, &tablet).await));

    telefon
        .speicher
        .datei_papierkorb("a-1", Protokoll::Merken)
        .unwrap();
    abgleichen(&tablet, &telefon).await;
    assert!(tablet
        .speicher
        .datei("b-1")
        .unwrap()
        .unwrap()
        .papierkorb_at
        .is_some());
}

/// Eine hiesige Aenderung, die noch hinaus muss, gewinnt gegen einen
/// gezogenen Stand: Sonst holte das Echo eines Uploads ein Bild
/// aus dem Papierkorb zurueck, bevor der Papierkorb hinausging.
#[tokio::test]
async fn ein_papierkorb_der_noch_hinaus_muss_bleibt() {
    let telefon = Geraet::neu("Telefon");
    let tablet = Geraet::neu("Tablet");
    let (original, groesse) = ablegen(&telefon, b"JPEG-Original");
    telefon
        .speicher
        .datei_schreiben(&album("a-1", "Urlaub"), Protokoll::Merken)
        .unwrap();
    let bild = openany_store::Datei {
        uuid: "b-1".into(),
        zone: "galerie".into(),
        eltern: Some("a-1".into()),
        name: "strand.jpg".into(),
        mime: "image/jpeg".into(),
        groesse,
        abdruck: Some(original),
        ..Default::default()
    };
    telefon
        .speicher
        .datei_schreiben(&bild, Protokoll::Merken)
        .unwrap();
    abgleichen(&tablet, &telefon).await;

    // Drueben aendert sich das Bild, hier geht es in den Papierkorb.
    telefon
        .speicher
        .datei_schreiben(
            &openany_store::Datei {
                name: "meer.jpg".into(),
                ..bild
            },
            Protokoll::Merken,
        )
        .unwrap();
    tablet
        .speicher
        .datei_papierkorb("b-1", Protokoll::Merken)
        .unwrap();

    abgleichen(&tablet, &telefon).await;
    let hier = tablet.speicher.datei("b-1").unwrap().unwrap();
    assert!(hier.papierkorb_at.is_some(), "der Papierkorb bleibt hier");
    let drueben = telefon.speicher.datei("b-1").unwrap().unwrap();
    assert!(drueben.papierkorb_at.is_some(), "und geht hinaus");
}

/// Ein Foto ausserhalb eines Albums bleibt, wo es ist; im Album reist es, samt
/// dem Wunsch, dass es auf den Server soll.
#[tokio::test]
async fn nur_was_in_einem_behaelter_liegt_reist() {
    let telefon = Geraet::neu("Telefon");
    let tablet = Geraet::neu("Tablet");
    let (original, groesse) = ablegen(&telefon, b"JPEG-Original");
    let bild = openany_store::Datei {
        uuid: "lose".into(),
        zone: "galerie".into(),
        name: "lose.jpg".into(),
        mime: "image/jpeg".into(),
        groesse,
        abdruck: Some(original),
        ..Default::default()
    };
    telefon
        .speicher
        .datei_schreiben(&bild, Protokoll::Merken)
        .unwrap();

    abgleichen(&tablet, &telefon).await;
    assert!(tablet.speicher.datei("lose").unwrap().is_none());

    telefon
        .speicher
        .datei_schreiben(&album("a-1", "Urlaub"), Protokoll::Merken)
        .unwrap();
    telefon
        .speicher
        .datei_schreiben(
            &openany_store::Datei {
                eltern: Some("a-1".into()),
                ..bild
            },
            Protokoll::Merken,
        )
        .unwrap();
    telefon
        .speicher
        .auf_server_setzen(&openany_client::Art::Datei, "lose", true, Protokoll::Merken)
        .unwrap();

    abgleichen(&tablet, &telefon).await;
    assert!(tablet.speicher.datei("lose").unwrap().is_some());
    assert!(tablet.speicher.auf_server("lose").unwrap());

    tablet
        .speicher
        .auf_server_setzen(
            &openany_client::Art::Datei,
            "lose",
            false,
            Protokoll::Merken,
        )
        .unwrap();
    abgleichen(&tablet, &telefon).await;
    assert!(!telefon.speicher.auf_server("lose").unwrap());
}

/// Beide Geraete ein paarmal in beide Richtungen, bis nichts mehr geschieht.
async fn zur_ruhe(a: &Geraet, b: &Geraet) {
    for _ in 0..4 {
        let x = abgleichen(a, b).await;
        let y = abgleichen(b, a).await;
        if nichts(&x) && nichts(&y) {
            return;
        }
    }
    panic!("die beiden kommen nicht zur Ruhe");
}

fn hole(g: &Geraet, uuid: &str) -> Datei {
    g.speicher.datei(uuid).unwrap().unwrap()
}

fn aendern(g: &Geraet, uuid: &str, was: impl Fn(&mut Datei)) {
    let mut d = hole(g, uuid);
    was(&mut d);
    d.geaendert_at = String::new();
    g.speicher.datei_schreiben(&d, Protokoll::Merken).unwrap();
}

fn neuer_inhalt(g: &Geraet, uuid: &str, bytes: &[u8]) -> String {
    let (abdruck, groesse) = ablegen(g, bytes);
    aendern(g, uuid, |d| {
        d.abdruck = Some(abdruck.clone());
        d.groesse = groesse;
    });
    abdruck
}

/// Name, Abdruck, Ordner von allem Lebendigen, was keine Akte ist.
fn bestand(g: &Geraet) -> Vec<(String, Option<String>, Option<String>)> {
    let mut l: Vec<_> = g
        .speicher
        .lebendige_dateien()
        .unwrap()
        .into_iter()
        .filter(|d| !d.ist_ordner)
        .map(|d| (d.name, d.abdruck, d.eltern))
        .collect();
    l.sort();
    l
}

/// Wer zuerst abgleicht, darf nichts aendern: jeden Fall in beiden Folgen.
async fn paar() -> [(Geraet, Geraet, bool); 2] {
    let mut aus = Vec::new();
    for a_zuerst in [true, false] {
        let (a, b) = (Geraet::neu("Tablet"), Geraet::neu("Mac"));
        ordner(&a, "o", "Akte");
        datei(&a, "f", "o", "Vertrag.pdf", b"alt");
        zur_ruhe(&a, &b).await;
        aus.push((a, b, a_zuerst));
    }
    aus.try_into().ok().unwrap()
}

async fn in_folge(a: &Geraet, b: &Geraet, a_zuerst: bool) {
    if a_zuerst {
        zur_ruhe(a, b).await
    } else {
        zur_ruhe(b, a).await
    }
    assert_eq!(bestand(a), bestand(b));
}

#[tokio::test]
async fn umbenannt_und_weitergeschrieben_bleibt_beides() {
    for (a, b, folge) in paar().await {
        let neu = neuer_inhalt(&a, "f", b"ausgefuellt");
        aendern(&b, "f", |d| d.name = "Vertrag Miete.pdf".into());
        in_folge(&a, &b, folge).await;
        assert_eq!(
            bestand(&a),
            [("Vertrag Miete.pdf".into(), Some(neu), Some("o".into()))]
        );
    }
}

#[tokio::test]
async fn beide_weitergeschrieben_gibt_eine_kopie() {
    for (a, b, folge) in paar().await {
        let von_a = neuer_inhalt(&a, "f", b"von A");
        let von_b = neuer_inhalt(&b, "f", b"von B");
        a.speicher
            .auf_server_setzen(
                &openany_client::Art::Datei,
                "f",
                true,
                openany_store::Protokoll::Merken,
            )
            .unwrap();
        in_folge(&a, &b, folge).await;
        let da = bestand(&a);
        assert_eq!(da.len(), 2, "{da:?}");
        for h in [von_a, von_b] {
            assert!(da.iter().any(|(_, x, _)| x.as_ref() == Some(&h)));
        }
        assert!(da.iter().any(|(n, _, _)| n.contains("(Konflikt, ")));

        // Und danach ist es wieder eine gewoehnliche Datei.
        neuer_inhalt(&b, "f", b"weiter");
        in_folge(&a, &b, folge).await;
        assert_eq!(bestand(&a).len(), 2);
    }
}

#[tokio::test]
async fn beide_dasselbe_gibt_keine_kopie() {
    for (a, b, folge) in paar().await {
        neuer_inhalt(&a, "f", b"gleich");
        neuer_inhalt(&b, "f", b"gleich");
        in_folge(&a, &b, folge).await;
        assert_eq!(bestand(&a).len(), 1);
    }
}

/// Was schon vor dem gemeinsamen Stand da war (kein Ursprung), wird bei der
/// ersten Aenderung nicht zum Konflikt.
#[tokio::test]
async fn ohne_gemeinsamen_stand_gilt_die_einzige_aenderung() {
    for (a, b, folge) in paar().await {
        for g in [&a, &b] {
            g.speicher
                .mit_verbindung(|db| db.execute("DELETE FROM ursprung", []))
                .unwrap();
        }
        neuer_inhalt(&a, "f", b"neu");
        in_folge(&a, &b, folge).await;
        assert_eq!(bestand(&a).len(), 1);
    }
}

#[tokio::test]
async fn vorschau_und_exif_fuehren_sich_zusammen() {
    for (a, b, folge) in paar().await {
        aendern(&a, "f", |d| d.vorschau = Some("v".into()));
        aendern(&b, "f", |d| d.exif = r#"{"ort":"x"}"#.into());
        in_folge(&a, &b, folge).await;
        for g in [&a, &b] {
            let d = hole(g, "f");
            assert_eq!(d.vorschau.as_deref(), Some("v"));
            assert!(d.exif.contains("ort"));
        }
    }
}

#[tokio::test]
async fn weggelegt_und_weitergeschrieben() {
    for (a, b, folge) in paar().await {
        let neu = neuer_inhalt(&a, "f", b"noch gebraucht");
        b.speicher.datei_papierkorb("f", Protokoll::Merken).unwrap();
        in_folge(&a, &b, folge).await;
        // Im Papierkorb liegt bei A der neue Inhalt; wiederhergestellt gilt
        // er ueberall, gleich auf welchem Geraet.

        // Endgueltig geloescht, waehrend hier geschrieben wurde: bleibt.
        for g in if folge { [&a, &b] } else { [&b, &a] } {
            g.speicher
                .datei_wiederherstellen("f", Protokoll::Merken)
                .unwrap();
        }
        in_folge(&a, &b, folge).await;
        assert_eq!(hole(&b, "f").abdruck, Some(neu));
        neuer_inhalt(&a, "f", b"immer noch gebraucht");
        b.speicher.datei_papierkorb("f", Protokoll::Merken).unwrap();
        b.speicher.datei_loeschen("f", Protokoll::Merken).unwrap();
        in_folge(&a, &b, folge).await;
        assert_eq!(bestand(&a).len(), 1);
    }
}

#[tokio::test]
async fn in_einen_geloeschten_ordner_gelegt() {
    for (a, b, folge) in paar().await {
        a.speicher.datei_papierkorb("o", Protokoll::Merken).unwrap();
        datei(&b, "neu", "o", "Neu.pdf", b"neu");
        in_folge(&a, &b, folge).await;
        for g in [&a, &b] {
            let oben = g.speicher.dateien_im_ordner("documents", None).unwrap();
            assert_eq!(oben.len(), 1, "sichtbar, obwohl der Ordner weg ist");
            assert_eq!(oben[0].uuid, "neu");
        }
        a.speicher.datei_loeschen("o", Protokoll::Merken).unwrap();
        in_folge(&a, &b, folge).await;
        for g in [&a, &b] {
            assert_eq!(
                bestand(g).len(),
                1,
                "den Papierkorb leeren trifft sie nicht"
            );
            assert!(g.speicher.datei("f").unwrap().is_none());
            let oben = g.speicher.dateien_im_ordner("documents", None).unwrap();
            assert_eq!(oben[0].uuid, "neu");
        }
    }
}

/// Eine Sicherung ist eingespielt, die aelter ist als das, was die anderen
/// schon gelesen haben.
#[tokio::test]
async fn nach_einer_aelteren_sicherung() {
    for (mut a, b, folge) in paar().await {
        gemeinsam::notiz(&a, "geloescht", "wieder gewollt");
        zur_ruhe(&a, &b).await;
        let ablage = tempfile::tempdir().unwrap();
        let abbild = ablage.path().join("s.sqlite");
        a.speicher.abbild_schreiben(&abbild).unwrap();

        let spaeter = neuer_inhalt(&a, "f", b"nach der Sicherung");
        for k in 0..10 {
            gemeinsam::notiz(&a, &format!("spaeter-{k}"), "x");
        }
        a.speicher
            .loeschen(&openany_client::Art::Notiz, "geloescht", Protokoll::Merken)
            .unwrap();
        zur_ruhe(&a, &b).await;

        a.speicher = openany_store::Speicher::oeffnen(&abbild).unwrap();
        a.speicher.eingespielt().unwrap();
        gemeinsam::notiz(&a, "danach", "nach dem Einspielen");
        in_folge(&a, &b, folge).await;

        assert!(b.speicher.notiz("danach").unwrap().is_some());
        // Was dieses Geraet selbst schon einmal geschickt hatte, kommt zurueck.
        assert_eq!(hole(&a, "f").abdruck, Some(spaeter));
        assert!(a.speicher.notiz("spaeter-9").unwrap().is_some());
        // Sein eigenes Loeschen nicht.
        assert!(a.speicher.notiz("geloescht").unwrap().is_some());
        assert_eq!(bestand(&a).len(), 1);
    }
}
