/*
 * Wie es um dieses Gerät und openany.de steht (`lage` in verbindung.rs).
 */
import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';

export function useLage() {
    const lage = ref(null);
    // Nie zwei Abfragen zugleich: Während der Abgleich seine Liste abarbeitet,
    // hält er den Speicher, und `lage` wartet -- ohne diese Wache stapelten sich
    // die Abfragen der Viertelminute. Wer fragt, während eine läuft, wartet auf
    // sie -- `beimOeffnenAbgleichen` braucht die Lage, nicht nur den Anstoß.
    let lageUnterwegs = null;
    function lageLesen() {
        if (!lageUnterwegs) {
            lageUnterwegs = invoke('lage')
                .then((l) => { lage.value = l; })
                .finally(() => { lageUnterwegs = null; });
        }
        return lageUnterwegs;
    }

    return { lage, lageLesen };
}
