/*
 * Rechtstexte von openany.de holen. Die zuletzt geholte Fassung bleibt für die
 * Zeit ohne Netz liegen. Das ist nur eine Bequemlichkeit: Fehlt sie, sagt die
 * Anzeige, dass der Text gerade nicht erreichbar ist.
 *
 * JEDER `invoke` AUF EINER ZEILE — verdrahtung.rs liest genau diese Zeilen.
 */
import { invoke } from '@tauri-apps/api/core';
import { i18n } from '@oberflaeche/i18n';

/*
 * IN DER SPRACHE DER OBERFLÄCHE: Gibt es eine Übersetzung, liefert der Server
 * sie, sonst den deutschen Text. Gemerkt wird je Sprache -- wer die Sprache
 * wechselt, sieht ohne Netz den Text, den er zuletzt in ihr hatte, und sonst
 * den zuletzt geholten überhaupt.
 */
const sprache = () => String(i18n.global.locale.value ?? 'de').slice(0, 2);
const merkName = (art, s = sprache()) => (s === 'de' ? `openany_rechtstext_${art}` : `openany_rechtstext_${art}_${s}`);

export function gemerkterRechtstext(art) {
    try {
        return localStorage.getItem(merkName(art)) ?? localStorage.getItem(merkName(art, 'de')) ?? '';
    } catch {
        return '';
    }
}

/** Der aktuelle Text. Wirft, wenn der Server nicht erreichbar ist. */
export async function rechtstextHolen(art) {
    const s = sprache();
    const text = await invoke('rechtstext_holen', { art, sprache: s });
    try {
        localStorage.setItem(merkName(art, s), text);
    } catch {
        // Dann eben beim nächsten Mal wieder aus dem Netz.
    }
    return text;
}
