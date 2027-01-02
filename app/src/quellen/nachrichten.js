/*
 * Nachrichten — die Wege der App (src-tauri/src/nachrichten/nachrichtenbefehle.rs);
 * „Vor Ort" (`nah`) geht ohne Server direkt zum Gerät (direktbefehle.rs).
 *
 * `matrix` geht von DIESEM Gerät aus, Ende-zu-Ende; `openany` läuft über den
 * Server, wie in der Webapp. Der Weg steht immer dabei und wird nie geraten:
 * Ein openany-Konto darf „@tiffy:matrix.org" heissen.
 *
 * Jeder `invoke` steht auf einer Zeile mit einfachen Schlüsseln: Der Test
 * src-tauri/tests/verdrahtung.rs liest genau diese Zeilen.
 */
import { invoke } from '@tauri-apps/api/core';
import { einsortieren } from './ablage';
import { i18n } from '@oberflaeche/i18n';
import { serverGrund } from '@oberflaeche/shared/verbindungFehler';
import { sicherheitQuelle } from './sicherheit';
import { lokaleAdressbuchQuelle } from './adressbuch';
import { alsBase64 } from '../base64';
import { base64AufsGeraet } from '../aufsGeraet';

/*
 * WARUM DER SATZ HIER ENTSTEHT UND NICHT IN DER FLÄCHE: Dass nur der
 * Matrix-Teil dasteht, gibt es so allein im Programm — drüben ist der Server
 * die einzige Quelle, und fällt er aus, gibt es gar keine Liste. Die Fläche
 * zeigt `serverfehler` nur an; was er bedeutet, weiss dieser Rahmen.
 */
const nurMatrix = (antwort) => ({
    ...antwort,
    serverfehler: antwort.serverfehler ? i18n.global.t('app.nachrichten.nurHier', { fehler: serverGrund(antwort.serverfehler, (k) => i18n.global.t(k)) }) : null,
});

/*
 * ANHÄNGE (docs/plan-email-pgp.md, Schritt 1) -- über Matrix und, seit
 * Schritt 4 der Ende-zu-Ende-Verschlüsselung, über openany (verschlüsselt
 * auf dem Gerät, bis 10 MB). Die Datei geht in EINEM Stück als Base64 über
 * die Brücke (base64.js).
 */

async function mitAnhang(ziel, text, datei, von, weg) {
    const daten = await alsBase64(datei);
    return invoke('nachricht_anhang_senden', { ziel, name: datei.name, mime: datei.type || '', daten, text, von, weg });
}

/**
 * Die Bytes eines Anhangs: aus der eigenen Ablage oder vom Homeserver. Der
 * Befehl schickt Base64 (auf Android kämen Bytes sonst als Zahlenliste an,
 * siehe nachrichtenbefehle.rs); hier wird daraus wieder ein Uint8Array.
 */
async function anhangBytes(zeile, index = 0) {
    const text = atob(await invoke('nachricht_anhang', { id: zeile.id, weg: zeile.transport, index }));
    const bytes = new Uint8Array(text.length);
    for (let i = 0; i < text.length; i += 1) bytes[i] = text.charCodeAt(i);
    return bytes;
}

/**
 * „Speichern" im Programm: in Dateien, oberste Ebene. Ein Download-Ordner
 * wäre ausserhalb von openany -- und ohne Abgleich.
 */
/*
 * ANHÄNGE EINSORTIEREN. „Speichern" legt einen Anhang
 * dorthin, wo man ihn sucht: Bilder und Videos in das Galerie-Album
 * „Anhänge", PDFs und Office-Dateien nach Dokumente/Anhänge, alles andere
 * nach Dateien/Anhänge. Album und Ordner entstehen beim ersten Mal.
 *
 * NUR AUF WUNSCH, NIE VON SELBST: Was dort liegt, geht in den Abgleich und
 * zählt gegen das Kontingent -- und ein verschlüsselter Anhang läge danach
 * unverschlüsselt auf dem Server. Deshalb fragt die Fläche bei einem
 * verschlüsselten vorher, und „Aufs Gerät" (Download-Ordner, ohne Abgleich)
 * steht daneben.
 */
/** Speichern und einsortieren (quellen/ablage.js). Gibt zurück, wo er jetzt liegt. */
async function anhangSpeichern(zeile, index = 0) {
    const bytes = await anhangBytes(zeile, index);
    const a = zeile.anhaenge?.[index] ?? zeile.anhang;
    return einsortieren(new File([bytes], a.name, { type: a.mime || '' }), 'Anhänge');
}

