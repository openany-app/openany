//! Der Start: Plugins, was beim Oeffnen der App losgeht, und die Liste der
//! Befehle, die die Oberflaeche rufen kann.

use crate::abgleich::{hintergrunddienste, nahtakt, serverabgleich};
use crate::dateien::{
    ablagebefehle, ablegen, aufserver, bereichswechsel, dateibefehle, dateiordnerbefehle,
    dateiteilen, fotowaechter, galeriebefehle, medien, teilen, uebernahme,
};
use crate::kalender::{caldav, kalenderbefehle, projektkalender, systemkalender};
use crate::kontakte::{kontaktbefehle, systemkontakte};
use crate::konto::{freischalten, kontoanlage, meldungsbefehle, tresor, verbindung, webspeicher};
use crate::nachrichten::{
    anfragen, direktbefehle, direktpost, mailbefehle, nachrichtenbefehle, pgpkontakt, wachdienst,
};
use crate::nah::nahbefehle;
use crate::nah::nahbefehle::nah_starten;
use crate::notizen::{
    anhangbefehle, notizbefehle, notizordnerbefehle, quellenbefehle, sitzungsbefehle, verlinkungen,
};
use crate::projekte::{
    chateinheit, einladungen, mappenteilen, projektbefehle, projektchat, projektschalter,
    projektwhiteboard, serverkette,
};
use crate::sicherung::sicherungsbefehle;
use crate::system::{aktualisierung, neue_version};
use crate::{papierkorbbefehle, startuebersicht, Zustand};
use tauri::{App, Builder, Manager, Wry};

pub(crate) fn starten() {
    mit_befehlen(mit_plugins(Builder::default()).setup(einrichten))
        .build(tauri::generate_context!())
        .expect("The window could not be opened.")
        .run(|_app, _ereignis| {
            // Klick aufs Dock-Symbol, wenn das Fenster versteckt ist.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _ereignis {
                hintergrunddienste::schreibtisch::fenster_zeigen(_app);
            }
        });
}

/// Die Plugins, je nach System.
fn mit_plugins(bau: Builder<Wry>) -> Builder<Wry> {
    // Muss als erstes Plugin stehen: Ein zweiter Start zeigt nur das Fenster
    // des ersten, das vielleicht versteckt im Hintergrund laeuft.
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    let bau = bau.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        hintergrunddienste::schreibtisch::fenster_zeigen(app);
    }));
    let bau = bau.plugin(tauri_plugin_opener::init());
    // Fingerabdruck, Gesicht oder Gerätecode (geraetebestaetigung.rs).
    #[cfg(any(target_os = "android", target_os = "ios", target_os = "macos"))]
    let bau = bau.plugin(tauri_plugin_biometric::init());
    // Die Dialoge des Systems -- nur auf dem Schreibtisch (ablagebefehle.rs).
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let bau = bau
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![hintergrunddienste::schreibtisch::STILLER_START]),
        ))
        .on_window_event(|fenster, ereignis| match ereignis {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                hintergrunddienste::schreibtisch::beim_schliessen(fenster, api);
            }
            tauri::WindowEvent::DragDrop(e) => ablegen::beim_ziehen(fenster, e),
            _ => {}
        });
    bau
}

