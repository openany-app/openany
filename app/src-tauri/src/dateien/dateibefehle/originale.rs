//! Welche Originale auf diesem Gerät liegen: holen, behalten, freigeben.

use super::*;

pub(super) fn frei(zustand: &Zustand) -> u64 {
    fs4::available_space(zustand.inhalte_wurzel()).unwrap_or(0)
}

pub(super) fn gesamt(zustand: &Zustand) -> u64 {
    fs4::total_space(zustand.inhalte_wurzel()).unwrap_or(0)
}

/// Welche Originale geholt werden.
pub enum Originale {
    Alle,
    /// Nur in diesen Ordnern und Alben (samt allem darunter).
    Ausgewaehlt(Vec<String>),
}

impl Originale {
    pub async fn nach_regel(zustand: &Zustand) -> Self {
        let e = zustand.einstellungen.lock().await;
        match e.regel() {
            "alles" => Originale::Alle,
            _ => Originale::Ausgewaehlt(e.alles_behalten()),
        }
    }
}

/// Einmal beim Start, solange noch keine gültige Regel gewählt ist. Rechner
/// und Geräte, die schon Inhalte tragen, behalten alles. Ein neues Handy oder
/// Tablet wählt selbst, was es trägt.
pub(crate) async fn regel_festlegen(zustand: &Zustand) {
    let mut e = zustand.einstellungen.lock().await;
    if matches!(e.inhalte_regel.as_str(), "alles" | "ausgewaehlt") {
        return;
    }
    let schreibtisch = cfg!(not(any(target_os = "android", target_os = "ios")));
    e.inhalte_regel = if schreibtisch || zustand.inhalte.belegt() > 0 {
        "alles".into()
    } else {
        "ausgewaehlt".into()
    };
    let _ = e.schreiben(&zustand.einstellungspfad());
}

/// Ein Behälter, den dieses Gerät gerade angelegt hat, soll hier auch sichtbar
/// bleiben. Liegt er in einem gewählten, gilt er ohnehin als gewählt.
pub(crate) async fn neuen_behaelter_waehlen(zustand: &Zustand, uuid: &str, eltern: Option<&str>) {
    let speicher = zustand.speicher.lock().await;
    let mut e = zustand.einstellungen.lock().await;
    let schon_sichtbar = match sichtbare_bereiche(&e, &speicher) {
        None => true,
        Some(b) => eltern.is_some_and(|el| b.contains(el)),
    };
    if !schon_sichtbar {
        e.behalten.push(uuid.to_string());
        let _ = e.schreiben(&zustand.einstellungspfad());
    }
}

/// Was dieses Gerät zeigt und trägt: `None` heißt alles.
pub(crate) fn sichtbare_bereiche(
    e: &crate::system::einstellungen::Einstellungen,
    speicher: &openany_store::Speicher,
) -> Option<std::collections::BTreeSet<String>> {
    if e.regel() == "alles" {
        return None;
    }
    let mut alle = std::collections::BTreeSet::new();
    for m in e.alles_behalten() {
        alle.extend(speicher.ordner_mit_inhalt(&m).unwrap_or_default());
    }
    Some(alle)
}

/// Die Abdrücke aller Originale in markierten Ordnern (auch Alben) -- ob sie
/// hier liegen oder nicht.
pub(super) async fn fehlend_ausgewaehlt(
    zustand: &Zustand,
    markiert: &[String],
) -> Result<std::collections::BTreeSet<String>, String> {
    let bereiche = behaltene_bereiche(zustand, markiert).await?;
    let speicher = zustand.speicher.lock().await;
    let mut aus = std::collections::BTreeSet::new();
    for d in speicher.lebendige_dateien().map_err(fehler)? {
        if d.eltern.as_deref().is_some_and(|e| bereiche.contains(e)) {
            aus.extend(d.abdruck);
        }
    }
    Ok(aus)
}

