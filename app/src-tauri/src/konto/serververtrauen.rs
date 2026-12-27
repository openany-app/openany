//! Was der Server behauptet, wird geprueft: ein nachgestellter Server, der
//! Schluessel, Geraete und Inhalte unterschiebt.
use crate::abgleich::servergegenstelle;
use crate::kontakte::adressbuch;
use crate::nachrichten::direktpost;
use crate::nah::nahbefehle;
use crate::projekte::{
    chateinheit, mappenteilen, planungseinheit, projektbefehle, projektchat, projektmerker,
    serverkette,
};
use crate::Zustand;
use openany_direktpost::{Kontoschluessel, Kontosiegel, Schluessel};
use openany_store::{Geprueft, Kontakt, Protokoll};
use openany_sync::Laeufer;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Default)]
struct Boese {
    verzeichnisse: HashMap<String, Value>,
    delta: Value,
    notiztext: String,
    mitgliederliste: Value,
    /// Antwort auf `GET /projects/p1/schluessel`.
    hubschluessel: Value,
    /// Der Hub-Chat; `after_id` gilt.
    nachrichten: Vec<Value>,
    /// Das Board des Hubs; `seit` gilt.
    board: Vec<Value>,
    /// Personenbindungen je Kontoname.
    bindungen: HashMap<String, Value>,
    /// Antwort auf `GET /mappen-freigaben`.
    freigaben: Value,
    /// So viele Anfragen nach einem Verzeichnis scheitern noch (503).
    verzeichnis_weg: usize,
    post: Vec<(String, Value)>,
}

async fn server(b: Arc<StdMutex<Boese>>) -> openany_client::OpenanyClient {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            let b = b.clone();
            tokio::spawn(async move {
                let mut roh = Vec::new();
                let mut puffer = [0u8; 65536];
                let ende = loop {
                    let n = s.read(&mut puffer).await.unwrap();
                    if n == 0 {
                        return;
                    }
                    roh.extend_from_slice(&puffer[..n]);
                    if let Some(i) = roh.windows(4).position(|w| w == b"\r\n\r\n") {
                        break i + 4;
                    }
                };
                let kopf = String::from_utf8_lossy(&roh[..ende]).to_string();
                let laenge: usize = kopf
                    .lines()
                    .find_map(|z| {
                        z.to_lowercase()
                            .strip_prefix("content-length:")
                            .map(|x| x.trim().parse().unwrap())
                    })
                    .unwrap_or(0);
                while roh.len() < ende + laenge {
                    let n = s.read(&mut puffer).await.unwrap();
                    roh.extend_from_slice(&puffer[..n]);
                }
                let erste = kopf.lines().next().unwrap().to_string();
                let koerper: Value = serde_json::from_slice(&roh[ende..]).unwrap_or(Value::Null);
                let mut weg = false;
                let aus: Vec<u8> = {
                    let mut b = b.lock().unwrap();
                    if erste.starts_with("GET /api/nachrichten/schluessel?name=")
                        && b.verzeichnis_weg > 0
                    {
                        b.verzeichnis_weg -= 1;
                        weg = true;
                    }
                    if erste.starts_with("GET /api/nachrichten/schluessel?name=") {
                        let name = erste
                            .split("name=")
                            .nth(1)
                            .unwrap()
                            .split(' ')
                            .next()
                            .unwrap();
                        b.verzeichnisse
                            .get(name)
                            .cloned()
                            .unwrap_or(json!({"konto": null, "geraete": []}))
                            .to_string()
                            .into_bytes()
                    } else if erste.starts_with("PUT /api/nachrichten/schluessel ") {
                        json!({"geraet": 1, "name": "Anna"})
                            .to_string()
                            .into_bytes()
                    } else if erste.starts_with("GET /api/nachrichten/kisten") {
                        json!({"kisten": []}).to_string().into_bytes()
                    } else if erste.starts_with("GET /api/delta") {
                        b.delta.to_string().into_bytes()
                    } else if erste.starts_with("GET /api/sync/content") {
                        b.notiztext.clone().into_bytes()
                    } else if erste.starts_with("GET /api/projects/p1/mitgliederliste ") {
                        json!({"liste": b.mitgliederliste}).to_string().into_bytes()
                    } else if erste.starts_with("GET /api/projects/p1/schluessel ") {
                        b.hubschluessel.to_string().into_bytes()
                    } else if erste.starts_with("GET /api/projects/p1/messages?after_id=") {
                        json!({"messages": seit(&erste, "after_id=", &b.nachrichten, "id")})
                            .to_string()
                            .into_bytes()
                    } else if erste.starts_with("GET /api/projects/p1/planung?seit=") {
                        json!({"eintraege": seit(&erste, "seit=", &b.board, "folge")})
                            .to_string()
                            .into_bytes()
                    } else if erste.starts_with("GET /api/personen/bindungen?name=") {
                        let name = erste.split(['=', ' ']).nth(2).unwrap();
                        json!({"bindungen": b.bindungen.get(name)})
                            .to_string()
                            .into_bytes()
                    } else if erste.starts_with("GET /api/mappen-freigaben ") {
                        b.freigaben.to_string().into_bytes()
                    } else {
                        b.post.push((erste, koerper));
                        json!({"id": 7}).to_string().into_bytes()
                    }
                };
                let k = format!("HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if weg { "503 Service Unavailable" } else { "200 OK" }, aus.len());
                s.write_all(k.as_bytes()).await.unwrap();
                s.write_all(&aus).await.unwrap();
                let _ = s.shutdown().await;
            });
        }
    });
    openany_client::OpenanyClient::neu(format!("http://127.0.0.1:{port}"), "probe").unwrap()
}

/// Was nach der Marke in der Adresse kommt.
fn seit<'a>(erste: &str, frage: &str, alle: &'a [Value], feld: &str) -> Vec<&'a Value> {
    let nach: i64 = erste
        .split(frage)
        .nth(1)
        .and_then(|r| r.split([' ', '&']).next())
        .unwrap()
        .parse()
        .unwrap();
    alle.iter()
        .filter(|m| m[feld].as_i64().unwrap() > nach)
        .collect()
}

