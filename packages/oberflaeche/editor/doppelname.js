/*
 * Wie ein Teilnehmer einer gemeinsamen Sitzung heißt: „Name · Gerät“ --
 * der Name der Person (Konto- oder Personenname) und der des Geräts, damit
 * man sieht, wer auf welchem Gerät schreibt, auch bei eigenen Geräten.
 * Fehlt einer oder sind beide gleich, steht nur der andere da.
 *
 * `hoechstens`: für die Fähnchen am Cursor und am Zeiger, die mitten im
 * Text stehen -- länger wird mit „…“ gekürzt.
 */
export function doppelname(teilnehmer, hoechstens = 0) {
  const teile = [teilnehmer?.name, teilnehmer?.geraetename]
    .map((s) => (s ?? '').trim())
    .filter(Boolean);
  const voll = [...new Set(teile)].join(' · ');
  if (!hoechstens || voll.length <= hoechstens) return voll;
  return `${voll.slice(0, hoechstens - 1).trimEnd()}…`;
}

/** Die Länge der Fähnchen am Cursor und am Zeiger. */
export const FAEHNCHEN = 20;
