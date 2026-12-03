/*
 * EIN BOARD IST EINE NOTIZ. Es liegt in einer Mappe, reist mit dem Abgleich
 * und mit geteilten Mappen, wandert in den Papierkorb -- alles wie eine
 * Notiz. Was es zum Board macht, steht in seinem Text:
 *
 *   ---
 *   openany: board
 *   ---
 *
 *   [[20261203101500 Einkauf]]          ← die eingebundenen Notizen
 *
 *   Texte vom Board, je Zeile einer     ← für die Suche
 *
 *   %% openany-board
 *   ```json
 *   {"elements":[…]}
 *   ```
 *
 * Die Verweise schreiben sich über die Kennung (`[[zk_id Titel]]`): So kennt
 * der Graph die Linien vom Board zu seinen Notizen, die Notizen kennen das
 * Board als Rückverweis, und Umbenennen bricht nichts. Beides -- Verweise und
 * Texte -- entsteht bei jedem Speichern neu aus den Elementen; gelesen wird
 * nur der JSON-Block.
 *
 * KEIN `[[` IM JSON. Der Graph sucht `[[…]]` im ganzen Text; ein Linienzug
 * mit einem Punkt (`"points":[[0,0]]`) oder ein Text mit Klammern wäre ein
 * Scheinverweis. Klammern in Zeichenketten gehen deshalb als `[`/`]`
 * hinaus, und doppelte Klammern der Struktur bekommen ein Leerzeichen --
 * JSON.parse liest beides unverändert zurück.
 */

export const BOARD_KOPF = '---\nopenany: board\n---\n';
const MARKE = '%% openany-board';

/** Ist dieser Notiztext ein Board? */
export function istBoard(inhalt) {
  return typeof inhalt === 'string' && inhalt.startsWith(BOARD_KOPF);
}

/**
 * Was die Suche durchsucht: bei einem Board nur Verweise und Texte, nicht
 * die Zeichendaten -- sonst fände „rectangle“ jedes Board. Wie
 * `Notiz::durchsuchbar` im Speicher (anyx-hub).
 */
export function durchsuchbar(inhalt) {
  if (!istBoard(inhalt)) return inhalt ?? '';
  const ende = inhalt.lastIndexOf(`${MARKE}\n`);
  return ende < 0 ? inhalt : inhalt.slice(0, ende);
}

/** Die Elemente aus dem Text eines Boards (leer, wenn nichts zu lesen ist). */
export function boardLesen(inhalt) {
  if (!istBoard(inhalt)) return [];
  const ab = inhalt.lastIndexOf(`${MARKE}\n\`\`\`json\n`);
  if (ab < 0) return [];
  const start = ab + MARKE.length + '\n```json\n'.length;
  const ende = inhalt.indexOf('\n```', start);
  try {
    const daten = JSON.parse(inhalt.slice(start, ende < 0 ? undefined : ende));
    return Array.isArray(daten?.elements) ? daten.elements : [];
  } catch {
    return [];
  }
}

/** JSON ohne `[[` und `]]` -- siehe oben. */
function ohneDoppelklammern(daten) {
  return JSON.stringify(daten)
    .replace(/"(?:[^"\\]|\\.)*"/g, (s) => s.replace(/\[/g, '\\u005b').replace(/\]/g, '\\u005d'))
    .replace(/\[\[/g, '[ [')
    .replace(/\]\]/g, '] ]')
    .replace(/\[\[/g, '[ [')
    .replace(/\]\]/g, '] ]');
}

const lebendig = (elemente) => (elemente ?? []).filter((e) => e && !e.isDeleted);

/** Die eingebundenen Notizen: `{ uuid, name }`, je Notiz einmal. */
export function notizKarten(elemente) {
  const gesehen = new Set();
  const karten = [];
  for (const e of lebendig(elemente)) {
    const v = e.customData?.verweis;
    if (v?.art !== 'notiz' || !v.uuid || gesehen.has(v.uuid)) continue;
    gesehen.add(v.uuid);
    karten.push({ uuid: String(v.uuid), name: String(v.name ?? '') });
  }
  return karten;
}

/** Die Texte auf dem Board -- ohne die Beschriftung der Karten. */
function texte(elemente) {
  const karten = new Set(lebendig(elemente).filter((e) => e.customData?.verweis).map((e) => e.id));
  return lebendig(elemente)
    .filter((e) => e.type === 'text' && !karten.has(e.containerId))
    .map((e) => String(e.text ?? '').replace(/\s+/g, ' ').trim())
    .filter(Boolean);
}

/**
 * Der Text eines Boards aus seinen Elementen. `name(uuid)` darf den
 * aktuellen Titel einer Notiz nennen; sonst steht der beim Einbinden.
 */
export function boardText(elemente, name = () => null) {
  const verweise = notizKarten(elemente)
    .map((k) => `[[${k.uuid} ${(name(k.uuid) ?? k.name).replace(/[[\]\n]/g, ' ').trim()}]]`.replace(/ \]\]$/, ']]'));
  const teile = [BOARD_KOPF];
  if (verweise.length) teile.push(verweise.join('\n'));
  const t = texte(elemente);
  if (t.length) teile.push(t.join('\n'));
  teile.push(`${MARKE}\n\`\`\`json\n${ohneDoppelklammern({ elements: elemente ?? [] })}\n\`\`\`\n`);
  return teile.join('\n');
}

/** Ein leeres Board. */
export const leeresBoard = () => boardText([]);

/** Ist `a` die neuere Fassung desselben Elements? Wie Excalidraw: höhere
 *  `version`, bei Gleichstand die kleinere `versionNonce`. */
const neuer = (a, b) => ((a.version ?? 0) !== (b.version ?? 0)
  ? (a.version ?? 0) > (b.version ?? 0)
  : (a.versionNonce ?? 0) < (b.versionNonce ?? 0));

/**
 * Zwei Fassungen eines Boards je Element zusammenführen -- etwa die eigene
 * mit dem, was ein anderes Gerät inzwischen gespeichert hat. Grabsteine
 * (`isDeleted`) zählen mit, sonst käme Gelöschtes zurück.
 */
export function zusammenfuehren(eigene, andere) {
  const nach = new Map();
  for (const e of [...(andere ?? []), ...(eigene ?? [])]) {
    const da = nach.get(e.id);
    if (!da || neuer(e, da)) nach.set(e.id, e);
  }
  return [...nach.values()];
}
