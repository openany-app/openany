/*
 * Die Datenquelle der Notizen-Arbeitsfläche — die lokale SQLite statt der API.
 *
 * Antworten als `{ data: … }`, wie die Arbeitsfläche sie erwartet. Die
 * Arbeitsfläche weiß nicht, woher sie ihre Notizen hat,
 * und soll es auch nicht wissen. Die Befehle dahinter stehen in
 * src-tauri/src/lib.rs (`notizbuch_*`).
 *
 * WAS HIER FEHLT, FEHLT MIT ABSICHT, und die Arbeitsfläche blendet dann den
 * Knopf aus: ZIP (`exportNoteFolder`), Bibliothek. Das PDF (`exportNotePdf`)
 * setzt das Gerät selbst (packages/oberflaeche/druck/); gespeichert wird über
 * app/src/aufsGeraet.js. Anhänge werden gelesen UND angelegt
 * (`notizbuch_anhang_*`): Ein Bild geht in die Galerie, ein
 * Dokument in die Akte „Notizen", und der Abgleich bringt beides hinüber.
 *
 * JEDER `invoke` STEHT AUF EINER ZEILE mit einfachen Schlüsseln: Der Test
 * src-tauri/tests/verdrahtung.rs liest genau diese Zeilen und prüft Namen und
 * Argumente gegen die Befehle.
 */
import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { stueckeSchicken, inhaltLesen, dateiExternOeffnen } from './dateien';
import { sitzungOeffnen } from '../sitzung';
import { i18n } from '@oberflaeche/i18n';
import { SCHREIBTISCH } from '../plattform.js';

const antwort = (data) => ({ data });

/** Ein CSL-Eintrag -> Vorschlag fuers Zitieren, wie `/notes/citations`. */
function zitierVorschlag(e) {
    return {
        key: String(e.id),
        title: String(e.title ?? ''),
        author: (e.author ?? []).map((a) => a?.family ?? a?.literal).filter(Boolean).join(', '),
        year: e.issued?.['date-parts']?.[0]?.[0] ?? null,
    };
}

/** Blob -> Base64 ohne „data:…;base64,"-Vorspann (wie app/src/aufsGeraet.js). */
function alsBase64(blob) {
    return new Promise((fertig, fehler) => {
        const leser = new FileReader();
        leser.onload = () => fertig(String(leser.result).replace(/^data:[^,]*,/, ''));
        leser.onerror = () => fehler(leser.error);
        leser.readAsDataURL(blob);
    });
}

/*
 * Ein Fehler aus Rust ist ein blanker Text. Die Arbeitsfläche erwartet eine
 * HTTP-artige Antwort und zeigt bei 422 die Meldung im Editor an — ohne diese
 * Hülle stünde dort nur „Fehler", ohne Grund.
 */
const alsFehler = (e) => Object.assign(new Error(String(e)), {
    response: { status: 422, data: { message: String(e), errors: { content: [String(e)] } } },
});

async function rufe(befehl) {
    try {
        return await befehl();
    } catch (e) {
        throw alsFehler(e);
    }
}

