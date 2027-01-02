//! Ob ein öffentlicher OpenPGP-Schlüssel noch gilt: Ablauf und Widerruf.
//!
//! Die Kiste `pgp` prüft nur, ob Unterschriften echt sind; was sie bedeuten,
//! steht hier (RFC 9580, Abschnitte 5.2.3 und 10.1).
//!
//! **Es zählt nur, was der Schlüssel selbst unterschrieben hat.**
//! [`bereinigen`] nimmt alles andere heraus: Unterschriften anderer Leute
//! (sie sagen nichts über Ablauf und Widerruf) und Gefälschtes. Sonst könnte
//! ein Schlüsselserver einen Schlüssel für widerrufen oder verlängert
//! erklären. Ein Widerruf durch eine beauftragte andere Person zählt deshalb
//! nicht mit.

use crate::{Ergebnis, PostFehler};
use pgp::composed::{SignedPublicKey, SignedPublicSubKey};
use pgp::packet::{PublicKey, PublicSubkey, Signature, SignatureType, SubpacketData};
use pgp::types::{KeyDetails, Tag};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stand {
    Gueltig,
    Abgelaufen,
    Widerrufen,
    /// Kein Schlüssel zum Verschlüsseln dabei.
    Ungeeignet,
}

/// Ob sich zu einem Zeitpunkt an den Schlüssel verschlüsseln lässt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gueltigkeit {
    pub stand: Stand,
    /// Bis wann er gilt oder galt, in Sekunden seit 1970; `None`: unbegrenzt.
    pub bis: Option<i64>,
}

fn zeit(s: &Signature) -> i64 {
    s.created().map_or(0, |t| i64::from(t.as_secs()))
}

/// Die jüngste Unterschrift, die keine Rücknahme ist; von gleich alten die
/// erste.
fn juengste<'a>(liste: impl IntoIterator<Item = &'a Signature>) -> Option<&'a Signature> {
    liste
        .into_iter()
        .filter(|s| !ruecknahme(s))
        .reduce(|a, b| if zeit(b) > zeit(a) { b } else { a })
}

/// Rücknahmen bleiben alle, sonst nur die jüngste: Die ersetzt die übrigen.
fn ohne_ueberholte(liste: &mut Vec<Signature>) {
    let neueste = juengste(&*liste).cloned();
    liste.retain(|s| ruecknahme(s) || Some(s) == neueste.as_ref());
}

fn ruecknahme(s: &Signature) -> bool {
    matches!(
        s.typ(),
        Some(
            SignatureType::CertRevocation
                | SignatureType::SubkeyRevocation
                | SignatureType::KeyRevocation
        )
    )
}

/// Die Dauer zählt ab Erzeugung des Schlüssels; 0 heißt unbegrenzt.
fn ablauf(k: &impl KeyDetails, s: &Signature) -> Option<i64> {
    let dauer = std::time::Duration::from(s.key_expiration_time()?).as_secs();
    (dauer > 0).then(|| i64::from(k.created_at().as_secs()) + dauer as i64)
}

/// Nur behalten, was der Schlüssel selbst echt unterschrieben hat und nicht
/// durch Jüngeres überholt ist.
pub(crate) fn bereinigen(k: &mut SignedPublicKey) {
    let haupt = k.primary_key.clone();
    k.details
        .revocation_signatures
        .retain(|s| s.verify_key(&haupt).is_ok());
    k.details
        .direct_signatures
        .retain(|s| s.verify_key(&haupt).is_ok());
    ohne_ueberholte(&mut k.details.direct_signatures);
    for u in &mut k.details.users {
        let id = u.id.clone();
        u.signatures
            .retain(|s| s.verify_certification(&haupt, Tag::UserId, &id).is_ok());
        ohne_ueberholte(&mut u.signatures);
    }
    k.details
        .users
        .retain(|u| juengste(&u.signatures).is_some());
    // Bilder und Ähnliches braucht hier niemand.
    k.details.user_attributes.clear();
    for u in &mut k.public_subkeys {
        let unter = u.key.clone();
        u.signatures.retain(|s| {
            s.verify_subkey_binding(&haupt, &unter).is_ok()
                && (!s.key_flags().sign()
                    || s.embedded_signature()
                        .is_some_and(|r| r.verify_primary_key_binding(&unter, &haupt).is_ok()))
        });
        ohne_ueberholte(&mut u.signatures);
    }
    k.public_subkeys
        .retain(|u| juengste(&u.signatures).is_some());
}

