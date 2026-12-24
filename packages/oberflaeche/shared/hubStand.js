/*
 * Der zuletzt geladene Stand eines Hubs über openany.de -- für ohne Netz
 * (offline puffern): Mitglieder und Freigabenliste, so wie die App sie
 * anzeigt. Nur zwischengespeichert: Er kommt nicht mit in die Sicherung
 * (webspeicher.js) und entsteht beim nächsten Laden neu.
 */
export const HUB_STAND = 'openany_hub_stand_';

const schluessel = (projekt, teil) => `${HUB_STAND}${projekt}:${teil}`;

/** Merken, was eben vom Server kam. */
export function hubStandMerken(speicher, projekt, teil, wert, jetzt = new Date()) {
  try {
    speicher.setItem(schluessel(projekt, teil), JSON.stringify({ wert, zeit: jetzt.toISOString() }));
  } catch {
    // Voller Speicher: Dann gibt es ohne Netz eben keinen Stand.
  }
}

/** `{ wert, zeit }` oder `null`, wenn nichts gemerkt ist. */
export function hubStandLesen(speicher, projekt, teil) {
  try {
    const g = JSON.parse(speicher.getItem(schluessel(projekt, teil)) ?? 'null');
    return g && 'wert' in g ? g : null;
  } catch {
    return null;
  }
}

/** Liegt es am fehlenden Netz (und nicht an etwas, das der Server ablehnt)? */
export function ohneVerbindung(fehler) {
  const s = String(fehler?.message ?? fehler ?? '');
  return s.includes('Not connected') || s.includes('Network error') || s.includes('error sending request');
}