/// Die markierten Ordner (auch Alben), aufgefaltet zu allem, was darin liegt.
pub(super) async fn behaltene_bereiche(
    zustand: &Zustand,
    markiert: &[String],
) -> Result<std::collections::BTreeSet<String>, String> {
    let speicher = zustand.speicher.lock().await;
    let mut alle = std::collections::BTreeSet::new();
    for m in markiert {
        alle.extend(speicher.ordner_mit_inhalt(m).map_err(fehler)?);
    }
    Ok(alle)
}

/// Was hier als Inhalt fehlt: (Abdruck, Größe), je Inhalt einmal.
///
/// Originale und Vorschaubilder von dem, was dieses Gerät trägt (`originale`);
/// von Notiz-Anhängen immer die Vorschau.
pub(super) async fn fehlend(
    zustand: &Zustand,
    originale: Originale,
) -> Result<Vec<(String, u64)>, String> {
    const VORSCHAU_GROESSE: u64 = 256 * 1024;
    let behalten = match &originale {
        Originale::Ausgewaehlt(liste) => behaltene_bereiche(zustand, liste).await?,
        _ => Default::default(),
    };
    let nimmt = |bereich: Option<&str>| match &originale {
        Originale::Alle => true,
        Originale::Ausgewaehlt(_) => bereich.is_some_and(|b| behalten.contains(b)),
    };
    let speicher = zustand.speicher.lock().await;
    let mut gesehen = std::collections::BTreeSet::new();
    let mut liste: Vec<(String, u64)> = Vec::new();
    let dateien = speicher.lebendige_dateien().map_err(fehler)?;
    // Vorschaubilder zuerst: Sie sind klein, und ohne sie zeigt das Raster
    // nur Platzhalter.
    for d in &dateien {
        if let Some(v) = d.vorschau.as_ref().filter(|_| nimmt(d.eltern.as_deref())) {
            liste.push((v.clone(), VORSCHAU_GROESSE));
        }
    }

    /*
     * ANHAENGE: DIE VORSCHAU IMMER, das Original nie von hier aus.
     *
     * Ein Bild, das an einer Notiz haengt, kommt drueben NICHT als eigene
     * Datei (Regel 1: jede Datei genau einmal) -- dieses Programm hat also
     * keine Zeile dafuer und faende es in der Schleife oben nicht.
     * Ohne diesen Zusatz kamen 26 Zuordnungen an und kein einziges Bild.
     *
     * Das Original bleibt aussen vor: Im Flusstext steht die Vorschau, und
     * wer den Anhang wirklich oeffnet, holt ihn ueber `von_geraeten_holen`.
     * Sonst zoege eine Notiz mit zwanzig Fotos zwanzig Originale nach.
     */
    for a in speicher.anhaenge_alle().map_err(fehler)? {
        if let Some(v) = a.vorschau {
            liste.push((v, VORSCHAU_GROESSE));
        }
    }
    for d in dateien {
        if let Some(a) = d.abdruck.filter(|_| nimmt(d.eltern.as_deref())) {
            liste.push((a, d.groesse));
        }
    }
    // Ohne Kopie übernommen: Das Original bleibt draußen, auch bei „alles“.
    let aussen = speicher.aussen_alle().map_err(fehler)?;
    Ok(liste
        .into_iter()
        .filter(|(a, _)| {
            !zustand.inhalte.hat(a) && !aussen.contains_key(a) && gesehen.insert(a.clone())
        })
        .collect())
}

/// Nach einem Abgleich: holen, was dieses Gerät nach seiner Regel trägt.
pub async fn fehlende_holen<G: openany_sync::Gegenstelle + ?Sized>(
    zustand: &Zustand,
    gegenstelle: &G,
) -> openany_sync::InhalteBericht {
    let originale = Originale::nach_regel(zustand).await;
    let liste = match fehlend(zustand, originale).await {
        Ok(l) => l,
        Err(e) => {
            return openany_sync::InhalteBericht {
                fehler: vec![e],
                ..Default::default()
            }
        }
    };
    let gesamt = gesamt(zustand);
    openany_sync::fehlende_inhalte_holen(
        &zustand.inhalte,
        gegenstelle,
        &liste,
        || frei(zustand),
        gesamt,
    )
    .await
}

