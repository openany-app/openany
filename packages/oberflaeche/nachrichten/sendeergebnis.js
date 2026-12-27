/*
 * Was nach dem Senden zu melden ist: `{ art, text }` -- die Art der Meldung
 * und der Schlüssel des Satzes. Was noch auf diesem Gerät liegt, ist nicht
 * gesendet, und was abgelehnt wurde, erst recht nicht.
 */
import { schluesselFehlt } from '../sicherheit/schluesselFehlt';

export function sendeergebnis(ergebnis) {
  const { fehler, wartet, transport } = ergebnis ?? {};
  if (schluesselFehlt(fehler)) return { art: 'info', text: 'app.sicherheit.schluesselFehltWartet' };
  if (wartet) return { art: 'info', text: transport === 'nah' ? 'settings.messages.nahWartetHinweis' : 'settings.messages.wartetNetzHinweis' };
  if (fehler) return { art: 'error', text: null };
  return { art: 'success', text: 'settings.messages.sendSuccess' };
}
