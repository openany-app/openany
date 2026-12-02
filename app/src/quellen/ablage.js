/*
 * Etwas von außen in den eigenen Speicher legen -- einsortiert: Bilder, Videos und Ton in ein Album unter Medien, PDFs und Office-
 * Dateien in eine Akte unter Dokumente, alles andere in einen Ordner unter
 * Dateien. Album und Ordner heißen wie `behaelter` (etwa „Anhänge" oder „Aus
 * Projekten") und entstehen beim ersten Mal.
 *
 * Was hier landet, geht in den Abgleich. Ob das gewollt ist (etwa bei etwas
 * Verschlüsseltem), fragt der Aufrufer vorher.
 */
import { invoke } from '@tauri-apps/api/core';
import { lokaleDateienQuelle } from './dateien';
import { lokaleGalerieQuelle } from './galerie';
import { bereichFuer } from '@oberflaeche/speicher/einordnen';

async function ordner(zone, name) {
    const { files } = await invoke('dateien_liste', { zone, ordner: null });
    const da = files.find((d) => d.type === 'folder' && d.name === name);
    if (da) return da.id;
    // Der Befehl gibt die Kennung des neuen Ordners zurück, kein Objekt.
    return invoke('datei_ordner_anlegen', { zone, ordner: null, name });
}

// Ein Album ist ein Ordner der Zone `galerie` (docs/plan-medien-als-dateien.md).
const album = (name) => ordner('galerie', name);

/** Ablegen und einsortieren. Gibt zurück, wo es jetzt liegt. */
export async function einsortieren(datei, behaelter) {
    const ziel = bereichFuer(datei.type, datei.name);
    if (ziel === 'galerie') {
        await lokaleGalerieQuelle().uploadMedia(await album(behaelter), datei);
        return `Medien › ${behaelter}`;
    }
    await lokaleDateienQuelle(null).uploadFile(await ordner(ziel, behaelter), datei, ziel);
    return `${ziel === 'documents' ? 'Dokumente' : 'Dateien'} › ${behaelter}`;
}

/** Eine Endung zu einem MIME-Typ, wo der Server keinen nennt. */
export function mimeAus(name) {
    const endung = String(name || '').toLowerCase().split('.').pop();
    return {
        pdf: 'application/pdf', jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', gif: 'image/gif',
        webp: 'image/webp', heic: 'image/heic', mp4: 'video/mp4', mov: 'video/quicktime', mp3: 'audio/mpeg', m4a: 'audio/mp4', ogg: 'audio/ogg', opus: 'audio/ogg', wav: 'audio/wav', flac: 'audio/flac', txt: 'text/plain',
        md: 'text/markdown', doc: 'application/msword', odt: 'application/vnd.oasis.opendocument.text',
        docx: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
        xlsx: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    }[endung] ?? 'application/octet-stream';
}
