//! Das Standbild eines Videos, gezogen vom Betriebssystem.
//!
//! Auf Android über `MediaMetadataRetriever` (`Standbild.kt`, per JNI): liest
//! direkt aus der Datei, mit dem Hardware-Decoder, ohne Webansicht und ohne
//! Abspielen -- also auch im Hintergrund nach dem Abgleich. In der
//! Webansicht des Programms spielen Videos nicht zuverlässig
//! (docs/plan-videos-galerie.md).
//!
//! Auf dem Schreibtisch: `None` -- dort zieht die Webansicht das Standbild
//! (app/src/quellen/galerie.js).

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::path::Path;

/// `(JPEG, Dauer in Sekunden)`. Das JPEG fehlt, wenn kein Bild zu ziehen war
/// -- die Dauer steht dann trotzdem da.
pub struct Standbild {
    pub jpeg: Option<Vec<u8>>,
    pub dauer: Option<f64>,
}

/// Aus der Antwort von `Standbild.ziehen`: `[Dauer ms, 8 Bytes BE] ‖ JPEG`.
fn zerlegen(roh: &[u8]) -> Option<Standbild> {
    let (kopf, jpeg) = roh.split_at_checked(8)?;
    let ms = u64::from_be_bytes(kopf.try_into().ok()?);
    Some(Standbild {
        jpeg: (!jpeg.is_empty()).then(|| jpeg.to_vec()),
        dauer: (ms > 0).then_some(ms as f64 / 1000.0),
    })
}

/// Blockiert (Dekodieren dauert): nicht auf dem Laufzeitkern rufen.
pub fn ziehen(pfad: &Path) -> Option<Standbild> {
    #[cfg(target_os = "android")]
    {
        android::rufen(&pfad.to_string_lossy()).and_then(|roh| zerlegen(&roh))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = pfad;
        None
    }
}

/// Die Vorschau eines Fotos vom Betriebssystem -- für das, was das
/// `image`-Crate nicht kann (HEIC/HEIF). JPEG oder `None`. Blockiert.
pub fn vorschau(pfad: &Path) -> Option<Vec<u8>> {
    #[cfg(target_os = "android")]
    {
        android::vorschau(&pfad.to_string_lossy())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = pfad;
        None
    }
}

#[cfg(target_os = "android")]
mod android {
    use crate::system::javaklasse::Javaklasse;
    use jni::objects::{JByteArray, JClass, JObject, JValue};
    use jni::JNIEnv;

    static KLASSE: Javaklasse = Javaklasse::neu();

    #[no_mangle]
    pub extern "system" fn Java_de_openany_app_Standbild_anmelden(env: JNIEnv, klasse: JClass) {
        KLASSE.anmelden(&env, &klasse);
    }

    pub(super) fn vorschau(pfad: &str) -> Option<Vec<u8>> {
        bytes_von("vorschau", pfad)
    }

    pub(super) fn rufen(pfad: &str) -> Option<Vec<u8>> {
        bytes_von("ziehen", pfad)
    }

    fn bytes_von(methode: &str, pfad: &str) -> Option<Vec<u8>> {
        KLASSE.rufen(|env, klasse| {
            let text = env.new_string(pfad)?;
            let antwort = env
                .call_static_method(
                    klasse,
                    methode,
                    "(Ljava/lang/String;)[B",
                    &[JValue::Object(&JObject::from(text))],
                )?
                .l()?;
            if antwort.is_null() {
                return Ok(None);
            }
            Ok(Some(env.convert_byte_array(JByteArray::from(antwort))?))
        })?
    }
}

#[cfg(test)]
mod tests {
    use super::zerlegen;

    #[test]
    fn antwort_zerlegen() {
        let mut roh = 26_200u64.to_be_bytes().to_vec();
        roh.extend_from_slice(b"\xFF\xD8jpeg");
        let s = zerlegen(&roh).unwrap();
        assert_eq!(s.dauer, Some(26.2));
        assert_eq!(s.jpeg.as_deref(), Some(&b"\xFF\xD8jpeg"[..]));

        let nur_dauer = zerlegen(&5_000u64.to_be_bytes()).unwrap();
        assert!(nur_dauer.jpeg.is_none());
        assert_eq!(nur_dauer.dauer, Some(5.0));

        assert!(zerlegen(b"kurz").is_none());
    }
}
