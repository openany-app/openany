/**
 * Fehlt vom Empfänger noch ein bestätigter Schlüssel? Der Wortlaut kommt aus
 * openany-client (OhneSchluessel); app/src-tauri/src/nachrichten/postausgang.rs prüft,
 * dass er hierzu passt. Die Oberfläche zeigt dafür ihren eigenen Satz.
 */
export const schluesselFehlt = (fehler) => String(fehler?.message ?? fehler ?? '').includes('cannot receive messages yet');