/// Vom Server holen (docs/plan-dateien-e2e.md): Dort liegt alles
/// verschluesselt. Was einen Schluessel hat, kommt und wird hier geoeffnet;
/// ohne Schluessel (der Kopf ging hier nicht auf) laesst es sich nicht lesen.
pub async fn fehlende_vom_server_holen(
    zustand: &Zustand,
    gegenstelle: &crate::abgleich::servergegenstelle::ServerGegenstelle,
) -> openany_sync::InhalteBericht {
    let originale = Originale::nach_regel(zustand).await;
    let liste = match fehlend(zustand, originale).await {
        Ok(l) => l,
        Err(e) => {
            return openany_sync::InhalteBericht {
                fehler: vec![e],
                ..Default::default()
            }
        }
    };
    let mut verschluesselt = Vec::new();
    {
        let speicher = zustand.speicher.lock().await;
        for (a, _) in liste {
            if let Ok(Some(k)) = speicher.inhaltsschluessel(&a) {
                verschluesselt.push(k);
            }
        }
    }
    let mut bericht = openany_sync::InhalteBericht::default();
    for k in verschluesselt {
        // Platz fuer Chiffrat und Klartext zugleich.
        if frei(zustand) < k.groesse.saturating_mul(2) + openany_sync::reserve(gesamt(zustand)) {
            bericht.zu_wenig_platz += 1;
            continue;
        }
        match crate::dateien::dateihinueber::holen(zustand, gegenstelle, &k).await {
            Ok(()) => {
                bericht.geholt += 1;
                let speicher = zustand.speicher.lock().await;
                let _ = speicher.inhalt_dort_merken(gegenstelle.basis_adresse(), &k.abdruck);
            }
            Err(e) => bericht.fehler.push(e),
        }
    }
    bericht
}

/// Was hier liegt und beim Server fehlt -- hinaufbringen.
///
/// **Die Gegenrichtung zu [`fehlende_holen`], und sie sieht anders aus.** Ein
/// Gerät in der Nähe holt sich selbst, was es braucht; beide Seiten laufen
/// gleich. Der Server holt nichts -- er wartet. Was dort fehlt, muss diese
/// Seite hinbringen, und zwar in Stücken über `POST /api/sync/uploads`.
///
/// **Vorschaubilder bleiben hier.** Der Server rechnet sie selbst
/// (`GenerateMediaThumbnail`). Sie hinaufzuschicken wäre doppelte Fracht für
/// ein Bild, das drüben ohnehin neu entsteht.
///
/// **Ein Vermerk erst nach dem Gelingen.** Bricht die Übertragung ab, gilt
/// der Inhalt weiter als fehlend und kommt beim nächsten Lauf wieder. Der
/// Server erkennt die angefangene Übertragung am Abdruck wieder und sagt beim
/// Anmelden, wie weit er ist -- es geht dort weiter, nicht von vorn.
pub async fn fehlende_hinauf(
    zustand: &Zustand,
    gegenstelle: &crate::abgleich::servergegenstelle::ServerGegenstelle,
) -> openany_sync::InhalteBericht {
    use openany_client::OpenanyError;

    let mut bericht = openany_sync::InhalteBericht::default();
    let liste = match hier_und_nicht_dort(zustand, gegenstelle).await {
        Ok(l) => l,
        Err(e) => {
            bericht.fehler.push(e);
            return bericht;
        }
    };

    let buch = gegenstelle.adressbuch();
    for s in liste {
        // Nur verschluesselt (docs/plan-dateien-e2e.md): Klartext nimmt der
        // Server nicht an. Ohne Konto-Schluessel (Geraet wartet
        // auf Freigabe) bleibt es hier, bis er da ist.
        if let (Some(buch), Some(eintrag)) = (buch, s.eintrag.clone()) {
            let hinauf = eintrag.clone();
            let h = crate::dateien::dateihinueber::Hinauf {
                art: &s.art,
                uuid: &s.uuid,
                abdruck: &s.abdruck,
                eintrag,
                vorschau: s.vorschau.as_deref(),
                schluessel: s.schluessel.clone(),
            };
            match crate::dateien::dateihinueber::hochladen(zustand, gegenstelle, buch, h).await {
                Ok(schluessel) => {
                    bericht.geholt += 1;
                    let speicher = zustand.speicher.lock().await;
                    for k in &schluessel {
                        if let Err(e) = speicher.inhaltsschluessel_merken(k) {
                            bericht.fehler.push(e.to_string());
                        }
                    }
                    if let Err(e) =
                        speicher.inhalt_dort_merken(gegenstelle.basis_adresse(), &s.abdruck)
                    {
                        bericht.fehler.push(e.to_string());
                    }
                    if let Err(e) =
                        speicher.sache_dort_merken(gegenstelle.basis_adresse(), &s.uuid, &s.abdruck)
                    {
                        bericht.fehler.push(e.to_string());
                    }
                    if let Err(e) = openany_sync::datei_liegt_dort(
                        &speicher,
                        gegenstelle.basis_adresse(),
                        &hinauf,
                    ) {
                        bericht.fehler.push(e.to_string());
                    }
                }
                Err(e @ OpenanyError::KeinPlatz(_)) => {
                    bericht.kontingent_voll = true;
                    bericht.fehler.push(e.to_string());
                    break;
                }
                // Kein Fehler, den bei jedem Lauf jemand sehen muss: Sobald die
                // Quelle wieder da ist, geht es hinauf.
                Err(OpenanyError::Unlesbar(e))
                    if e == crate::dateien::dateihinueber::NICHT_HIER => {}
                Err(e) => bericht.fehler.push(e.to_string()),
            }
            continue;
        }
    }

    bericht
}

