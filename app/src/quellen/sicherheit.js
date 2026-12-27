/*
 * Sicherheitsnummer (docs/plan-adressbuch-e2e.md, 2c) -- für Nachrichten und
 * Adressbuch. Die Befehle: `sicherheitsnummer*` in src-tauri/src/nachrichten/direktpost.rs.
 *
 * JEDER `invoke` AUF EINER ZEILE mit einfachen Schlüsseln — verdrahtung.rs
 * liest genau diese Zeilen.
 */
import { invoke } from '@tauri-apps/api/core';

export const sicherheitQuelle = {
    sicherheitsnummer: async (name) => await invoke('sicherheitsnummer', { name }),
    sicherheitsnummerBestaetigen: async (name, nummer) => await invoke('sicherheitsnummer_bestaetigen', { name, nummer }),
    sicherheitsnummerAufheben: async (name) => await invoke('sicherheitsnummer_aufheben', { name }),
    sicherheitsnummerUebernehmen: async (name, nummer) => await invoke('sicherheitsnummer_uebernehmen', { name, nummer }),
    sicherheitsnummerStand: async (namen) => await invoke('sicherheitsnummer_stand', { namen }),
    sicherheitsnummernGeaendert: async () => await invoke('sicherheitsnummern_geaendert'),
};