/// Annas Geraet, fertig eingerichtet; der Server nennt sie zunaechst ehrlich.
fn anna(b: &Arc<StdMutex<Boese>>) -> (Arc<Zustand>, Kontoschluessel, tempfile::TempDir) {
    let o = tempfile::tempdir().unwrap();
    let z = Zustand::oeffnen(o.path().join("d"), o.path().join("c")).unwrap();
    let s = direktpost::schluessel(&z).unwrap();
    let mut k = Kontoschluessel::neu();
    let siegel = Kontosiegel::erzeugen().unwrap();
    k.siegel_setzen(siegel.clone());
    openany_konto::konto_merken(z.as_ref(), &k).unwrap();
    let (age, ed) = s.oeffentlich();
    b.lock().unwrap().verzeichnisse.insert(
        "Anna".into(),
        json!({
            "konto": {"version": 1, "age": k.oeffentlich(), "siegel": siegel.oeffentlich()},
            "geraete": [{"geraet": 1, "age": age, "ed25519": ed, "aktiv": true, "freigegeben": true,
                "siegel": siegel.geraet_siegeln(&age, &ed)}],
        }),
    );
    (z, k, o)
}

/// Ein fremdes Konto, frisch eingerichtet: mit eigenem, neuem Siegel.
fn konto_json(k: &Kontoschluessel) -> Value {
    konto_von(&Kontosiegel::erzeugen().unwrap(), 1, k)
}

/// Das Konto zu `siegel`, wie ein ehrlicher Server es nennt.
fn konto_von(siegel: &Kontosiegel, fassung: u32, k: &Kontoschluessel) -> Value {
    let age = k.oeffentlich();
    json!({"konto": {"version": fassung, "age": age, "siegel": siegel.oeffentlich(),
        "unterschrift": siegel.konto_unterschreiben(fassung, &age)}, "geraete": []})
}

fn nennt(b: &Arc<StdMutex<Boese>>, name: &str, konto: Value) {
    b.lock().unwrap().verzeichnisse.insert(name.into(), konto);
}

/// So viele Direktnachrichten kamen beim Server an.
fn angekommen(b: &Arc<StdMutex<Boese>>) -> usize {
    let b = b.lock().unwrap();
    b.post
        .iter()
        .filter(|(p, _)| p.starts_with("POST /api/messages"))
        .count()
}

fn letzte(b: &Arc<StdMutex<Boese>>, pfad: &str) -> Value {
    let b = b.lock().unwrap();
    b.post
        .iter()
        .rev()
        .find(|(p, _)| p.contains(pfad))
        .unwrap_or_else(|| panic!("{pfad} kam nicht"))
        .1
        .clone()
}

/// Ben, dessen Sicherheitsnummer zu `age` Anna verglichen hat.
async fn ben_geprueft(z: &Zustand, age: Option<String>) {
    let ben = Kontakt {
        uuid: "00000000-0000-4000-8000-000000000001".into(),
        anzeigename: "Ben".into(),
        geprueft: age
            .map(|age| Geprueft {
                name: "Ben".into(),
                age,
            })
            .into_iter()
            .collect(),
        ..Default::default()
    };
    z.speicher
        .lock()
        .await
        .kontakt_schreiben(&ben, Protokoll::Merken)
        .unwrap();
}

/// Nennt der Server fuer das eigene Konto einen fremden Schluessel, liest er
/// damit nicht mit -- die eigene Kopie geht an den Schluessel von hier.
#[tokio::test]
async fn die_eigene_kopie_geht_an_den_eigenen_schluessel() {
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, echt, _o) = anna(&b);
    let c = server(b.clone()).await;
    let (ben, spion) = (Kontoschluessel::neu(), Kontoschluessel::neu());
    {
        let mut b = b.lock().unwrap();
        b.verzeichnisse.insert("Ben".into(), konto_json(&ben));
        b.verzeichnisse.get_mut("Anna").unwrap()["konto"]["age"] = spion.oeffentlich().into();
    }
    direktpost::senden(&z, &c, "Ben", "geheim", None)
        .await
        .unwrap();
    let inhalt = letzte(&b, "/messages")["inhalt"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(spion.entschluesseln_b64(&inhalt).is_err());
    assert!(ben.entschluesseln_b64(&inhalt).is_ok());
    assert!(echt.entschluesseln_b64(&inhalt).is_ok());
}

/// Eine verglichene Nummer gilt vor dem Senden, nicht erst danach.
#[tokio::test]
async fn an_eine_geaenderte_nummer_geht_nichts_hinaus() {
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, _, _o) = anna(&b);
    let c = server(b.clone()).await;
    let (ben, spion) = (Kontoschluessel::neu(), Kontoschluessel::neu());
    ben_geprueft(&z, Some(ben.oeffentlich())).await;
    b.lock()
        .unwrap()
        .verzeichnisse
        .insert("Ben".into(), konto_json(&ben));
    direktpost::senden(&z, &c, "Ben", "vorher", None)
        .await
        .unwrap();

    b.lock()
        .unwrap()
        .verzeichnisse
        .insert("Ben".into(), konto_json(&spion));
    // Anders geschrieben ist es derselbe Name.
    b.lock()
        .unwrap()
        .verzeichnisse
        .insert("ben".into(), konto_json(&spion));
    b.lock().unwrap().post.clear();
    let e = direktpost::senden(&z, &c, "ben", "geheim", None)
        .await
        .unwrap_err();
    assert!(direktpost::nummer_geaendert(&e.to_string()), "{e}");
    assert!(b
        .lock()
        .unwrap()
        .post
        .iter()
        .all(|(p, _)| !p.contains("/messages")));

    // Ohne Vergleich uebernommen: Anna hat entschieden, es geht wieder.
    let (gezeigt, _) = direktpost::sicherheit(&z, &c, "Ben").await.unwrap();
    direktpost::uebernehmen(&z, &c, "Ben", &gezeigt.nummer.unwrap())
        .await
        .unwrap();
    direktpost::senden(&z, &c, "Ben", "danach", None)
        .await
        .unwrap();
}

