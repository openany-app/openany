//! Gibt es eine neue Version? Und wenn ja: ein Hinweis in den Nachrichten.
//!
//! DIE FRAGE GEHT OHNE KONTO. Auf dem Schreibtisch fragt der Updater im
//! oeffentlichen Repo (aktualisierung.rs), unter Android fragt die App
//! openany.de (`/api/downloads`, der Server holt die Liste bei GitHub) -- so
//! spricht sie weiter nur mit openany.de. Unter iOS gibt es noch keine
//! Veroeffentlichung, also nichts.
//!
//! DER HINWEIS LIEGT NUR AUF DIESEM GERAET (`hinweise.json` im App-Ordner):
//! Er entsteht, sobald eine neuere Version gefunden wird, je Version einmal
//! -- auch wenn man ihn loescht, kommt er fuer dieselbe Version nicht
//! wieder. Er geht in keinen Abgleich; jedes Geraet hat seine eigene
//! Version. Den Text setzt die Oberflaeche in ihrer Sprache ein
//! (`app.hinweise.*`), hier steht nur, was geschah.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::{jetzt, Zustand};

/// Was die Einstellungen zeigen: die neue Version und was der Knopf tut.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct NeueVersion {
    pub version: String,
    /// `installieren` (Schreibtisch, aktualisierung.rs) oder `herunterladen`
    /// (Android: `url` im Browser oeffnen).
    pub aktion: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Hinweis {
    pub id: String,
    /// Heute nur `neue_version`.
    pub art: String,
    pub version: String,
    pub created_at: String,
    pub read_at: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct Ablage {
    hinweise: Vec<Hinweis>,
    /// Versionen, zu denen schon ein Hinweis entstand -- damit ein
    /// geloeschter nicht wiederkommt.
    gemeldet: Vec<String>,
}

/// Lesen und Schreiben der Datei nacheinander.
static SPERRE: Mutex<()> = Mutex::new(());

fn pfad(ordner: &Path) -> PathBuf {
    ordner.join("hinweise.json")
}

fn lesen(ordner: &Path) -> Ablage {
    std::fs::read(pfad(ordner))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn schreiben(ordner: &Path, ablage: &Ablage) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(ablage).map_err(|e| e.to_string())?;
    let ziel = pfad(ordner);
    let zwischen = ziel.with_extension("json.neu");
    std::fs::write(&zwischen, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&zwischen, &ziel).map_err(|e| e.to_string())
}

fn aendern<T>(ordner: &Path, f: impl FnOnce(&mut Ablage) -> T) -> Result<T, String> {
    let _sperre = SPERRE.lock().unwrap_or_else(|e| e.into_inner());
    let mut ablage = lesen(ordner);
    let ergebnis = f(&mut ablage);
    schreiben(ordner, &ablage)?;
    Ok(ergebnis)
}

/// Einen Hinweis zu `version` anlegen, wenn es noch keinen gab. `true`, wenn
/// er eben entstand.
pub(crate) fn merken(ordner: &Path, version: &str, jetzt: &str) -> Result<bool, String> {
    {
        let _sperre = SPERRE.lock().unwrap_or_else(|e| e.into_inner());
        if lesen(ordner).gemeldet.iter().any(|v| v == version) {
            return Ok(false);
        }
    }
    aendern(ordner, |a| {
        if a.gemeldet.iter().any(|v| v == version) {
            return false;
        }
        a.gemeldet.push(version.to_string());
        a.hinweise.push(Hinweis {
            id: format!("neue-version-{version}"),
            art: "neue_version".into(),
            version: version.to_string(),
            created_at: jetzt.to_string(),
            read_at: None,
        });
        true
    })
}

/// Wie viele Hinweise noch niemand gelesen hat -- fuer den Zaehler.
pub(crate) fn ungelesen(ordner: &Path) -> usize {
    let _sperre = SPERRE.lock().unwrap_or_else(|e| e.into_inner());
    lesen(ordner)
        .hinweise
        .iter()
        .filter(|h| h.read_at.is_none())
        .count()
}

/* ── Suchen ────────────────────────────────────────────────────────────── */

/// Die Version, die openany.de fuer Android nennt, samt APK.
#[cfg(target_os = "android")]
async fn android_neueste() -> Option<(String, Option<String>)> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .ok()?;
    let antwort = http
        .get(format!(
            "{}/api/downloads",
            crate::system::einstellungen::OPENANY
        ))
        .header("Accept", "application/json")
        .send()
        .await
        .ok()?;
    if !antwort.status().is_success() {
        return None;
    }
    let koerper: serde_json::Value = antwort.json().await.ok()?;
    let android = koerper.get("systeme")?.get("android")?;
    let version = android.get("version")?.as_str()?.to_string();
    let apk = android
        .get("dateien")
        .and_then(|d| d.get("apk"))
        .and_then(|a| a.as_str())
        .map(str::to_string);
    Some((version, apk))
}