/// Was beim Oeffnen der App losgeht.
fn einrichten(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    // Derselbe Ordner, den auf Android auch der Auffrischer nennt
    // (`Auffrischer.kt`: dataDir und cacheDir): `app_data_dir` ist
    // dort `getDataDir` ohne Zusatz. Weicht das je ab, oeffnet der
    // Hintergrund eine ZWEITE Datenbank -- und niemand merkt es.
    let ordner = app.path().app_data_dir()?;
    let zwischenspeicher = app.path().app_cache_dir()?;
    let zustand = Zustand::holen(ordner, zwischenspeicher)?;
    app.manage(zustand.clone());

    // Geraete in der Naehe: im Hintergrund, damit das Fenster nicht auf
    // Netz und Zertifikat wartet. Scheitert es (Port belegt, kein
    // Netz), laeuft das Programm ohne -- und sagt, warum.
    tauri::async_runtime::spawn(nah_starten(zustand.clone()));
    // Eine eben eingespielte Sicherung mit Ausweis: tauschen
    // (docs/plan-registrierung-app.md, A2). Oder ein Konto, dessen
    // Anlegen unterbrochen wurde: zu Ende bringen.
    tauri::async_runtime::spawn({
        let zustand = zustand.clone();
        async move {
            kontoanlage::tauschen_falls_faellig(zustand.clone()).await;
            if let Err(e) = kontoanlage::fortsetzen(&zustand).await {
                eprintln!("Konto anlegen: noch offen: {e}");
            }
        }
    });
    // Zugaenge reisen nur noch in der Naehe (docs/plan-geheimnisse-laufend.md,
    // K6-5): der Schluessel des Geheimnis-Platzes auf openany.de geht;
    // seine Merkliste raeumt datenordner::verwaistes_wegraeumen weg.
    let _ = tresor::ablage(zustand.ordner.join("ausweise").join("geheimnisplatz")).vergessen();
    tauri::async_runtime::block_on(dateibefehle::regel_festlegen(&zustand));
    nahtakt::starten(zustand.clone());

    // Auffrischen und Wachdienst auf dem Schreibtisch, solange das
    // Programm laeuft (hintergrunddienste.rs). Unter Android plant das
    // System beides.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    hintergrunddienste::schreibtisch::starten(app.handle(), &zustand);
    // Mappen, die mit einem Ordner verbunden sind (notizordnerbefehle.rs).
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    notizordnerbefehle::schreibtisch::starten(app.handle(), &zustand);
    // Ordner, die mit Dateien oder Dokumenten verbunden sind (D4).
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    dateiordnerbefehle::schreibtisch::starten(app.handle(), &zustand);
    // Neue Version? Dann ein Hinweis in den Nachrichten (neue_version.rs).
    neue_version::beim_start(app.handle().clone(), zustand.clone());

    // Nachrichten: Ist ein Matrix-Konto verbunden, gleich abgleichen
    // -- im Hintergrund, ein Homeserver darf das Fenster nicht aufhalten.
    tauri::async_runtime::spawn(nachrichtenbefehle::starten(
        app.handle().clone(),
        zustand.clone(),
    ));
    // Eine Übernahme vom letzten Mal fortsetzen.
    uebernahme::beim_start(app.handle(), &zustand);
    // Neue Fotos automatisch (D5): Wächter einplanen, Verschlucktes nachholen.
    fotowaechter::beim_start(app.handle(), &zustand);
    // Der Kalenderdienst für andere Programme (K5, nur Desktop).
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    caldav::beim_start(&zustand);
    // Kalender im Kalender des Telefons (K1).
    #[cfg(target_os = "android")]
    systemkalender::beim_start(&zustand);
    // Kontakte im Adressbuch des Telefons (K4).
    #[cfg(target_os = "android")]
    systemkontakte::beim_start(&zustand);
    // E-Mail: ist ein Postfach verbunden, im Hintergrund abholen.
    tauri::async_runtime::spawn(mailbefehle::starten(app.handle().clone(), zustand));

    Ok(())
}

