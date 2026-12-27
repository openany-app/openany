//! Der Aufbau der Datei -- und wie sie nachgezogen wird.
//!
//! **`PRAGMA user_version` und keine eigene Tabelle.** SQLite fuehrt die Zahl
//! ohnehin im Kopf der Datei; eine `schema_migrations`-Tabelle daneben waere
//! eine zweite Buchfuehrung ueber dieselbe Sache -- und die erste Abweichung
//! zwischen beiden ein Programm, das eine Wanderung zweimal laufen laesst.
//!
//! **Vorwaerts, nie zurueck.** Es gibt kein `down`. Ein ausgeliefertes
//! Programm rollt nicht zurueck: Auf dem Telefon liegt eine Datei, und wer
//! sie herunterstuft, verliert alles, was die neuere Fassung hineingeschrieben
//! hat. Deshalb bricht [`nachziehen`] bei einer unbekannt hohen Zahl ab,
//! statt zu raten.

use crate::{Ergebnis, SpeicherFehler};
use rusqlite::Connection;

/// Der Stand, den dieses Programm kennt. Jede Aenderung am Aufbau erhoeht ihn
/// und bekommt einen Schritt in [`SCHRITTE`].
pub const STAND: i64 = 42;

/// Ein Schritt je Stand. Der Index ist der Stand davor: `SCHRITTE[0]` fuehrt
/// von 0 nach 1.
const SCHRITTE: [&str; STAND as usize] = [
    SCHRITT_1, SCHRITT_2, SCHRITT_3, SCHRITT_4, SCHRITT_5, SCHRITT_6, SCHRITT_7, SCHRITT_8,
    SCHRITT_9, SCHRITT_10, SCHRITT_11, SCHRITT_12, SCHRITT_13, SCHRITT_14, SCHRITT_15, SCHRITT_16,
    SCHRITT_17, SCHRITT_18, SCHRITT_19, SCHRITT_20, SCHRITT_21, SCHRITT_22, SCHRITT_23, SCHRITT_24,
    SCHRITT_25, SCHRITT_26, SCHRITT_27, SCHRITT_28, SCHRITT_29, SCHRITT_30, SCHRITT_31, SCHRITT_32,
    SCHRITT_33, SCHRITT_34, SCHRITT_35, SCHRITT_36, SCHRITT_37, SCHRITT_38, SCHRITT_39, SCHRITT_40,
    SCHRITT_41, SCHRITT_42,
];

pub fn stand(db: &Connection) -> Ergebnis<i64> {
    Ok(db.query_row("PRAGMA user_version", [], |z| z.get(0))?)
}

/// Die Datei auf [`STAND`] bringen.
pub fn nachziehen(db: &Connection) -> Ergebnis<()> {
    let gefunden = stand(db)?;

    if gefunden > STAND {
        return Err(SpeicherFehler::ZuNeu {
            gefunden,
            bekannt: STAND,
        });
    }

    for (i, schritt) in SCHRITTE.iter().enumerate().skip(gefunden as usize) {
        // In EINER Transaktion je Schritt: Ein Abbruch mittendrin -- Akku
        // leer, Programm weggewischt -- darf keine halb umgebaute Datei
        // hinterlassen, die beim naechsten Start weder das eine noch das
        // andere ist.
        //
        // `IMMEDIATE` und der Stand INNERHALB der Sperre: Oeffnet eine zweite
        // Verbindung dieselbe Datei zugleich, wartet sie hier und sieht danach,
        // dass der Schritt schon getan ist -- statt ihn ein zweites Mal zu
        // versuchen.
        db.execute_batch("BEGIN IMMEDIATE;")?;
        if stand(db)? > i as i64 {
            db.execute_batch("COMMIT;")?;
            continue;
        }
        if let Err(e) = db.execute_batch(&format!(
            "{schritt} PRAGMA user_version = {}; COMMIT;",
            i + 1
        )) {
            let _ = db.execute_batch("ROLLBACK;");
            return Err(e.into());
        }
    }

    Ok(())
}

/// Stand 1 -- Notizen, Kalender, Termine, Kontakte, Protokoll, Marken,
/// Urspruenge.
///
/// **Zeiten als ISO-8601-Text und nicht als Zahl.** Dieselbe Schreibweise wie
/// ueber der Leitung; ein Umrechnen an jeder Grenze ist eine Gelegenheit,
/// sich um eine Stunde zu irren. Und Text laesst sich in der Datei lesen,
/// wenn jemand einmal nachsehen muss, was das Programm wirklich gespeichert
/// hat.
///
/// **Papierkorb als Spalte und nicht als Loeschung.** Der Server unterscheidet
/// `trash` und `delete`, und die Verwechslung ist die teuerste an der ganzen
/// Strecke: Ein Griff in den Papierkorb auf der einen Seite wuerde auf der
/// anderen zur endgueltigen Vernichtung.
const SCHRITT_1: &str = r#"
CREATE TABLE notizen (
    zk_id         TEXT PRIMARY KEY,
    titel         TEXT NOT NULL DEFAULT '',
    inhalt        TEXT NOT NULL DEFAULT '',
    -- Der Mappenpfad, wie er ueber die Leitung geht -- NICHT eine lokale Id.
    -- NULL heisst Wurzel.
    mappe         TEXT,
    papierkorb_at TEXT,
    geaendert_at  TEXT NOT NULL
);

CREATE TABLE kalender (
    uuid          TEXT PRIMARY KEY,
    name          TEXT NOT NULL DEFAULT '',
    farbe         TEXT NOT NULL DEFAULT '',
    papierkorb_at TEXT,
    geaendert_at  TEXT NOT NULL
);

CREATE TABLE termine (
    uuid          TEXT PRIMARY KEY,
    -- OHNE Fremdschluessel, und das ist Absicht: Beim Ziehen kann der Termin
    -- vor seinem Kalender ankommen. Ein Fremdschluessel wuerde ihn dann
    -- abweisen; so wird er abgelegt und beim naechsten Lauf sichtbar. Was er
    -- NICHT darf, ist in irgendeinen Kalender wandern -- das entscheidet der
    -- Laeufer, nicht die Tabelle.
    kalender_uuid TEXT NOT NULL,
    titel         TEXT NOT NULL DEFAULT '',
    beschreibung  TEXT NOT NULL DEFAULT '',
    ort           TEXT NOT NULL DEFAULT '',
    beginn        TEXT NOT NULL DEFAULT '',
    ende          TEXT NOT NULL DEFAULT '',
    ganztags      INTEGER NOT NULL DEFAULT 0,
    rrule         TEXT NOT NULL DEFAULT '',
    rrule_bis     TEXT NOT NULL DEFAULT '',
    exdates       TEXT NOT NULL DEFAULT '',
    papierkorb_at TEXT,
    geaendert_at  TEXT NOT NULL
);
CREATE INDEX termine_nach_kalender ON termine (kalender_uuid);
CREATE INDEX termine_nach_beginn   ON termine (beginn);

