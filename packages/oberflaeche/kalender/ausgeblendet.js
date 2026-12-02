/*
 * Welche Kalender auf diesem Gerät ausgeblendet sind.
 *
 * Gemerkt wird, was AUSGEBLENDET ist: Ein Kalender, der neu dazukommt – etwa
 * einer, den ein Mitglied im Hub teilt –, ist so von selbst zu sehen.
 *
 * Die Kalenderansicht schreibt den Merker, die Startübersicht liest ihn mit:
 * Was im Kalender ausgeblendet ist, steht auch unter „Heute“ nicht.
 */

const AUSGEBLENDET = 'openany_hidden_calendars';
// Früher stand hier, was eingeblendet war; einmal umgerechnet.
const EINGEBLENDET_ALT = 'openany_visible_calendars';

/**
 * Die Kennungen der ausgeblendeten Kalender.
 * @param {Array<{id: string}>} alle  Die bekannten Kalender -- nur für die
 *        einmalige Umrechnung des alten Merkers gebraucht.
 * @returns {Set<string>}
 */
export function ausgeblendetLesen(alle = []) {
  try {
    const gemerkt = localStorage.getItem(AUSGEBLENDET);
    if (gemerkt) return new Set(JSON.parse(gemerkt));
    const alt = localStorage.getItem(EINGEBLENDET_ALT);
    if (alt) {
      const sichtbar = new Set(JSON.parse(alt));
      const aus = new Set(alle.map(c => c.id).filter(id => !sichtbar.has(id)));
      localStorage.setItem(AUSGEBLENDET, JSON.stringify(Array.from(aus)));
      localStorage.removeItem(EINGEBLENDET_ALT);
      return aus;
    }
  } catch {
    // Ohne lesbaren Speicher ist alles zu sehen.
  }
  return new Set();
}

/** Den Merker schreiben. */
export function ausgeblendetMerken(ausgeblendet) {
  try {
    localStorage.setItem(AUSGEBLENDET, JSON.stringify(Array.from(ausgeblendet)));
  } catch {
    // Dann gilt es nur bis zum nächsten Öffnen.
  }
}
