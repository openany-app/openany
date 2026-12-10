/*
 * Formeln in Tabellen anzeigen (Rechnen: formeln.js).
 *
 * Steht in einer Zelle „=…“, zeigt der Editor das Ergebnis; die Formel
 * selbst bleibt im Dokument und kommt wieder zum Vorschein, sobald der
 * Cursor in der Zelle steht. Gemacht mit Dekorationen -- am Dokument ändert
 * sich nichts, gespeichert wird die Formel.
 */
import { Extension } from '@tiptap/core';
import { Plugin, PluginKey } from '@tiptap/pm/state';
import { Decoration, DecorationSet } from '@tiptap/pm/view';
import { auswerten, formatieren } from './formeln';

const SCHLUESSEL = new PluginKey('formelAnzeige');

/** Zellen einer Tabelle: Positionen und Texte, Zeile für Zeile. */
function zellenVon(tabelle, pos) {
  const zellen = [];
  tabelle.forEach((zeile, zOff) => {
    const reihe = [];
    zeile.forEach((zelle, sOff) => {
      reihe.push({ pos: pos + 1 + zOff + 1 + sOff, knoten: zelle, text: zelle.textContent });
    });
    zellen.push(reihe);
  });
  return zellen;
}

function dekorationen(state, { sprache, erklaerung }) {
  const deko = [];
  const { from, to } = state.selection;
  state.doc.descendants((knoten, pos) => {
    if (knoten.type.name !== 'table') return true;
    const zellen = zellenVon(knoten, pos);
    if (!zellen.some((r) => r.some((z) => /^\s*=/.test(z.text)))) return false;
    const ergebnis = auswerten(zellen.map((r) => r.map((z) => z.text)));
    zellen.forEach((reihe, zi) => reihe.forEach((z, si) => {
      const e = ergebnis[zi][si];
      if (!e?.formel) return;
      const anfang = z.pos + 1;
      const ende = z.pos + z.knoten.nodeSize - 1;
      // Der Cursor in der Zelle: die Formel zeigen, wie sie dasteht.
      if (from >= anfang && to <= ende) return;
      deko.push(Decoration.inline(anfang, ende, { class: 'formel-roh' }));
      const anzeige = formatieren(e, sprache());
      const titel = e.fehler ? `${erklaerung(e.art)}\n${z.text.trim()}` : z.text.trim();
      // Ans Ende des ersten Absatzes der Zelle.
      const absatzEnde = z.pos + 1 + (z.knoten.firstChild?.nodeSize ?? 2) - 1;
      deko.push(Decoration.widget(absatzEnde, () => {
        const span = document.createElement('span');
        span.className = e.fehler ? 'formel-wert formel-fehler' : 'formel-wert';
        span.textContent = anzeige;
        span.title = titel;
        return span;
      }, { side: 1, key: `${z.pos}:${anzeige}:${titel}`, ignoreSelection: true }));
    }));
    return false;
  });
  return DecorationSet.create(state.doc, deko);
}

export const FormelAnzeige = Extension.create({
  name: 'formelAnzeige',

  addOptions() {
    return {
      // Schreibweise der Zahlen (Sprache der Oberfläche).
      sprache: () => 'de',
      // Was ein Fehler bedeutet, für den Hinweis beim Darüberfahren.
      erklaerung: (art) => art,
    };
  },

  addProseMirrorPlugins() {
    const optionen = this.options;
    return [
      new Plugin({
        key: SCHLUESSEL,
        props: {
          decorations: (state) => dekorationen(state, optionen),
        },
      }),
    ];
  },
});
