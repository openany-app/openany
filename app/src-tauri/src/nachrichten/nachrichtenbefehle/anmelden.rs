//! Matrix-Konten anmelden und abmelden.

use super::*;

/// Ein Konto hinzufuegen -- dieses Geraet wird dort ein neues Matrix-Geraet.
///
/// **Jedes Konto bekommt einen frischen Speicherordner.** Ein alter gehoerte
/// zu einem anderen Geraet (oder Konto); seine Schluessel passen nicht zu
/// dem, das gleich entsteht, und das SDK weigerte sich, ihn zu oeffnen.
#[tauri::command]
pub async fn nachrichten_anmelden(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    homeserver: String,
    benutzer: String,
    passwort: String,
) -> Result<NachrichtenLage, String> {
    konto_anmelden(app, zustand.inner(), homeserver, benutzer, passwort).await?;
    Ok(lage_von(&zustand).await)
}

/// Anmelden und den Abgleich starten -- aus der Kachel und für mitgereiste
/// Zugänge ([`wartende_anmelden`]).
pub(super) async fn konto_anmelden(
    app: tauri::AppHandle,
    zustand: &Arc<Zustand>,
    homeserver: String,
    benutzer: String,
    passwort: String,
) -> Result<(), String> {
    let homeserver = homeserver.trim().trim_end_matches('/').to_string();
    let benutzer = benutzer.trim().to_string();
    if homeserver.is_empty() || benutzer.is_empty() || passwort.is_empty() {
        return Err("Please enter homeserver, user name and password.".into());
    }
    let mut liste = sitzungen(zustand);
    if benutzer.starts_with('@') && liste.iter().any(|s| s.mxid.eq_ignore_ascii_case(&benutzer)) {
        return Err(SCHON_VERBUNDEN.into());
    }

    // Das erste Konto in `matrix` (wie bisher), jedes weitere daneben.
    let ordnername = if liste.is_empty() {
        erster_ordner()
    } else {
        format!(
            "matrix-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..12]
        )
    };
    let ordner = zustand.ordner.join(&ordnername);
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).map_err(fehler)?;
    let passphrase = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );

    let geraetename = zustand.einstellungen.lock().await.name();
    let angemeldet = match matrix::anmelden(
        matrix::Anmeldung {
            homeserver: &homeserver,
            benutzer: &benutzer,
            passwort: &passwort,
            geraetename: &geraetename,
        },
        &ordner,
        &passphrase,
    )
    .await
    {
        Ok(a) => a,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&ordner);
            return Err(format!("{e:#}"));
        }
    };

    let sitzung = Sitzung {
        homeserver,
        mxid: angemeldet.mxid.to_string(),
        device_id: angemeldet.device_id.to_string(),
        access_token: angemeldet.access_token,
        passphrase,
        ordner: ordnername,
        passwort: Some(passwort),
        wiederherstellung: None,
    };
    // Mit Kurzname angemeldet und doch schon da: das eben entstandene Geraet
    // wieder abmelden, sonst stuende es beim Homeserver herum.
    if liste.iter().any(|s| s.mxid == sitzung.mxid) {
        if let Ok(c) =
            matrix::wiederaufnehmen(wiederaufnahme(&sitzung), &ordner, &sitzung.passphrase).await
        {
            let _ = matrix::abmelden(&c).await;
        }
        let _ = std::fs::remove_dir_all(&ordner);
        return Err(SCHON_VERBUNDEN.into());
    }
    liste.push(sitzung.clone());
    sitzungen_speichern(zustand, &liste)?;

    starten_eines(app, zustand.clone(), sitzung).await;
    // Laeuft der Wachdienst schon, soll auch dieses neue Konto ihn wecken.
    crate::nachrichten::wachdienst::matrix_nachtragen(zustand).await;
    Ok(())
}

pub(super) const SCHON_VERBUNDEN: &str = "This account is already connected.";

/// Das Programm -- für das Anmelden mitgereister Zugänge, das nach einer
/// Übernahme ohne Fenster-Befehl anläuft. Gesetzt in [`starten`].
pub(super) static APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

