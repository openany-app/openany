//! Videos (und Ton) in der Oberfläche abspielen -- über einen winzigen Dienst
//! nur auf diesem Gerät.
//!
//! **Warum:** Ein Video-Player liest nicht in einem Stück, sondern in
//! Abschnitten (`Range: bytes=…`), um zu springen und um Angaben vom
//! Dateiende zu holen. Auf Android reicht die App Anfragen an eigene
//! Adressen (asset:) selbst durch, und dieser Weg kann keine Abschnitte --
//! der Player hing am Dateiende. Ein Dienst auf `127.0.0.1` kann es, so wie
//! viele Webansicht-Apps es lösen.
//!
//! **Sicherheit:** Er lauscht nur auf `127.0.0.1` (nie im Netz), auf einem
//! freien Anschluss, und antwortet nur auf Pfade mit einem Schlüssel, der je
//! Start neu gewürfelt wird. Er liefert nur Inhalte aus der Ablage (per
//! Abdruck), nur lesend, nur `GET` und `HEAD`.
//!
//! **Abschnitte:** Höchstens [`STUECK`] Bytes je Antwort, auch wenn der
//! Player „ab hier bis zum Ende“ fragt. Das ist erlaubt (206 mit
//! `Content-Range`), Player fragen danach das nächste Stück -- und nichts
//! landet ganz im Speicher.

use bytes::Bytes;
use http_body_util::Full;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use openany_store::Inhalte;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use tokio::sync::OnceCell;

/// Größte Antwort je Anfrage.
const STUECK: u64 = 4 * 1024 * 1024;

struct Dienst {
    basis: String,
}

static DIENST: OnceCell<Dienst> = OnceCell::const_new();

/// Die Adresse, unter der ein Inhalt abspielbar ist. Startet den Dienst beim
/// ersten Mal.
pub(crate) async fn adresse(
    inhalte: &Arc<Inhalte>,
    abdruck: &str,
    mime: &str,
) -> Result<String, String> {
    if inhalte.pfad(abdruck).filter(|p| p.is_file()).is_none() {
        return Err("The content is not on this device.".into());
    }
    let dienst = DIENST.get_or_try_init(|| starten(inhalte.clone())).await?;
    Ok(format!("{}/{abdruck}?typ={}", dienst.basis, kodieren(mime)))
}

async fn starten(inhalte: Arc<Inhalte>) -> Result<Dienst, String> {
    let lauscher = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|e| e.to_string())?;
    let port = lauscher.local_addr().map_err(|e| e.to_string())?.port();
    let schluessel = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let basis = format!("http://127.0.0.1:{port}/{schluessel}");
    let erwartet = Arc::new(format!("/{schluessel}/"));
    tauri::async_runtime::spawn(async move {
        loop {
            let Ok((strom, _)) = lauscher.accept().await else {
                continue;
            };
            let inhalte = inhalte.clone();
            let erwartet = erwartet.clone();
            tauri::async_runtime::spawn(async move {
                let dienst = hyper::service::service_fn(move |a| {
                    let inhalte = inhalte.clone();
                    let erwartet = erwartet.clone();
                    async move {
                        Ok::<_, std::convert::Infallible>(beantworten(&inhalte, &erwartet, a).await)
                    }
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(strom), dienst)
                    .await;
            });
        }
    });
    Ok(Dienst { basis })
}