/** Aufs Gerät, ohne Abgleich: Android in „Download" (MainActivity.kt), sonst Speichern-Dialog. */
async function anhangAufsGeraet(zeile, index = 0) {
    const a = zeile.anhaenge?.[index] ?? zeile.anhang;
    const b64 = await invoke('nachricht_anhang', { id: zeile.id, weg: zeile.transport, index });
    return base64AufsGeraet(a.name, a.mime, b64);
}

/*
 * E-MAIL (docs/plan-email-pgp.md, Schritt 2): Das Gerät spricht selbst mit
 * dem Mailserver (src-tauri/src/nachrichten/mailbefehle.rs). Anhänge wie bei Matrix als
 * Base64, aber mehrere und bis 20 MB zusammen.
 */
async function mailSenden(an, text, dateien, extra = {}) {
    const anhaenge = [];
    for (const d of dateien) anhaenge.push({ name: d.name, mime: d.type || '', daten: await alsBase64(d) });
    return invoke('mail_senden', { an, betreff: extra.betreff ?? '', text, anhaenge, antwortAuf: extra.antwortAuf ?? null, von: extra.von ?? null, verschluesseln: Boolean(extra.verschluesseln) });
}

export const mailQuelle = {
    lage: () => invoke('mail_lage'),
    serverFinden: (adresse) => invoke('mail_server_finden', { adresse }),
    verbinden: (konto) => invoke('mail_verbinden', { konto }),
    trennen: (adresse) => invoke('mail_trennen', { adresse }),
    standard: (adresse) => invoke('mail_standard', { adresse }),
    // Ohne Adresse: alle Postfächer.
    abholen: (adresse = null) => invoke('mail_abholen', { adresse }),
    // Spamverdacht: frisch vom Server, nicht im Verlauf.
    spam: (adresse) => invoke('mail_spam', { adresse }),
    keinSpam: (adresse, uid) => invoke('mail_kein_spam', { adresse, uid }),
    spamLoeschen: (adresse, uid) => invoke('mail_spam_loeschen', { adresse, uid }),
    // OpenPGP (Schritt 3a): der eigene Schlüssel je Postfach ...
    pgpErzeugen: (adresse) => invoke('mail_pgp_erzeugen', { adresse }),
    pgpEinlesen: (adresse, daten, passphrase) => invoke('mail_pgp_einlesen', { adresse, daten, passphrase }),
    pgpEntfernen: (adresse) => invoke('mail_pgp_entfernen', { adresse }),
    pgpAusfuhr: (adresse, passphrase) => invoke('mail_pgp_ausfuhr', { adresse, passphrase }),
    pgpOeffentlich: (adresse) => invoke('mail_pgp_oeffentlich', { adresse }),
    // Die öffentlichen der Gegenüber liegen am Kontakt (adressbuch.js).
};

/*
 * HINWEISE DER APP SELBST (neue_version.rs): etwa „eine neue Version ist
 * da“. Sie liegen nur auf diesem Gerät, kommen ohne Konto und stehen als
 * Nachricht von openany ganz normal im Verlauf -- Weg `app`, ohne Antworten.
 * Den Satz setzt diese Seite in ihrer Sprache ein.
 */
function hinweisAlsNachricht(h) {
    return {
        id: h.id,
        transport: 'app',
        body: i18n.global.t(`app.hinweise.${h.art}`, { version: h.version }),
        created_at: h.created_at,
        read_at: h.read_at,
        von_mir: false,
        peer: 'openany',
        anhang: null,
    };
}

/** Passen die Hinweise zum Filter? Ein Weg-, Anhang- oder Kontaktfilter blendet sie aus. */
function hinweisePassen(filter) {
    return !filter?.wege?.length && !filter?.anhang && !filter?.mit?.length;
}

async function mitHinweisen(antwort, seite, filter) {
    if ((seite ?? 1) !== 1 || !hinweisePassen(filter)) return antwort;
    let alle;
    try {
        alle = (await invoke('app_hinweise')).map(hinweisAlsNachricht);
    } catch {
        return antwort;
    }
    const q = (filter?.q ?? '').trim().toLowerCase();
    const hinweise = alle.filter((n) => (!filter?.ungelesen || !n.read_at) && (!q || n.body.toLowerCase().includes(q)));
    if (!hinweise.length) return antwort;
    const items = [...antwort.items, ...hinweise].sort((a, b) => String(b.created_at).localeCompare(String(a.created_at)));
    return { ...antwort, items };
}

