//! Verschlüsselte Mails: PGP/MIME (RFC 3156) mit geschütztem Betreff
//! (docs/plan-email-pgp.md, Schritt 3b).
//!
//! **Senden.** Die ganze Mail -- Text, Anhänge, der echte Betreff -- wird zu
//! einem inneren MIME-Teil, der verschlüsselt und signiert wird. Außen steht
//! nur `multipart/encrypted` mit dem Betreff „...", wie bei Thunderbird: Der
//! Mailanbieter sieht Absender, Empfänger und Zeit, aber nicht, worum es
//! geht.
//!
//! **Verschlüsselt wird an den Empfänger UND an sich selbst.** Sonst ließe
//! sich die eigene Mail in „Gesendet" -- in Thunderbird, oder hier nach einem
//! Neuaufsetzen -- nicht mehr lesen.
//!
//! **Empfangen.** Entschlüsseln mit dem eigenen Schlüssel, dann die Signatur
//! gegen den bekannten Schlüssel des Absenders prüfen. Auch „inline"
//! verschlüsselte Mails (der Text selbst ist ein `BEGIN PGP MESSAGE`) werden
//! gelesen.
//!
//! **Nur unterschrieben** (`multipart/signed`): [`unterschrift_pruefen`]. So
//! kommt auch manche verschlüsselte Mail innen an: erst unterschrieben, dann
//! als Ganzes verschlüsselt.

use crate::gueltigkeit::{self, Unterschreibend};
use crate::mime::{AnhangDaten, Signiert};
use crate::{Ergebnis, PostFehler};
use base64::Engine;
use pgp::composed::{
    Deserializable, DetachedSignature, Message, MessageBuilder, SignedPublicKey, SignedSecretKey,
};
use pgp::crypto::hash::HashAlgorithm;
use pgp::crypto::sym::SymmetricKeyAlgorithm;
use pgp::packet::{Signature, SignatureType};
use pgp::types::Password;

fn fehler(e: impl std::fmt::Display) -> PostFehler {
    PostFehler::Schluessel(e.to_string())
}

/// Was die Signatur einer Mail sagt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signatur {
    /// Nicht signiert.
    Keine,
    /// Signiert, und der bekannte Schlüssel des Absenders bestätigt es.
    Gueltig,
    /// Signiert, aber nicht vom bekannten Schlüssel des Absenders -- oder
    /// die Mail wurde verändert.
    Ungueltig,
    /// Signiert, aber der Schlüssel des Absenders ist hier nicht bekannt.
    Unbekannt,
    /// Die Signatur stammt vom bekannten Schlüssel, aber der ist widerrufen
    /// oder war beim Unterschreiben schon abgelaufen.
    SchluesselUngueltig,
}

impl Signatur {
    pub fn als_text(self) -> Option<&'static str> {
        match self {
            Signatur::Keine => None,
            Signatur::Gueltig => Some("gueltig"),
            Signatur::Ungueltig => Some("ungueltig"),
            Signatur::Unbekannt => Some("unbekannt"),
            Signatur::SchluesselUngueltig => Some("schluessel_ungueltig"),
        }
    }
}

/* ── Der innere Teil ───────────────────────────────────────────────────── */

/// RFC 2047 für Kopfzeilen mit Nicht-ASCII.
fn kopfwort(s: &str) -> String {
    if s.is_ascii() && !s.contains(['\r', '\n']) {
        s.to_string()
    } else {
        format!(
            "=?UTF-8?B?{}?=",
            base64::engine::general_purpose::STANDARD.encode(s.replace(['\r', '\n'], " "))
        )
    }
}