CREATE TABLE kontakte (
    uuid          TEXT PRIMARY KEY,
    anzeigename   TEXT NOT NULL DEFAULT '',
    -- Beide NULL-bar: Ein Kontakt kann ueber genau einen Weg erreichbar sein.
    -- Was hier NICHT steht, ist die im lokalen Netz gefundene Adresse -- sie
    -- gilt nur hier und jetzt, und in einer abgeglichenen Tabelle wanderte
    -- sie als Muell auf die anderen Geraete. Erreichbarkeit ist
    -- Laufzeitzustand, kein Stammdatum.
    matrix_id     TEXT,
    meshtastic_id TEXT,
    papierkorb_at TEXT,
    geaendert_at  TEXT NOT NULL
);

-- Was sich HIER geaendert hat. Das Gegenstueck zu openanys `change_log`.
CREATE TABLE aenderungen (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    art         TEXT NOT NULL,
    schluessel  TEXT NOT NULL,
    was         TEXT NOT NULL,
    at          TEXT NOT NULL
);
CREATE INDEX aenderungen_nach_sache ON aenderungen (art, schluessel);

-- Wie weit ist der Abgleich mit einer Gegenstelle?
--
-- ZWEI Marken und nicht eine: Was von dort gelesen und was dorthin geschickt
-- wurde, gehen unterschiedlich weit. Mit einer gemeinsamen Marke risse ein
-- abgebrochener Lauf beide Richtungen mit.
CREATE TABLE marken (
    gegenstelle    TEXT PRIMARY KEY,
    fremde_marke   INTEGER NOT NULL DEFAULT 0,
    eigene_marke   INTEGER NOT NULL DEFAULT 0,
    letzter_lauf   TEXT,
    letzter_fehler TEXT
);

-- Der zuletzt beidseitig bekannte Stand je Sache.
--
-- DIE GEGENSTELLE STEHT IM SCHLUESSEL -- siehe den Kopf von lib.rs. Sie
-- spaeter nachzuziehen entwertete jeden vorhandenen Ursprung, und der erste
-- Abgleich danach machte aus jeder Notiz eine Konfliktkopie.
CREATE TABLE ursprung (
    gegenstelle TEXT NOT NULL,
    art         TEXT NOT NULL,
    schluessel  TEXT NOT NULL,
    abdruck     TEXT NOT NULL,
    PRIMARY KEY (gegenstelle, art, schluessel)
);
"#;

/// Stand 2 -- leer angelegte Notiz-Mappen (15.09.2026).
///
/// **Nur hier, nicht im Abgleich.** Eine Mappe ist drueben kein eigener
/// Eintrag im Delta, sondern der Pfad an der Notiz. Ohne diese Tabelle haette
/// eine eben angelegte, noch leere Mappe keinen Ort und waere beim naechsten
/// Oeffnen verschwunden. Sobald eine Notiz darin liegt, traegt ihr Pfad sie.
const SCHRITT_2: &str = r#"
CREATE TABLE mappen (
    pfad        TEXT PRIMARY KEY,
    angelegt_at TEXT NOT NULL
);
"#;

/// Stand 3 -- vollstaendige Kontakte (15.09.2026).
///
/// Wege als JSON-Liste in `kontakte.wege`, der Abdruck des Fotos, und die
/// Foto-Bytes in einer eigenen Tabelle -- sie sind hundertmal groesser als
/// der Rest und sollen nicht bei jeder Liste mitgelesen werden.
///
/// **Die beiden alten Kennungen wandern mit**, sonst verloere ein Programm
/// beim Nachziehen jede Matrix- und Meshtastic-Kennung, die es schon kannte.
/// Die Spalten bleiben stehen (SQLite entfernt sie nicht gern), werden aber
/// nicht mehr geschrieben.
///
/// `hinaus` in `kontaktfotos`: 1 = hier geaendert, beim naechsten Abgleich
/// hinueberzuschicken; `bytes` NULL mit `hinaus` 1 = hier entfernt.
const SCHRITT_3: &str = r#"
ALTER TABLE kontakte ADD COLUMN wege TEXT NOT NULL DEFAULT '[]';
ALTER TABLE kontakte ADD COLUMN foto_abdruck TEXT;

UPDATE kontakte SET wege = CASE
    WHEN coalesce(matrix_id, '') <> '' AND coalesce(meshtastic_id, '') <> '' THEN json_array(
        json_object('kind', 'matrix', 'label', NULL, 'value', matrix_id),
        json_object('kind', 'meshtastic', 'label', NULL, 'value', meshtastic_id))
    WHEN coalesce(matrix_id, '') <> '' THEN json_array(
        json_object('kind', 'matrix', 'label', NULL, 'value', matrix_id))
    WHEN coalesce(meshtastic_id, '') <> '' THEN json_array(
        json_object('kind', 'meshtastic', 'label', NULL, 'value', meshtastic_id))
    ELSE '[]'
END;

CREATE TABLE kontaktfotos (
    kontakt_uuid TEXT PRIMARY KEY,
    abdruck      TEXT,
    bytes        BLOB,
    hinaus       INTEGER NOT NULL DEFAULT 0
);
"#;

/// Stand 4 -- mehr als zwei eigene Geraete (15.09.2026).
///
/// `aenderungen.herkunft`: von welcher Gegenstelle eine angenommene Aenderung
/// kam (NULL = hier entstanden). Sie geht an alle anderen weiter, nur nicht
/// dorthin zurueck.
///
/// `ursprung.at`: wann ein Ursprung zuletzt gemerkt wurde -- fuer
/// `juengster_ursprung`. Vorhandene bleiben ohne Zeit und zaehlen als die
/// aeltesten.
const SCHRITT_4: &str = r#"
ALTER TABLE aenderungen ADD COLUMN herkunft TEXT;
ALTER TABLE ursprung ADD COLUMN at TEXT;
"#;

/// Stand 5 -- Dateien und Ordner (15.09.2026, Phase 3 Stufe A).
///
/// Nur, WAS es gibt; die Bytes liegen nach Abdruck in `inhalte/`
/// (`Inhalte`). `eltern` ist die uuid des Ordners, NULL die oberste Ebene.
const SCHRITT_5: &str = r#"
CREATE TABLE dateien (
    uuid          TEXT PRIMARY KEY,
    zone          TEXT NOT NULL DEFAULT 'files',
    ist_ordner    INTEGER NOT NULL DEFAULT 0,
    eltern        TEXT,
    name          TEXT NOT NULL,
    groesse       INTEGER NOT NULL DEFAULT 0,
    mime          TEXT NOT NULL DEFAULT '',
    abdruck       TEXT,
    papierkorb_at TEXT,
    geaendert_at  TEXT NOT NULL
);
CREATE INDEX dateien_im_ordner ON dateien (zone, eltern);
CREATE INDEX dateien_nach_abdruck ON dateien (abdruck);
"#;

/// Stand 6 -- die Galerie (15.09.2026, Phase 3 Stufe C).
///
/// `medien.album` NULL = Bild auf der obersten Ebene. `exif` wie drueben in
/// `custom_properties.exif`, als JSON-Text. `vorschau` ist der Abdruck des
/// Vorschaubilds -- ein eigener Inhalt, der immer mitreist.
const SCHRITT_6: &str = r#"
CREATE TABLE alben (
    uuid          TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    beschreibung  TEXT NOT NULL DEFAULT '',
    eltern        TEXT,
    papierkorb_at TEXT,
    geaendert_at  TEXT NOT NULL
);
CREATE INDEX alben_unter ON alben (eltern);