export const nachrichtenQuelle = {
    ...sicherheitQuelle,
    lage: () => invoke('nachrichten_lage'),
    anmelden: (homeserver, benutzer, passwort) => invoke('nachrichten_anmelden', { homeserver, benutzer, passwort }),
    abmelden: (mxid) => invoke('nachrichten_abmelden', { mxid }),
    // Mitgereiste Zugänge (docs/plan-geraetepaket.md, K5-4).
    wartendAnmelden: (mxid, passwort) => invoke('nachrichten_wartend_anmelden', { mxid, passwort }),
    wartendVerwerfen: (mxid) => invoke('nachrichten_wartend_verwerfen', { mxid }),
    // Welches Matrix-Konto neue Nachrichten schickt (das erste der Liste).
    standard: (mxid) => invoke('nachrichten_standard', { mxid }),
    // Filter und Suche: `{ wege, ungelesen, anhang, q, mit }`.
    liste: async (seite, filter) => mitHinweisen(nurMatrix(await invoke('nachrichten_liste', { seite, filter })), seite, filter),
    // „Nach Kontakt": je Gegenüber eine Zeile, über alle drei Wege.
    unterhaltungen: async (filter) => nurMatrix(await invoke('nachrichten_unterhaltungen', { filter })),
    senden: (ziel, text, weg, datei, extra) => {
        if (weg === 'email') return mailSenden(ziel, text, datei ? [datei] : [], extra);
        // `von`: das eigene Konto, bei Matrix; ohne das Standard-Konto.
        const von = extra?.von ?? null;
        return datei && (weg === 'matrix' || weg === 'openany')
            ? mitAnhang(ziel, text, datei, von, weg)
            : invoke('nachricht_senden', { ziel, text, weg, von });
    },
    gelesen: (id, weg) => (weg === 'app' ? invoke('app_hinweis_gelesen', { id }) : invoke('nachricht_gelesen', { id, weg })),
    loeschen: (id, weg, auchServer = false) => (weg === 'app' ? invoke('app_hinweis_loeschen', { id }) : invoke('nachricht_loeschen', { id, weg, auchServer })),
    // E-Mail 20 MB, openany 10 MB (ANHAENGE_HOECHSTENS, ANHANG_OPENANY_HOECHSTENS); Matrix fragt den Homeserver.
    anhangGrenze: (weg) => (weg === 'email' ? Promise.resolve(20 * 1024 * 1024) : weg === 'openany' ? Promise.resolve(10 * 1024 * 1024) : invoke('nachrichten_anhang_grenze')),
    // Beim Öffnen des Verlaufs gleich nach neuen Mails sehen.
    abholen: () => invoke('mail_abholen', { adresse: null }),
    // Vor Ort, ohne Server: wen man anschreiben kann, und blockieren.
    nahZiele: () => invoke('nah_nachricht_ziele'),
    blockieren: (person) => invoke('nah_blockieren', { person }),
    // Anfragen und Bestätigen vor Ort (direktbefehle.rs).
    kontaktBestaetigen: (ziel) => invoke('nah_kontakt_bestaetigen', { ziel }),
    anfragen: () => invoke('nah_anfragen'),
    // Über openany merkt es sich der Server (anfragen.rs).
    // `personen` (was Unbekannte schrieben) und `hubs` (Einladungen).
    openanyAnfragen: () => invoke('nachrichten_anfragen'),
    hubEinladung: (projekt, annehmen, hub = null) => invoke('hub_einladung_beantworten', { projekt, annehmen, hub }),
    kontaktAnnehmen: (name) => invoke('nachrichten_annehmen', { name }),
    kontaktBlockieren: (name) => invoke('nachrichten_blockieren', { name }),
    kontaktFreigeben: (name) => invoke('nachrichten_freigeben', { name }),
    blockierte: () => invoke('nachrichten_blockierte'),
    anfragenErlauben: (an) => invoke('nah_anfragen_erlauben', { an }),
    // OpenPGP im Schreibfeld: eigener Schlüssel da, Empfänger bekannt?
    pgpStatus: (von, an) => invoke('mail_pgp_status', { von, an }),
    // Absender ohne Kontakt: einen anlegen, mit dem Schlüssel aus seiner Mail.
    alsKontakt: (adresse, name) => invoke('mail_als_kontakt', { adresse, name }),
    // Für das Empfängerfeld: Vorschläge aus dem Adressbuch (EmpfaengerFeld.vue).
    kontakte: () => lokaleAdressbuchQuelle().getContacts(),
    anhang: anhangBytes,
    anhangSpeichern,
    anhangAufsGeraet,
};