/// Warum sich ein mitgereister Zugang zuletzt nicht anmelden ließ.
pub(super) static WARTEND_FEHLER: std::sync::Mutex<std::collections::BTreeMap<String, String>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Nur ein Anmeldegang zugleich -- zwei hätten beim Homeserver zwei Geräte
/// angelegt.
pub(super) static WARTEND_SPERRE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(super) fn wartend_fehler_setzen(mxid: &str, fehler: Option<String>) {
    if let Ok(mut f) = WARTEND_FEHLER.lock() {
        match fehler {
            Some(e) => {
                f.insert(mxid.to_string(), e);
            }
            None => {
                f.remove(mxid);
            }
        }
    }
}

pub(super) fn wartend_entfernen(zustand: &Zustand, mxid: &str) -> Result<(), String> {
    wartend_fehler_setzen(mxid, None);
    ohne_in(&*wartende_ablage(zustand), mxid)
}

/// Einen Zugang aus der Warteliste nehmen; die letzte nimmt den Eintrag im
/// Tresor mit.
pub(super) fn ohne_in(ablage: &dyn Tokenspeicher, mxid: &str) -> Result<(), String> {
    let mut liste = wartende(ablage)?;
    liste.retain(|z| z.mxid != mxid);
    if liste.is_empty() {
        return ablage.vergessen().map_err(fehler);
    }
    ablage
        .schreiben(&serde_json::to_string(&liste).map_err(fehler)?)
        .map_err(fehler)
}

/// Einen mitgereisten Zugang anmelden (docs/plan-geraetepaket.md, K5-4):
/// eigene Sitzung mit dem Passwort, dann -- ist ein
/// Wiederherstellungsschlüssel dabei -- gleich bestätigen. Passt der nicht,
/// bleibt das Konto angemeldet und unbestätigt wie nach einem Anmelden von
/// Hand.
pub(super) async fn zugang_anmelden(
    app: tauri::AppHandle,
    zustand: &Arc<Zustand>,
    z: &Zugang,
    passwort: String,
) -> Result<(), String> {
    match konto_anmelden(app, zustand, z.homeserver.clone(), z.mxid.clone(), passwort).await {
        Ok(()) => {}
        // Inzwischen von Hand verbunden: dann wartet nichts mehr.
        Err(e) if e == SCHON_VERBUNDEN => return wartend_entfernen(zustand, &z.mxid),
        Err(e) => {
            wartend_fehler_setzen(&z.mxid, Some(e.clone()));
            return Err(e);
        }
    }
    wartend_entfernen(zustand, &z.mxid)?;
    if let Some(w) = z
        .wiederherstellung
        .as_deref()
        .filter(|w| !w.trim().is_empty())
    {
        if let Ok(client) = client_fuer(zustand, &z.mxid).await {
            if matrix::bestaetigen(&client, w).await.is_ok() {
                let _ = wiederherstellung_merken(zustand, &z.mxid, w);
            }
        }
    }
    Ok(())
}

/// Alle mitgereisten Zugänge mit Passwort anmelden. Was nicht geht (kein
/// Netz, Passwort geändert), wartet weiter; die Kachel sagt warum.
pub(crate) async fn wartende_anmelden(app: tauri::AppHandle, zustand: Arc<Zustand>) {
    let _sperre = WARTEND_SPERRE.lock().await;
    let Ok(liste) = wartende(&*wartende_ablage(&zustand)) else {
        return;
    };
    for z in liste {
        let Some(passwort) = z.passwort.clone().filter(|p| !p.is_empty()) else {
            continue;
        };
        if let Err(e) = zugang_anmelden(app.clone(), &zustand, &z, passwort).await {
            eprintln!("Matrix-Zugang {} wartet weiter: {e}", z.mxid);
        }
    }
}