/// Ein Schluessel zaehlt nur mit der Unterschrift seines Kontos -- auch wenn
/// nie jemand die Nummer verglichen hat.
#[tokio::test]
async fn ohne_unterschrift_geht_nichts_hinaus() {
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, _, _o) = anna(&b);
    let c = server(b.clone()).await;
    let siegel = Kontosiegel::erzeugen().unwrap();
    let (ben, neu, spion) = (
        Kontoschluessel::neu(),
        Kontoschluessel::neu(),
        Kontoschluessel::neu(),
    );
    let fehlt = |r: Result<Value, openany_client::OpenanyError>| {
        crate::nachrichten::postausgang::schluessel_fehlt(&r.unwrap_err())
    };

    // Noch gar kein Schluessel, dann einer ohne Unterschrift.
    assert!(fehlt(direktpost::senden(&z, &c, "Ben", "x", None).await));
    let mut ohne = konto_von(&siegel, 1, &ben);
    ohne["konto"]["unterschrift"] = Value::Null;
    nennt(&b, "Ben", ohne);
    assert!(fehlt(direktpost::senden(&z, &c, "Ben", "x", None).await));

    // Der Server tauscht nur den Schluessel aus.
    let mut getauscht = konto_von(&siegel, 1, &ben);
    getauscht["konto"]["age"] = spion.oeffentlich().into();
    nennt(&b, "Ben", getauscht);
    assert!(fehlt(direktpost::senden(&z, &c, "Ben", "x", None).await));
    assert_eq!(angekommen(&b), 0);

    // Ein Wechsel, den das Konto unterschreibt, geht ohne Rueckfrage durch ...
    for (fassung, k) in [(1, &ben), (2, &neu)] {
        nennt(&b, "Ben", konto_von(&siegel, fassung, k));
        direktpost::senden(&z, &c, "Ben", "x", None).await.unwrap();
    }
    assert_eq!(angekommen(&b), 2);
    // ... zurueck zum abgeloesten Schluessel nicht.
    nennt(&b, "Ben", konto_von(&siegel, 1, &ben));
    assert!(fehlt(direktpost::senden(&z, &c, "Ben", "x", None).await));
    assert_eq!(angekommen(&b), 2);
}

/// Ein neues Kontosiegel haelt auf, auch ohne frueheren Vergleich -- bis Anna
/// den neuen Schluessel uebernimmt.
#[tokio::test]
async fn ein_neues_konto_unter_altem_namen_haelt_auf() {
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, _, _o) = anna(&b);
    let c = server(b.clone()).await;
    nennt(&b, "Ben", konto_json(&Kontoschluessel::neu()));
    direktpost::senden(&z, &c, "Ben", "x", None).await.unwrap();

    nennt(&b, "Ben", konto_json(&Kontoschluessel::neu()));
    let e = direktpost::senden(&z, &c, "Ben", "x", None)
        .await
        .unwrap_err();
    assert!(direktpost::nummer_geaendert(&e.to_string()), "{e}");
    let (gezeigt, _) = direktpost::sicherheit(&z, &c, "Ben").await.unwrap();
    assert_eq!(gezeigt.stand, "geaendert");
    let nummer = gezeigt.nummer.unwrap();

    // Zwischen Zeigen und Uebernehmen nennt der Server wieder ein anderes.
    nennt(&b, "Ben", konto_json(&Kontoschluessel::neu()));
    let e = direktpost::uebernehmen(&z, &c, "Ben", &nummer)
        .await
        .unwrap_err();
    assert!(direktpost::nummer_geaendert(&e), "{e}");
    assert!(direktpost::senden(&z, &c, "Ben", "x", None).await.is_err());

    let (gezeigt, _) = direktpost::sicherheit(&z, &c, "Ben").await.unwrap();
    let danach = direktpost::uebernehmen(&z, &c, "Ben", &gezeigt.nummer.unwrap())
        .await
        .unwrap();
    assert_eq!(danach.stand, "offen");
    direktpost::senden(&z, &c, "Ben", "x", None).await.unwrap();
    assert_eq!(angekommen(&b), 2);
}

/// Uebernehmen ohne Vergleich vergisst nicht, welche Fassung schon galt.
#[tokio::test]
async fn uebernehmen_nimmt_keinen_abgeloesten_schluessel() {
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, _, _o) = anna(&b);
    let c = server(b.clone()).await;
    let siegel = Kontosiegel::erzeugen().unwrap();
    let (alt, neu) = (Kontoschluessel::neu(), Kontoschluessel::neu());
    nennt(&b, "Ben", konto_von(&siegel, 2, &neu));
    ben_geprueft(&z, Some(neu.oeffentlich())).await;
    direktpost::senden(&z, &c, "Ben", "x", None).await.unwrap();

    nennt(&b, "Ben", konto_von(&siegel, 1, &alt));
    let (gezeigt, _) = direktpost::sicherheit(&z, &c, "Ben").await.unwrap();
    assert_eq!(gezeigt.stand, "geaendert");
    direktpost::uebernehmen(&z, &c, "Ben", &gezeigt.nummer.unwrap())
        .await
        .unwrap();
    assert!(direktpost::senden(&z, &c, "Ben", "x", None).await.is_err());
    assert_eq!(angekommen(&b), 1);
}

/// Was am Schluessel des Empfaengers liegt, wartet und geht von selbst
/// hinaus, sobald er da ist.
#[tokio::test]
async fn wartende_gehen_hinaus_sobald_der_schluessel_da_ist() {
    use crate::nachrichten::postausgang;
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, _, _o) = anna(&b);
    let c = server(b.clone()).await;
    postausgang::einreihen(&z, "Ben", "erste", None);
    assert_eq!(
        postausgang::hinausschicken(&z, &c, postausgang::alle).await,
        1
    );
    let grund = postausgang::alle(&z)[0].fehler.clone();
    assert!(grund.is_some());
    // Unveraendert: nichts Neues zu zeigen, und der Grund bleibt.
    assert_eq!(
        postausgang::hinausschicken(&z, &c, postausgang::faellige).await,
        0
    );
    assert_eq!(postausgang::alle(&z)[0].fehler, grund);

    nennt(&b, "Ben", konto_json(&Kontoschluessel::neu()));
    assert_eq!(
        postausgang::hinausschicken(&z, &c, postausgang::faellige).await,
        1
    );
    assert!(postausgang::alle(&z).is_empty());
    assert_eq!(angekommen(&b), 1);
}

/// Minutentakt und Hintergrundlauf treffen sich: Es geht trotzdem nur eine
/// hinaus.
#[tokio::test]
async fn zwei_gaenge_zugleich_schicken_nichts_doppelt() {
    use crate::nachrichten::postausgang;
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, _, _o) = anna(&b);
    let c = server(b.clone()).await;
    nennt(&b, "Ben", konto_json(&Kontoschluessel::neu()));
    postausgang::einreihen(&z, "Ben", "einmal", None);
    let (eins, zwei) = tokio::join!(
        postausgang::hinausschicken(&z, &c, postausgang::alle),
        postausgang::hinausschicken(&z, &c, postausgang::alle),
    );
    assert_eq!(eins + zwei, 1);
    assert_eq!(angekommen(&b), 1);
}

