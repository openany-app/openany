//! Der Gerätename des Systems -- so heißt das Gerät, wenn in openany keiner
//! eingetragen ist (`Einstellungen::name`). Dieselbe Regel auf allen
//! Systemen: erst der eigene Name in openany, dann der des Systems, zuletzt
//! der Ersatzname nach Plattform („Android-Gerät“, „Mac“ …).
//!
//! | System  | woher                                              |
//! |---------|----------------------------------------------------|
//! | Android | Einstellungen → Über das Telefon → Gerätename      |
//! | macOS   | Systemeinstellungen → Allgemein → Info → Name      |
//! | Windows | Einstellungen → System → Info → Gerätename         |
//! | Linux   | der „schöne“ Rechnername, sonst der Hostname       |
//! | iOS     | keiner: Apple nennt ohne Sondererlaubnis nur „iPhone“/„iPad“ |
//!
//! Gelesen einmal je Start: Wer das Gerät im System umbenennt, sieht den
//! neuen Namen beim nächsten Öffnen.

use std::sync::OnceLock;

static GELESEN: OnceLock<String> = OnceLock::new();

/// Der Gerätename des Systems; `None`, wenn es keinen nennt.
pub(crate) fn vom_system() -> Option<String> {
    if let Some(n) = GELESEN.get() {
        return Some(n.clone());
    }
    // Nur einen gefundenen Namen merken: Unter Android ist die Brücke
    // vielleicht erst später angemeldet.
    let n = bereinigt(&lesen()?)?;
    Some(GELESEN.get_or_init(|| n).clone())
}

/// Leeres und Platzhalter des Systems zählen nicht als Name.
fn bereinigt(roh: &str) -> Option<String> {
    let n = roh.trim();
    (!n.is_empty() && !n.eq_ignore_ascii_case("localhost")).then(|| n.to_string())
}

#[cfg(target_os = "android")]
fn lesen() -> Option<String> {
    android::name()
}

#[cfg(target_os = "macos")]
fn lesen() -> Option<String> {
    let aus = std::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()?;
    aus.status
        .success()
        .then(|| String::from_utf8_lossy(&aus.stdout).into_owned())
}

#[cfg(target_os = "windows")]
fn lesen() -> Option<String> {
    std::env::var("COMPUTERNAME").ok()
}

#[cfg(target_os = "linux")]
fn lesen() -> Option<String> {
    let schoen = std::fs::read_to_string("/etc/machine-info")
        .ok()
        .and_then(|t| schoener_name(&t));
    schoen.or_else(|| std::fs::read_to_string("/proc/sys/kernel/hostname").ok())
}

#[cfg(target_os = "ios")]
fn lesen() -> Option<String> {
    None
}

/// `PRETTY_HOSTNAME=…` aus /etc/machine-info (hostnamectl), ohne Anführungszeichen.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn schoener_name(machine_info: &str) -> Option<String> {
    machine_info.lines().find_map(|z| {
        let wert = z.trim().strip_prefix("PRETTY_HOSTNAME=")?;
        Some(wert.trim_matches('"').trim_matches('\'').to_string())
    })
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{GlobalRef, JClass, JString};
    use jni::{JNIEnv, JavaVM};
    use std::sync::OnceLock;

    static KLASSE: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

    #[no_mangle]
    pub extern "system" fn Java_de_openany_app_Systemname_anmelden(env: JNIEnv, klasse: JClass) {
        if KLASSE.get().is_some() {
            return;
        }
        if let (Ok(vm), Ok(global)) = (env.get_java_vm(), env.new_global_ref(&klasse)) {
            let _ = KLASSE.set((vm, global));
        }
    }

    pub(super) fn name() -> Option<String> {
        let (vm, klasse) = KLASSE.get()?;
        let mut env = vm.attach_current_thread_permanently().ok()?;
        let erg = env.with_local_frame(4, |env| -> jni::errors::Result<String> {
            let k: &JClass = klasse.as_obj().into();
            let o = env
                .call_static_method(k, "name", "()Ljava/lang/String;", &[])?
                .l()?;
            Ok(env.get_string(&JString::from(o))?.into())
        });
        match erg {
            Ok(n) => Some(n),
            Err(_) => {
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leeres_und_localhost_sind_kein_name() {
        assert_eq!(
            bereinigt("  Galaxy S7 edge \n"),
            Some("Galaxy S7 edge".into())
        );
        assert_eq!(bereinigt("   "), None);
        assert_eq!(bereinigt("localhost"), None);
    }

    #[test]
    fn der_schoene_rechnername_aus_machine_info() {
        let t = "CHASSIS=laptop\nPRETTY_HOSTNAME=\"Küchenlaptop\"\n";
        assert_eq!(schoener_name(t), Some("Küchenlaptop".into()));
        assert_eq!(schoener_name("CHASSIS=laptop\n"), None);
    }
}