/// Ob eine Benutzerkennung zurückgenommen ist. Anders als ein Schlüssel kann
/// sie danach wieder bestätigt werden: Die jüngste Unterschrift entscheidet.
pub(crate) fn kennung_gilt(signaturen: &[Signature]) -> bool {
    let weg = signaturen.iter().filter(|s| ruecknahme(s)).map(zeit).max();
    juengste(signaturen).is_some_and(|s| weg.is_none_or(|w| zeit(s) > w))
}

/// Ob der Zweck des Unterschlüssels angegeben ist.
fn zweck_angegeben(s: &Signature) -> bool {
    s.config().is_some_and(|c| {
        c.hashed_subpackets()
            .any(|p| matches!(p.data, SubpacketData::KeyFlags(_)))
    })
}

/// Zum Verschlüsseln bestimmt; ohne Angabe zählt, was das Verfahren kann.
fn zum_verschluesseln(u: &SignedPublicSubKey, s: &Signature) -> bool {
    let f = s.key_flags();
    u.key.algorithm().can_encrypt()
        && (!zweck_angegeben(s) || f.encrypt_comms() || f.encrypt_storage())
}

/// Der Ablauf des Hauptschlüssels: Er steht an der jüngsten Kennung, sonst an
/// der jüngsten Unterschrift über den Schlüssel selbst.
fn haupt_ablauf(k: &SignedPublicKey) -> Option<i64> {
    let an_kennung = juengste(
        k.details
            .users
            .iter()
            .filter(|u| kennung_gilt(&u.signatures))
            .flat_map(|u| &u.signatures),
    );
    let direkt = juengste(&k.details.direct_signatures);
    [an_kennung, direkt]
        .into_iter()
        .flatten()
        .find_map(|s| ablauf(&k.primary_key, s))
}

/// Die Unterschlüssel zum Verschlüsseln, die nicht widerrufen sind, mit
/// ihrem Ablauf; der jüngste zuerst.
fn unterschluessel(k: &SignedPublicKey) -> Vec<(&SignedPublicSubKey, Option<i64>)> {
    let mut alle: Vec<_> = k
        .public_subkeys
        .iter()
        .filter(|u| !u.signatures.iter().any(ruecknahme))
        .filter_map(|u| {
            let s = juengste(&u.signatures)?;
            zum_verschluesseln(u, s).then(|| (u, ablauf(&u.key, s)))
        })
        .collect();
    alle.sort_by_key(|(u, _)| std::cmp::Reverse(u.key.created_at().as_secs()));
    alle
}

/// `k` muss bereinigt sein ([`bereinigen`]).
pub(crate) fn pruefen(k: &SignedPublicKey, jetzt: i64) -> Gueltigkeit {
    let haupt = haupt_ablauf(k);
    if !k.details.revocation_signatures.is_empty() {
        return Gueltigkeit {
            stand: Stand::Widerrufen,
            bis: haupt,
        };
    }
    let unter = unterschluessel(k);
    if unter.is_empty() {
        let widerrufen = k
            .public_subkeys
            .iter()
            .any(|u| u.key.algorithm().can_encrypt() && u.signatures.iter().any(ruecknahme));
        return Gueltigkeit {
            stand: if widerrufen {
                Stand::Widerrufen
            } else {
                Stand::Ungeeignet
            },
            bis: haupt,
        };
    }
    // Unbegrenzt ist länger als jedes Datum.
    let laengster = unter
        .iter()
        .map(|(_, b)| b.unwrap_or(i64::MAX))
        .max()
        .unwrap_or(i64::MAX);
    let bis = laengster.min(haupt.unwrap_or(i64::MAX));
    Gueltigkeit {
        stand: if bis <= jetzt {
            Stand::Abgelaufen
        } else {
            Stand::Gueltig
        },
        bis: (bis != i64::MAX).then_some(bis),
    }
}

/// Der Unterschlüssel, an den verschlüsselt wird. `k` muss bereinigt sein.
pub(crate) fn empfangsschluessel(k: &SignedPublicKey, jetzt: i64) -> Ergebnis<&SignedPublicSubKey> {
    let kennung = k.primary_key.fingerprint();
    let grund = match pruefen(k, jetzt).stand {
        Stand::Gueltig => None,
        Stand::Abgelaufen => Some("has expired"),
        Stand::Widerrufen => Some("has been revoked"),
        Stand::Ungeeignet => Some("cannot encrypt"),
    };
    if let Some(g) = grund {
        return Err(PostFehler::Schluessel(format!("The key {kennung:X} {g}.")));
    }
    unterschluessel(k)
        .into_iter()
        .find(|(_, b)| b.is_none_or(|b| b > jetzt))
        .map(|(u, _)| u)
        .ok_or_else(|| PostFehler::Schluessel(format!("The key {kennung:X} cannot encrypt.")))
}