/// In der Kiste liegt das ganze Konto: Sie geht nur an Geraete mit Siegel --
/// und fuer das eigene an den Schluessel von hier.
#[tokio::test]
async fn der_schluesselwechsel_packt_nur_fuer_gesiegelte_geraete() {
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, k, _o) = anna(&b);
    let c = server(b.clone()).await;
    let (schein, tablet) = (
        Schluessel::erzeugen().unwrap(),
        Schluessel::erzeugen().unwrap(),
    );
    let geraet = |id: i64, s: &Schluessel, siegel: Option<String>| {
        let (age, ed) = s.oeffentlich();
        json!({"geraet": id, "age": age, "ed25519": ed, "aktiv": true, "freigegeben": true, "siegel": siegel})
    };
    let (age, ed) = tablet.oeffentlich();
    {
        let mut b = b.lock().unwrap();
        let g = b.verzeichnisse.get_mut("Anna").unwrap()["geraete"]
            .as_array_mut()
            .unwrap();
        g[0]["age"] = schein.oeffentlich().0.into();
        g.push(geraet(
            2,
            &tablet,
            Some(k.siegel().unwrap().geraet_siegeln(&age, &ed)),
        ));
        g.push(geraet(99, &schein, None));
        g.push(geraet(
            98,
            &schein,
            Some(k.siegel().unwrap().geraet_siegeln(&age, &ed)),
        ));
    }
    direktpost::wechseln(&z, &c).await.unwrap();
    let p = letzte(&b, "/nachrichten/konto ");
    let kisten = p["kisten"].as_array().unwrap();
    let ids: Vec<i64> = kisten
        .iter()
        .map(|k| k["geraet"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, [1, 2]);
    let ich = direktpost::schluessel(&z).unwrap();
    let auf = |s: &Schluessel, i: usize| {
        let (c, sig) = (
            kisten[i]["chiffrat"].as_str().unwrap(),
            kisten[i]["signatur"].as_str().unwrap(),
        );
        openany_direktpost::kiste_oeffnen(s, ids[i], 2, c, sig, &ich.oeffentlich().1)
    };
    assert!(auf(&ich, 0).is_ok());
    assert!(auf(&schein, 0).is_err());
    assert!(auf(&tablet, 1).is_ok());
}

/// Lesbare Kontakte und Notizen hat kein eigenes Geraet geschrieben.
#[tokio::test]
async fn lesbares_vom_server_kommt_nicht_an() {
    use openany_sync::Gegenstelle;
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, k, _o) = anna(&b);
    let c = server(b.clone()).await;
    let ben = "00000000-0000-4000-8000-000000000001";
    ben_geprueft(&z, Some("age1echt".into())).await;
    let art = |t: &str, id: &str, action: &str| json!({"type": t, "key": id, "action": action, "title": "x", "name": "x", "updated_at": "2026-01-01T10:00:00Z"});
    {
        let mut b = b.lock().unwrap();
        b.notiztext = "vom Server".into();
        let mut kontakt = art("contact", ben, "upsert");
        kontakt["display_name"] = "Ben".into();
        kontakt["geprueft"] = json!([{"name": "Ben", "age": "age1falsch"}]);
        let mut notiz = art("note", "20260101000002", "upsert");
        notiz["hash"] = openany_client::notizabdruck("vom Server").into();
        notiz["size"] = 10.into();
        let mut alle = vec![kontakt, notiz];
        for t in ["calendar", "event", "file", "image", "album"] {
            alle.push(art(t, "00000000-0000-4000-8000-000000000002", "upsert"));
        }
        alle.push(art(
            "project",
            "00000000-0000-4000-8000-000000000003",
            "upsert",
        ));
        alle.push(art("note", "20260101000009", "delete"));
        b.delta = json!({"cursor": 5, "more": false, "entries": alle});
    }
    let buch = adressbuch::Adressbuch {
        ich: direktpost::schluessel(&z).unwrap(),
        konto: k,
        geraet: 1,
        geraete: HashMap::new(),
    };
    let g = servergegenstelle::ServerGegenstelle::neu(c).mit_adressbuch(Some(buch));
    let d = g.delta(0).await.unwrap();
    let da: Vec<&str> = d.eintraege.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(
        da,
        ["00000000-0000-4000-8000-000000000003", "20260101000009"]
    );
    assert!(g.notiztext("20260101000002").await.is_err());
    assert!(g.kontaktfoto(ben).await.is_err());

    let _ = Laeufer::neu(&*z.speicher, &g, "Probe").lauf().await;
    let s = z.speicher.lock().await;
    assert!(s.notiz("20260101000002").unwrap().is_none());
    assert_eq!(s.kontakt(ben).unwrap().unwrap().geprueft[0].age, "age1echt");
}

/// Das Geraet unterschreibt seinen Kontoschluessel beim Einrichten -- nie
/// einen, den nur der Server nennt.
#[tokio::test]
async fn unterschrieben_wird_nur_der_eigene_kontoschluessel() {
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, k, _o) = anna(&b);
    let c = server(b.clone()).await;
    let ehrlich = b.lock().unwrap().verzeichnisse["Anna"].clone();

    b.lock().unwrap().verzeichnisse.get_mut("Anna").unwrap()["konto"]["age"] =
        Kontoschluessel::neu().oeffentlich().into();
    openany_konto::bereit(z.as_ref(), &c).await.unwrap();
    assert!(b.lock().unwrap().post.is_empty());

    b.lock()
        .unwrap()
        .verzeichnisse
        .insert("Anna".into(), ehrlich);
    openany_konto::bereit(z.as_ref(), &c).await.unwrap();
    let p = letzte(&b, "/nachrichten/konto/unterschrift");
    openany_direktpost::kontounterschrift_pruefen(
        &k.siegel().unwrap().oeffentlich(),
        1,
        &k.oeffentlich(),
        p["siegel"].as_str().unwrap(),
    )
    .unwrap();
    assert_eq!(p["version"], 1);
}