/// Alles, was die Oberflaeche mit `invoke` rufen kann.
fn mit_befehlen(bau: Builder<Wry>) -> Builder<Wry> {
    bau.invoke_handler(tauri::generate_handler![
        // Abgleich mit openany.de
        hintergrunddienste::hintergrund_lage,
        hintergrunddienste::hintergrund_setzen,
        serverabgleich::abgleichen,
        serverabgleich::bestand_neu_holen,
        // Konto, Geräte und Geheimnisse
        freischalten::freischaltung_beginnen,
        freischalten::freischaltung_laeuft,
        freischalten::freischaltung_schritt,
        freischalten::freischaltung_abbrechen,
        freischalten::freischaltanfragen,
        freischalten::anfrage_freischalten,
        freischalten::fremde_anmeldung_bestaetigen,
        freischalten::anfrage_ablehnen,
        kontoanlage::konto_anlegen_beginnen,
        kontoanlage::konto_anlegen_stand,
        kontoanlage::konto_anlegen_abbrechen,
        kontoanlage::konto_fristen,
        kontoanlage::konto_abschied,
        kontoanlage::konto_bestaetigen,
        kontoanlage::konto_aktiv,
        kontoanlage::sicherung_anbieten,
        meldungsbefehle::meldungen_lesen,
        meldungsbefehle::meldung_antworten,
        meldungsbefehle::meldung_stand_setzen,
        verbindung::lage,
        verbindung::einstellungen_speichern,
        verbindung::openany_verbinden,
        verbindung::kopplung_laeuft,
        verbindung::kopplung_abholen,
        verbindung::abmelden,
        verbindung::app_mindestversion,
        verbindung::rechtstext_holen,
        webspeicher::webspeicher_stand_melden,
        webspeicher::webspeicher_mitgebracht,
        // Geräte in der Nähe
        nahbefehle::nah_lage,
        nahbefehle::nah_suchen,
        nahbefehle::nah_koppeln,
        nahbefehle::nah_koppeln_eintippen,
        nahbefehle::nah_koppeln_schliessen,
        nahbefehle::nah_vergessen,
        nahbefehle::nah_person_name,
        nahbefehle::nah_einladen,
        nahbefehle::nah_einladung_bestaetigen,
        nahbefehle::nah_einladung_abbrechen,
        nahbefehle::nah_abgleichen,
        // Nachrichten
        direktbefehle::nah_nachricht_ziele,
        direktbefehle::nah_blockieren,
        direktbefehle::nah_anfragen,
        direktbefehle::nah_anfragen_erlauben,
        direktbefehle::nah_kontakt_bestaetigen,
        anfragen::nachrichten_anfragen,
        anfragen::nachrichten_annehmen,
        anfragen::nachrichten_blockieren,
        anfragen::nachrichten_freigeben,
        anfragen::nachrichten_blockierte,
        einladungen::hub_einladung_beantworten,
        direktpost::nachrichtenschluessel_lage,
        direktpost::nachrichtenschluessel_ablehnen,
        direktpost::nachrichtenschluessel_zurueckziehen,
        direktpost::nachrichtenschluessel_wechseln,
        direktpost::konto_loeschen,
        direktpost::support_senden,
        direktpost::sicherheitsnummer,
        direktpost::sicherheitsnummer_bestaetigen,
        direktpost::sicherheitsnummer_aufheben,
        direktpost::sicherheitsnummer_uebernehmen,
        direktpost::sicherheitsnummer_stand,
        direktpost::sicherheitsnummern_geaendert,
        mailbefehle::mail_lage,
        mailbefehle::mail_server_finden,
        mailbefehle::mail_verbinden,
        mailbefehle::mail_trennen,
        mailbefehle::mail_abholen,
        mailbefehle::mail_standard,
        mailbefehle::mail_spam,
        mailbefehle::mail_kein_spam,
        mailbefehle::mail_spam_loeschen,
        mailbefehle::mail_pgp_erzeugen,
        mailbefehle::mail_pgp_einlesen,
        mailbefehle::mail_pgp_entfernen,
        mailbefehle::mail_pgp_status,
        mailbefehle::mail_pgp_ausfuhr,
        mailbefehle::mail_pgp_oeffentlich,
        mailbefehle::mail_senden,
        nachrichtenbefehle::nachrichten_lage,
        nachrichtenbefehle::nachrichten_anmelden,
        nachrichtenbefehle::nachrichten_wartend_anmelden,
        nachrichtenbefehle::nachrichten_wartend_verwerfen,
        nachrichtenbefehle::nachrichten_abmelden,
        nachrichtenbefehle::matrix_sitzungen_von,
        nachrichtenbefehle::matrix_sitzungen_abmelden,
        nachrichtenbefehle::matrix_bestaetigung,
        nachrichtenbefehle::matrix_bestaetigen,
        nachrichtenbefehle::matrix_sicherung_anlegen,
        nachrichtenbefehle::nachrichten_standard,
        nachrichtenbefehle::nachrichten_liste,
        nachrichtenbefehle::nachrichten_unterhaltungen,
        nachrichtenbefehle::nachricht_senden,
        nachrichtenbefehle::nachrichten_nachsenden,
        nachrichtenbefehle::nachricht_anhang_senden,
        nachrichtenbefehle::nachricht_anhang,
        nachrichtenbefehle::nachrichten_anhang_grenze,
        nachrichtenbefehle::nachricht_gelesen,
        nachrichtenbefehle::nachricht_loeschen,
        pgpkontakt::kontakt_pgp_suchen,
        pgpkontakt::kontakt_pgp_datei,
        pgpkontakt::kontakt_pgp_handeln,
        pgpkontakt::mail_als_kontakt,
        wachdienst::fenster_sichtbar,
        // Notizen
        anhangbefehle::notizbuch_anhang_beginnen,
        anhangbefehle::notizbuch_anhang_fertig,
        anhangbefehle::notizbuch_anhang_oeffnen,
        notizbefehle::notizbuch_liste,
        notizbefehle::notizbuch_notiz,
        notizbefehle::notizbuch_anlegen,
        notizbefehle::notizbuch_aendern,
        notizbefehle::notizbuch_mappen,
        notizbefehle::notizbuch_anhaenge,
        notizbefehle::notizbuch_mappe_anlegen,
        notizbefehle::notizbuch_mappe_umbenennen,
        notizbefehle::notizbuch_druckfassung_setzen,
        notizbefehle::notizbuch_mappe_loeschen,
        notizbefehle::notizbuch_titel,
        notizbefehle::notizbuch_aufloesen,
        notizbefehle::notizbuch_tags,
        notizbefehle::notizbuch_rueckverweise,
        notizbefehle::notizbuch_graph,
        notizbefehle::notiz_papierkorb,
        notizordnerbefehle::notizordner_liste,
        notizordnerbefehle::notizordner_verbinden,
        notizordnerbefehle::notizordner_trennen,
        notizordnerbefehle::notizordner_zeigen,
        quellenbefehle::notizbuch_quellen_lesen,
        quellenbefehle::notizbuch_quellen_speichern,
        sitzungsbefehle::sitzung_beitreten,
        sitzungsbefehle::sitzung_senden,
        sitzungsbefehle::sitzung_warten,
        sitzungsbefehle::sitzung_zusammenfassen,
        sitzungsbefehle::sitzung_speichern,
        sitzungsbefehle::sitzung_verlassen,
        verlinkungen::notizbuch_verlinkungen,
        verlinkungen::notizbuch_verlinkung_entfernen,
        // Kalender
        caldav::kalenderdienst_stand,
        caldav::kalenderdienst_setzen,
        caldav::kalenderdienst_neues_kennwort,
        kalenderbefehle::kalenderbuch_kalender,
        kalenderbefehle::kalenderbuch_kalender_anlegen,
        kalenderbefehle::kalenderbuch_kalender_aendern,
        kalenderbefehle::kalenderbuch_kalender_loeschen,
        kalenderbefehle::kalenderbuch_abo_auffrischen,
        kalenderbefehle::kalenderbuch_ics_einlesen,
        kalenderbefehle::kalenderbuch_ics,
        kalenderbefehle::kalenderbuch_termine,
        kalenderbefehle::kalenderbuch_termin_speichern,
        kalenderbefehle::termin_papierkorb,
        projektkalender::projekt_kalender,
        projektkalender::projekt_kalender_teilen,
        projektkalender::projekt_kalender_beenden,
        systemkalender::systemkalender_stand,
        systemkalender::systemkalender_setzen,
        // Kontakte
        kontaktbefehle::adressbuch_kontakte,
        kontaktbefehle::adressbuch_speichern,
        kontaktbefehle::adressbuch_loeschen,
        kontaktbefehle::adressbuch_wartet,
        kontaktbefehle::adressbuch_foto_setzen,
        kontaktbefehle::adressbuch_foto_entfernen,
        systemkontakte::systemkontakte_stand,
        systemkontakte::systemkontakte_setzen,
        // Dateien und Medien
        ablagebefehle::sicherung_waehlen,
        ablagebefehle::aufs_geraet,
        ablegen::uebernahme_ablegen,
        aufserver::auf_server_setzen,
        aufserver::server_belegung,
        aufserver::server_reste,
        aufserver::server_reste_nehmen,
        bereichswechsel::speicher_wechsel_vorschlaege,
        bereichswechsel::ordner_bereich_wechseln,
        dateibefehle::dateien_liste,
        dateibefehle::dateien_baum,
        dateibefehle::speicher_suchen,
        dateibefehle::dateien_text_offen,
        dateibefehle::datei_text_setzen,
        dateibefehle::datei_ordner_anlegen,
        dateibefehle::datei_umbenennen,
        dateibefehle::datei_verschieben,
        dateibefehle::datei_papierkorb,
        dateibefehle::datei_hochladen_beginnen,
        dateibefehle::datei_hochladen_stueck,
        dateibefehle::datei_hochladen_fertig,
        dateibefehle::datei_ersetzen_fertig,
        dateibefehle::datei_hochladen_abbrechen,
        dateibefehle::datei_inhalt,
        dateibefehle::datei_oeffnen,
        dateibefehle::datei_aufs_geraet,
        dateibefehle::datei_holen,
        dateibefehle::dokument_ablegen,
        dateibefehle::speicher_lage,
        dateibefehle::speicher_regel_setzen,
        dateibefehle::platz_freigeben,
        dateibefehle::behalten_setzen,
        dateiordnerbefehle::dateiordner_liste,
        dateiordnerbefehle::dateiordner_verbinden,
        dateiordnerbefehle::dateiordner_trennen,
        dateiordnerbefehle::dateiordner_zeigen,
        dateiteilen::projekt_sache_teilen,
        dateiteilen::projekt_freigabe_sachen,
        dateiteilen::projekt_freigabe_holen,
        dateiteilen::projekt_freigabe_bytes,
        dateiteilen::projekt_mappe_anhaenge,
        fotowaechter::fotos_automatisch_stand,
        fotowaechter::fotos_automatisch_setzen,
        galeriebefehle::galerie_oeffnen,
        galeriebefehle::galerie_abspieladresse,
        galeriebefehle::galerie_ton_dauer,
        galeriebefehle::galerie_inhalt,
        galeriebefehle::galerie_aufnahme_ablegen,
        galeriebefehle::galerie_standbild_setzen,
        galeriebefehle::galerie_alben,
        galeriebefehle::galerie_album,
        galeriebefehle::galerie_album_anlegen,
        galeriebefehle::galerie_kamera_album,
        galeriebefehle::galerie_bilder,
        galeriebefehle::galerie_bild_fertig,
        galeriebefehle::galerie_bild_holen,
        galeriebefehle::galerie_bild_aufs_geraet,
        medien::medien_uebersicht,
        medien::medien_uebernehmen,
        teilen::geteilt_stand,
        teilen::geteilt_uebernehmen,
        teilen::geteilt_verwerfen,
        uebernahme::uebernahme_waehlen,
        uebernahme::uebernahme_stand,
        uebernahme::uebernahme_pausieren,
        uebernahme::uebernahme_nicht_uebernommen,
        uebernahme::uebernahme_abschliessen,
        uebernahme::uebernahme_abbrechen,
        uebernahme::uebernahme_vergessen,
        // Hubs
        chateinheit::projekt_chat,
        chateinheit::projekt_chat_senden,
        chateinheit::projekt_chat_aktion,
        serverkette::projekt_neue_schluessel,
        mappenteilen::projekt_mappen,
        mappenteilen::projekt_mappe_teilen,
        mappenteilen::projekt_mappe_beenden,
        mappenteilen::projekt_mappe_notizen,
        mappenteilen::projekt_mappe_notiz_speichern,
        mappenteilen::projekt_mappe_notiz_loeschen,
        projektbefehle::projekte_liste,
        projektbefehle::projekt_mitglieder_server,
        projektbefehle::projekt_mitglieder,
        projektbefehle::projekt_lokal_loeschen,
        projektbefehle::projekt_server_loeschen,
        projektbefehle::projekt_mitglied_entfernen,
        projektbefehle::projekt_austreten,
        projektbefehle::projekt_chat_ungelesen,
        projektbefehle::projekt_chat_gelesen,
        projektbefehle::projekt_notiz_sperren,
        projektbefehle::projekt_notiz_speichern,
        projektbefehle::projekt_notiz_entsperren,
        projektbefehle::projekt_lokale_freigaben,
        projektbefehle::projekt_lokal_freigeben,
        projektbefehle::projekt_geteilte_notiz,
        projektbefehle::projekt_geteilter_inhalt,
        projektbefehle::projekte_nah_abgleichen,
        projektbefehle::projekte_abgleichen,
        projektbefehle::projekt_abgleichen,
        projektchat::projekt_server_umbenennen,
        projektschalter::projekt_anlegen,
        projektschalter::projekte_gruendungen,
        projektschalter::projekt_einschalten,
        projektschalter::projekt_ausschalten,
        projektwhiteboard::projekt_board,
        projektwhiteboard::projekt_board_speichern,
        // Sicherung
        sicherungsbefehle::sicherung_vorschlag,
        sicherungsbefehle::sicherung_anlegen,
        sicherungsbefehle::sicherung_ablegen,
        sicherungsbefehle::sicherung_oeffnen,
        sicherungsbefehle::sicherung_verwerfen,
        sicherungsbefehle::sicherung_einspielen,
        sicherungsbefehle::sicherung_pruefen,
        sicherungsbefehle::geraet_leeren,
        sicherungsbefehle::webspeicher_abholen,
        // Rund um das Programm
        aktualisierung::aktualisierung_version,
        aktualisierung::aktualisierung_lage,
        aktualisierung::aktualisierung_installieren,
        neue_version::neue_version,
        neue_version::app_hinweise,
        neue_version::app_hinweis_gelesen,
        neue_version::app_hinweis_loeschen,
        // Startseite und Papierkorb
        papierkorbbefehle::papierkorb_liste,
        papierkorbbefehle::papierkorb_zurueck,
        papierkorbbefehle::papierkorb_endgueltig,
        startuebersicht::start_uebersicht,
    ])
}