/// Ein Inhalt, der hinaufgebracht werden will -- alles, was das Anmelden
/// einer Übertragung braucht.
pub(super) struct Hinauf {
    abdruck: String,
    /// `file_node` oder `media`.
    art: String,
    uuid: String,
    /// Der Ordner oder das Album, in dem die Sache liegt.
    behaelter: Option<String>,
    /// Der Eintrag, aus dem der Kopf wird ...
    eintrag: Option<openany_client::Eintrag>,
    /// ... die Vorschau eines Bilds (Klartext-Abdruck) ...
    vorschau: Option<String>,
    /// ... und der Schluessel, falls der Inhalt schon einen hat.
    schluessel: Option<openany_store::Inhaltsschluessel>,
}

/// Inhalte, die hier vollständig liegen und drüben noch fehlen.
pub(super) async fn hier_und_nicht_dort(
    zustand: &Zustand,
    gegenstelle: &crate::abgleich::servergegenstelle::ServerGegenstelle,
) -> Result<Vec<Hinauf>, String> {
    let speicher = zustand.speicher.lock().await;
    let mut liste = Vec::new();
    let verschluesselt = gegenstelle.adressbuch().is_some();
    let eintrag = |art: &openany_client::Art,
                   uuid: &str|
     -> Result<Option<openany_client::Eintrag>, String> {
        if !verschluesselt {
            return Ok(None);
        }
        openany_sync::sache_als_eintrag(&speicher, art, uuid).map_err(fehler)
    };

    // Ohne Kopie übernommen: Das Original liegt außen und kommt von dort --
    // auf Wunsch nur ohne gemessene Verbindung (WLAN).
    let aussen = speicher.aussen_alle().map_err(fehler)?;
    let gemessen = crate::dateien::medien::gemessen();
    let erreichbar = |a: &String| {
        zustand.inhalte.hat(a) || aussen.get(a).is_some_and(|x| !(x.nur_wlan && gemessen))
    };
    for d in speicher.lebendige_dateien().map_err(fehler)? {
        if let Some(a) = d.abdruck.filter(erreichbar) {
            liste.push(Hinauf {
                eintrag: eintrag(&openany_client::Art::Datei, &d.uuid)?,
                schluessel: speicher.inhaltsschluessel(&a).map_err(fehler)?,
                vorschau: d.vorschau,
                abdruck: a,
                art: "file_node".into(),
                behaelter: d.eltern,
                uuid: d.uuid,
            });
        }
    }

    // Nur verschluesselt: ohne Konto-Schluessel geht nichts hinauf.
    //
    // JE SACHE: Verschluesselt haengen die Bytes drueben an genau einer uuid.
    // Ein Bild mit demselben Inhalt wie ein anderes (eine Kopie, ein schon
    // geloeschtes) gaelte nach Abdruck als „liegt dort" und kaeme nie hinauf.
    // Massgeblich ist, was fuer DIESE uuid vermerkt ist -- und ohne
    // Schluessel war der Inhalt noch nie oben.
    if !verschluesselt {
        return Ok(Vec::new());
    }
    let dort = speicher
        .sachen_dort(gegenstelle.basis_adresse())
        .map_err(fehler)?;
    let gewuenscht =
        crate::dateien::aufserver::Gewuenscht::lesen(&speicher, gegenstelle.dateifreigaben())
            .map_err(fehler)?;
    Ok(liste
        .into_iter()
        .filter(|h| gewuenscht.soll(&h.uuid, h.behaelter.as_deref()))
        .filter(|h| h.schluessel.is_none() || dort.get(&h.uuid) != Some(&h.abdruck))
        .collect())
}

