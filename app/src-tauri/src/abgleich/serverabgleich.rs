//! Ein Abgleich mit openany.de, von Anfang bis Ende -- fuer den Knopf und
//! fuer den Auffrischer im Hintergrund (`hintergrund.rs`).

use crate::abgleich::servergegenstelle::ServerGegenstelle;
use crate::dateien::{dateibefehle, galeriebefehle};
use crate::kalender::projektkalender;
use crate::konto::{personenbindung, verbindung};
use crate::nachrichten::direktpost;
use crate::projekte::mappenteilen::{self, Freigabe};
use crate::projekte::projektchat;
use crate::{fehler, Zustand};
use openany_client::OpenanyClient;
use openany_store::Speicher;
use openany_sync::{Bericht, InhalteBericht, Laeufer};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Serialize)]
pub struct Abgleichanzeige {
    pub(crate) gezogen: usize,
    pub(crate) geschoben: usize,
    pub(crate) uebersprungen: usize,
    /// Je Grund, wie oft -- damit "uebersprungen 7" eine Auskunft ist und
    /// keine Zahl, die jemand deuten muss (siehe `openany_sync::Bericht`).
    pub(crate) uebersprungen_weil: std::collections::BTreeMap<String, usize>,
    pub(crate) konflikte: usize,
    /// Abgelehnt, weil das Kontingent voll ist; wieder vorgemerkt.
    pub(crate) ohne_platz: usize,
    pub(crate) fehler: Vec<String>,
    pub(crate) belegt: Option<u64>,
    pub(crate) grenze: Option<u64>,
    /// Dateiinhalte, die dieses Geraet nach seiner Regel geholt hat.
    pub(crate) inhalte: Option<InhalteBericht>,
}

impl Abgleichanzeige {
    fn aus(bericht: Bericht, inhalte: Option<InhalteBericht>) -> Self {
        Self {
            gezogen: bericht.gezogen,
            geschoben: bericht.geschoben,
            uebersprungen: bericht.uebersprungen,
            uebersprungen_weil: bericht.gruende,
            konflikte: bericht.konflikte,
            ohne_platz: bericht.ohne_platz,
            fehler: bericht.fehler,
            belegt: bericht.speicher.map(|s| s.belegt),
            grenze: bericht.speicher.and_then(|s| s.grenze),
            inhalte,
        }
    }
}