fn base64_zeilen(daten: &[u8]) -> String {
    let b = base64::engine::general_purpose::STANDARD.encode(daten);
    b.as_bytes()
        .chunks(76)
        .map(|z| std::str::from_utf8(z).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\r\n")
}

fn grenze() -> String {
    let mut z = [0u8; 12];
    let _ = rustls::crypto::ring::default_provider()
        .secure_random
        .fill(&mut z);
    format!(
        "oa-{}",
        z.iter().map(|b| format!("{b:02x}")).collect::<String>()
    )
}

/// Der innere MIME-Teil: Text und Anhänge, mit dem echten Betreff als
/// „protected header" (draft-autocrypt-lamps-protected-headers).
pub fn inneres(
    von: &str,
    an: &[String],
    betreff: &str,
    text: &str,
    anhaenge: &[AnhangDaten],
) -> Vec<u8> {
    let g = grenze();
    let mut s = String::new();
    s.push_str(&format!(
        "Content-Type: multipart/mixed; boundary=\"{g}\"; protected-headers=\"v1\"\r\n"
    ));
    s.push_str(&format!("Subject: {}\r\n", kopfwort(betreff)));
    s.push_str(&format!("From: {}\r\n", kopfwort(von)));
    s.push_str(&format!("To: {}\r\n", kopfwort(&an.join(", "))));
    s.push_str("\r\n");
    s.push_str(&format!("--{g}\r\n"));
    s.push_str("Content-Type: text/plain; charset=utf-8\r\n");
    s.push_str("Content-Transfer-Encoding: base64\r\n\r\n");
    s.push_str(&base64_zeilen(text.as_bytes()));
    s.push_str("\r\n");
    for a in anhaenge {
        let name = kopfwort(&a.name).replace('"', "'");
        s.push_str(&format!("--{g}\r\n"));
        s.push_str(&format!("Content-Type: {}; name=\"{name}\"\r\n", a.mime));
        s.push_str(&format!(
            "Content-Disposition: attachment; filename=\"{name}\"\r\n"
        ));
        s.push_str("Content-Transfer-Encoding: base64\r\n\r\n");
        s.push_str(&base64_zeilen(&a.daten));
        s.push_str("\r\n");
    }
    s.push_str(&format!("--{g}--\r\n"));
    s.into_bytes()
}

/* ── Verschlüsseln und entschlüsseln ───────────────────────────────────── */

fn oeffentlich(armored: &str) -> Ergebnis<SignedPublicKey> {
    let mut k = SignedPublicKey::from_string(armored).map_err(fehler)?.0;
    gueltigkeit::bereinigen(&mut k);
    Ok(k)
}

fn geheim(armored: &str) -> Ergebnis<SignedSecretKey> {
    Ok(SignedSecretKey::from_string(armored).map_err(fehler)?.0)
}

/// `daten` verschlüsseln an alle `empfaenger` und an den eigenen Schlüssel,
/// signiert mit dem eigenen. Zurück kommt eine armored Nachricht. Ist ein
/// Schlüssel der Empfänger abgelaufen oder widerrufen, ist das ein Fehler.
pub fn verschluesseln(
    daten: Vec<u8>,
    empfaenger: &[String],
    eigener_geheim: &str,
) -> Ergebnis<String> {
    let eigen = geheim(eigener_geheim)?;
    let mut eigen_oeffentlich = eigen.to_public_key();
    gueltigkeit::bereinigen(&mut eigen_oeffentlich);
    let jetzt = chrono::Utc::now().timestamp();
    let fremde: Vec<SignedPublicKey> = empfaenger
        .iter()
        .map(|k| oeffentlich(k))
        .collect::<Ergebnis<_>>()?;

    let mut rng = rand::thread_rng();
    let mut b =
        MessageBuilder::from_bytes("", daten).seipd_v1(&mut rng, SymmetricKeyAlgorithm::AES256);
    for k in &fremde {
        let unter = gueltigkeit::empfangsschluessel(k, jetzt)?;
        b.encrypt_to_key(&mut rng, &unter.key).map_err(fehler)?;
    }
    let unter = gueltigkeit::eigener_empfangsschluessel(&eigen_oeffentlich)
        .ok_or_else(|| PostFehler::Schluessel("Your own key cannot encrypt.".into()))?;
    b.encrypt_to_key(&mut rng, &unter.key).map_err(fehler)?;
    b.sign(&eigen.primary_key, Password::empty(), HashAlgorithm::Sha256);
    b.to_armored_string(&mut rng, Default::default())
        .map_err(fehler)
}

/// Eine Signatur gegen den Schlüssel `k` des Absenders halten. `pruefe` sagt
/// zu einem seiner Schlüssel, ob er sie erzeugt hat.
fn beurteilen<'a>(
    k: &SignedPublicKey,
    pruefe: impl Fn(Unterschreibend) -> Option<&'a Signature>,
) -> Signatur {
    for (schluessel, widerrufen, ablauf) in gueltigkeit::unterschreibende(k) {
        let Some(s) = pruefe(schluessel) else {
            continue;
        };
        // Zu diesen Verfahren lässt sich ein zweiter Text mit derselben
        // Signatur herstellen.
        let schwach = matches!(
            s.hash_alg(),
            None | Some(HashAlgorithm::Md5 | HashAlgorithm::Sha1 | HashAlgorithm::Ripemd160)
        );
        let Some(zeit) = s.created().filter(|_| !schwach) else {
            return Signatur::Ungueltig;
        };
        let zu_spaet = ablauf.is_some_and(|bis| i64::from(zeit.as_secs()) >= bis);
        return if widerrufen || zu_spaet {
            Signatur::SchluesselUngueltig
        } else {
            Signatur::Gueltig
        };
    }
    Signatur::Ungueltig
}

