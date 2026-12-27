//! Statische Methoden einer Kotlin-Klasse rufen. Nur unter Android.
//!
//! Jede Klasse meldet sich einmal selbst an (`anmelden`): Von einem Faden,
//! den Rust gestartet hat, findet `FindClass` sie nicht.

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::jstring;
use jni::{JNIEnv, JavaVM};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, OnceLock};

pub(crate) struct Javaklasse(OnceLock<(JavaVM, GlobalRef)>);

impl Javaklasse {
    pub(crate) const fn neu() -> Self {
        Self(OnceLock::new())
    }

    /// Die Klasse festhalten; ein zweites Anmelden ändert nichts.
    pub(crate) fn anmelden(&self, env: &JNIEnv, klasse: &JClass) {
        if self.0.get().is_some() {
            return;
        }
        if let (Ok(vm), Ok(global)) = (env.get_java_vm(), env.new_global_ref(klasse)) {
            let _ = self.0.set((vm, global));
        }
    }

    /// `None`: nicht angemeldet oder eine Java-Ausnahme. Sie wird abgeräumt,
    /// sonst bräche sie den nächsten Aufruf auf diesem Faden.
    ///
    /// Dauerhaft angehängt: Ein tokio-Faden kommt wieder. Die lokalen
    /// Referenzen räumt der Rahmen ab.
    pub(crate) fn rufen<T>(
        &self,
        tun: impl FnOnce(&mut JNIEnv, &JClass) -> jni::errors::Result<T>,
    ) -> Option<T> {
        let (vm, klasse) = self.0.get()?;
        let mut env = vm.attach_current_thread_permanently().ok()?;
        match env.with_local_frame(16, |env| tun(env, klasse.as_obj().into())) {
            Ok(r) => Some(r),
            Err(_) => {
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                None
            }
        }
    }

    /// Eine Methode `(): Unit`.
    pub(crate) fn tun(&self, methode: &str) {
        let _ = self.rufen(|env, k| env.call_static_method(k, methode, "()V", &[])?.v());
    }

    /// Eine Methode `(String): Unit`.
    pub(crate) fn tun_mit(&self, methode: &str, text: &str) {
        let _ = self.rufen(|env, k| {
            let t = env.new_string(text)?;
            env.call_static_method(
                k,
                methode,
                "(Ljava/lang/String;)V",
                &[JValue::Object(&JObject::from(t))],
            )?
            .v()
        });
    }

    /// Eine Methode `(): String`.
    pub(crate) fn text(&self, methode: &str) -> Option<String> {
        self.rufen(|env, k| {
            let o = env
                .call_static_method(k, methode, "()Ljava/lang/String;", &[])?
                .l()?;
            Ok(env.get_string(&JString::from(o))?.into())
        })
    }

    /// Eine Methode `(String): String`.
    pub(crate) fn text_mit(&self, methode: &str, text: &str) -> Option<String> {
        self.rufen(|env, k| {
            let t = env.new_string(text)?;
            let o = env
                .call_static_method(
                    k,
                    methode,
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(&JObject::from(t))],
                )?
                .l()?;
            Ok(env.get_string(&JString::from(o))?.into())
        })
    }
}

/// Der SyncAdapter ruft: `tun` mit dem Zustand der App, auch ohne Fenster.
/// Zurück geht der Grund, wenn es scheitert, sonst `""`. Ein Absturz bleibt
/// hier -- über die Grenze zu Java darf er nicht.
pub(crate) fn sync_lauf(
    mut env: JNIEnv,
    daten: &JString,
    zwischen: &JString,
    absturz: &str,
    tun: impl FnOnce(Arc<crate::Zustand>) -> Result<(), String>,
) -> jstring {
    let mut text =
        |t: &JString| -> String { env.get_string(t).map(Into::into).unwrap_or_default() };
    let (daten, zwischen) = (text(daten), text(zwischen));
    let ergebnis = catch_unwind(AssertUnwindSafe(|| {
        crate::Zustand::holen(daten.into(), zwischen.into())
            .and_then(tun)
            .err()
            .unwrap_or_default()
    }))
    .unwrap_or_else(|_| absturz.into());
    env.new_string(ergebnis)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