/// Die gepaarten Geräte als Gegenstellen -- die gerade in der Nähe sind zuerst.
pub(crate) async fn gegenstellen(zustand: &Zustand) -> Vec<openany_nahbereich::NahGegenstelle> {
    let Ok(ident) = crate::nah::nahbefehle::ident_laden(zustand).await else {
        return Vec::new();
    };
    let mut liste = Vec::new();
    for (fp, name) in zustand.gastgeber.gepaarte() {
        // Auch kurz nach dem Start, wenn noch niemand gefunden wurde: dann
        // wird gesucht und kurz gewartet (`adresse_zum_abgleichen`).
        if let Ok(adresse) = crate::nah::nahbefehle::adresse_zum_abgleichen(zustand, &fp).await {
            if let Ok(g) = openany_nahbereich::NahGegenstelle::neu(
                &ident,
                &adresse,
                openany_nahbereich::DIENST_PORT,
                &fp,
                &name,
            ) {
                liste.push(g);
            }
        }
    }
    liste
}

/// Alle, die einen Inhalt haben könnten: Geräte in der Nähe UND der Server.
///
/// **DIE REIHENFOLGE IST DIE AUSSAGE.** Ein Gerät im selben WLAN antwortet
/// schneller und kostet kein Mobilfunkvolumen; der Server ist der Rückfall,
/// der immer da ist. Deshalb Nachbarn zuerst.
///
/// OFFEN UND BEWUSST NICHT GEBAUT: nachfragen, bevor über Mobilfunk etwas
/// Großes geholt wird. Im WLAN wäre die Frage nur im Weg; unterwegs wäre sie
/// nötig. Solange es die Unterscheidung nicht gibt, holt dieses Programm
/// wortlos.
pub(super) async fn alle_gegenstellen(
    zustand: &Arc<Zustand>,
) -> Vec<Box<dyn openany_sync::Gegenstelle>> {
    let mut liste: Vec<Box<dyn openany_sync::Gegenstelle>> = gegenstellen(zustand)
        .await
        .into_iter()
        .map(|g| Box::new(g) as Box<dyn openany_sync::Gegenstelle>)
        .collect();

    if let Some(server) = crate::abgleich::serverabgleich::server_gegenstelle(zustand).await {
        liste.push(Box::new(server));
    }

    liste
}