/// Die Signatur einer nur unterschriebenen Mail gegen `absender` prüfen.
/// Sind es mehrere, genügt eine gültige.
pub fn unterschrift_pruefen(s: &Signiert, absender: Option<&str>) -> Signatur {
    let Some(k) = absender.and_then(|a| oeffentlich(a).ok()) else {
        return Signatur::Unbekannt;
    };
    let Ok((alle, _)) = DetachedSignature::from_reader_many(&s.signatur[..]) else {
        return Signatur::Ungueltig;
    };
    let mut ergebnis = Signatur::Ungueltig;
    for d in alle.take(5).flatten() {
        // Andere Arten unterschreiben etwas anderes als eine Nachricht.
        if !matches!(
            d.signature.typ(),
            Some(SignatureType::Binary | SignatureType::Text)
        ) {
            continue;
        }
        match beurteilen(&k, |schluessel| {
            match schluessel {
                Unterschreibend::Haupt(h) => d.verify(h, &s.teil),
                Unterschreibend::Unter(u) => d.verify(u, &s.teil),
            }
            .ok()
            .map(|()| &d.signature)
        }) {
            Signatur::Gueltig => return Signatur::Gueltig,
            Signatur::Ungueltig => {}
            anders => ergebnis = anders,
        }
    }
    ergebnis
}