/// Wer einen Hub selbst verlaesst, schickt den eigenen Austritt mit. Mit dem
/// Grabstein zurueck, belegt er ihn; ohne ihn bliebe der Hub vor Ort.
#[tokio::test]
async fn der_eigene_austritt_geht_mit_und_belegt_den_grabstein() {
    use openany_nahbereich::{Gastgeber, Identitaet, Mitgliederliste, Person};
    use openany_sync::Gegenstelle;
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, _k, _o) = anna(&b);
    let ich = nahbefehle::geraet_identitaet(&z).unwrap();
    let person = Person::neu(&ich, "Tablet").unwrap();
    z.gastgeber.person_merken(person.clone());

    // Bens Hub, in den Anna eingeladen wurde.
    let ben_tel = Identitaet::erzeugen().unwrap();
    let ben = Person::neu(&ben_tel, "Telefon").unwrap();
    let mut liste = Mitgliederliste::gruenden(&ben_tel, &ben, "p1").unwrap();
    liste
        .eintragen(
            &ben_tel,
            "beitritt",
            &person.personen_id,
            "Anna",
            openany_nahbereich::mitglieder::MITGLIED,
            &ich.fingerabdruck,
        )
        .unwrap();
    let gemerkt = serde_json::to_string(&liste).unwrap();
    {
        let s = z.speicher.lock().await;
        s.projekt_schreiben(&openany_store::Projekt {
            uuid: "p1".into(),
            name: "Garten".into(),
            rolle: "member".into(),
            geaendert_at: String::new(),
            mitgliederliste: None,
            auf_server: true,
        })
        .unwrap();
        s.projekt_server_kette_schreiben("p1", &gemerkt).unwrap();
    }
    b.lock().unwrap().mitgliederliste = serde_json::to_value(&liste).unwrap();
    let c = server(b.clone()).await;

    projektbefehle::selbst_gehen(&z, &c, "p1", 7).await.unwrap();
    assert!(z.speicher.lock().await.projekt("p1").unwrap().is_none());

    // Auf einem anderen eigenen Geraet: der Grabstein mit und ohne Austritt.
    let austritt = letzte(&b, "/projects/p1/members/7")["austritt"].clone();
    let g = servergegenstelle::ServerGegenstelle::neu(c).mit_zustand(z.clone());
    let grabstein = |l: Value| {
        openany_client::Eintrag::neu(
            openany_client::Art::aus("project"),
            "p1",
            openany_client::Was::Fort,
        )
        .mit("mitgliederliste", l)
    };
    let ohne = serde_json::to_value(&liste).unwrap();
    let mut mit = ohne.clone();
    mit["eintraege"].as_array_mut().unwrap().push(austritt);
    let gemerkt = [gemerkt];
    assert!(g
        .projekt_fort_belegt(&grabstein(mit), &gemerkt)
        .await
        .unwrap());
    assert!(!g
        .projekt_fort_belegt(&grabstein(ohne), &gemerkt)
        .await
        .unwrap());
}

/// Loest Ben seinen Hub von einem weiteren Geraet auf, muss sein Konto dafuer
/// buergen. Laesst es sich gerade nicht fragen, ist das kein Nein -- sonst
/// bliebe der Hub hier fuer immer stehen.
#[tokio::test]
async fn eine_aufloesung_wartet_auf_das_verzeichnis() {
    use openany_nahbereich::{Gastgeber, Identitaet, Mitgliederliste, Person};
    use openany_sync::Gegenstelle;
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, _k, _o) = anna(&b);
    let ich = nahbefehle::geraet_identitaet(&z).unwrap();
    let person = Person::neu(&ich, "Tablet").unwrap();
    z.gastgeber.person_merken(person.clone());

    let (tel, mac) = (
        Identitaet::erzeugen().unwrap(),
        Identitaet::erzeugen().unwrap(),
    );
    let mut ben = Person::neu(&tel, "Telefon").unwrap();
    ben.name = "Ben".into();
    let mut liste = Mitgliederliste::gruenden(&tel, &ben, "p1").unwrap();
    liste
        .eintragen(
            &tel,
            "beitritt",
            &person.personen_id,
            "Anna",
            openany_nahbereich::mitglieder::MITGLIED,
            &ich.fingerabdruck,
        )
        .unwrap();
    let gemerkt = [serde_json::to_string(&liste).unwrap()];
    liste
        .eintragen(
            &mac,
            openany_nahbereich::mitglieder::AUFLOESUNG,
            &ben.personen_id,
            "",
            "",
            &mac.fingerabdruck,
        )
        .unwrap();

    let siegel = Kontosiegel::erzeugen().unwrap();
    let mut geraete = Vec::new();
    let mut bindungen = Vec::new();
    for (nr, ident) in [(2, &tel), (3, &mac)] {
        let s = Schluessel::erzeugen().unwrap();
        let (age, ed) = s.oeffentlich();
        geraete.push(
            json!({"geraet": nr, "age": age, "ed25519": ed, "aktiv": true,
            "freigegeben": true, "siegel": siegel.geraet_siegeln(&age, &ed)}),
        );
        bindungen.push(json!({"geraet": nr, "personen_id": ben.personen_id,
            "fingerabdruck": ident.fingerabdruck,
            "signatur": openany_direktpost::personenbindung_unterschreiben(
                &s, "Ben", nr, &ben.personen_id, &ident.fingerabdruck)}));
    }
    {
        let mut b = b.lock().unwrap();
        b.verzeichnisse.insert(
            "Ben".into(),
            json!({"konto": {"version": 1, "age": Kontoschluessel::neu().oeffentlich(),
                "siegel": siegel.oeffentlich()}, "geraete": geraete}),
        );
        b.bindungen.insert("Ben".into(), bindungen.into());
        b.verzeichnis_weg = usize::MAX;
    }

    let c = server(b.clone()).await;
    let g = servergegenstelle::ServerGegenstelle::neu(c).mit_zustand(z.clone());
    let grabstein = openany_client::Eintrag::neu(
        openany_client::Art::aus("project"),
        "p1",
        openany_client::Was::Fort,
    )
    .mit("mitgliederliste", serde_json::to_value(&liste).unwrap());
    let e = g
        .projekt_fort_belegt(&grabstein, &gemerkt)
        .await
        .unwrap_err();
    assert!(e.voruebergehend());

    b.lock().unwrap().verzeichnis_weg = 0;
    assert!(g.projekt_fort_belegt(&grabstein, &gemerkt).await.unwrap());
}

/// Hub-Schluessel sind je Programm gemerkt, nicht je Zustand: Diese Tests
/// laufen nacheinander.
static EIN_HUB: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Annas eigener Hub „p1" auf openany.de.
struct Hub {
    b: Arc<StdMutex<Boese>>,
    z: Arc<Zustand>,
    c: openany_client::OpenanyClient,
    /// Annas Kontoschluessel.
    k: Kontoschluessel,
    /// Der Hub-Schluessel, dessen Kiste der Server nennt.
    p: Kontoschluessel,
    person: openany_nahbereich::Person,
    liste: openany_nahbereich::Mitgliederliste,
    _o: tempfile::TempDir,
    _einer: tokio::sync::MutexGuard<'static, ()>,
}