/// Ob es eine neuere Version gibt als die laufende.
pub(crate) async fn suchen(app: &tauri::AppHandle) -> Option<NeueVersion> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        crate::system::aktualisierung::neue_version(app)
            .await
            .map(|version| NeueVersion {
                version,
                aktion: "installieren",
                url: None,
            })
    }
    #[cfg(target_os = "android")]
    {
        let laufend = app.package_info().version.to_string();
        let (version, apk) = android_neueste().await?;
        openany_client::zu_alt(&laufend, &version).then(|| NeueVersion {
            version,
            aktion: "herunterladen",
            url: Some(apk.unwrap_or_else(|| {
                format!("{}/#downloads", crate::system::einstellungen::OPENANY)
            })),
        })
    }
    #[cfg(target_os = "ios")]
    {
        let _ = app;
        None
    }
}

/// Suchen und, wenn neu, den Hinweis anlegen und die Seite wecken.
async fn suchen_und_merken(app: &tauri::AppHandle, zustand: &Zustand) -> Option<NeueVersion> {
    let neu = suchen(app).await?;
    if merken(&zustand.ordner, &neu.version, &jetzt()).unwrap_or(false) {
        crate::nachrichten::nachrichtenbefehle::melden(app);
        // Einmal kurz ansagen (App.vue, Toast).
        use tauri::Manager;
        if let Some(fenster) = app.get_webview_window("main") {
            let version = serde_json::to_string(&neu.version).unwrap_or_default();
            let _ = fenster.eval(format!(
                "window.dispatchEvent(new CustomEvent('openany-aktualisierung', {{ detail: {version} }}))"
            ));
        }
    }
    Some(neu)
}

/// Beim Start, leise und spaet, danach einmal am Tag.
pub(crate) fn beim_start(app: tauri::AppHandle, zustand: Arc<Zustand>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
        loop {
            suchen_und_merken(&app, &zustand).await;
            tokio::time::sleep(std::time::Duration::from_secs(24 * 60 * 60)).await;
        }
    });
}

/* ── Befehle ───────────────────────────────────────────────────────────── */

/// Fuer die Kachel oben in den Einstellungen: `None`, wenn nichts Neues da
/// ist (oder sich nicht fragen liess).
#[tauri::command]
pub async fn neue_version(
    app: tauri::AppHandle,
    zustand: tauri::State<'_, Arc<Zustand>>,
) -> Result<Option<NeueVersion>, String> {
    Ok(suchen_und_merken(&app, &zustand).await)
}

#[tauri::command]
pub async fn app_hinweise(zustand: tauri::State<'_, Arc<Zustand>>) -> Result<Vec<Hinweis>, String> {
    let _sperre = SPERRE.lock().unwrap_or_else(|e| e.into_inner());
    let mut liste = lesen(&zustand.ordner).hinweise;
    liste.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(liste)
}

#[tauri::command]
pub async fn app_hinweis_gelesen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<(), String> {
    let wann = jetzt();
    aendern(&zustand.ordner, |a| {
        for h in a.hinweise.iter_mut().filter(|h| h.id == id) {
            h.read_at.get_or_insert_with(|| wann.clone());
        }
    })
}

#[tauri::command]
pub async fn app_hinweis_loeschen(
    zustand: tauri::State<'_, Arc<Zustand>>,
    id: String,
) -> Result<(), String> {
    aendern(&zustand.ordner, |a| a.hinweise.retain(|h| h.id != id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn je_version_ein_hinweis_auch_nach_dem_loeschen() {
        let ordner = tempfile::tempdir().unwrap();
        let o = ordner.path();
        assert!(merken(o, "1.3.0", "2026-12-03T10:00:00Z").unwrap());
        assert!(!merken(o, "1.3.0", "2026-12-03T11:00:00Z").unwrap());
        assert_eq!(ungelesen(o), 1);

        aendern(o, |a| a.hinweise.clear()).unwrap();
        assert!(!merken(o, "1.3.0", "2026-12-04T10:00:00Z").unwrap());
        assert_eq!(ungelesen(o), 0);

        assert!(merken(o, "1.3.1", "2026-12-05T10:00:00Z").unwrap());
        assert_eq!(lesen(o).hinweise.len(), 1);
    }
}
