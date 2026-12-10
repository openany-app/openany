/*
 * Downloads der Oberfläche aufs Gerät.
 *
 * Die Arbeitsflächen aus dem Paket rufen `downloadBlob` (Notiz als PDF oder
 * Markdown, Druckfassung). In der Webansicht führt der Browser-Download ins
 * Leere; hier geht die Datei denselben Weg wie ein Nachrichten-Anhang
 * (quellen/nachrichten.js): auf Android nach „Download" (MainActivity.kt),
 * auf dem Schreibtisch in einen Speichern-Dialog (ablagebefehle.rs).
 */
import { invoke } from '@tauri-apps/api/core';
import { setBlobAblage } from '@oberflaeche/shared/download';
import { useToast } from '@oberflaeche/composables/useToast';
import { i18n } from '@oberflaeche/i18n';
import { einsortieren } from './quellen/ablage';

/** Blob -> Base64 ohne „data:…;base64,"-Vorspann. */
function alsBase64(blob) {
    return new Promise((fertig, fehler) => {
        const leser = new FileReader();
        leser.onload = () => fertig(String(leser.result).replace(/^data:[^,]*,/, ''));
        leser.onerror = () => fehler(leser.error);
        leser.readAsDataURL(blob);
    });
}

/** Eine Datei aus dem Speicher der App aufs Gerät (Handy: „Download“, Schreibtisch: Dialog). */
export async function ablegen(blob, name) {
    const b64 = await alsBase64(blob);
    let ort;
    if (window.openanyAblage?.inDownloadsBase64) {
        const fehler = window.openanyAblage.inDownloadsBase64(name, blob.type || 'application/octet-stream', b64);
        if (fehler) throw new Error(fehler);
        ort = `Download/${name}`;
    } else {
        // Schreibtisch: `null` = abgebrochen, dann keine Meldung.
        ort = await invoke('aufs_geraet', { name, daten: b64 });
        if (!ort) return null;
    }
    useToast().success(i18n.global.t('app.download.gespeichert', { ort }));
    return ort;
}

/**
 * Ein Original aufs Gerät: `holen` nennt seinen Pfad (Handy) oder legt es selbst
 * mit Dialog ab (Schreibtisch; `null` = abgebrochen).
 */
export async function originalAblegen(holen, name, mime) {
    const pfad = await holen();
    if (!pfad) return;
    let ort = pfad;
    if (window.openanyAblage?.inDownloadsDatei) {
        const fehler = window.openanyAblage.inDownloadsDatei(pfad, name, mime || 'application/octet-stream');
        if (fehler) throw new Error(fehler);
        ort = `Download/${name}`;
    }
    useToast().success(i18n.global.t('app.download.gespeichert', { ort }));
}

/*
 * DOWNLOAD-LINKS FREMDER BAUSTEINE. Excalidraw (Board: „Als PNG/SVG
 * exportieren“) speichert über browser-fs-access: ein unsichtbares
 * `<a download href="blob:…">` und `click()`. Android WebView und WebKit
 * tun damit nichts. Solche Klicks fängt die App ab: Bilder kommen in den
 * eigenen Speicher, ins Album „Boards“ unter Medien (quellen/ablage.js);
 * alles andere geht denselben Weg wie oben.
 *
 * UNTER WINDOWS hat die Webansicht (WebView2) die Dateidialoge des Browsers
 * (`showSaveFilePicker` …); browser-fs-access nähme sie und speicherte am
 * Speicher vorbei. Darum fallen sie hier weg, bevor Excalidraw lädt -- dann
 * geht auch dort der Weg über den Link. Sonst braucht sie in der App
 * niemand.
 *
 * Die Bytes kommen nicht per `fetch(blob:)` -- das verböte die CSP
 * (`connect-src`) --, sondern aus einer Liste der Blobs, die gerade eine
 * Adresse haben (bis `revokeObjectURL`).
 */
const blobs = new Map();

function blobLinksAbfangen() {
    for (const name of ['showOpenFilePicker', 'showSaveFilePicker', 'showDirectoryPicker']) {
        try {
            delete Window.prototype[name];
            delete window[name];
        } catch {
            // Nicht löschbar: Dann bleibt es bei diesem Dialog.
        }
    }
    const anlegen = URL.createObjectURL.bind(URL);
    const freigeben = URL.revokeObjectURL.bind(URL);
    URL.createObjectURL = (obj) => {
        const url = anlegen(obj);
        if (obj instanceof Blob) blobs.set(url, obj);
        return url;
    };
    URL.revokeObjectURL = (url) => {
        blobs.delete(url);
        freigeben(url);
    };

    const klick = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = function klicken() {
        const name = this.getAttribute('download');
        const blob = name !== null ? blobVon(this.href) : null;
        if (!blob) return klick.call(this);
        const fertig = blob.type.startsWith('image/')
            ? insAlbum(blob, name || 'board.png')
            : ablegen(blob, name || 'download');
        fertig.catch((e) => useToast().error(String(e?.message ?? e)));
        return undefined;
    };
}

/** Ein Bild aus dem Board ins Album „Boards“ (entsteht beim ersten Mal). */
async function insAlbum(blob, name) {
    const ort = await einsortieren(new File([blob], name, { type: blob.type }), 'Boards');
    useToast().success(i18n.global.t('app.download.gespeichert', { ort }));
}

/** Der Blob hinter einer `blob:`- oder `data:`-Adresse, sonst `null`. */
function blobVon(href) {
    if (blobs.has(href)) return blobs.get(href);
    const m = /^data:([^;,]*)(;base64)?,(.*)$/s.exec(href ?? '');
    if (!m) return null;
    const type = m[1] || 'application/octet-stream';
    if (!m[2]) return new Blob([decodeURIComponent(m[3])], { type });
    const text = atob(m[3]);
    const bytes = new Uint8Array(text.length);
    for (let i = 0; i < text.length; i += 1) bytes[i] = text.charCodeAt(i);
    return new Blob([bytes], { type });
}

export function downloadsAufsGeraet() {
    setBlobAblage(ablegen);
    blobLinksAbfangen();
}