impl Hub {
    async fn neu() -> Self {
        use openany_nahbereich::{Gastgeber, Mitgliederliste, Person};
        let _einer = EIN_HUB.lock().await;
        openany_hub::hubschluessel::schluessel_vergessen("p1");
        openany_hub::hubschluessel::zugehoerigkeit_vergessen("p1");
        let b = Arc::new(StdMutex::new(Boese::default()));
        let (z, k, _o) = anna(&b);
        let c = server(b.clone()).await;
        let ich = nahbefehle::geraet_identitaet(&z).unwrap();
        let person = Person::neu(&ich, "Tablet").unwrap();
        z.gastgeber.person_merken(person.clone());
        let liste = Mitgliederliste::gruenden(&ich, &person, "p1").unwrap();
        {
            let s = z.speicher.lock().await;
            let projekt = openany_store::Projekt {
                uuid: "p1".into(),
                name: "Garten".into(),
                rolle: "owner".into(),
                geaendert_at: String::new(),
                mitgliederliste: None,
                auf_server: true,
            };
            s.projekt_schreiben(&projekt).unwrap();
            s.projekt_lokal_schreiben(&projekt, &serde_json::to_string(&liste).unwrap())
                .unwrap();
        }
        let p = Kontoschluessel::neu();
        let h = Hub {
            b,
            z,
            c,
            k,
            p,
            person,
            liste,
            _o,
            _einer,
        };
        h.b.lock().unwrap().mitgliederliste = serde_json::to_value(&h.liste).unwrap();
        h.kiste(&h.p);
        // Den Hub-Schluessel hat dieses Geraet schon.
        projektchat::schluessel(&h.z, &h.c, "p1")
            .await
            .unwrap()
            .unwrap();
        h
    }

    /// Der Server nennt ab jetzt die Kiste mit diesem Hub-Schluessel.
    fn kiste(&self, p: &Kontoschluessel) {
        let s = direktpost::schluessel(&self.z).unwrap();
        let (c, sig) =
            openany_direktpost::projektkiste_packen(&s, p, "p1", 7, &self.k.oeffentlich()).unwrap();
        self.b.lock().unwrap().hubschluessel = json!({"ich": 7, "fehlende": [],
            "fassung": {"version": p.aktuell_fassung()}, "wechsel_faellig": false,
            "kisten": [{"version": p.aktuell_fassung(), "chiffrat": c, "signatur": sig,
                "von_geraet": 1, "von_name": "Anna"}]});
    }

    /// Eine Nachricht im Chat, von einem Geraet dieses Kontos.
    fn schreibt(
        &self,
        id: i64,
        p: &Kontoschluessel,
        konto: (&str, i64, &Schluessel),
        ident: &openany_nahbereich::Identitaet,
        person: &str,
    ) {
        let n = openany_nahbereich::chat::Nachricht::schreiben(
            ident,
            "p1",
            person,
            konto.0,
            &format!("Nachricht {id}"),
        )
        .unwrap();
        let text = json!({"typ": "nachricht", "daten": n}).to_string();
        let (v, version) =
            openany_direktpost::projekt_verschluesseln(konto.2, p, "p1", konto.0, &text).unwrap();
        self.b.lock().unwrap().nachrichten.push(
            json!({"id": id, "user": {"name": konto.0}, "geraet": konto.1,
                "version": version, "inhalt": v.inhalt, "signatur": v.signatur}),
        );
    }

    /// Anna selbst schreibt in den Chat (etwa auf ihrem Tablet).
    fn anna_schreibt(&self, id: i64, p: &Kontoschluessel) {
        self.schreibt(
            id,
            p,
            ("Anna", 1, &direktpost::schluessel(&self.z).unwrap()),
            &nahbefehle::geraet_identitaet(&self.z).unwrap(),
            &self.person.personen_id,
        );
    }

    fn anna_zeichnet(&self, folge: i64, p: &Kontoschluessel) {
        let ich = nahbefehle::geraet_identitaet(&self.z).unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let e = openany_nahbereich::planung::Eintrag::schreiben(
            &ich,
            "p1",
            &id,
            &id,
            "whiteboard",
            &self.person.personen_id,
            Some("{}"),
        )
        .unwrap();
        let (v, version) = openany_direktpost::projektfeld_verschluesseln(
            &direktpost::schluessel(&self.z).unwrap(),
            p,
            "p1",
            &planungseinheit::feld(&id),
            &serde_json::to_string(&e).unwrap(),
        )
        .unwrap();
        self.b
            .lock()
            .unwrap()
            .board
            .push(json!({"folge": folge, "kennung": id, "von_name": "Anna",
                "geraet": 1, "version": version, "inhalt": v.inhalt, "signatur": v.signatur}));
    }

    /// Bens Konto, wie der Server es ab jetzt nennt: ein Geraet unter diesem
    /// Kontosiegel, im Nahbereich `ident`.
    fn ben_hat(
        &self,
        siegel: &Kontosiegel,
        geraet: i64,
        schluessel: &Schluessel,
        ident: &openany_nahbereich::Identitaet,
        ben: &openany_nahbereich::Person,
    ) {
        let (age, ed) = schluessel.oeffentlich();
        let mut b = self.b.lock().unwrap();
        b.verzeichnisse.insert(
            "Ben".into(),
            json!({"konto": {"version": 1, "age": Kontoschluessel::neu().oeffentlich(),
                "siegel": siegel.oeffentlich()},
                "geraete": [{"geraet": geraet, "age": age, "ed25519": ed, "aktiv": true,
                    "freigegeben": true, "siegel": siegel.geraet_siegeln(&age, &ed)}]}),
        );
        b.bindungen.insert(
            "Ben".into(),
            json!([{"geraet": geraet, "personen_id": ben.personen_id,
                "fingerabdruck": ident.fingerabdruck,
                "signatur": openany_direktpost::personenbindung_unterschreiben(
                    schluessel, "Ben", geraet, &ben.personen_id, &ident.fingerabdruck)}]),
        );
    }

    fn ben_tritt_bei(
        &mut self,
        ident: &openany_nahbereich::Identitaet,
        ben: &openany_nahbereich::Person,
    ) {
        let ich = nahbefehle::geraet_identitaet(&self.z).unwrap();
        self.liste
            .eintragen(
                &ich,
                "beitritt",
                &ben.personen_id,
                "Ben",
                openany_nahbereich::mitglieder::MITGLIED,
                &ident.fingerabdruck,
            )
            .unwrap();
        self.b.lock().unwrap().mitgliederliste = serde_json::to_value(&self.liste).unwrap();
    }