/// Ein Schlüssel, der unterschreibt.
#[derive(Clone, Copy)]
pub(crate) enum Unterschreibend<'a> {
    Haupt(&'a PublicKey),
    Unter(&'a PublicSubkey),
}

/// Womit dieser Schlüssel unterschreibt: der Hauptschlüssel und die
/// Unterschlüssel, die ausdrücklich dafür bestimmt sind – nur bei denen hat
/// [`bereinigen`] die Gegenunterschrift geprüft. Dazu je, ob er widerrufen ist
/// und wann er abläuft. `k` muss bereinigt sein.
pub(crate) fn unterschreibende(
    k: &SignedPublicKey,
) -> Vec<(Unterschreibend<'_>, bool, Option<i64>)> {
    let widerrufen = !k.details.revocation_signatures.is_empty();
    let haupt = haupt_ablauf(k);
    let mut alle = vec![(Unterschreibend::Haupt(&k.primary_key), widerrufen, haupt)];
    for u in &k.public_subkeys {
        let Some(s) = juengste(&u.signatures).filter(|s| s.key_flags().sign()) else {
            continue;
        };
        alle.push((
            Unterschreibend::Unter(&u.key),
            widerrufen || u.signatures.iter().any(ruecknahme),
            [ablauf(&u.key, s), haupt].into_iter().flatten().min(),
        ));
    }
    alle
}

/// Der eigene Unterschlüssel für die Kopie an sich selbst, auch nach Ablauf:
/// Lesen kann man damit weiter.
pub(crate) fn eigener_empfangsschluessel(k: &SignedPublicKey) -> Option<&SignedPublicSubKey> {
    unterschluessel(k).into_iter().next().map(|(u, _)| u)
}

/// Was `neu` über denselben Schlüssel mehr weiß, in `alt` übernehmen:
/// Widerrufe, Verlängerungen, weitere Adressen und Unterschlüssel. Nichts
/// fällt weg, ein bekannter Widerruf bleibt also bestehen. Überholtes nimmt
/// danach [`bereinigen`] heraus.
pub(crate) fn zusammenfuehren(alt: &mut SignedPublicKey, neu: SignedPublicKey) {
    fn dazu(ziel: &mut Vec<Signature>, von: Vec<Signature>) {
        for s in von {
            if !ziel.contains(&s) {
                ziel.push(s);
            }
        }
    }
    dazu(
        &mut alt.details.revocation_signatures,
        neu.details.revocation_signatures,
    );
    dazu(
        &mut alt.details.direct_signatures,
        neu.details.direct_signatures,
    );
    for u in neu.details.users {
        match alt.details.users.iter_mut().find(|a| a.id == u.id) {
            Some(a) => dazu(&mut a.signatures, u.signatures),
            None => alt.details.users.push(u),
        }
    }
    for u in neu.public_subkeys {
        match alt.public_subkeys.iter_mut().find(|a| a.key == u.key) {
            Some(a) => dazu(&mut a.signatures, u.signatures),
            None => alt.public_subkeys.push(u),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schluessel::{self, gueltigkeit, oeffentlich_lesen};
    use pgp::composed::Deserializable;

    const ABLAUF: &[u8] = include_bytes!("../tests/schluessel/ablauf.asc");
    const VERLAENGERT: &[u8] = include_bytes!("../tests/schluessel/ablauf-verlaengert.asc");
    const WIDERRUF: &[u8] = include_bytes!("../tests/schluessel/widerruf.asc");
    const WIDERRUF_VORHER: &[u8] = include_bytes!("../tests/schluessel/widerruf-vorher.asc");
    const ZWEI: &[u8] = include_bytes!("../tests/schluessel/zwei.asc");
    const ZWEI_WIDERRUFEN: &[u8] = include_bytes!("../tests/schluessel/zwei-widerrufen.asc");
    const ENDE_2025: i64 = 1_767_268_800;
    const ENDE_2029: i64 = 1_893_499_200;

    fn stand(daten: &[u8], jetzt: i64) -> (Stand, Option<i64>) {
        let k = oeffentlich_lesen(daten).unwrap();
        let g = gueltigkeit(&k.oeffentlich, jetzt).unwrap();
        (g.stand, g.bis)
    }

    #[test]
    fn ablauf_wie_bei_gnupg() {
        assert_eq!(
            stand(ABLAUF, ENDE_2025 - 1),
            (Stand::Gueltig, Some(ENDE_2025))
        );
        assert_eq!(
            stand(ABLAUF, ENDE_2025),
            (Stand::Abgelaufen, Some(ENDE_2025))
        );
        assert_eq!(
            stand(VERLAENGERT, ENDE_2025),
            (Stand::Gueltig, Some(ENDE_2029))
        );
        assert_eq!(stand(ZWEI, ENDE_2029), (Stand::Gueltig, None));
    }

    #[test]
    fn widerrufen_ganz_oder_nur_der_unterschluessel() {
        assert_eq!(stand(WIDERRUF_VORHER, ENDE_2025).0, Stand::Gueltig);
        assert_eq!(stand(WIDERRUF, ENDE_2025).0, Stand::Widerrufen);
        // Auch zurückdatiert: Ein Widerruf gilt für immer.
        assert_eq!(stand(WIDERRUF, 0).0, Stand::Widerrufen);
        assert_eq!(stand(ZWEI_WIDERRUFEN, ENDE_2025).0, Stand::Widerrufen);
    }

    /// Ein untergeschobener Widerruf von einem anderen Schlüssel zählt nicht.
    #[test]
    fn nur_eigene_unterschriften_zaehlen() {
        let (mut k, _) = SignedPublicKey::from_reader_single(ABLAUF).unwrap();
        let (w, _) = SignedPublicKey::from_reader_single(WIDERRUF).unwrap();
        k.details
            .revocation_signatures
            .extend(w.details.revocation_signatures);
        bereinigen(&mut k);
        assert_eq!(pruefen(&k, 0).stand, Stand::Gueltig);
    }

    /// Von jemand anderem mit unterschrieben, und der erste Unterschlüssel ist
    /// nur zum Unterschreiben da.
    #[test]
    fn der_richtige_unterschluessel() {
        let k = oeffentlich_lesen(ZWEI).unwrap();
        assert_eq!(k.adressen, vec!["zwei@beispiel.test"]);
        let (k, _) = SignedPublicKey::from_string(&k.oeffentlich).unwrap();
        let u = empfangsschluessel(&k, ENDE_2025).unwrap();
        assert!(format!("{:X}", u.key.fingerprint()).ends_with("F17608F8508B8DCF"));
    }

    #[test]
    fn auffrischen_bringt_verlaengerung_und_widerruf() {
        let alt = oeffentlich_lesen(ABLAUF).unwrap().oeffentlich;
        let neu = schluessel::zusammenfuehren(&alt, VERLAENGERT).unwrap();
        let g = gueltigkeit(&neu.oeffentlich, ENDE_2025).unwrap();
        assert_eq!((g.stand, g.bis), (Stand::Gueltig, Some(ENDE_2029)));
        // Ein älterer Stand nimmt nichts zurück und ist nichts Neues, auch
        // wenn die Datei seine Unterschriften nicht mehr enthielt.
        for stand in [neu.oeffentlich.as_bytes(), VERLAENGERT] {
            let k = oeffentlich_lesen(stand).unwrap();
            let wieder = schluessel::zusammenfuehren(&k.oeffentlich, ABLAUF).unwrap();
            assert_eq!(wieder, k);
        }

        // Schlüsselserver liefern Widerrufenes ohne Adresse.
        let vorher = oeffentlich_lesen(WIDERRUF_VORHER).unwrap().oeffentlich;
        let (mut nackt, _) = SignedPublicKey::from_reader_single(WIDERRUF).unwrap();
        nackt.details.users.clear();
        let nackt = nackt.to_armored_bytes(Default::default()).unwrap();
        let neu = schluessel::zusammenfuehren(&vorher, &nackt).unwrap();
        assert_eq!(neu.adressen, vec!["widerruf@beispiel.test"]);
        assert_eq!(
            gueltigkeit(&neu.oeffentlich, 0).unwrap().stand,
            Stand::Widerrufen
        );

        assert!(schluessel::zusammenfuehren(&alt, WIDERRUF).is_err());
    }
}