CREATE TABLE medien (
    uuid          TEXT PRIMARY KEY,
    album         TEXT,
    name          TEXT NOT NULL,
    mime          TEXT NOT NULL DEFAULT '',
    groesse       INTEGER NOT NULL DEFAULT 0,
    abdruck       TEXT,
    vorschau      TEXT,
    exif          TEXT NOT NULL DEFAULT '',
    papierkorb_at TEXT,
    geaendert_at  TEXT NOT NULL
);
CREATE INDEX medien_im_album ON medien (album);
CREATE INDEX medien_nach_abdruck ON medien (abdruck);
"#;

/// Stand 7 -- wer welche Inhalte hat (16.09.2026, Phase 3 Stufe D).
///
/// **Die Frage, die der Server nicht beantworten kann.** Zwei Geraete
/// benennen Inhalte nach ihrem Abdruck und koennen einander deshalb fragen:
/// "welche dieser sha256 hast du?" (`inhalte_da`). Der Server kennt diese
/// Sicht gar nicht -- bei ihm haengen Bytes an einer Datei oder einem Bild,
/// und einen Abdruck fuehrt er nirgends. Gefragt werden kann er also nicht.
///
/// Also wird gemerkt, was man selbst weiss: Ein Inhalt liegt drueben, wenn
/// er von dort kam oder erfolgreich dorthin ging. Mehr behauptet diese
/// Tabelle nicht.
///
/// **Sie ist ein Gedaechtnis, kein Stammdatum.** Geht sie verloren, wird
/// hoechstens etwas ein zweites Mal geschickt -- der Server erkennt dieselbe
/// Datei am Abdruck wieder und nimmt sie nicht doppelt an. Sie reist deshalb
/// auch nicht im Abgleich mit: Was Geraet A ueber den Server weiss, gilt
/// nicht fuer Geraet B.
///
/// **Ein Eintrag verschwindet nur mit seiner Gegenstelle.** Dass drueben
/// jemand loescht, erfaehrt diese Seite ueber das Aenderungsprotokoll --
/// und raeumt den Vermerk dann selbst weg.
const SCHRITT_7: &str = r#"
CREATE TABLE inhalt_dort (
    basis   TEXT NOT NULL,
    abdruck TEXT NOT NULL,
    seit    TEXT NOT NULL,
    PRIMARY KEY (basis, abdruck)
);
"#;

/// Stand 8 -- Notiz-Anhaenge (16.09.2026).
///
/// Ein Anhang ist eine ZUORDNUNG, keine Datei: Der Notiztext bleibt
/// Standard-Markdown (`![](bild.png)`), und diese Tabelle sagt, worauf der
/// relative Pfad zeigt. Die Bytes gehoeren dem Ziel -- einem Bild oder einer
/// Datei -- und reisen einmal, ueber deren eigenen Eintrag.
///
/// **Geschluesselt nach MAPPENPFAD, nicht nach einer Mappen-Id.** So kommt er
/// ueber die Leitung (`DeltaFeed` macht ihn ausdruecklich portabel), und so
/// heisst die Mappe hier ohnehin: `mappen.pfad` ist der Primaerschluessel.
/// Eine Id waere eine zweite Wahrheit ueber denselben Ort.
///
/// **Ohne Papierkorb.** Drueben hat `note_assets` keinen: Die Zuordnung ist da
/// oder sie ist weg. `DeltaFeed::imPapierkorb` haelt das ausdruecklich aus.
const SCHRITT_8: &str = r#"
CREATE TABLE anhaenge (
    mappe     TEXT NOT NULL,
    pfad      TEXT NOT NULL,
    ziel_art  TEXT NOT NULL,
    ziel_uuid TEXT NOT NULL,
    groesse   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (mappe, pfad)
);
"#;

/// Stand 9 -- die Abdruecke des Anhang-ZIELS (16.09.2026).
///
/// Ein Anhang traegt keine Bytes, er zeigt auf welche. Fuer ein BILD ist das
/// besonders bitter: Drueben haelt "Regel 1" (jede Datei genau einmal) es aus
/// dem `media`-Strom heraus -- es reist als Anhang. Dieses Programm kennt die
/// Sache also gar nicht und haette ohne Abdruck keine Adresse dafuer.
///
/// Beim ersten Lauf kamen 26 Zuordnungen an und kein einziges Bild: Die Notiz
/// wusste, dass dort etwas hingehoert, und konnte es nicht zeigen.
///
/// **Zwei Abdruecke, und das ist kein Luxus.** Im Flusstext gehoert die
/// Vorschau -- klein, und ein Geraet "bei Bedarf" hat sie immer. Das Original
/// erst beim Oeffnen.
///
/// Als eigener Schritt und nicht in SCHRITT_8 hinein: Der stand schon auf
/// einem Geraet, und eine Datei, die sich fuer Stand 8 haelt, muss den Weg
/// nach 9 gehen duerfen.
const SCHRITT_9: &str = r#"
ALTER TABLE anhaenge ADD COLUMN abdruck TEXT;
ALTER TABLE anhaenge ADD COLUMN vorschau TEXT;
"#;

/// Stand 10 -- abonnierte Kalender (17.09.2026).
///
/// **Ein Abo ist eine ADRESSE, kein Inhalt.** So steht es seit jeher drueben
/// in `Calendar::shouldRecordChanges`: Ein abonnierter Kalender bleibt aus dem
/// Abgleich heraus, weil `performSync()` bei jedem Abruf alle seine Termine
/// loescht und aus dem Feed neu anlegt -- ihn durch die Leitung zu schieben
/// waere bei jedem Abruf der ganze Kalender.
///
/// Der Satz dort endet mit: "Das Programm auf dem Telefon abonniert den Feed
/// SELBST, wenn es ihn will." Gebaut war das nie. Ein Termin aus einem
/// FamilyWall-Kalender erreichte deshalb kein Geraet -- mit openany-Konto so
/// wenig wie ohne, denn ohne Konto gab es das Feld gar nicht.
///
/// **Und es ist der Fall, fuer den sich regelmaessiges Nachfragen ueberhaupt
/// lohnt.** Notizen und Dateien aendert der Mensch selbst; ein fremder
/// Kalender aendert sich, waehrend er schlaeft.
const SCHRITT_10: &str = r#"
ALTER TABLE kalender ADD COLUMN abo_url TEXT;
ALTER TABLE kalender ADD COLUMN zuletzt_geholt TEXT;
"#;

/// Stand 11 -- Nachrichten (Phase 4, 17.09.2026).
///
/// **Kein Eintrag im Protokoll, keine Marke, kein Ursprung.** Nachrichten
/// reisen nicht ueber den Abgleich: Sie kommen vom Homeserver, und jedes
/// Geraet ist dort ein eigenes Matrix-Geraet mit eigenen Schluesseln. Sie
/// ueber openany.de zu schieben hiesse, sie dort lesbar abzulegen -- genau
/// das, was die App anders macht als die Webapp.
///
/// **Die Ereignis-Id ist der Schluessel.** Das eigene Echo kommt mit
/// derselben Id zurueck, unter der das Senden die Zeile schon angelegt hat;
/// `INSERT OR IGNORE` macht daraus keine zweite.
///
/// **Geloescht heisst hier: nur auf diesem Geraet weg** (`geloescht_at`).
/// Ein Matrix-Raum vergisst nichts, und der naechste Abgleich brachte die
/// Zeile sonst zurueck.
const SCHRITT_11: &str = r#"
CREATE TABLE nachrichten (
    event_id     TEXT PRIMARY KEY,
    raum         TEXT NOT NULL,
    gegenueber   TEXT,
    absender     TEXT NOT NULL,
    von_mir      INTEGER NOT NULL DEFAULT 0,
    text         TEXT NOT NULL,
    zeit         TEXT NOT NULL,
    gelesen_at   TEXT,
    geloescht_at TEXT
);
CREATE INDEX nachrichten_zeit ON nachrichten (zeit);
"#;