/// Nach einer Übernahme (geheimnisse.rs): die neuen Zugänge im Hintergrund
/// anmelden. Vor dem ersten Fenster (kein Programm) tut das [`starten`].
pub(crate) fn wartende_anstossen() {
    let (Some(app), Some(zustand)) = (APP.get().cloned(), crate::GETEILT.get().cloned()) else {
        return;
    };
    tauri::async_runtime::spawn(wartende_anmelden(app, zustand));
}

/// Einen mitgereisten Zugang ohne (passendes) Passwort von Hand anmelden.
#[tauri::command]
pub async fn nachrichten_wartend_anmelden(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
    mxid: String,
    passwort: String,
) -> Result<NachrichtenLage, String> {
    if passwort.is_empty() {
        return Err("Please enter the password.".into());
    }
    let _sperre = WARTEND_SPERRE.lock().await;
    let z = wartende(&*wartende_ablage(&zustand))?
        .into_iter()
        .find(|z| z.mxid == mxid)
        .ok_or("This account is not waiting.")?;
    zugang_anmelden(app, zustand.inner(), &z, passwort).await?;
    Ok(lage_von(&zustand).await)
}

/// Einen mitgereisten Zugang hier nicht anmelden.
#[tauri::command]
pub async fn nachrichten_wartend_verwerfen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mxid: String,
) -> Result<NachrichtenLage, String> {
    let _sperre = WARTEND_SPERRE.lock().await;
    wartend_entfernen(&zustand, &mxid)?;
    Ok(lage_von(&zustand).await)
}

/// Zum Standard-Konto fuer neue Nachrichten machen (nach vorn).
#[tauri::command]
pub async fn nachrichten_standard(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mxid: String,
) -> Result<NachrichtenLage, String> {
    let mut liste = sitzungen(&zustand);
    let i = liste
        .iter()
        .position(|s| s.mxid == mxid)
        .ok_or("This account is not connected.")?;
    let s = liste.remove(i);
    liste.insert(0, s);
    sitzungen_speichern(&zustand, &liste)?;
    Ok(lage_von(&zustand).await)
}

#[derive(Serialize)]
pub struct Getrennt {
    /// Hat der Homeserver das Geraet abgemeldet? Wenn nicht, steht es dort
    /// noch in der Liste -- das soll die Oberflaeche sagen, nicht verschweigen.
    geraet_abgemeldet: bool,
}

/// Ein Konto trennen: Geraet abmelden, Sitzung und Schluessel weg, sein
/// Verlauf weg.
#[tauri::command]
pub async fn nachrichten_abmelden(
    zustand: tauri::State<'_, Arc<Zustand>>,
    mxid: String,
) -> Result<Getrennt, String> {
    abmelden(&zustand, &mxid).await
}

pub(super) async fn abmelden(zustand: &Zustand, mxid: &str) -> Result<Getrennt, String> {
    let s = sitzung(zustand, mxid).ok_or("This account is not connected.")?;
    let lauf = zustand.matrix.lock().await.remove(mxid);
    let geraet_abgemeldet = match lauf {
        Some(l) => {
            l.aufgabe.abort();
            matrix::abmelden(&l.client).await.is_ok()
        }
        // Laeuft keiner (kein Netz beim Start), fuer das Abmelden kurz einen
        // aufnehmen -- sonst bliebe das Geraet beim Homeserver stehen.
        None => match matrix::wiederaufnehmen(
            wiederaufnahme(&s),
            &speicherordner(zustand, &s),
            &s.passphrase,
        )
        .await
        {
            Ok(c) => matrix::abmelden(&c).await.is_ok(),
            Err(_) => false,
        },
    };

    let mut liste = sitzungen(zustand);
    liste.retain(|x| x.mxid != mxid);
    sitzungen_speichern(zustand, &liste)?;
    let _ = std::fs::remove_dir_all(speicherordner(zustand, &s));
    zustand.matrix_fehler.lock().await.remove(mxid);
    zustand
        .speicher
        .lock()
        .await
        .nachrichten_vergessen(mxid)
        .map_err(fehler)?;

    Ok(Getrennt { geraet_abgemeldet })
}
