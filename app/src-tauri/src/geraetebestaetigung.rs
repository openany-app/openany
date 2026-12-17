//! GERÄT BESTÄTIGEN (docs/plan-koppeln.md, K3): Fingerabdruck, Gesicht oder
//! Gerätecode, bevor etwas Weitreichendes geschieht.
//!
//! Ein Baustein, kein Teil des Koppelns: Jede Stelle, die vorher fragen
//! will, ruft [`bestaetigen`] mit ihren eigenen Worten -- heute das Koppeln
//! auf beiden Wegen, später vielleicht das Öffnen eines Postfachs. Es
//! bestätigt nur, dass hier jemand das Gerät entsperren kann; ein zweiter
//! Faktor bei einem Dienst (Mailserver, Matrix) ist das nicht.
//!
//! - Android, iOS, macOS: `tauri-plugin-biometric`, mit dem Gerätecode als
//!   Ausweg (Android PIN oder Muster, Apple das Kennwort).
//! - Windows: Windows Hello über das Fenster der App.
//! - Linux: keine Abfrage -- dafür gibt es keinen gemeinsamen Weg.
//!
//! IN DEN BEFEHLEN, NICHT IN DER OBERFLÄCHE: Wer die Oberfläche umgeht,
//! umgeht die Abfrage nicht. Die Oberfläche liefert nur die Worte.
//!
//! OHNE SPERRE GEHT ES TROTZDEM ([`Ergebnis::OhneSperre`]): Ein Gerät ohne
//! Displaysperre (oder ohne Windows Hello) hat nichts abzufragen, und wer es
//! in der Hand hat, kommt ohnehin an alles. Es zu sperren hieße nur, dass es
//! nie koppeln kann -- die Oberfläche sagt stattdessen, dass eine Sperre
//! fehlt.

use serde::{Deserialize, Serialize};

/// Abgebrochen, gescheitert oder zu oft falsch: Dann geschieht nichts.
pub const NICHT_BESTAETIGT: &str = "grund:nicht_bestaetigt";

/// Die Worte der Abfrage, übersetzt von der Oberfläche.
#[derive(Debug, Clone, Deserialize)]
pub struct Abfrage {
    pub titel: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ergebnis {
    Bestaetigt,
    /// Das Gerät hat keine Sperre, also gab es nichts zu fragen.
    OhneSperre,
    /// Auf diesem System wird nicht gefragt (Linux).
    #[cfg_attr(
        any(
            target_os = "android",
            target_os = "ios",
            target_os = "macos",
            target_os = "windows"
        ),
        allow(dead_code)
    )]
    NichtGefragt,
}

/// Fragt und wartet auf die Antwort. Ein `Err` heißt: nicht weitermachen.
pub async fn bestaetigen(app: &tauri::AppHandle, abfrage: &Abfrage) -> Result<Ergebnis, String> {
    let app = app.clone();
    let abfrage = abfrage.clone();
    // Alle Wege blockieren, bis die Antwort da ist: nicht im Faden der
    // Laufzeit -- und nie im Hauptfaden, der zeichnet die Abfrage.
    tauri::async_runtime::spawn_blocking(move || system::fragen(&app, &abfrage))
        .await
        .map_err(|_| NICHT_BESTAETIGT.to_string())?
}

/// Die Fehlerkennungen des Plugins sind auf allen drei Systemen dieselben.
/// Nur „keine Sperre eingerichtet“ lässt weitermachen.
#[cfg_attr(
    not(any(target_os = "android", target_os = "ios", target_os = "macos")),
    allow(dead_code)
)]
fn einordnen(code: Option<&str>) -> Result<Ergebnis, String> {
    match code {
        Some("passcodeNotSet") => Ok(Ergebnis::OhneSperre),
        _ => Err(NICHT_BESTAETIGT.into()),
    }
}

#[cfg(any(target_os = "android", target_os = "ios", target_os = "macos"))]
mod system {
    use super::{einordnen, Abfrage, Ergebnis};
    use tauri_plugin_biometric::{AuthOptions, BiometricExt};

    pub fn fragen(app: &tauri::AppHandle, abfrage: &Abfrage) -> Result<Ergebnis, String> {
        let optionen = AuthOptions {
            allow_device_credential: true,
            // Der Titel erscheint nur auf Android; Apple zeigt den Text.
            title: Some(abfrage.titel.clone()),
            ..Default::default()
        };
        match app.biometric().authenticate(abfrage.text.clone(), optionen) {
            Ok(()) => Ok(Ergebnis::Bestaetigt),
            Err(e) => {
                eprintln!("Gerät bestätigen: {e}");
                einordnen(code(&e).as_deref())
            }
        }
    }

