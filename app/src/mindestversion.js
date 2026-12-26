/*
 * Ist diese App zu alt für openany.de (B37)? Dann die Mindestversion, sonst ''.
 * Die Antwort steht neben der Versionsnummer in Hilfe und Über-Ansicht als
 * „Bitte aktualisieren“ und oben im Streifen statt „offline“.
 */
import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';

const mindestversion = ref('');
let gefragt = false;

/** Noch einmal fragen: Die Grenze kann steigen, während die App läuft. */
export function mindestversionFragen() {
    gefragt = true;
    invoke('app_mindestversion')
        .then((v) => { mindestversion.value = v ?? ''; })
        .catch(() => {});
}

export function useMindestversion() {
    if (!gefragt) mindestversionFragen();
    return mindestversion;
}
