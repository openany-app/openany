import { invoke } from '@tauri-apps/api/core';

export { fingerabdruckLesbar } from '@oberflaeche/shared/fingerabdruck';

/**
 * Text als Datei auf dem Gerät ablegen, AUSSERHALB von „Dateien" (die gehen
 * in den Abgleich). Auf Android über `openanyAblage` in den Ordner
 * „Download" (MainActivity.kt); auf dem Schreibtisch über den
 * Speichern-Dialog (`aufs_geraet`, ablagebefehle.rs). Gibt zurück, wo sie
 * liegt, `null` bei Abbruch, oder wirft den Grund.
 */
export async function aufsGeraet(name, mime, text) {
    if (window.openanyAblage) {
        const fehler = window.openanyAblage.inDownloads(name, mime, text);
        if (fehler) throw new Error(fehler);
        return `Download/${name}`;
    }
    const bytes = new TextEncoder().encode(text);
    let roh = '';
    for (const b of bytes) roh += String.fromCharCode(b);
    return invoke('aufs_geraet', { name, daten: btoa(roh) });
}