export function lokaleNotizenQuelle() {
    const quelle = {
        ai: null,

        // Kurz nach dem letzten Tastendruck speichern statt nach zehn Sekunden
        // wie in der Webapp: Hier ist Speichern eine Zeile in der SQLite, kein
        // Dateischreiben auf einem Server. Mehrere Speicherungen derselben
        // Notiz fasst der Abgleich ohnehin zu einer zusammen.
        speicherTaktMs: 1500,

        // Notizen
        getNotes: (folderId, page, tag, q) => rufe(async () => antwort(
            await invoke('notizbuch_liste', { mappe: folderId ?? null, seite: page, tag: tag ?? null, suche: q || null }))),
        getNote: (id) => rufe(async () => antwort(await invoke('notizbuch_notiz', { id }))),
        // Gemeinsam schreiben (docs/plan-gemeinsam-schreiben.md): jede geöffnete
        // eigene Notiz tritt ihrer Sitzung bei -- hier oder bei einem eigenen
        // Gerät in der Nähe, das sie schon offen hat.
        // Ein Board bringt mit `ausgangstext` mit, wie es eine leere Sitzung anlegt.
        sitzungOeffnen: (note, extra = {}) => sitzungOeffnen({ id: note.id, ausgangstext: extra.ausgangstext ?? null }),
        createNote: (daten) => rufe(async () => antwort(
            await invoke('notizbuch_anlegen', { titel: daten.title ?? '', inhalt: daten.content ?? '', mappe: daten.note_folder_id ?? null }))),
        updateNote: (id, daten) => rufe(async () => antwort(
            await invoke('notizbuch_aendern', { id, titel: daten.title ?? null, inhalt: daten.content ?? null, mappeSetzen: 'note_folder_id' in daten, mappe: daten.note_folder_id ?? null }))),
        deleteNote: (id) => rufe(async () => antwort(await invoke('notiz_papierkorb', { zkId: id }))),

        // Mappen
        getNoteFolders: () => rufe(async () => antwort({ folders: await invoke('notizbuch_mappen') })),
        createNoteFolder: (name, parentId) => rufe(async () => antwort(
            { id: await invoke('notizbuch_mappe_anlegen', { name, eltern: parentId ?? null }) })),
        updateNoteFolder: (id, daten) => rufe(async () => antwort(
            { id: await invoke('notizbuch_mappe_umbenennen', { id, name: daten.name }) })),
        deleteNoteFolder: (id, mode) => rufe(async () => antwort(await invoke('notizbuch_mappe_loeschen', { id, modus: mode }))),

        // Titel, Tags, Rückverweise
        getNoteTitles: () => rufe(async () => antwort({ items: await invoke('notizbuch_titel') })),
        resolveTitle: (title) => rufe(async () => antwort({ note: await invoke('notizbuch_aufloesen', { ziel: title }) })),
        getNoteTags: () => rufe(async () => antwort({ items: await invoke('notizbuch_tags') })),
        getNoteBacklinks: (id) => rufe(async () => antwort({ items: await invoke('notizbuch_rueckverweise', { id }) })),
        // Der Graph: aus dem eigenen Speicher.
        getGraph: () => rufe(async () => antwort(await invoke('notizbuch_graph'))),

        /*
         * ANHÄNGE.
         *
         * Ein Anhang ist eine Zuordnung — „dieser Pfad im Text meint dieses
         * Bild". Sie kommt über den Abgleich (`Art::Notizanhang`); die Bytes
         * gehören dem Ziel und reisen über dessen eigenen Eintrag.
         *
         * `assetUrl` ist SYNCHRON (die Arbeitsfläche ruft es beim Zeichnen),
         * deshalb bringt die Liste den lokalen Pfad schon mit — und die
         * Antwort auf ein Speichern ebenso, damit das Bild sofort dasteht.
         */
        getNoteAssets: async (mappe) => antwort({ items: await invoke('notizbuch_anhaenge', { mappe: mappe ?? null }) }),
        assetUrl: (anhang) => (anhang?.pfad ? convertFileSrc(anhang.pfad) : null),

        // Zitier-Vorschlaege im Editor ([@…]): aus der Quellenliste der
        // Mappe (quellenbefehle.rs).
        getNoteCitations: async (folderId) => {
            if (folderId == null) return antwort({ items: [] });
            try {
                const { data } = await quelle.quellenLesen(folderId);
                return antwort({ items: (data.eintraege ?? []).map(zitierVorschlag) });
            } catch {
                return antwort({ items: [] });
            }
        },

        // Die Quellenliste einer Mappe (QuellenDialog.vue): eine CSL-JSON-Datei
        // unter Dateien, an der Mappe verknuepft -- wie drueben.
        quellenLesen: (mappeId) => rufe(async () => antwort(await invoke('notizbuch_quellen_lesen', { id: mappeId }))),
        quellenSpeichern: (mappeId, eintraege) => rufe(async () => antwort(
            await invoke('notizbuch_quellen_speichern', { id: mappeId, eintraege }))),

        // Speichern: in Stücken über dieselbe Brücke wie eine Datei
        // (Base64, siehe dateien.js). Am Ende entstehen Sache und Zuordnung.
        uploadNoteAsset: (folderId, datei) => rufe(async () => {
            const kennzeichen = await invoke('notizbuch_anhang_beginnen', { mappe: folderId ?? null, name: datei.name, mime: datei.type || '' });
            await stueckeSchicken(kennzeichen, datei);
            return antwort(await invoke('notizbuch_anhang_fertig', { kennzeichen }));
        }),

        /*
         * ÖFFNEN STATT HERUNTERLADEN. Die Webapp lädt einen Anhang als Blob
         * und stößt einen Browser-Download an; in der Webansicht auf Android
         * läuft das ins Leere. Hier legt die Schale die Datei bereit, und
         * `openanyOeffnen` (MainActivity) reicht sie an ein anderes Programm
         * weiter — wie bei Dateien. Auf dem Schreibtisch öffnet die Schale
         * selbst und gibt nichts zurück.
         */
        // Der Abschnitt „Verlinkt“ einer Mappe (verlinkungen.rs): was ihre
        // Notizen einbinden, dazu PDF- und Markdown-Fassungen. Die Einträge
        // sind Dateien -- geöffnet wird über deren Kennung.
        getFolderLinks: (folderId) => rufe(async () => antwort(await invoke('notizbuch_verlinkungen', { mappe: folderId ?? null }))),
        verlinkungBytes: (v) => rufe(() => inhaltLesen(v.id)),
        verlinkungEntfernen: (folderId, v, loeschen) => rufe(async () => await invoke('notizbuch_verlinkung_entfernen', { mappe: folderId ?? null, pfad: v.pfad, loeschen })),
        verlinkungExtern: (v) => rufe(async () => {
            if (!(await dateiExternOeffnen(v))) throw new Error(i18n.global.t('app.fehler.anhangOeffnen'));
        }),

        openNoteAsset: (anhang, folderId) => rufe(async () => {
            const offen = await invoke('notizbuch_anhang_oeffnen', { mappe: folderId ?? null, path: anhang.path });
            if (offen && !window.openanyOeffnen?.oeffnen(offen.pfad, offen.mime)) {
                throw new Error(i18n.global.t('app.fehler.anhangOeffnen'));
            }
        }),

        // Eine Notiz als PDF: nachgeladen, erst wenn jemand den Knopf drückt.
        // Die Quelle reicht sich selbst weiter -- Notiz und Bilder kommen
        // so aus der eigenen SQLite.
        exportNotePdf: (id) => import('@oberflaeche/druck/notizAlsPdf').then((m) => m.notizAlsPdf(quelle, id)),
        cleanAlsPdf: (id) => import('@oberflaeche/druck/notizAlsPdf').then((m) => m.cleanAlsPdf(quelle, id)),
        // Als Brief (DIN 5008): Empfänger aus dem Adressbuch -- jede
        // Postanschrift eines Kontakts zur Wahl.
        briefAlsPdf: (id, angaben) => import('@oberflaeche/druck/briefAlsPdf').then((m) => m.briefAlsPdf(quelle, id, angaben)),
        briefEmpfaenger: async () => (await invoke('adressbuch_kontakte')).flatMap((k) => (k.channels ?? [])
            .filter((w) => w.kind === 'address' && w.value?.trim())
            .map((w) => ({ name: k.display_name, adresse: w.value }))),

        // PDFs gehen in eine Akte unter Dokumente (shared/ablage.js), nicht
        // nach „Download". „Öffnen" springt dorthin (App.vue, `openany-gehzu`).
        // Mit `verlinkenIn` steht die Fassung auch in der Mappe (verlinkungen.rs).
        dokumentAblegen: async (akte, name, blob, verlinkenIn) => {
            const daten = await alsBase64(blob);
            const mime = blob.type || null;
            const verlinken = Boolean(verlinkenIn);
            const mappe = verlinkenIn?.mappe ?? null;
            return rufe(async () => await invoke('dokument_ablegen', { akte, name, daten, mime, verlinken, mappe }));
        },
        dokumentOeffnen: (datei) => window.dispatchEvent(new CustomEvent('openany-gehzu', {
            detail: { id: 'files', mitgabe: { tab: 'documents', ordner: datei.parent_id, datei: datei.id } },
        })),
        ablageMitDownload: false,

        // Die Druckfassung einer Mappe (DruckfassungDialog.vue): Angaben an
        // der Mappe aufheben -- sie reisen im Abgleich (`note_folder`) --,
        // dann alle Notizen auf dem Gerät zu einem Dokument setzen.
        druckfassungSpeichern: (mappeId, angaben) => rufe(async () => antwort(
            await invoke('notizbuch_druckfassung_setzen', { id: mappeId, angaben }))),
        // Mappe mit einem Ordner verbinden (Zettlr & Co., docs/plan-notizen-e2e.md
        // 6d) -- nur auf dem Schreibtisch; unten für Android/iOS wieder entfernt.
        ordnerLage: () => rufe(async () => antwort(await invoke('notizordner_liste'))),
        ordnerVerbinden: (mappeId) => rufe(async () => antwort(await invoke('notizordner_verbinden', { mappe: mappeId }))),
        ordnerTrennen: (mappeId) => rufe(async () => antwort(await invoke('notizordner_trennen', { mappe: mappeId }))),
        ordnerZeigen: (mappeId) => rufe(async () => antwort(await invoke('notizordner_zeigen', { mappe: mappeId }))),

        druckfassungAlsPdf: (mappe, angaben, nur) => import('@oberflaeche/druck/druckfassungAlsPdf').then((m) => m.druckfassungAlsPdf(quelle, mappe, angaben, nur)),
    };
    // Auf Telefon und Tablet gibt es keinen Ordner für Zettlr -- ohne die
    // Methoden blendet die Arbeitsfläche das Menü aus.
    if (!SCHREIBTISCH) {
        delete quelle.ordnerLage;
        delete quelle.ordnerVerbinden;
        delete quelle.ordnerTrennen;
        delete quelle.ordnerZeigen;
    }
    return quelle;
}