/// Stand 12 -- Projekte und ihre Sachen (22.09.2026).
///
/// **EINE Tabelle fuer alles, was in einem Projekt liegt.** Drueben stehen
/// Boards, Spalten und Karten in eigenen Tabellen -- dort haengen
/// Fremdschluessel, Zaehler und Abfragen der Webapp daran. Hier zeichnet und
/// aendert das Programm nur; zehn Schema-Staende fuer zehn Planungstypen
/// waeren zehnmal derselbe Handgriff. Was eine Art ausmacht, sagt der Server
/// in seiner Karte (`Abgleichsarten`), und die Felder reisen als JSON.
///
/// **Das Projekt ist eine Gegenstelle.** Sein Strom hat eigene Marken --
/// dafuer braucht es keine neue Tabelle: `marken` ist nach der Gegenstelle
/// geschluesselt, und die heisst hier `<basis>#projekt:<uuid>`.
///
/// **Das Protokoll bekommt eine Spalte.** Ohne sie schoebe der persoenliche
/// Lauf Karten an openany.de und der Projektlauf Notizen an das Projekt --
/// beide Male an die falsche Adresse. `projekt IS NULL` heisst: gehoert mir,
/// nicht einem Projekt.
const SCHRITT_12: &str = r#"
CREATE TABLE projekte (
    uuid        TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    rolle       TEXT NOT NULL DEFAULT 'member',
    geaendert_at TEXT NOT NULL DEFAULT ''
);

CREATE TABLE projektsachen (
    projekt      TEXT NOT NULL,
    art          TEXT NOT NULL,
    uuid         TEXT NOT NULL,
    eltern       TEXT,
    felder       TEXT NOT NULL DEFAULT '{}',
    geaendert_at TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (projekt, uuid)
);
CREATE INDEX projektsachen_nach_art ON projektsachen (projekt, art);
CREATE INDEX projektsachen_nach_eltern ON projektsachen (projekt, eltern);

ALTER TABLE aenderungen ADD COLUMN projekt TEXT;
CREATE INDEX aenderungen_nach_projekt ON aenderungen (projekt, id);
"#;

/// Stand 13 -- Anhänge an Nachrichten (28.09.2026, docs/plan-email-pgp.md).
///
/// **Eine Spalte mit JSON, keine eigene Tabelle.** Eine Nachricht trägt
/// höchstens einen Anhang (so schickt Matrix sie), und was darin steht --
/// Name, Typ, Größe, Quelle -- liest nur die App selbst. Die Bytes liegen
/// nicht hier: Das SDK holt sie bei Bedarf und hält sie in seinem eigenen,
/// verschlüsselten Zwischenspeicher.
const SCHRITT_13: &str = r#"
ALTER TABLE nachrichten ADD COLUMN anhang TEXT;
"#;

