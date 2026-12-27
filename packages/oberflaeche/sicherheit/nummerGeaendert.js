/**
 * Lehnt die Schale etwas ab, weil sich die verglichene Sicherheitsnummer
 * geändert hat? Der Wortlaut kommt aus app/src-tauri/src/nachrichten/direktpost.rs
 * (NUMMER_GEAENDERT); die Oberfläche zeigt dafür ihren eigenen Satz.
 */
export const nummerGeaendert = (fehler) => String(fehler?.message ?? fehler ?? '').includes('The safety number has changed');
