/*
 * „Hier lassen“ für Ordner, die nur noch Medien bzw. Dokumente enthalten
 * (S5): Die App fragt einmal je Ordner und merkt sich die Antwort auf DIESEM
 * Gerät. Geht der Speicher des Browsers nicht, fragt sie eben wieder.
 */
const SCHLUESSEL = 'openany_speicher_hier_lassen';
const GEFRAGT = 'openany_speicher_wechsel_gefragt';

function liste() {
  try {
    const roh = JSON.parse(localStorage.getItem(SCHLUESSEL));
    return Array.isArray(roh) ? roh : [];
  } catch {
    return [];
  }
}

export const hierGelassen = (id) => liste().includes(id);

export function hierLassen(id) {
  try {
    localStorage.setItem(SCHLUESSEL, JSON.stringify([...new Set([...liste(), id])]));
  } catch { /* dann fragt es wieder */ }
}

/** Die gesammelte Frage für schon bestehende Ordner kommt nur einmal. */
export function gesammeltGefragt() {
  try { return localStorage.getItem(GEFRAGT) === '1'; } catch { return false; }
}

export function gesammeltErledigt() {
  try { localStorage.setItem(GEFRAGT, '1'); } catch { /* dann fragt es wieder */ }
}