/// Stand 14 -- Mails (29.09.2026, docs/plan-email-pgp.md, Schritt 2).
///
/// **Eine eigene Tabelle, nicht `nachrichten`.** Eine Mail hat Betreff,
/// Ordner, UID und Message-ID; eine Matrix-Nachricht nichts davon. Beides in
/// eine Tabelle zu zwingen hiesse, die Hälfte der Spalten je Zeile leer zu
/// lassen. Der Verlauf fügt beide erst in der Anzeige zusammen.
///
/// Die Anhänge liegen in der Inhaltsablage; die Zeile nennt ihren Abdruck.
/// `mail_staende` merkt sich je Ordner, bis wohin gelesen ist.
const SCHRITT_14: &str = r#"
CREATE TABLE mails (
    id              TEXT PRIMARY KEY,
    ordner          TEXT NOT NULL DEFAULT '',
    uidvalidity     INTEGER NOT NULL DEFAULT 0,
    uid             INTEGER NOT NULL DEFAULT 0,
    message_id      TEXT NOT NULL DEFAULT '',
    in_reply_to     TEXT,
    referenzen      TEXT NOT NULL DEFAULT '[]',
    von_mir         INTEGER NOT NULL DEFAULT 0,
    gegenueber      TEXT NOT NULL DEFAULT '',
    gegenueber_name TEXT NOT NULL DEFAULT '',
    betreff         TEXT NOT NULL DEFAULT '',
    text            TEXT NOT NULL DEFAULT '',
    zeit            TEXT NOT NULL,
    gelesen_at      TEXT,
    geloescht_at    TEXT,
    anhaenge        TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX mails_zeit ON mails (zeit);
CREATE INDEX mails_message_id ON mails (message_id);
CREATE INDEX mails_ort ON mails (ordner, uidvalidity, uid);

CREATE TABLE mail_staende (
    ordner      TEXT PRIMARY KEY,
    uidvalidity INTEGER NOT NULL,
    letzte_uid  INTEGER NOT NULL
);
"#;

/// Stand 15 -- mehrere Postfächer. Mails und Lesestände gehören jetzt zu
/// einem Postfach (seiner Adresse). Was schon da ist, bekommt `''` und wird
/// beim ersten Start dem bisher einzigen Postfach zugeordnet
/// (`mails_zuordnen`).
const SCHRITT_15: &str = r#"
ALTER TABLE mails ADD COLUMN postfach TEXT NOT NULL DEFAULT '';
DROP INDEX mails_ort;
CREATE INDEX mails_ort ON mails (postfach, ordner, uidvalidity, uid);

CREATE TABLE mail_staende_neu (
    postfach    TEXT NOT NULL DEFAULT '',
    ordner      TEXT NOT NULL,
    uidvalidity INTEGER NOT NULL,
    letzte_uid  INTEGER NOT NULL,
    PRIMARY KEY (postfach, ordner)
);
INSERT INTO mail_staende_neu (ordner, uidvalidity, letzte_uid)
    SELECT ordner, uidvalidity, letzte_uid FROM mail_staende;
DROP TABLE mail_staende;
ALTER TABLE mail_staende_neu RENAME TO mail_staende;
"#;

/// Stand 16 -- mehrere Matrix-Konten. Eine Nachricht gehört zu einem Konto
/// (seiner Kennung), und der Schlüssel wird `(konto, event_id)`: Schreiben
/// sich zwei Konten auf demselben Gerät, kommt DASSELBE Ereignis bei beiden
/// an -- einmal als eigenes, einmal als fremdes. Was schon da ist, bekommt
/// `''` und wird beim Start dem bisher einzigen Konto zugeordnet.
const SCHRITT_16: &str = r#"
CREATE TABLE nachrichten_neu (
    konto        TEXT NOT NULL DEFAULT '',
    event_id     TEXT NOT NULL,
    raum         TEXT NOT NULL,
    gegenueber   TEXT,
    absender     TEXT NOT NULL,
    von_mir      INTEGER NOT NULL DEFAULT 0,
    text         TEXT NOT NULL,
    zeit         TEXT NOT NULL,
    gelesen_at   TEXT,
    geloescht_at TEXT,
    anhang       TEXT,
    PRIMARY KEY (konto, event_id)
);
INSERT INTO nachrichten_neu
    (event_id, raum, gegenueber, absender, von_mir, text, zeit, gelesen_at, geloescht_at, anhang)
    SELECT event_id, raum, gegenueber, absender, von_mir, text, zeit, gelesen_at, geloescht_at, anhang
    FROM nachrichten;
DROP TABLE nachrichten;
ALTER TABLE nachrichten_neu RENAME TO nachrichten;
CREATE INDEX nachrichten_zeit ON nachrichten (zeit);
"#;

/// Stand 17 -- öffentliche OpenPGP-Schlüssel der Gegenüber (Schritt 3a).
///
/// **Nur auf diesem Gerät, nicht im Abgleich** (Tiffy, 29.09.2026): Sonst
/// sähe openany.de, mit wem verschlüsselt geschrieben wird. Einer je
/// Adresse; kommt ein anderer, ersetzt er den alten, und `vorher` behält
/// dessen Fingerabdruck, damit die Oberfläche den Wechsel zeigen kann.
const SCHRITT_17: &str = r#"
CREATE TABLE pgp_schluessel (
    adresse         TEXT PRIMARY KEY,
    fingerabdruck   TEXT NOT NULL,
    oeffentlich     TEXT NOT NULL,
    quelle          TEXT NOT NULL,
    zuerst_at       TEXT NOT NULL,
    aktualisiert_at TEXT NOT NULL,
    vorher          TEXT,
    geaendert_at    TEXT
);
"#;

/// Stand 18 -- verschlüsselte Mails (Schritt 3b). `pgp`: `verschluesselt`,
/// oder `unlesbar`, solange der passende Schlüssel fehlt (dann steht die
/// OpenPGP-Nachricht in `text`, damit sie sich später noch entschlüsseln
/// lässt). `signatur`: `gueltig`, `ungueltig`, `unbekannt` oder leer.
const SCHRITT_18: &str = r#"
ALTER TABLE mails ADD COLUMN pgp TEXT;
ALTER TABLE mails ADD COLUMN signatur TEXT;
"#;

/// Stand 19 -- lokale Projekte (01.10.2026,
/// docs/konzept-lokale-mitgliedschaften.md). Ein Projekt, das auf diesem
/// Gerät entstand, trägt seine unterschriebene Mitgliederliste als JSON;
/// bei einem Projekt vom Server bleibt die Spalte leer -- dort entscheidet
/// der Server, wer dabei ist.
const SCHRITT_19: &str = r#"
ALTER TABLE projekte ADD COLUMN mitgliederliste TEXT;
"#;

/// Stand 20 -- Freigaben in lokale Projekte (01.10.2026): die
/// unterschriebenen Eintraege als JSON. Was andere freigegeben haben, liegt
/// als Projektsache der Art `geteilte_notiz` daneben.
const SCHRITT_20: &str = r#"
ALTER TABLE projekte ADD COLUMN freigaben TEXT;
"#;

/// Stand 21 -- der Text der Dateien, fuer die Suche im Inhalt (Speicher-Suche
/// Stufe 2, 02.10.2026). Ausgelesen in der Oberflaeche (pdf.js), hier nur
/// abgelegt -- zum Abdruck der Datei, aus der er stammt: Aendert sie sich,
/// passt er nicht mehr und sie wird neu gelesen. Ein Index, kein Inhalt: Er
/// reist nicht im Abgleich, jedes Geraet liest selbst.
const SCHRITT_21: &str = r#"
CREATE TABLE dateitexte (
    uuid    TEXT PRIMARY KEY,
    abdruck TEXT NOT NULL,
    stand   TEXT NOT NULL,
    text    TEXT
);
"#;

/// Stand 22 -- die Fassung des Lesers: Was ein aelterer als `unlesbar`
/// ablegte, liest ein neuerer noch einmal (02.10.2026: pdf.js 6 hatte die
/// Auslese jedes PDFs scheitern lassen).
const SCHRITT_22: &str = r#"
ALTER TABLE dateitexte ADD COLUMN version INTEGER NOT NULL DEFAULT 1;
"#;

/// Stand 23 -- was an einer Notiz-Mappe haengt (15.10.2026): die Angaben der
/// Druckfassung und welche Datei ihre Quellenliste ist.
///
/// **Eigene Tabelle, nicht `mappen`.** Die traegt nur leer angelegte Mappen
/// und bleibt aus dem Abgleich; diese hier reist (`note_folder`). Geschluesselt
/// nach Pfad wie alles an Mappen -- so kommt es ueber die Leitung.
const SCHRITT_23: &str = r#"
CREATE TABLE mappen_angaben (
    pfad          TEXT PRIMARY KEY,
    druckfassung  TEXT,
    bibliothek    TEXT,
    geaendert_at  TEXT NOT NULL
);
"#;

/// Stand 24 -- welche Konto-Schluessel an einem Kontakt per
/// Sicherheitsnummer geprueft sind (docs/plan-adressbuch-e2e.md, 2c). JSON-Liste
/// `[{name, age}]`; reist verschluesselt im Adressbuch mit.
const SCHRITT_24: &str = r#"
ALTER TABLE kontakte ADD COLUMN geprueft TEXT NOT NULL DEFAULT '[]';
"#;

/// Stand 25 -- Mappen, die auf diesem Computer mit einem Ordner verbunden
/// sind (docs/plan-notizen-e2e.md, 6d), und je gespiegelter Notiz, wie ihre
/// Datei zuletzt aussah. Nur auf diesem Geraet, nicht im Abgleich.
const SCHRITT_25: &str = r#"
CREATE TABLE notizordner (
    mappe TEXT PRIMARY KEY,
    ordner TEXT NOT NULL,
    verbunden_at TEXT NOT NULL
);
CREATE TABLE notizordner_dateien (
    zk_id TEXT PRIMARY KEY,
    mappe TEXT NOT NULL,
    relpfad TEXT NOT NULL,
    datei_abdruck TEXT NOT NULL,
    notiz_abdruck TEXT NOT NULL,
    groesse INTEGER NOT NULL,
    mtime INTEGER NOT NULL
);
"#;

/// Stand 26 -- die Schluessel verschluesselter Inhalte (docs/plan-dateien-e2e.md,
/// 7b): je Klartext-Abdruck die age-Identitaet und der Abdruck des
/// Chiffrats, unter dem der Server ihn fuehrt. Kommt aus dem Kopf einer Datei
/// (beim Holen) oder entsteht beim Verschluesseln (beim Hochladen). Nur auf
/// diesem Geraet; ein anderes liest ihn aus dem Kopf.
const SCHRITT_26: &str = r#"
CREATE TABLE inhaltsschluessel (
    abdruck TEXT PRIMARY KEY,
    schluessel TEXT NOT NULL,
    chiffrat TEXT NOT NULL,
    groesse INTEGER NOT NULL DEFAULT 0
);
"#;

/// Stand 27 -- welcher Inhalt beim Server an welcher Sache haengt
/// (20.10.2026, docs/plan-dateien-e2e.md). Verschluesselt haengen Bytes an
/// genau einer Datei oder einem Bild; „liegt dort" nach Abdruck allein hielt
/// eine Kopie mit demselben Inhalt fuer schon hochgeladen.
const SCHRITT_27: &str = r#"
CREATE TABLE sache_dort (
    basis TEXT NOT NULL,
    uuid TEXT NOT NULL,
    abdruck TEXT NOT NULL,
    PRIMARY KEY (basis, uuid)
);
"#;

/// Stand 28 -- Bilder im Notizordner (20.10.2026, docs/plan-dateien-e2e.md,
/// 7c-3): wie jedes Bild beim letzten Durchlauf aussah.
const SCHRITT_28: &str = r#"
CREATE TABLE notizordner_bilder (
    mappe TEXT NOT NULL,
    relpfad TEXT NOT NULL,
    abdruck TEXT NOT NULL,
    groesse INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    PRIMARY KEY (mappe, relpfad)
);
"#;

/// Stand 29 -- die unterschriebene Mitgliederliste auch fuer Projekte auf
/// openany.de (27.10.2026, docs/plan-projekte-eine-art.md, E2): die zuletzt
/// gepruefte Abschrift. Eine neue vom Server muss sie fortsetzen, sonst gilt
/// sie nicht. Getrennt von `mitgliederliste`, die (noch) „lokal" bedeutet --
/// E3 legt beide zusammen.
const SCHRITT_29: &str = r#"
ALTER TABLE projekte ADD COLUMN server_kette TEXT;
"#;

/// Stand 30 -- eine Art Projekt (27.10.2026, docs/plan-projekte-eine-art.md,
/// E3). Jedes Projekt fuehrt seine unterschriebene Mitgliederliste in
/// `mitgliederliste`; ob es AUCH ueber openany.de abgleicht, sagt
/// `auf_server`. Bisher hiess eine leere Liste „vom Server": Diese Projekte
/// werden `auf_server`, und ihre Abschrift aus E2 (`server_kette`) wird ihre
/// Liste.
const SCHRITT_30: &str = r#"
ALTER TABLE projekte ADD COLUMN auf_server INTEGER NOT NULL DEFAULT 0;
UPDATE projekte SET auf_server = 1 WHERE mitgliederliste IS NULL;
UPDATE projekte SET mitgliederliste = server_kette WHERE auf_server = 1 AND server_kette IS NOT NULL;
"#;

/// Was auf Wunsch auf dem Server liegen soll: ein Foto, eine Datei, ein Album,
/// ein Ordner oder eine Akte. Siehe `Speicher::auf_server_setzen`.
const SCHRITT_31: &str = "
CREATE TABLE auf_server (
    uuid TEXT PRIMARY KEY NOT NULL
);
";

/// Stand 32 -- viele Dateien auf einmal übernehmen (docs/plan-viele-dateien.md, D2):
/// die Warteschlange und die Liste dessen, was schon einmal übernommen war.
///
/// **`quelle_schluessel`** macht eine Quelle wiedererkennbar, ohne sie zu
/// lesen: auf dem Desktop Pfad, Größe und Änderungszeit, unter Android später
/// die Kennung in der Medienbibliothek. **`uebernommen` bleibt**, auch wenn die
/// entstandene Sache gelöscht wird -- gelöscht bleibt gelöscht.
const SCHRITT_32: &str = "
CREATE TABLE uebernahmen (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    quelle TEXT NOT NULL,
    quelle_schluessel TEXT NOT NULL,
    zone TEXT NOT NULL,
    ziel TEXT,
    name TEXT NOT NULL,
    mime TEXT NOT NULL DEFAULT '',
    groesse INTEGER NOT NULL DEFAULT 0,
    stand TEXT NOT NULL DEFAULT 'wartet',
    grund TEXT,
    ergebnis TEXT,
    angelegt_at TEXT NOT NULL
);
CREATE INDEX uebernahmen_stand ON uebernahmen (stand, id);

CREATE TABLE uebernommen (
    quelle_schluessel TEXT PRIMARY KEY NOT NULL,
    zone TEXT NOT NULL,
    uuid TEXT,
    uebernommen_at TEXT NOT NULL
);
";

/// Stand 33 -- Ordner auf diesem Computer abgleichen (docs/plan-viele-dateien.md,
/// D4): die Paare und je Paar, wie Dateien und Ordner beim letzten Durchlauf
/// aussahen. Nur auf diesem Gerät, nicht im Abgleich.
const SCHRITT_33: &str = "
CREATE TABLE dateiordner (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    zone TEXT NOT NULL,
    wurzel TEXT,
    ordner TEXT NOT NULL,
    verbunden_at TEXT NOT NULL
);
CREATE TABLE dateiordner_stand (
    paar INTEGER NOT NULL,
    relpfad TEXT NOT NULL,
    uuid TEXT NOT NULL,
    ist_ordner INTEGER NOT NULL,
    abdruck TEXT NOT NULL,
    groesse INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    PRIMARY KEY (paar, relpfad)
);
";

/// Stand 34 -- Fotos vom Gerät ohne Kopie (docs/plan-viele-dateien.md,
/// Entscheidung 1): Die Schlange merkt sich, ob ohne Kopie und nur im WLAN;
/// `aussen` sagt, wo ein Original außerhalb der App liegt.
const SCHRITT_34: &str = "
ALTER TABLE uebernahmen ADD COLUMN ohne_kopie INTEGER NOT NULL DEFAULT 0;
ALTER TABLE uebernahmen ADD COLUMN nur_wlan INTEGER NOT NULL DEFAULT 0;
CREATE TABLE aussen (
    abdruck TEXT PRIMARY KEY NOT NULL,
    quelle TEXT NOT NULL,
    groesse INTEGER NOT NULL,
    nur_wlan INTEGER NOT NULL DEFAULT 0
);
";

/// Stand 35 -- Erinnerungen an Termine (docs/plan-kalender-kontakte-im-system.md,
/// K3): Minuten vor Beginn, leer = keine.
const SCHRITT_35: &str = "
ALTER TABLE termine ADD COLUMN erinnerung TEXT NOT NULL DEFAULT '';
";

/// Stand 36 -- der CalDAV-/CardDAV-Dienst am Desktop (K5): wie ein fremdes
/// Programm eine Sache nennt (`davnamen.rs`). Nur auf diesem Gerät.
const SCHRITT_36: &str = "
CREATE TABLE davnamen (
    art TEXT NOT NULL,
    uuid TEXT NOT NULL,
    name TEXT NOT NULL,
    uid TEXT NOT NULL,
    PRIMARY KEY (art, uuid)
);
CREATE INDEX davnamen_nach_name ON davnamen (art, name);
";

/// Wiederholungen über die Frequenz hinaus und einzeln geänderte Vorkommen
/// (`Terminfelder::regel`, `serie`, `vorkommen`).
const SCHRITT_37: &str = "
ALTER TABLE termine ADD COLUMN regel TEXT NOT NULL DEFAULT '';
ALTER TABLE termine ADD COLUMN serie TEXT NOT NULL DEFAULT '';
ALTER TABLE termine ADD COLUMN vorkommen TEXT NOT NULL DEFAULT '';
";

/// Stand 38 -- Medien als Dateien (openany docs/plan-medien-als-dateien.md, U1):
/// Bilder, Videos, Ton und Alben sind Dateien und Ordner in der Zone
/// `galerie`; Dateien tragen dafür Vorschau-Abdruck und EXIF.
///
/// **Der Bestand geht** (Tiffy, 30.11.2026): alle Medien und Alben, auch die
/// Bilder in Notizen (deren Anhänge zeigen danach einen Platzhalter), samt
/// allem, was auf sie zeigt -- Protokoll, Herkunft, Server-Wünsche,
/// Projekt-Abschriften, „ohne Kopie“, Übernahmen. Auch das Gedächtnis der
/// Übernahme in die Galerie geht, damit dieselben Gerätefotos wieder
/// übernommen werden können. Die Bytes in der Ablage gibt die App frei,
/// sobald nichts sie mehr nennt.
const SCHRITT_38: &str = "
DELETE FROM sache_dort WHERE uuid IN (
    SELECT uuid FROM alben UNION SELECT uuid FROM medien
    UNION SELECT uuid FROM dateien WHERE zone = 'galerie');
DELETE FROM auf_server WHERE uuid IN (
    SELECT uuid FROM alben UNION SELECT uuid FROM medien
    UNION SELECT uuid FROM dateien WHERE zone = 'galerie');
DELETE FROM dateitexte WHERE uuid IN (SELECT uuid FROM dateien WHERE zone = 'galerie');
DELETE FROM aussen WHERE abdruck IN (SELECT abdruck FROM medien WHERE abdruck IS NOT NULL)
    AND abdruck NOT IN (
        SELECT abdruck FROM dateien WHERE zone <> 'galerie' AND abdruck IS NOT NULL);
DELETE FROM aenderungen WHERE art IN ('album', 'media');
DELETE FROM ursprung WHERE art IN ('album', 'media');
DELETE FROM projektsachen WHERE art IN ('album', 'media', 'geteiltes_bild');
UPDATE projekte SET freigaben = (
    SELECT json_group_array(json(value)) FROM json_each(projekte.freigaben)
    WHERE json_extract(value, '$.art') <> 'album')
WHERE freigaben IS NOT NULL AND json_valid(freigaben);
DELETE FROM anhaenge WHERE ziel_art = 'media';
DELETE FROM notizordner_bilder;
DELETE FROM uebernahmen WHERE zone = 'galerie';
DELETE FROM uebernommen WHERE zone = 'galerie';
DELETE FROM dateien WHERE zone = 'galerie';
DROP TABLE medien;
DROP TABLE alben;
ALTER TABLE dateien ADD COLUMN vorschau TEXT;
ALTER TABLE dateien ADD COLUMN exif TEXT NOT NULL DEFAULT '';
CREATE INDEX dateien_nach_vorschau ON dateien (vorschau);
";

/// Stand 39: der Autocrypt-Schluessel an der Mail, die ihn mitbrachte -- fuer
/// „Als Kontakt anlegen“ bei einem Absender ohne Kontakt
/// (docs/plan-pgp-am-kontakt.md im openany-Repo, F2). Er gehoert zur
/// Nachricht und geht mit ihr; eine Sammlung je Adresse ist das nicht.
const SCHRITT_39: &str = "
ALTER TABLE mails ADD COLUMN autocrypt_fingerabdruck TEXT;
ALTER TABLE mails ADD COLUMN autocrypt_schluessel TEXT;
";

/// Stand 40: ein Anhang, der AUSDRUECKLICH in seiner Mappe verlinkt ist --
/// die PDF- oder Markdown-Fassung einer Notiz (docs/plan-verlinkungen-in-
/// mappen.md im openany-Repo). Alle bisherigen sind es nicht: Sie gelten nur,
/// solange ihr Pfad im Text steht.
const SCHRITT_40: &str = "
ALTER TABLE anhaenge ADD COLUMN verlinkt INTEGER NOT NULL DEFAULT 0;
";

/// Stand 41: Die Sammlung `pgp_schluessel` geht. Ein öffentlicher Schlüssel
/// liegt am E-Mail-Weg seines Kontakts (openany docs/plan-pgp-am-kontakt.md);
/// die App hat die Sammlung dorthin übernommen und dabei geleert.
const SCHRITT_41: &str = "
DROP TABLE IF EXISTS pgp_schluessel;
";

/// Stand 42 -- `vorfahren`: aeltere Fassungen einer Notiz, eines Termins oder
/// einer Datei, die schon einmal mit jemandem geteilt waren
/// ([`crate::Speicher::vorfahren`]). `ursprung` haelt je Gegenstelle nur die letzte.
const SCHRITT_42: &str = "
CREATE TABLE vorfahren (
    art        TEXT NOT NULL,
    schluessel TEXT NOT NULL,
    abdruck    TEXT NOT NULL,
    at         TEXT NOT NULL,
    PRIMARY KEY (art, schluessel, abdruck)
) WITHOUT ROWID;

INSERT OR IGNORE INTO vorfahren (art, schluessel, abdruck, at)
SELECT art, schluessel, abdruck, COALESCE(at, '') FROM ursprung
WHERE art IN ('note', 'event', 'file_node');
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn es_gibt_zu_jedem_stand_einen_schritt() {
        // Wer STAND erhoeht und den Schritt vergisst, bekommt sonst eine
        // Datei, die sich fuer neu haelt und leer ist.
        assert_eq!(SCHRITTE.len(), STAND as usize);
    }

    /// Stand 30: Was keine Liste hatte, kam vom Server -- und bekommt seine
    /// Abschrift aus E2 als Liste.
    #[test]
    fn projekte_vom_server_werden_auf_server() {
        let db = Connection::open_in_memory().unwrap();
        let bis_29: String = SCHRITTE[..29].join("\n");
        db.execute_batch(&bis_29).unwrap();
        db.execute_batch(
            "INSERT INTO projekte (uuid, name, rolle, geaendert_at, mitgliederliste, server_kette)
             VALUES ('vor-ort', 'a', 'owner', 'x', '{\"l\":1}', NULL),
                    ('server', 'b', 'owner', 'x', NULL, '{\"s\":1}'),
                    ('alt', 'c', 'member', 'x', NULL, NULL);",
        )
        .unwrap();
        db.execute_batch(SCHRITT_30).unwrap();
        let zeile = |uuid: &str| -> (i64, Option<String>) {
            db.query_row(
                "SELECT auf_server, mitgliederliste FROM projekte WHERE uuid = ?1",
                [uuid],
                |z| Ok((z.get(0)?, z.get(1)?)),
            )
            .unwrap()
        };
        assert_eq!(zeile("vor-ort"), (0, Some("{\"l\":1}".into())));
        assert_eq!(zeile("server"), (1, Some("{\"s\":1}".into())));
        assert_eq!(zeile("alt"), (1, None));
    }

    #[test]
    fn die_alten_kennungen_wandern_in_die_wege() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(&format!("{SCHRITT_1} {SCHRITT_2} PRAGMA user_version = 2;"))
            .unwrap();
        db.execute_batch(
            "INSERT INTO kontakte (uuid, anzeigename, matrix_id, meshtastic_id, geaendert_at)
             VALUES ('a', 'Beide', '@a:m.org', '!1234', 'x'),
                    ('b', 'Nur Funk', NULL, '!5678', 'x'),
                    ('c', 'Keiner', '', NULL, 'x');",
        )
        .unwrap();

        nachziehen(&db).unwrap();

        let wege = |uuid: &str| -> String {
            db.query_row("SELECT wege FROM kontakte WHERE uuid = ?1", [uuid], |z| {
                z.get(0)
            })
            .unwrap()
        };
        assert_eq!(
            wege("a"),
            r#"[{"kind":"matrix","label":null,"value":"@a:m.org"},{"kind":"meshtastic","label":null,"value":"!1234"}]"#
        );
        assert_eq!(
            wege("b"),
            r#"[{"kind":"meshtastic","label":null,"value":"!5678"}]"#
        );
        assert_eq!(wege("c"), "[]");
    }

    /// Stand 38: Medien und Alben gehen samt allem, was auf sie zeigt;
    /// gewöhnliche Dateien, ihre Anhänge und fremde Freigaben bleiben.
    #[test]
    fn stand_38_verwirft_medien_und_alben() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(&SCHRITTE[..37].join("\n")).unwrap();
        db.execute_batch(
            r#"
            INSERT INTO alben (uuid, name, geaendert_at) VALUES ('al', 'Urlaub', 'x');
            INSERT INTO medien (uuid, album, name, abdruck, vorschau, geaendert_at)
                VALUES ('m1', 'al', 'a.jpg', 'bild', 'klein', 'x');
            INSERT INTO dateien (uuid, zone, name, abdruck, geaendert_at)
                VALUES ('d1', 'files', 'brief.pdf', 'pdf', 'x'),
                       ('g1', 'galerie', 'alt.jpg', 'alt', 'x');
            INSERT INTO aenderungen (art, schluessel, was, at)
                VALUES ('media', 'm1', 'da', 'x'), ('file_node', 'd1', 'da', 'x');
            INSERT INTO auf_server (uuid) VALUES ('al'), ('d1');
            INSERT INTO anhaenge (mappe, pfad, ziel_art, ziel_uuid)
                VALUES ('Uni', 'bild.png', 'media', 'm1'), ('Uni', 'brief.pdf', 'file_node', 'd1');
            INSERT INTO aussen (abdruck, quelle, groesse) VALUES ('bild', 'content://1', 1);
            INSERT INTO uebernommen (quelle_schluessel, zone, uebernommen_at)
                VALUES ('foto-1', 'galerie', 'x'), ('datei-1', 'files', 'x');
            INSERT INTO projekte (uuid, name, rolle, geaendert_at, freigaben)
                VALUES ('p', 'Hub', 'owner', 'x',
                        '[{"art":"album","schluessel":"al"},{"art":"file_folder","schluessel":"o1"}]');
            INSERT INTO projektsachen (projekt, art, uuid) VALUES ('p', 'geteiltes_bild', 'x:1'),
                                                                   ('p', 'geteilte_datei', 'x:2');
            "#,
        )
        .unwrap();

        db.execute_batch(SCHRITT_38).unwrap();

        let zahl = |sql: &str| -> i64 { db.query_row(sql, [], |z| z.get(0)).unwrap() };
        assert_eq!(
            zahl("SELECT count(*) FROM sqlite_master WHERE name IN ('alben', 'medien')"),
            0
        );
        assert_eq!(
            zahl("SELECT count(*) FROM dateien"),
            1,
            "nur brief.pdf bleibt"
        );
        assert_eq!(
            zahl("SELECT count(*) FROM aenderungen WHERE art = 'media'"),
            0
        );
        assert_eq!(zahl("SELECT count(*) FROM aenderungen"), 1);
        assert_eq!(zahl("SELECT count(*) FROM auf_server"), 1);
        assert_eq!(zahl("SELECT count(*) FROM anhaenge"), 1);
        assert_eq!(zahl("SELECT count(*) FROM aussen"), 0);
        assert_eq!(zahl("SELECT count(*) FROM uebernommen"), 1);
        assert_eq!(zahl("SELECT count(*) FROM projektsachen"), 1);
        let freigaben: String = db
            .query_row("SELECT freigaben FROM projekte", [], |z| z.get(0))
            .unwrap();
        assert_eq!(freigaben, r#"[{"art":"file_folder","schluessel":"o1"}]"#);
        // Die neuen Spalten stehen.
        db.execute_batch(
            "INSERT INTO dateien (uuid, zone, name, vorschau, exif, geaendert_at)
             VALUES ('n', 'galerie', 'neu.jpg', 'v', '{}', 'x')",
        )
        .unwrap();
    }

    /// Stand 41: Die alte Schlüsselsammlung geht samt Inhalt.
    #[test]
    fn stand_41_nimmt_die_schluesselsammlung_weg() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(&format!(
            "{} PRAGMA user_version = 40;",
            SCHRITTE[..40].join("\n")
        ))
        .unwrap();
        db.execute_batch(
            "INSERT INTO pgp_schluessel (adresse, fingerabdruck, oeffentlich, quelle, zuerst_at, aktualisiert_at)
             VALUES ('max@beispiel.test', 'A', 'k', 'autocrypt', 'x', 'x');",
        )
        .unwrap();

        nachziehen(&db).unwrap();

        let zahl: i64 = db
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'pgp_schluessel'",
                [],
                |z| z.get(0),
            )
            .unwrap();
        assert_eq!(zahl, 0);
        assert_eq!(stand(&db).unwrap(), STAND);
    }

    #[test]
    fn nachziehen_ist_wiederholbar() {
        let db = Connection::open_in_memory().unwrap();

        nachziehen(&db).unwrap();
        nachziehen(&db).unwrap();

        assert_eq!(stand(&db).unwrap(), STAND);
    }

    #[test]
    fn alle_vierzehn_tabellen_stehen() {
        let db = Connection::open_in_memory().unwrap();
        nachziehen(&db).unwrap();

        let mut abfrage = db
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap();
        let namen: Vec<String> = abfrage
            .query_map([], |z| z.get::<_, String>(0))
            .unwrap()
            .map(Result::unwrap)
            .filter(|n| !n.starts_with("sqlite_"))
            .collect();

        assert_eq!(
            namen,
            vec![
                "aenderungen",
                "anhaenge",
                "auf_server",
                "aussen",
                "dateien",
                "dateiordner",
                "dateiordner_stand",
                "dateitexte",
                "davnamen",
                "inhalt_dort",
                "inhaltsschluessel",
                "kalender",
                "kontakte",
                "kontaktfotos",
                "mail_staende",
                "mails",
                "mappen",
                "mappen_angaben",
                "marken",
                "nachrichten",
                "notizen",
                "notizordner",
                "notizordner_bilder",
                "notizordner_dateien",
                "projekte",
                "projektsachen",
                "sache_dort",
                "termine",
                "uebernahmen",
                "uebernommen",
                "ursprung",
                "vorfahren",
            ]
        );
    }
}