    async fn abgleichen(&self) {
        chateinheit::server_abgleichen(&self.z, &self.c, "p1")
            .await
            .unwrap();
        planungseinheit::abgleichen(&self.z, &self.c, "p1")
            .await
            .unwrap();
    }

    /// Wie viel hier angekommen ist: (Chat, Board).
    async fn da(&self) -> (usize, usize) {
        use openany_nahbereich::projektnah;
        let s = self.z.speicher.lock().await;
        (
            projektnah::chat_lesen(&s, "p1").unwrap().len(),
            projektnah::planung_eintraege_lesen(&s, "p1").unwrap().len(),
        )
    }
}

fn gewechselt(p: &Kontoschluessel) -> Kontoschluessel {
    let mut neu = Kontoschluessel::aus_text(&p.als_text()).unwrap();
    neu.wechseln();
    neu
}

/// Nach einem Schluesselwechsel holt der Lauf den neuen Hub-Schluessel gleich
/// -- und wartet, solange seine Kiste noch nicht da ist.
#[tokio::test]
async fn mit_neuem_hubschluessel_geht_nichts_verloren() {
    let h = Hub::neu().await;
    let neu = gewechselt(&h.p);
    h.anna_schreibt(1, &h.p);
    h.anna_schreibt(2, &neu);
    h.anna_schreibt(3, &h.p);
    h.anna_zeichnet(1, &h.p);
    h.anna_zeichnet(2, &neu);

    h.abgleichen().await;
    assert_eq!(h.da().await, (1, 1), "nur, was vor der neuen Fassung kam");

    h.kiste(&neu);
    h.abgleichen().await;
    assert_eq!(h.da().await, (3, 2));
}

/// Laesst sich gerade nicht pruefen, wer schrieb, wartet der Eintrag auf den
/// naechsten Lauf.
#[tokio::test]
async fn ohne_erreichbares_verzeichnis_geht_nichts_verloren() {
    let h = Hub::neu().await;
    h.anna_schreibt(1, &h.p);
    h.anna_zeichnet(1, &h.p);
    h.b.lock().unwrap().verzeichnis_weg = usize::MAX;
    h.abgleichen().await;
    assert_eq!(h.da().await, (0, 0));

    h.b.lock().unwrap().verzeichnis_weg = 0;
    h.abgleichen().await;
    assert_eq!(h.da().await, (1, 1));
}

/// Was nie gilt, haelt nichts auf: ein unbekanntes Geraet, eine falsche
/// Unterschrift, ein Konto, das nicht zum Hub gehoert.
#[tokio::test]
async fn ungueltiges_haelt_den_abgleich_nicht_auf() {
    let h = Hub::neu().await;
    for id in 1..=4 {
        h.anna_schreibt(id, &h.p);
        h.anna_zeichnet(id, &h.p);
    }
    {
        let mut b = h.b.lock().unwrap();
        b.nachrichten[0]["geraet"] = 99.into();
        b.nachrichten[1]["signatur"] = "x".into();
        b.nachrichten[2]["user"]["name"] = "Mallory".into();
        b.board[0]["geraet"] = 99.into();
        b.board[1]["signatur"] = "x".into();
        b.board[2]["von_name"] = "Mallory".into();
    }
    h.abgleichen().await;
    assert_eq!(h.da().await, (1, 1));
}

/// Wer eben erst beitrat, steht in der gemerkten Mitgliederliste noch nicht.
#[tokio::test]
async fn ein_neues_mitglied_wird_gleich_gelesen() {
    use openany_nahbereich::{Identitaet, Person};
    let mut h = Hub::neu().await;
    let tel = Identitaet::erzeugen().unwrap();
    let ben = Person::neu(&tel, "Telefon").unwrap();
    let bens = Schluessel::erzeugen().unwrap();
    let siegel = Kontosiegel::erzeugen().unwrap();
    h.ben_hat(&siegel, 2, &bens, &tel, &ben);
    // Eine Nachricht von Ben, solange er nicht dazugehoert: Die Liste ist
    // danach gemerkt, und sie sagt Nein.
    h.schreibt(1, &h.p, ("Ben", 2, &bens), &tel, &ben.personen_id);
    h.abgleichen().await;
    assert_eq!(h.da().await.0, 0);

    h.ben_tritt_bei(&tel, &ben);
    h.schreibt(2, &h.p, ("Ben", 2, &bens), &tel, &ben.personen_id);
    h.abgleichen().await;
    assert_eq!(h.da().await.0, 1);
}

/// Richtet ein Mitglied die Schluessel seines Kontos neu ein, zaehlt es hier
/// erst wieder, wenn ein Mensch das gelten laesst. Der Hub nennt es bis
/// dahin, und danach kommt, was es inzwischen schrieb.
#[tokio::test]
async fn nach_dem_uebernehmen_neuer_schluessel_kommt_das_uebergangene() {
    use openany_nahbereich::{Identitaet, Person};
    let mut h = Hub::neu().await;
    let tel = Identitaet::erzeugen().unwrap();
    let ben = Person::neu(&tel, "Telefon").unwrap();
    let alte = Schluessel::erzeugen().unwrap();
    h.ben_hat(&Kontosiegel::erzeugen().unwrap(), 2, &alte, &tel, &ben);
    h.ben_tritt_bei(&tel, &ben);
    h.schreibt(1, &h.p, ("Ben", 2, &alte), &tel, &ben.personen_id);
    h.abgleichen().await;
    assert_eq!(h.da().await.0, 1);
    let offen = || serverkette::neue_schluessel(&h.z, "p1");
    assert!(offen().await.unwrap().is_empty());

    let neue = Schluessel::erzeugen().unwrap();
    h.ben_hat(&Kontosiegel::erzeugen().unwrap(), 3, &neue, &tel, &ben);
    h.schreibt(2, &h.p, ("Ben", 3, &neue), &tel, &ben.personen_id);
    h.anna_schreibt(3, &h.p);
    h.abgleichen().await;
    assert_eq!(h.da().await.0, 2, "Annas ja, Bens nicht");
    assert_eq!(offen().await.unwrap(), ["Ben"]);
    let nachgelesen = h.z.ordner.join("freigaben-nachgelesen");
    std::fs::write(&nachgelesen, b"").unwrap();

    let nummer = direktpost::sicherheit(&h.z, &h.c, "Ben")
        .await
        .unwrap()
        .0
        .nummer
        .unwrap();
    direktpost::uebernehmen(&h.z, &h.c, "Ben", &nummer)
        .await
        .unwrap();
    assert!(offen().await.unwrap().is_empty());
    assert!(!nachgelesen.exists(), "auch die eigenen Freigaben");
    h.abgleichen().await;
    assert_eq!(h.da().await.0, 3);
}