/// Den Inhalt einer Datei von einem gepaarten Gerät holen -- beim Öffnen,
/// wenn er hier fehlt („bei Bedarf").
#[tauri::command]
pub async fn datei_holen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<(), String> {
    let d = {
        let speicher = zustand.speicher.lock().await;
        lebendig(&speicher, &id)?
    };
    let abdruck = d.abdruck.ok_or("A folder has no content.")?;
    von_geraeten_holen(&zustand, &abdruck, d.groesse).await
}

/// Einen Inhalt von irgendeinem erreichbaren gepaarten Gerät holen, das ihn hat.
pub async fn von_geraeten_holen(
    zustand: &Arc<Zustand>,
    abdruck: &str,
    groesse: u64,
) -> Result<(), String> {
    if zustand.inhalte.hat(abdruck) {
        return Ok(());
    }
    // Ohne Kopie übernommen: aus der Quelle auf diesem Gerät, ohne Netz.
    if let Ok(Some(p)) = crate::dateien::medien::aussen_zwischenkopie(zustand, abdruck).await {
        if zustand.inhalte.uebernehmen(&p).is_ok() {
            return Ok(());
        }
        let _ = std::fs::remove_file(&p);
    }
    if frei(zustand) < groesse.saturating_add(openany_sync::reserve(gesamt(zustand))) {
        return Err(
            "Not enough storage on this device. You can free up space under Settings → Storage."
                .into(),
        );
    }

    let gegenueber = alle_gegenstellen(zustand).await;
    if gegenueber.is_empty() {
        return Err("The content is on another device, and none is reachable right now.".into());
    }
    let gesucht = [abdruck.to_string()];
    let mut letzter = String::new();
    for g in &gegenueber {
        match g.inhalte_da(&gesucht).await {
            Ok(da) if da.iter().any(|a| a == abdruck) => {}
            Ok(_) => continue,
            Err(e) => {
                letzter = format!("{}: {e}", g.name());
                continue;
            }
        }
        match openany_sync::inhalt_holen(&zustand.inhalte, &**g, abdruck, groesse).await {
            Ok(()) => return Ok(()),
            Err(e) => letzter = format!("{}: {e}", g.name()),
        }
    }
    Err(if letzter.is_empty() {
        "No reachable device has this content.".into()
    } else {
        letzter
    })
}

#[derive(Serialize)]
pub struct SpeicherLage {
    verbunden: bool,
    /// Was die Inhalte hier belegen.
    belegt: u64,
    frei: u64,
    gesamt: u64,
    reserve: u64,
    /// `alles`, `ausgewaehlt` oder `bei_bedarf`.
    regel: &'static str,
    /// Inhalte, die hier (noch) fehlen.
    fehlend: usize,
    fehlend_bytes: u64,
    /// Die markierten Ordner und Alben.
    behalten: Vec<Behalten>,
}

#[derive(Serialize)]
pub struct Behalten {
    id: String,
    name: String,
    /// `ordner` oder `album`.
    art: &'static str,
}

#[tauri::command]
pub async fn speicher_lage(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<SpeicherLage, String> {
    let liste = fehlend(&zustand, Originale::Alle).await?;
    let gesamt = gesamt(&zustand);
    let (regel, markiert, verbunden) = {
        let e = zustand.einstellungen.lock().await;
        (e.regel(), e.behalten.clone(), e.verbunden())
    };
    let behalten = {
        let speicher = zustand.speicher.lock().await;
        markiert
            .into_iter()
            .filter_map(|id| {
                let d = speicher.datei(&id).ok().flatten()?;
                Some(Behalten {
                    art: if d.zone == crate::dateien::galeriebefehle::GALERIE {
                        "album"
                    } else {
                        "ordner"
                    },
                    id,
                    name: d.name,
                })
            })
            .collect()
    };
    Ok(SpeicherLage {
        belegt: zustand.inhalte.belegt(),
        frei: frei(&zustand),
        gesamt,
        reserve: openany_sync::reserve(gesamt),
        verbunden,
        regel,
        behalten,
        fehlend: liste.len(),
        fehlend_bytes: liste.iter().map(|(_, g)| g).sum(),
    })
}

#[tauri::command]
pub async fn speicher_regel_setzen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    regel: String,
) -> Result<(), String> {
    let mut e = zustand.einstellungen.lock().await;
    e.inhalte_regel = match regel.as_str() {
        "alles" => regel,
        _ => "ausgewaehlt".into(),
    };
    e.schreiben(&zustand.einstellungspfad()).map_err(fehler)?;
    drop(e);
    nachholen_im_hintergrund(zustand.inner().clone());
    Ok(())
}