/// Eine armored (oder binäre) Nachricht mit dem eigenen Schlüssel
/// entschlüsseln und, wenn sie signiert ist, gegen `absender` prüfen.
pub fn entschluesseln(
    nachricht: &[u8],
    eigener_geheim: &str,
    absender: Option<&str>,
) -> Ergebnis<(Vec<u8>, Signatur)> {
    let eigen = geheim(eigener_geheim)?;
    let (msg, _) = Message::from_armor(nachricht)
        .or_else(|_| Message::from_bytes(nachricht).map(|m| (m, Default::default())))
        .map_err(|_| PostFehler::Schluessel("Not a readable OpenPGP message.".into()))?;
    let mut klar = msg
        .decrypt(&Password::empty(), &eigen)
        .map_err(|_| PostFehler::Schluessel("This mail is not encrypted to your key.".into()))?;
    if klar.is_compressed() {
        klar = klar.decompress().map_err(fehler)?;
    }
    let daten = klar.as_data_vec().map_err(fehler)?;

    let signatur = if !klar.is_signed() {
        Signatur::Keine
    } else {
        match absender.and_then(|a| oeffentlich(a).ok()) {
            None => Signatur::Unbekannt,
            Some(k) => beurteilen(&k, |schluessel| {
                match schluessel {
                    Unterschreibend::Haupt(h) => klar.verify(h),
                    Unterschreibend::Unter(u) => klar.verify(u),
                }
                .ok()
            }),
        }
    };
    Ok((daten, signatur))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schluessel::erzeugen;

    #[test]
    fn hin_und_zurueck_mit_signatur() {
        let tiffy = erzeugen("tiffy@beispiel.test", "Tiffy").unwrap();
        let ferdinand = erzeugen("ferdinand@beispiel.test", "").unwrap();
        let innen = inneres(
            "tiffy@beispiel.test",
            &["ferdinand@beispiel.test".into()],
            "Geheime Grüße",
            "Hallo Ferdinand!",
            &[AnhangDaten {
                name: "plan.pdf".into(),
                mime: "application/pdf".into(),
                daten: b"%PDF-1.4\n".to_vec(),
            }],
        );
        let zu = verschluesseln(
            innen.clone(),
            std::slice::from_ref(&ferdinand.oeffentlich),
            &tiffy.geheim,
        )
        .unwrap();
        assert!(zu.starts_with("-----BEGIN PGP MESSAGE-----"));

        // Ferdinand liest und prüft gegen Tiffys Schlüssel.
        let (klar, sig) =
            entschluesseln(zu.as_bytes(), &ferdinand.geheim, Some(&tiffy.oeffentlich)).unwrap();
        assert_eq!(klar, innen);
        assert_eq!(sig, Signatur::Gueltig);
        let m = crate::mime::lesen(&klar).unwrap();
        assert_eq!(m.betreff, "Geheime Grüße");
        assert_eq!(m.text, "Hallo Ferdinand!");
        assert_eq!(m.anhaenge[0].daten, b"%PDF-1.4\n");

        // Tiffy liest ihre eigene (Gesendet).
        assert!(entschluesseln(zu.as_bytes(), &tiffy.geheim, None).is_ok());

        // Mit fremdem Schlüssel geprüft: ungültig; ohne: unbekannt.
        let (_, sig) = entschluesseln(
            zu.as_bytes(),
            &ferdinand.geheim,
            Some(&ferdinand.oeffentlich),
        )
        .unwrap();
        assert_eq!(sig, Signatur::Ungueltig);
        let (_, sig) = entschluesseln(zu.as_bytes(), &ferdinand.geheim, None).unwrap();
        assert_eq!(sig, Signatur::Unbekannt);

        // Ein Dritter kann nichts lesen.
        let dritter = erzeugen("mallory@beispiel.test", "").unwrap();
        assert!(entschluesseln(zu.as_bytes(), &dritter.geheim, None).is_err());
    }

    /// Ein Teil und Unterschriften aus GnuPG; der Hauptschlüssel bestätigt
    /// nur, unterschrieben hat ein Unterschlüssel.
    const TEIL: &str = include_str!("../tests/unterschrift/teil.eml");
    const GUT: &str = include_str!("../tests/unterschrift/gut.sig");
    const SCHLUESSEL: &str = include_str!("../tests/unterschrift/unterschrift.asc");

    /// `teile` und die Signatur zu einer Mail, mit einer Grenze, mit der auch
    /// eine Zeile im Inneren beginnt.
    fn unterschrieben(teile: &[&str], signatur: &str) -> String {
        let mut m = String::from(
            "From: unterschrift@beispiel.test\nSubject: ...\nMIME-Version: 1.0\n\
Content-Type: multipart/signed; micalg=pgp-sha256;\n\
\x20protocol=\"application/pgp-signature\"; boundary=\"inn\"\n\nVorspann\n",
        );
        for t in teile {
            m.push_str(&format!("--inn\n{t}\n"));
        }
        m.push_str(&format!(
            "--inn\nContent-Type: application/pgp-signature; name=\"signature.asc\"\n\n{signatur}\n--inn--\n"
        ));
        m.replace('\n', "\r\n")
    }

    fn urteil(mail: &str, absender: Option<&str>) -> Signatur {
        let m = crate::mime::lesen(mail.as_bytes()).unwrap();
        unterschrift_pruefen(&m.signiert.unwrap(), absender)
    }

    #[test]
    fn nur_unterschriebene_mails() {
        let mail = unterschrieben(&[TEIL], GUT);
        let m = crate::mime::lesen(mail.as_bytes()).unwrap();
        // Der Betreff aus dem unterschriebenen Teil, die Signatur kein Anhang.
        assert_eq!(m.betreff, "Rechnung 2027-4");
        assert!(m.text.starts_with("Anbei die Rechnung. Grüße"));
        assert_eq!(m.anhaenge.len(), 1);
        assert_eq!(m.anhaenge[0].name, "r.pdf");

        assert_eq!(urteil(&mail, Some(SCHLUESSEL)), Signatur::Gueltig);
        assert_eq!(
            urteil(&mail.replace("\r\n", "\n"), Some(SCHLUESSEL)),
            Signatur::Gueltig
        );
        assert_eq!(urteil(&mail, None), Signatur::Unbekannt);
        // Ein Zeichen anders, von jemand anderem, mit schwachem Verfahren
        // oder gar keine Signatur.
        assert_eq!(
            urteil(&mail.replace("Anbei", "Anbel"), Some(SCHLUESSEL)),
            Signatur::Ungueltig
        );
        for s in [
            include_str!("../tests/unterschrift/fremd.sig"),
            include_str!("../tests/unterschrift/sha1.sig"),
            "nichts",
        ] {
            assert_eq!(
                urteil(&unterschrieben(&[TEIL], s), Some(SCHLUESSEL)),
                Signatur::Ungueltig
            );
        }
    }

    /// Widerrufen, oder beim Unterschreiben schon abgelaufen.
    #[test]
    fn unterschrift_mit_ungueltigem_schluessel() {
        for k in [
            include_str!("../tests/unterschrift/widerrufen.asc"),
            include_str!("../tests/unterschrift/kurz.asc"),
        ] {
            assert_eq!(
                urteil(&unterschrieben(&[TEIL], GUT), Some(k)),
                Signatur::SchluesselUngueltig
            );
        }
    }

    /// Was neben dem unterschriebenen Teil liegt, darf nicht als
    /// unterschrieben gelten.
    #[test]
    fn ein_dritter_teil_ist_nicht_unterschrieben() {
        let mail = unterschrieben(
            &[TEIL, "Content-Type: application/pdf; name=\"x.pdf\"\n\nx"],
            GUT,
        );
        let m = crate::mime::lesen(mail.as_bytes()).unwrap();
        assert!(m.signiert.is_none());
    }

    /// Erst unterschrieben, dann als Ganzes verschlüsselt.
    #[test]
    fn unterschrieben_und_darum_verschluesselt() {
        let ich = erzeugen("tiffy@beispiel.test", "").unwrap();
        let zu =
            verschluesseln(unterschrieben(&[TEIL], GUT).into_bytes(), &[], &ich.geheim).unwrap();
        let (klar, _) = entschluesseln(zu.as_bytes(), &ich.geheim, None).unwrap();
        assert_eq!(
            urteil(std::str::from_utf8(&klar).unwrap(), Some(SCHLUESSEL)),
            Signatur::Gueltig
        );
    }

    /// Ein einziger ungültiger Empfänger hält die ganze Mail auf.
    #[test]
    fn nicht_an_abgelaufene_und_widerrufene() {
        let ich = erzeugen("tiffy@beispiel.test", "").unwrap();
        for (datei, grund) in [
            (
                &include_bytes!("../tests/schluessel/ablauf.asc")[..],
                "expired",
            ),
            (
                include_bytes!("../tests/schluessel/widerruf.asc"),
                "revoked",
            ),
        ] {
            let k = crate::schluessel::oeffentlich_lesen(datei).unwrap();
            let e = verschluesseln(
                b"x".to_vec(),
                &[ich.oeffentlich.clone(), k.oeffentlich],
                &ich.geheim,
            )
            .unwrap_err();
            assert!(e.to_string().contains(grund), "{e}");
        }
    }
}
