//! Dateien aus der App hinaus legen und von außen wählen -- auf dem
//! Schreibtisch über die Dialoge des Systems (docs/plan-desktop.md, 1b).
//!
//! Unter Android tut das `MainActivity.kt` (`openanyAblage`); diese Befehle
//! gibt es dort zwar, sie lehnen aber ab. Unter iOS gehen sie ohne Dialog in
//! den Ordner der App (`dokumente`).
//!
//! **Den Pfad wählt der Mensch, nicht die Seite.** Der Dialog öffnet sich
//! HIER, in Rust. Ein Befehl „schreib diese Bytes nach X" wäre eine Tür, durch
//! die eine fremde Zeile im Webview jede Datei des Nutzers überschreiben
//! könnte.

use std::path::PathBuf;

/// iOS hat weder Speichern-Dialog noch „Download"-Ordner. Was hinaus soll,
/// landet im Ordner „Dokumente" der App -- die Dateien-App zeigt ihn als
/// „Auf meinem iPhone › openany" (Info.plist: `UIFileSharingEnabled`). Von
/// dort holt sich das Einspielen auch eine Sicherung.
///
/// Den Namen gibt die Seite, deshalb zählt nur sein letzter Teil: Ein
/// „../" darf nicht aus dem Ordner hinausführen.
#[cfg(target_os = "ios")]
pub(crate) mod dokumente {
    use std::path::{Path, PathBuf};
    use tauri::Manager;

    fn ordner(app: &tauri::AppHandle) -> Result<PathBuf, String> {
        let o = app.path().document_dir().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&o).map_err(|e| e.to_string())?;
        Ok(o)
    }

    /// Ein freier Platz: „Name.pdf", sonst „Name (2).pdf" und so fort.
    fn frei(ordner: &Path, name: &str) -> Result<PathBuf, String> {
        let name = Path::new(name)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.is_empty())
            .ok_or("Invalid file name.")?;
        let ziel = ordner.join(&name);
        if !ziel.exists() {
            return Ok(ziel);
        }
        let p = Path::new(&name);
        let stamm = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let endung = p
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        (2..10_000)
            .map(|i| ordner.join(format!("{stamm} ({i}){endung}")))
            .find(|z| !z.exists())
            .ok_or_else(|| "No free file name.".into())
    }

    /// Wie die Oberfläche den Ort nennt.
    fn anzeige(ziel: &Path) -> String {
        let name = ziel
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        format!("openany/{name}")
    }

    pub(crate) fn schreiben(
        app: &tauri::AppHandle,
        name: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let ziel = frei(&ordner(app)?, name)?;
        std::fs::write(&ziel, bytes).map_err(|e| e.to_string())?;
        Ok(anzeige(&ziel))
    }

    /// Kopieren -- oder verschieben, wenn die Quelle danach fort soll.
    pub(crate) fn ablegen(
        app: &tauri::AppHandle,
        quelle: &Path,
        name: &str,
        verschieben: bool,
    ) -> Result<String, String> {
        let ziel = frei(&ordner(app)?, name)?;
        if !(verschieben && std::fs::rename(quelle, &ziel).is_ok()) {
            std::fs::copy(quelle, &ziel).map_err(|e| e.to_string())?;
            if verschieben {
                let _ = std::fs::remove_file(quelle);
            }
        }
        Ok(anzeige(&ziel))
    }

    /// Die jüngste Sicherung (`*.age`) im Ordner.
    pub(crate) fn juengste_sicherung(app: &tauri::AppHandle) -> Result<Option<PathBuf>, String> {
        let eintraege = std::fs::read_dir(ordner(app)?).map_err(|e| e.to_string())?;
        Ok(eintraege
            .filter_map(Result::ok)
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("age"))
            })
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .max_by_key(|(zeit, _)| *zeit)
            .map(|(_, p)| p))
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn speichern_unter(app: &tauri::AppHandle, name: &str, endung: Option<&str>) -> Option<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    let mut d = app.dialog().file().set_file_name(name);
    if let Some(e) = endung {
        d = d.add_filter(e, &[e]);
    }
    d.blocking_save_file().and_then(|p| p.into_path().ok())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn oeffnen(app: &tauri::AppHandle, endung: &str) -> Option<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .add_filter(endung, &[endung])
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
}

/// Bytes (Base64) unter einem Namen ablegen, den Ort wählt der Mensch.
/// `None`: abgebrochen.
#[tauri::command]
pub async fn aufs_geraet(
    app: tauri::AppHandle,
    name: String,
    daten: String,
) -> Result<Option<String>, String> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(daten.as_bytes())
            .map_err(|e| e.to_string())?;
        tauri::async_runtime::spawn_blocking(move || {
            let Some(ziel) = speichern_unter(&app, &name, None) else {
                return Ok(None);
            };
            std::fs::write(&ziel, bytes).map_err(|e| e.to_string())?;
            Ok(Some(ziel.to_string_lossy().to_string()))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(target_os = "ios")]
    {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(daten.as_bytes())
            .map_err(|e| e.to_string())?;
        dokumente::schreiben(&app, &name, &bytes).map(Some)
    }
    #[cfg(target_os = "android")]
    {
        let _ = (app, name, daten);
        Err("Not available on this platform.".into())
    }
}

/// Eine vorhandene Datei unter ihrem Namen an einen Ort nach Wahl kopieren.
/// `None`: abgebrochen.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub async fn datei_ablegen_mit_dialog(
    app: tauri::AppHandle,
    quelle: PathBuf,
    name: String,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(ziel) = speichern_unter(&app, &name, None) else {
            return Ok(None);
        };
        std::fs::copy(&quelle, &ziel).map_err(|e| e.to_string())?;
        Ok(Some(ziel.to_string_lossy().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Die fertige Sicherung aus dem Arbeitsordner an einen Ort nach Wahl.
/// `None`: abgebrochen (die Datei bleibt dann liegen, bis zum nächsten
/// Anlegen oder Verwerfen).
pub async fn sicherung_ablegen_mit_dialog(
    app: tauri::AppHandle,
    quelle: PathBuf,
) -> Result<Option<String>, String> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        tauri::async_runtime::spawn_blocking(move || {
            let name = quelle
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let Some(ziel) = speichern_unter(&app, &name, Some("age")) else {
                return Ok(None);
            };
            if std::fs::rename(&quelle, &ziel).is_err() {
                std::fs::copy(&quelle, &ziel).map_err(|e| e.to_string())?;
                let _ = std::fs::remove_file(&quelle);
            }
            Ok(Some(ziel.to_string_lossy().to_string()))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(target_os = "ios")]
    {
        let name = quelle
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        dokumente::ablegen(&app, &quelle, &name, true).map(Some)
    }
    #[cfg(target_os = "android")]
    {
        let _ = (app, quelle);
        Err("Not available on this platform.".into())
    }
}

/// Eine Sicherungsdatei wählen. `None`: abgebrochen.
#[tauri::command]
pub async fn sicherung_waehlen(app: tauri::AppHandle) -> Result<Option<String>, String> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        tauri::async_runtime::spawn_blocking(move || {
            Ok(oeffnen(&app, "age").map(|p| p.to_string_lossy().to_string()))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    // Ohne Dialog: die jüngste Sicherung im Ordner der App.
    #[cfg(target_os = "ios")]
    {
        match dokumente::juengste_sicherung(&app)? {
            Some(p) => Ok(Some(p.to_string_lossy().to_string())),
            None => Err("No backup in the openany folder.".into()),
        }
    }
    #[cfg(target_os = "android")]
    {
        let _ = app;
        Err("Not available on this platform.".into())
    }
}