async fn beantworten(
    inhalte: &Arc<Inhalte>,
    erwartet: &str,
    a: Request<hyper::body::Incoming>,
) -> Response<Full<Bytes>> {
    let kopf = a.method() == hyper::Method::HEAD;
    if a.method() != hyper::Method::GET && !kopf {
        return leer(405);
    }
    let pfad = a.uri().path();
    // Gleich lange Vergleiche, damit die Antwortzeit nichts über den
    // Schlüssel verrät.
    let Some(abdruck) = schluessel_pruefen(pfad, erwartet) else {
        return leer(404);
    };
    let typ = a
        .uri()
        .query()
        .and_then(|q| q.split('&').find_map(|t| t.strip_prefix("typ=")))
        .map(dekodieren)
        .filter(|t| t.starts_with("video/") || t.starts_with("audio/") || t == "application/mp4")
        .unwrap_or_else(|| "application/octet-stream".into());
    let Some(datei) = inhalte.pfad(&abdruck).filter(|p| p.is_file()) else {
        return leer(404);
    };
    let bereich = a
        .headers()
        .get(hyper::header::RANGE)
        .and_then(|w| w.to_str().ok())
        .map(str::to_owned);
    let gelesen =
        tauri::async_runtime::spawn_blocking(move || lesen(&datei, bereich.as_deref(), kopf)).await;
    match gelesen {
        Ok(Ok(Stueck {
            status,
            von,
            bis,
            gesamt,
            bytes,
        })) => {
            let mut r = Response::builder()
                .status(status)
                .header("Content-Type", typ)
                .header("Accept-Ranges", "bytes")
                .header("Cache-Control", "no-store")
                // Die Oberfläche hat eine andere Herkunft; der Schlüssel im
                // Pfad schützt, nicht die Herkunft. Nötig für <video
                // crossorigin> (Standbild nachreichen).
                .header("Access-Control-Allow-Origin", "*")
                .header("Content-Length", (bis + 1 - von).to_string());
            if status == 206 {
                r = r.header("Content-Range", format!("bytes {von}-{bis}/{gesamt}"));
            }
            r.body(Full::new(bytes)).unwrap_or_else(|_| leer(500))
        }
        Ok(Err(416)) => Response::builder()
            .status(416)
            .body(Full::new(Bytes::new()))
            .unwrap_or_else(|_| leer(500)),
        _ => leer(500),
    }
}

fn schluessel_pruefen(pfad: &str, erwartet: &str) -> Option<String> {
    if pfad.len() <= erwartet.len() {
        return None;
    }
    let (vorn, rest) = pfad.split_at(erwartet.len());
    let gleich = vorn
        .bytes()
        .zip(erwartet.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0;
    (gleich && !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| rest.to_string())
}

struct Stueck {
    status: u16,
    von: u64,
    bis: u64,
    gesamt: u64,
    bytes: Bytes,
}

/// Den gewünschten Abschnitt lesen, höchstens [`STUECK`] Bytes. Ohne
/// `Range` wie `bytes=0-`. Fehler `416`: Abschnitt außerhalb der Datei.
fn lesen(datei: &std::path::Path, bereich: Option<&str>, nur_kopf: bool) -> Result<Stueck, u16> {
    let mut f = std::fs::File::open(datei).map_err(|_| 500u16)?;
    let gesamt = f.metadata().map_err(|_| 500u16)?.len();
    let (von, bis, status) = match bereich.map(abschnitt) {
        None => (0, gesamt.saturating_sub(1), 206),
        Some(Some((von, bis))) => {
            let bis = bis.map_or(gesamt.saturating_sub(1), |b| {
                b.min(gesamt.saturating_sub(1))
            });
            let (von, bis) = match von {
                Some(v) => (v, bis),
                // `bytes=-500`: die letzten 500 Bytes.
                None => (
                    gesamt.saturating_sub(bis.saturating_add(1).min(gesamt)),
                    gesamt.saturating_sub(1),
                ),
            };
            (von, bis, 206)
        }
        Some(None) => return Err(416),
    };
    if gesamt == 0 || von > bis || von >= gesamt {
        return Err(416);
    }
    let bis = bis.min(von + STUECK - 1);
    let mut bytes = Vec::new();
    if !nur_kopf {
        bytes = vec![0; (bis + 1 - von) as usize];
        f.seek(SeekFrom::Start(von)).map_err(|_| 500u16)?;
        f.read_exact(&mut bytes).map_err(|_| 500u16)?;
    }
    Ok(Stueck {
        status,
        von,
        bis,
        gesamt,
        bytes: Bytes::from(bytes),
    })
}

/// `bytes=A-B`, `bytes=A-` oder `bytes=-N` (dann `(None, Some(N))`). Mehrere
/// Abschnitte auf einmal fragen Player nicht; die gelten als ungültig.
fn abschnitt(kopf: &str) -> Option<(Option<u64>, Option<u64>)> {
    let rest = kopf.trim().strip_prefix("bytes=")?;
    if rest.contains(',') {
        return None;
    }
    let (a, b) = rest.split_once('-')?;
    let a = a.trim();
    let b = b.trim();
    match (a.is_empty(), b.is_empty()) {
        (false, false) => Some((Some(a.parse().ok()?), Some(b.parse().ok()?))),
        (false, true) => Some((Some(a.parse().ok()?), None)),
        (true, false) => Some((None, Some(b.parse::<u64>().ok()?.checked_sub(1)?))),
        (true, true) => None,
    }
}

fn kodieren(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn dekodieren(s: &str) -> String {
    let b = s.as_bytes();
    let mut aus = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(w) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                aus.push(w);
                i += 3;
                continue;
            }
        }
        aus.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&aus).into_owned()
}