    #[cfg(mobile)]
    fn code(e: &tauri_plugin_biometric::Error) -> Option<String> {
        use tauri::plugin::mobile::PluginInvokeError;
        match e {
            tauri_plugin_biometric::Error::PluginInvoke(PluginInvokeError::InvokeRejected(r)) => {
                r.code.clone()
            }
            _ => None,
        }
    }

    #[cfg(desktop)]
    fn code(e: &tauri_plugin_biometric::Error) -> Option<String> {
        use tauri_plugin_biometric::Error;
        match e {
            Error::AuthenticationFailed { code, .. } | Error::Unavailable { code, .. } => {
                code.clone()
            }
            _ => None,
        }
    }
}

/// WINDOWS HELLO über das Fenster der App: Die Abfrage ohne Fenster kann
/// hinter der App aufgehen, und dann wartet man auf nichts.
#[cfg(target_os = "windows")]
mod system {
    use super::{Abfrage, Ergebnis, NICHT_BESTAETIGT};
    use tauri::Manager;
    use windows::core::{factory, HSTRING};
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult as Antwort, UserConsentVerifier,
        UserConsentVerifierAvailability as Lage,
    };
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
    use windows_future::IAsyncOperation;

    pub fn fragen(app: &tauri::AppHandle, abfrage: &Abfrage) -> Result<Ergebnis, String> {
        let gescheitert = |e: windows::core::Error| {
            eprintln!("Gerät bestätigen: {e}");
            NICHT_BESTAETIGT.to_string()
        };
        let lage = UserConsentVerifier::CheckAvailabilityAsync()
            .and_then(|f| f.join())
            .map_err(gescheitert)?;
        if [
            Lage::DeviceNotPresent,
            Lage::NotConfiguredForUser,
            Lage::DisabledByPolicy,
        ]
        .contains(&lage)
        {
            return Ok(Ergebnis::OhneSperre);
        }
        // Windows Hello hat keinen eigenen Titel -- er steht über dem Text.
        let text = HSTRING::from(format!("{}\n{}", abfrage.titel, abfrage.text));
        let fenster = app
            .get_webview_window("main")
            .and_then(|w| w.hwnd().ok())
            .map(|h| HWND(h.0));
        let antwort = match fenster {
            Some(hwnd) => factory::<UserConsentVerifier, IUserConsentVerifierInterop>()
                .and_then(|i| unsafe {
                    i.RequestVerificationForWindowAsync::<IAsyncOperation<Antwort>>(hwnd, &text)
                })
                .and_then(|f| f.join()),
            None => UserConsentVerifier::RequestVerificationAsync(&text).and_then(|f| f.join()),
        }
        .map_err(gescheitert)?;
        match antwort {
            Antwort::Verified => Ok(Ergebnis::Bestaetigt),
            Antwort::DeviceNotPresent
            | Antwort::NotConfiguredForUser
            | Antwort::DisabledByPolicy => Ok(Ergebnis::OhneSperre),
            _ => Err(NICHT_BESTAETIGT.into()),
        }
    }
}

#[cfg(not(any(
    target_os = "android",
    target_os = "ios",
    target_os = "macos",
    target_os = "windows"
)))]
mod system {
    use super::{Abfrage, Ergebnis};

    pub fn fragen(_app: &tauri::AppHandle, _abfrage: &Abfrage) -> Result<Ergebnis, String> {
        Ok(Ergebnis::NichtGefragt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_eine_fehlende_sperre_laesst_weitermachen() {
        assert_eq!(einordnen(Some("passcodeNotSet")), Ok(Ergebnis::OhneSperre));
        for code in [
            "userCancel",
            "systemCancel",
            "biometryLockout",
            "authenticationFailed",
        ] {
            assert_eq!(einordnen(Some(code)), Err(NICHT_BESTAETIGT.to_string()));
        }
        assert_eq!(einordnen(None), Err(NICHT_BESTAETIGT.to_string()));
    }

    #[test]
    fn das_ergebnis_heisst_in_der_oberflaeche_wie_im_code() {
        assert_eq!(
            serde_json::to_value(Ergebnis::OhneSperre).unwrap(),
            serde_json::json!("ohne_sperre")
        );
    }
}