/// Beim naechsten Lauf wieder bei null anfangen -- also den BESTAND holen.
///
/// **Wozu.** Die Marke sagt „so weit kenne ich die Gegenstelle". Steht sie auf
/// 0, fragt der Laeufer nicht nach Aenderungen, sondern nach dem Bestand
/// (serverseitig `ChangeLog::bestand`). Das ist der Weg fuer ein Geraet, das
/// nachweislich etwas verpasst hat.
///
/// Ohne diesen Knopf hiesse der einzige Ausweg „loeschen und neu
/// einrichten".
///
/// **Es loescht nichts.** Was hier liegt, bleibt liegen; es kommt nur alles
/// noch einmal herueber und wird dabei zusammengefuehrt. Ein zweiter Abgleich
/// derselben Sache ist kein Streitfall, sondern ein Upsert auf denselben
/// Stand.
#[tauri::command]
pub(crate) async fn bestand_neu_holen(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<(), String> {
    let basis = zustand.einstellungen.lock().await.openany_basis.clone();

    if basis.trim().is_empty() {
        return Err("No instance entered.".into());
    }

    let speicher = zustand.speicher.lock().await;

    speicher
        .fremde_marke_setzen(basis.trim(), 0)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn abgleichen(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Abgleichanzeige, String> {
    server_abgleich(&zustand, true).await
}

/// Die Antwort, wenn schon ein Abgleich laeuft -- die Oberflaeche erkennt
/// sie und meldet das freundlich statt als Fehler (App.vue).
pub(crate) const LAEUFT_SCHON: &str = "A sync with openany.de is already running.";

/// Der Abgleich mit openany.de -- fuer den Knopf UND fuer den Auffrischer im
/// Hintergrund (`hintergrund.rs`). Eine Fassung, damit beide dasselbe tun.
///
/// `inhalte_auch`: nach dem Lauf die Bytes holen und hinaufbringen. Im
/// Hintergrund auf einer Mobilfunkleitung lieber nicht -- die Liste ist
/// klein, ein Original nicht.
pub(crate) async fn server_abgleich(
    zustand: &Arc<Zustand>,
    inhalte_auch: bool,
) -> Result<Abgleichanzeige, String> {
    // Nur EIN Abgleich zugleich. Wer zu spaet kommt, wartet nicht, sondern
    // erfaehrt es: Der laufende tut ohnehin, was der zweite wollte.
    let Ok(_sperre) = zustand.abgleich.try_lock() else {
        return Err(LAEUFT_SCHON.into());
    };

    let e = zustand.einstellungen.lock().await.clone();
    if !e.verbunden() {
        return Err("No instance entered.".into());
    }
    let Some(schluessel) = zustand.schluesselablage().lesen().map_err(fehler)? else {
        return Err("This device is not paired.".into());
    };
    let client = OpenanyClient::neu_mit_ca(&e.openany_basis, &schluessel, e.ca().as_deref())
        .map_err(fehler)?;

    // Die Nachrichtenschluessel melden, falls noch nicht geschehen
    // (direktpost.rs) -- damit andere an dieses Geraet verschluesseln koennen,
    // bevor es selbst etwas schreibt -- und mit dem Konto-Schluessel das
    // Adressbuch ver- und entschluesseln (adressbuch.rs). Ohne ihn (wartet
    // auf Freigabe) laeuft der Abgleich trotzdem, nur ohne verschluesselte
    // Kontakte.
    let adressbuch = direktpost::adressbuch(zustand, &client).await;
    let mit_schluessel = adressbuch.is_some();
    let freigaben = if mit_schluessel {
        verschlossenes_neu_holen(zustand, &client).await?;
        let freigaben = mappenteilen::eigene(zustand, &client).await?;
        freigaben_nachlesen(zustand, &client, &freigaben).await?;
        freigaben
    } else {
        Vec::new()
    };

    // VOR dem Lauf: Der Hub kommt dann gleich mit ihm.
    crate::projekte::einladungen::bestaetigte_annehmen(zustand, &client).await;

    // Schluessel verschluesselter Inhalte (docs/plan-dateien-e2e.md, 7b):
    // VOR dem Lauf, der Speicher ist waehrenddessen gesperrt.
    // Dazu, was in welcher eigenen Freigabe liegt (7c) -- ebenso vorher.
    let (inhaltsschluessel, dateifreigaben) = {
        let speicher = zustand.speicher.lock().await;
        (
            speicher.alle_inhaltsschluessel().unwrap_or_default(),
            mappenteilen::dateifreigaben(&speicher, &freigaben),
        )
    };
    let gegenstelle = ServerGegenstelle::neu(client)
        .mit_adressbuch(adressbuch)
        .mit_zustand(zustand.clone())
        .mit_freigaben(freigaben)
        .mit_dateifreigaben(dateifreigaben)
        .mit_inhaltsschluesseln(inhaltsschluessel);

    let mut bericht = ein_lauf(zustand, &gegenstelle, e.name()).await;

    if gegenstelle.verpasst() > 0 {
        let _ = std::fs::write(adressbuch_wartet_marke(zustand), b"");
    }
    // Was schiefging, steht in der Anzeige -- und hier, damit es auch ohne
    // Oberflaeche zu sehen ist.
    for f in &bericht.fehler {
        eprintln!("Abgleich: {f}");
    }
    verbindung::zurueckgezogen_vergessen(zustand, &bericht).await;

    if mit_schluessel {
        nach_dem_lauf(zustand, gegenstelle.client(), &bericht).await;
    }

    // Erst NACH dem Lauf und ohne gesperrten Speicher: Inhalte koennen
    // Minuten dauern, und die Oberflaeche soll bedienbar bleiben.
    let inhalte = if bericht.durchgelaufen() && inhalte_auch {
        Some(inhalte_abgleichen(zustand, gegenstelle, e.name(), &mut bericht).await?)
    } else {
        None
    };

    // Videos und Fotos, deren Inhalt jetzt hier liegt, aber noch ohne
    // Vorschau: machen und zum Server schicken (galeriebefehle.rs) -- der
    // Server rechnet keine Vorschau. Auch im
    // Hintergrund -- der Auffrischer ruft genau diese Funktion.
    galeriebefehle::standbilder_nachziehen(zustand).await;

    kontingent_merken(zustand, &bericht, inhalte.as_ref(), e.kontingent_voll).await;

    Ok(Abgleichanzeige::aus(bericht, inhalte))
}

/// Einmal alles neu holen, wenn frueher etwas vorbeikam, das sich erst mit dem
/// Konto-Schluessel lesen laesst. Loescht nichts, s. [`bestand_neu_holen`].
async fn verschlossenes_neu_holen(zustand: &Zustand, client: &OpenanyClient) -> Result<(), String> {
    let basis = OpenanyClient::basis(client);
    let speicher = zustand.speicher.lock().await;

    // Frisch freigegeben: Was vorher verschluesselt vorbeikam, ging hier
    // nicht auf.
    let wartet = adressbuch_wartet_marke(zustand);
    if wartet.exists() {
        speicher.fremde_marke_setzen(basis, 0).map_err(fehler)?;
        let _ = std::fs::remove_file(&wartet);
    }

    // Seit Stand 27 merkt sich das Geraet je Datei und Bild, welcher Inhalt
    // drueben daran haengt (`sache_dort`). Ist das noch leer, obwohl schon
    // verschluesselt wurde: neu holen -- die Koepfe fuellen es, statt dass
    // jeder Inhalt noch einmal hinaufginge.
    let leer = speicher.sachen_dort(basis).is_ok_and(|d| d.is_empty());
    let schon_verschluesselt = speicher
        .alle_inhaltsschluessel()
        .is_ok_and(|k| !k.is_empty());
    if leer && schon_verschluesselt {
        speicher.fremde_marke_setzen(basis, 0).map_err(fehler)?;
    }
    Ok(())
}

/// Einmal alles neu holen, wenn hier etwas geteilt ist: Was ein Mitglied
/// hineinschrieb, waehrend sich seine Unterschrift nicht pruefen liess, kann
/// fehlen, obwohl die Marke schon dahinter steht.
async fn freigaben_nachlesen(
    zustand: &Zustand,
    client: &OpenanyClient,
    freigaben: &[Freigabe],
) -> Result<(), String> {
    let nachgelesen = freigaben_nachgelesen_marke(zustand);
    if nachgelesen.exists() {
        return Ok(());
    }
    if !freigaben.is_empty() {
        zustand
            .speicher
            .lock()
            .await
            .fremde_marke_setzen(OpenanyClient::basis(client), 0)
            .map_err(fehler)?;
    }
    let _ = std::fs::write(&nachgelesen, b"");
    Ok(())
}

fn freigaben_nachgelesen_marke(zustand: &Zustand) -> PathBuf {
    zustand.ordner.join("freigaben-nachgelesen")
}

/// Der naechste Abgleich liest die eigenen Freigaben noch einmal nach
/// ([`freigaben_nachlesen`]).
pub(crate) fn freigaben_wieder_nachlesen(zustand: &Zustand) {
    let _ = std::fs::remove_file(freigaben_nachgelesen_marke(zustand));
}

/// Ein Lauf durch die Liste, danach die gezogenen Schluessel in den Speicher.
///
/// Der Lauf sperrt den Speicher nur je Schritt (openany_sync::Speicherzugang):
/// Die Gegenstelle darf waehrend des Laufs selbst hinein, etwa um einen
/// Projektschluessel zu pruefen, und die Oberflaeche bleibt bedienbar.
async fn ein_lauf(zustand: &Zustand, gegenstelle: &ServerGegenstelle, name: String) -> Bericht {
    let bericht = Laeufer::neu(&*zustand.speicher, gegenstelle, name)
        .lauf()
        .await;
    schluessel_nachtragen(&*zustand.speicher.lock().await, gegenstelle, bericht)
}

/// Nach einem Lauf: Was an Schluesseln verschluesselter Inhalte aus Koepfen
/// kam, in den Speicher (docs/plan-dateien-e2e.md, 7b) -- und den Bericht
/// unveraendert weiterreichen.
fn schluessel_nachtragen(
    speicher: &Speicher,
    gegenstelle: &ServerGegenstelle,
    bericht: Bericht,
) -> Bericht {
    for k in gegenstelle.gezogene_schluessel() {
        let _ = speicher.inhaltsschluessel_merken(&k);
    }
    for (uuid, abdruck) in gegenstelle.gezogene_dort() {
        let _ = speicher.sache_dort_merken(gegenstelle.basis_adresse(), &uuid, &abdruck);
    }
    bericht
}

/// Was nach einem Lauf mit dem Konto-Schluessel noch zu tun ist.
async fn nach_dem_lauf(zustand: &Arc<Zustand>, client: &OpenanyClient, bericht: &Bericht) {
    // Projektnamen eigener Projekte verschluesseln, die noch im Klartext
    // liegen (docs/plan-projektchat-e2e.md, 3c) -- nur nach einem Lauf ohne
    // Fehler.
    if bericht.durchgelaufen() {
        projektchat::namen_umstellen(zustand, client).await;
    }
    // Das Folgende braucht keinen fehlerfreien Lauf: Ein einzelner Fehler
    // irgendwo hielte sonst Personenbindung und geteilte Kalender ganz auf.
    //
    // Welche Person dieses Geraet im Nahbereich ist -- fuer das Einladen
    // aus der Ferne (docs/plan-projekte-eine-art.md, E1).
    personenbindung::melden(zustand, client).await;
    // Geteilte Kalender lesen (docs/plan-kalender-bearbeiten.md) --
    // die eigenen gehen mit dem Abgleich selbst hinaus.
    projektkalender::auffrischen(zustand, client).await;
}

/// Die Bytes der Dateien und Bilder holen und hinaufbringen.
///
/// Beide Richtungen, anders als bei einem Geraet in der Naehe: Der Server
/// holt sich nichts, er wartet. Was hier liegt und dort fehlt, muss diese
/// Seite hinbringen.
async fn inhalte_abgleichen(
    zustand: &Arc<Zustand>,
    gegenstelle: ServerGegenstelle,
    name: String,
    bericht: &mut Bericht,
) -> Result<InhalteBericht, String> {
    let gegenstelle = wegweiser_bauen(zustand, gegenstelle).await?;
    let mut zusammen = dateibefehle::fehlende_vom_server_holen(zustand, &gegenstelle).await;
    let hinauf = dateibefehle::fehlende_hinauf(zustand, &gegenstelle).await;

    zusammen.geholt += hinauf.geholt;
    zusammen.fehler.extend(hinauf.fehler);

    // NACHREICHEN. Ein hier angelegter Anhang zeigt auf ein Bild, dessen
    // Bytes eben erst hinuebergingen -- der Server legt das Bild erst
    // damit an und hat den Anhang deshalb im Lauf davor uebergangen. Er
    // ist wieder vorgemerkt (`Bericht::offen`); ein zweiter Lauf bringt
    // ihn jetzt, wo das Ziel drueben steht. Nur dann: Ohne Bytes und
    // ohne Offenes waere es ein Lauf, der nichts zu tun hat.
    if bericht.offen > 0 && hinauf.geholt > 0 {
        bericht.dazu(ein_lauf(zustand, &gegenstelle, name).await);
    }
    Ok(zusammen)
}

/// Ob das Kontingent voll ist, fuer die Anzeige zwischen den Laeufen.
/// `bisher`: der Stand vor diesem Lauf; er gilt weiter, wenn keine Inhalte
/// abgeglichen wurden.
async fn kontingent_merken(
    zustand: &Zustand,
    bericht: &Bericht,
    inhalte: Option<&InhalteBericht>,
    bisher: bool,
) {
    let Some(stand) = bericht.speicher else {
        return;
    };
    let voll = bericht.ohne_platz > 0
        || stand.grenze.is_some_and(|g| stand.belegt >= g)
        || inhalte.map_or(bisher, |i| i.kontingent_voll);
    let mut jetzt = zustand.einstellungen.lock().await;
    if jetzt.kontingent_voll != voll {
        jetzt.kontingent_voll = voll;
        let _ = jetzt.schreiben(&zustand.einstellungspfad());
    }
}

/// Liegt, solange beim Server verschluesselte Kontakte liegen, die dieses
/// Geraet noch nicht lesen kann -- fuer den Hinweis im Adressbuch und das
/// Nachholen nach der Freigabe.
pub(crate) fn adressbuch_wartet_marke(zustand: &Zustand) -> PathBuf {
    zustand.ordner.join("adressbuch-wartet")
}

/// Ein Client fuer die eingetragene Instanz -- oder `None`, wenn dieses
/// Geraet keine hat oder nicht gekoppelt ist.
///
/// Fuer die Projektstroeme: Sie sprechen mit derselben Instanz und demselben
/// Schluessel wie der persoenliche Lauf, nur unter anderen Adressen.
pub(crate) async fn server_client(zustand: &Arc<Zustand>) -> Option<OpenanyClient> {
    let e = zustand.einstellungen.lock().await.clone();

    if !e.verbunden() {
        return None;
    }

    let schluessel = zustand.schluesselablage().lesen().ok()??;

    OpenanyClient::neu_mit_ca(&e.openany_basis, &schluessel, e.ca().as_deref()).ok()
}

/// openany.de als Gegenstelle fuer einzelne Inhalte, ohne Lauf.
pub(crate) async fn server_gegenstelle(zustand: &Arc<Zustand>) -> Option<ServerGegenstelle> {
    let client = server_client(zustand).await?;
    wegweiser_bauen(zustand, ServerGegenstelle::neu(client))
        .await
        .ok()
}

/// Die beiden Tabellen bauen, mit denen die Gegenstelle uebersetzen kann.
///
/// Erst jetzt, nach dem Lauf: Was drueben neu ist, steht hier auch erst seit
/// eben, und ein Wegweiser von vorher kennte es nicht.
async fn wegweiser_bauen(
    zustand: &Arc<Zustand>,
    gegenstelle: ServerGegenstelle,
) -> Result<ServerGegenstelle, String> {
    let speicher = zustand.speicher.lock().await;

    let mut wegweiser = std::collections::BTreeMap::new();

    for d in speicher.lebendige_dateien().map_err(|e| e.to_string())? {
        /*
         * ZWEI STROEME, ZWEI ADRESSEN. Ein Bild hat ein Original und eine
         * Vorschau; ein Abdruck zeigt auf genau einen von beiden.
         *
         * Beide brauchen eine Adresse: `crate::dateien::dateibefehle::fehlend` meldet die
         * Vorschauen IMMER zum Holen an, auch bei "bei Bedarf".
         *
         * Die Vorschau zuerst, und das ist nicht Geschmack: Traegt ein Bild
         * denselben Abdruck fuer beides -- bei einem Bild, das kleiner ist
         * als seine Vorschau, faellt die Verkleinerung auf das Original
         * zurueck -- dann soll das ORIGINAL gewinnen. Es ist die
         * vollstaendige Antwort; die Vorschau waere nur zufaellig dieselbe.
         */
        if let Some(v) = d.vorschau {
            wegweiser.insert(v, ("file_node_vorschau".to_string(), d.uuid.clone()));
        }
        if let Some(a) = d.abdruck {
            wegweiser.insert(a, ("file_node".to_string(), d.uuid));
        }
    }

    /*
     * ANHAENGE BRAUCHEN EINE EIGENE ZEILE IM WEGWEISER.
     *
     * Ein Bild an einer Notiz kommt drueben nicht als eigene Datei (Regel 1),
     * also steht es nicht in `lebendige_dateien` und faende hier keine
     * Adresse. Sein Ziel ist aber eine gewoehnliche Datei -- geholt wird es
     * also als `file_node_vorschau` beziehungsweise `file_node`.
     */
    for a in speicher.anhaenge_alle().map_err(|e| e.to_string())? {
        if let Some(v) = a.vorschau {
            wegweiser.insert(v, ("file_node_vorschau".to_string(), a.ziel_uuid.clone()));
        }
        if let Some(d) = a.abdruck {
            wegweiser.insert(d, ("file_node".to_string(), a.ziel_uuid));
        }
    }

    Ok(gegenstelle.mit_wegweiser(wegweiser))
}
