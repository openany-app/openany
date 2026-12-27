/*
 * Ungelesene Nachrichten: der Zähler im Menü und an der Leiste, und das
 * Signal, wenn eine neue ankommt.
 */
import { nextTick, onMounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { regelmaessig } from '@oberflaeche/shared/takt';
import { signalGeben } from '../signal';

/**
 * @param offen welche Ansicht offen ist (wege.js)
 * @param nah   was die Nähe meldet (nahAbgleich.js)
 */
export function useUngelesen({ offen, nah }) {
    /*
     * UNGELESENE NACHRICHTEN im Menü und an der Leiste. Die Zahl kommt aus `nachrichten_lage` --
     * Matrix, E-Mail und „Vor Ort", was auf diesem Gerät liegt. Nachgezogen,
     * wenn etwas ankam (Ereignis `openany-nachrichten`, Zähler `direkt` aus
     * `nah_lage`), beim Ortswechsel und sonst alle 15 s.
     */
    const ungelesen = ref(0);
    // Was beim Start oder beim Zurückkommen schon wartet, gibt kein Signal: Das
    // hat das System gemeldet. Erst der Anstieg nach dem ersten Lesen zählt.
    let signalStumm = true;
    async function ungeleseneLesen() {
        try {
            ungelesen.value = (await invoke('nachrichten_lage'))?.ungelesen ?? 0;
            await nextTick(); // der Beobachter unten läuft zuerst
            signalStumm = document.visibilityState !== 'visible';
        } catch {
            // bleibt beim letzten Stand
        }
    }
    // Steigt der Zähler, gibt die App ein Signal -- nicht in den Nachrichten
    // selbst, dort ist die neue Nachricht ohnehin zu sehen (signal.js).
    watch(ungelesen, (jetzt, vorher) => {
        if (!signalStumm && jetzt > vorher && offen.value !== 'messages' && document.visibilityState === 'visible') signalGeben();
    });
    // Sichtbar meldet sich die App selbst; dann schweigt die Mitteilung des
    // Systems (wachdienst.rs).
    function sichtbarkeitMelden() {
        if (document.visibilityState !== 'visible') signalStumm = true;
        invoke('fenster_sichtbar', { sichtbar: document.visibilityState === 'visible' }).catch(() => {});
    }
    document.addEventListener('visibilitychange', sichtbarkeitMelden);
    sichtbarkeitMelden();
    watch(() => nah.value?.direkt, (jetzt, vorher) => {
        if (vorher !== undefined && jetzt !== vorher) ungeleseneLesen();
    });

    watch(offen, ungeleseneLesen);
    onMounted(() => {
        window.addEventListener('openany-nachrichten', ungeleseneLesen);
        ungeleseneLesen();
        regelmaessig(ungeleseneLesen, 15000);
    });

    return ungelesen;
}
