/*
 * Kam ein Abgleich nur deshalb nicht durch, weil keine Verbindung zustande
 * kam? Dann genügt ein Satz statt der Meldung aus dem Netzwerkteil.
 *
 * Erkannt am eigenen englischen Text des Rust-Teils (`OpenanyError::Transport`
 * und `adresse_zum_abgleichen`), nicht an dem des Betriebssystems.
 *
 * EIN FALSCHER FINGERABDRUCK ODER EIN UNGÜLTIGES ZERTIFIKAT kommt ebenfalls
 * als „Network error“ an. Dort antwortet aber jemand, nur nicht der Richtige:
 * Das muss zu lesen bleiben.
 */
const NETZ = 'Network error: ';
const NICHT_GEFUNDEN = 'Not found. Is openany open there';
const FALSCHES_GEGENUEBER = /fingerprint|certificate|handshake/i;

export function nurVerbindung(fehler) {
  const s = String(fehler?.message ?? fehler ?? '');
  if (s.includes(NICHT_GEFUNDEN)) return true;
  return s.includes(NETZ) && !FALSCHES_GEGENUEBER.test(s);
}

/** Der Grund in einer Zeile wie „Letzter Versuch gescheitert: …“. */
export const serverGrund = (fehler, t) =>
  (nurVerbindung(fehler) ? t('app.abgleich.keineVerbindung') : String(fehler ?? ''));

/** Dasselbe für eine Liste: Fehlt nur die Verbindung, steht es einmal da. */
export const serverGruende = (fehler, t) => [...new Set((fehler ?? []).map((f) => serverGrund(f, t)))];

/** Zeigt jeden Satz nur einmal: Ohne Netz scheitert jeder Hub gleich. */
export function einmalMelden(toast) {
  const gezeigt = new Set();
  return (text) => {
    if (gezeigt.has(text)) return;
    gezeigt.add(text);
    toast.error(text);
  };
}