/// Eine Marke ohne Fassung gilt nicht: Was davor liegt, kommt noch einmal --
/// und nur einmal an.
#[tokio::test]
async fn alte_lesemarken_fangen_von_vorn_an() {
    let h = Hub::neu().await;
    h.anna_schreibt(1, &h.p);
    h.anna_zeichnet(1, &h.p);
    {
        let s = h.z.speicher.lock().await;
        projektmerker::merken(&s, "p1", "chat_marke", json!({"id": 1})).unwrap();
        projektmerker::merken(&s, "p1", "planung_marke", json!({"folge": 1})).unwrap();
    }
    h.abgleichen().await;
    assert_eq!(h.da().await, (1, 1));
    let s = h.z.speicher.lock().await;
    assert_eq!(projektmerker::lesemarke(&s, "p1", "chat_marke", "id"), 1);
    assert_eq!(
        projektmerker::lesemarke(&s, "p1", "planung_marke", "folge"),
        1
    );
}

/// Eine Notiz in der eigenen geteilten Mappe, von einem Mitglied: Laesst sich
/// seine Unterschrift gerade nicht pruefen, haelt der Lauf an.
#[tokio::test]
async fn geteiltes_wartet_auf_das_verzeichnis_des_mitglieds() {
    use openany_sync::Gegenstelle;
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, k, _o) = anna(&b);
    let c = server(b.clone()).await;
    let bens = Schluessel::erzeugen().unwrap();
    let siegel = Kontosiegel::erzeugen().unwrap();
    let (age, ed) = bens.oeffentlich();
    let f = mappenteilen::Freigabe {
        uuid: "f1".into(),
        art: "mappe".into(),
        pfad: "Garten".into(),
        wurzel: None,
        schluessel: Kontoschluessel::neu(),
    };
    let notiz = |zk: &str, s: &Kontoschluessel| {
        let inhalt = mappenteilen::NotizInhalt {
            v: 1,
            zk_id: zk.into(),
            title: "Beete".into(),
            folder: Some("Garten".into()),
            content: "Bohnen".into(),
        };
        let (v, version) = mappenteilen::notiz_zu(&bens, "f1", s, &inhalt).unwrap();
        json!({"type": "note", "key": zk, "action": "upsert", "updated_at": "2026-01-01T10:00:00Z",
            "freigabe": "f1", "von_name": "Ben", "geraet": 2, "version": version,
            "inhalt": v.inhalt, "signatur": v.signatur})
    };
    {
        let mut b = b.lock().unwrap();
        b.verzeichnisse.insert(
            "Ben".into(),
            json!({"konto": {"version": 1, "age": Kontoschluessel::neu().oeffentlich(),
                "siegel": siegel.oeffentlich()},
                "geraete": [{"geraet": 2, "age": age, "ed25519": ed, "aktiv": true,
                    "freigegeben": true, "siegel": siegel.geraet_siegeln(&age, &ed)}]}),
        );
        b.delta = json!({"cursor": 5, "more": false, "entries": [
            notiz("20260101000001", &f.schluessel)]});
        b.verzeichnis_weg = 1;
    }
    let buch = adressbuch::Adressbuch {
        ich: direktpost::schluessel(&z).unwrap(),
        konto: k,
        geraet: 1,
        geraete: HashMap::new(),
    };
    let neuer = notiz("20260101000002", &gewechselt(&f.schluessel));
    let g = servergegenstelle::ServerGegenstelle::neu(c)
        .mit_adressbuch(Some(buch))
        .mit_zustand(z.clone())
        .mit_freigaben(vec![f]);
    assert!(g.delta(0).await.is_err());
    assert_eq!(g.delta(0).await.unwrap().eintraege.len(), 1);
    assert_eq!(g.verpasst(), 0);

    // Mit einem Schluessel, den erst der naechste Lauf holt: vorgemerkt.
    b.lock().unwrap().delta["entries"] = json!([neuer]);
    assert_eq!(g.delta(0).await.unwrap().eintraege.len(), 0);
    assert_eq!(g.verpasst(), 1);
    // Ebenso aus einer Mappe, die eben erst geteilt wurde.
    b.lock().unwrap().delta["entries"][0]["freigabe"] = "f2".into();
    assert_eq!(g.delta(0).await.unwrap().eintraege.len(), 0);
    assert_eq!(g.verpasst(), 2);
}

/// Faellt das eigene Verzeichnis aus, heisst das nicht „nichts geteilt":
/// Sonst gingen die Notizen geteilter Mappen mit dem Kontoschluessel hinaus.
#[tokio::test]
async fn eigene_freigaben_fehlen_nicht_still() {
    let b = Arc::new(StdMutex::new(Boese::default()));
    let (z, k, _o) = anna(&b);
    let c = server(b.clone()).await;
    openany_konto::bereit(z.as_ref(), &c).await.unwrap();
    let s = direktpost::schluessel(&z).unwrap();
    let f = Kontoschluessel::neu();
    let (kiste, sig) =
        openany_direktpost::projektkiste_packen(&s, &f, "mappe:f1:konto", 0, &k.oeffentlich())
            .unwrap();
    let mut eine = openany_hub::freigaben::kopf_zu(
        &s,
        "f1",
        &f,
        &openany_hub::freigaben::Kopf {
            v: 1,
            pfad: "Garten".into(),
            name: "Garten".into(),
            wurzel: None,
            zone: None,
        },
    )
    .unwrap();
    eine["uuid"] = "f1".into();
    eine["besitzer_name"] = "Anna".into();
    eine["geraet"] = 1.into();
    eine["kisten"] = json!([{"version": 1, "chiffrat": kiste, "signatur": sig, "von_geraet": 1}]);
    b.lock().unwrap().freigaben = json!({"freigaben": [eine]});

    assert_eq!(mappenteilen::eigene(&z, &c).await.unwrap().len(), 1);
    b.lock().unwrap().verzeichnis_weg = 1;
    assert!(mappenteilen::eigene(&z, &c).await.is_err());
}