/// Einen Ordner oder ein Album auf diesem Gerät behalten (oder nicht mehr).
#[tauri::command]
pub async fn behalten_setzen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
    an: bool,
) -> Result<(), String> {
    let mut e = zustand.einstellungen.lock().await;
    e.behalten.retain(|b| *b != id);
    if an {
        e.behalten.push(id);
    }
    e.schreiben(&zustand.einstellungspfad()).map_err(fehler)?;
    drop(e);
    if an {
        nachholen_im_hintergrund(zustand.inner().clone());
    }
    Ok(())
}

/// Nach einer neuen Markierung oder Regel: von jedem erreichbaren Gerät holen,
/// was jetzt fehlt -- im Hintergrund, die Oberfläche wartet nicht darauf.
pub(crate) fn nachholen_im_hintergrund(zustand: Arc<Zustand>) {
    tauri::async_runtime::spawn(async move {
        for g in alle_gegenstellen(&zustand).await {
            let _ = fehlende_holen(&zustand, &*g).await;
        }
    });
}

#[derive(Serialize)]
pub struct Freigegeben {
    entfernt: usize,
    bytes: u64,
    /// Liegen nur hier -- bleiben.
    einzig_hier: usize,
}

/// Platz freigeben: Inhalte löschen, die ein erreichbares gepaartes Gerät
/// nachweislich hat. NIE die letzte Kopie -- was kein anderes Gerät bestätigt,
/// bleibt.
#[tauri::command]
pub async fn platz_freigeben(
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Freigegeben, String> {
    let hier: Vec<(String, u64)> = {
        let speicher = zustand.speicher.lock().await;
        let mut gesehen = std::collections::BTreeSet::new();
        speicher
            .lebendige_dateien()
            .map_err(fehler)?
            .into_iter()
            .filter_map(|d| Some((d.abdruck?, d.groesse)))
            .filter(|(a, _)| zustand.inhalte.hat(a) && gesehen.insert(a.clone()))
            .collect()
    };
    // Was ausdrücklich behalten werden soll, bleibt -- auch wenn es woanders
    // liegt. Dazu die eigenen Freigaben in Projekten.
    let markiert = zustand.einstellungen.lock().await.alles_behalten();
    let geschuetzt: std::collections::BTreeSet<String> =
        fehlend_ausgewaehlt(&zustand, &markiert).await?;
    let hier: Vec<(String, u64)> = hier
        .into_iter()
        .filter(|(a, _)| !geschuetzt.contains(a))
        .collect();
    let abdruecke: Vec<String> = hier.iter().map(|(a, _)| a.clone()).collect();

    let mut woanders = std::collections::BTreeSet::new();
    for g in alle_gegenstellen(&zustand).await {
        for teil in abdruecke.chunks(500) {
            if let Ok(da) = g.inhalte_da(teil).await {
                woanders.extend(da);
            }
        }
    }
    if woanders.is_empty() && !hier.is_empty() {
        return Err(
            "No paired device is reachable -- nothing is deleted without confirmation.".into(),
        );
    }

    let mut frei = Freigegeben {
        entfernt: 0,
        bytes: 0,
        einzig_hier: 0,
    };
    for (abdruck, groesse) in hier {
        if woanders.contains(&abdruck) {
            zustand.inhalte.entfernen(&abdruck).map_err(fehler)?;
            frei.entfernt += 1;
            frei.bytes += groesse;
        } else {
            frei.einzig_hier += 1;
        }
    }
    Ok(frei)
}