fn leer(status: u16) -> Response<Full<Bytes>> {
    Response::builder()
        .status(status)
        .body(Full::new(Bytes::new()))
        .unwrap_or_else(|_| Response::new(Full::new(Bytes::new())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abschnitte_lesen() {
        assert_eq!(abschnitt("bytes=0-"), Some((Some(0), None)));
        assert_eq!(abschnitt("bytes=10-19"), Some((Some(10), Some(19))));
        assert_eq!(abschnitt("bytes=-500"), Some((None, Some(499))));
        assert_eq!(abschnitt("bytes=0-1,5-6"), None);
        assert_eq!(abschnitt("items=0-1"), None);
        assert_eq!(abschnitt("bytes=-"), None);
    }

    #[test]
    fn stuecke_aus_einer_datei() {
        let ordner =
            std::env::temp_dir().join(format!("medienserver-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&ordner).unwrap();
        let datei = ordner.join("v");
        std::fs::write(&datei, (0u8..100).collect::<Vec<_>>()).unwrap();

        let s = lesen(&datei, Some("bytes=10-19"), false).unwrap();
        assert_eq!((s.status, s.von, s.bis, s.gesamt), (206, 10, 19, 100));
        assert_eq!(&s.bytes[..], &(10u8..20).collect::<Vec<_>>()[..]);

        let s = lesen(&datei, Some("bytes=90-"), false).unwrap();
        assert_eq!((s.von, s.bis), (90, 99));

        let s = lesen(&datei, Some("bytes=-5"), false).unwrap();
        assert_eq!((s.von, s.bis), (95, 99));

        let s = lesen(&datei, None, true).unwrap();
        assert_eq!((s.von, s.bis, s.bytes.len()), (0, 99, 0));

        assert_eq!(lesen(&datei, Some("bytes=200-"), false).err(), Some(416));
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    #[test]
    fn schluessel_und_pfad() {
        assert_eq!(
            schluessel_pruefen("/abc/0123ff", "/abc/"),
            Some("0123ff".into())
        );
        assert_eq!(schluessel_pruefen("/abd/0123ff", "/abc/"), None);
        assert_eq!(schluessel_pruefen("/abc/../x", "/abc/"), None);
        assert_eq!(schluessel_pruefen("/abc/", "/abc/"), None);
    }

    #[test]
    fn typ_hin_und_zurueck() {
        assert_eq!(dekodieren(&kodieren("video/mp4")), "video/mp4");
        assert_eq!(kodieren("video/mp4"), "video%2Fmp4");
    }
}
