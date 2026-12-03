import { describe, it, expect } from 'vitest';
import { istBoard, boardLesen, boardText, leeresBoard, notizKarten } from './boardnotiz';

const karte = (id, uuid, name) => ({
  id, type: 'rectangle', version: 1, customData: { verweis: { art: 'notiz', uuid, name } },
});

describe('boardnotiz', () => {
  it('erkennt ein Board am Kopf', () => {
    expect(istBoard(leeresBoard())).toBe(true);
    expect(istBoard('# Notiz')).toBe(false);
    expect(istBoard(null)).toBe(false);
  });

  it('liest zurück, was es schreibt -- auch Klammern in Texten und Punkten', () => {
    const elemente = [
      { id: 'a', type: 'line', points: [[0, 0]], version: 2 },
      { id: 'b', type: 'text', text: 'Siehe [[Plan]] und [x]', version: 1 },
      { id: 'c', type: 'arrow', points: [[0, 0], [10, 5]], isDeleted: true, version: 4 },
    ];
    const text = boardText(elemente);
    expect(boardLesen(text)).toEqual(elemente);
  });

  it('schreibt kein [[ in den JSON-Block', () => {
    const text = boardText([{ id: 'a', type: 'line', points: [[[1, 2]]], text: '[[x]]' }]);
    const json = text.slice(text.indexOf('```json'));
    expect(json).not.toMatch(/\[\[|\]\]/);
  });

  it('nennt eingebundene Notizen als Verweis über die Kennung, je Notiz einmal', () => {
    const elemente = [
      karte('k1', '20261203101500', 'Einkauf'),
      karte('k2', '20261203101500', 'Einkauf'),
      karte('k3', '20261203101600', 'Alt'),
      { ...karte('k4', '20261203101700', 'Weg'), isDeleted: true },
    ];
    expect(notizKarten(elemente).map((k) => k.uuid)).toEqual(['20261203101500', '20261203101600']);
    const text = boardText(elemente, (uuid) => (uuid === '20261203101600' ? 'Neu' : null));
    expect(text).toContain('[[20261203101500 Einkauf]]');
    expect(text).toContain('[[20261203101600 Neu]]');
    expect(text.slice(0, text.indexOf('%% openany-board'))).not.toContain('20261203101700');
  });

  it('listet Texte für die Suche, ohne die Beschriftung der Karten', () => {
    const elemente = [
      karte('k1', '20261203101500', 'Einkauf'),
      { id: 't1', type: 'text', text: 'Einkauf\nNotiz', containerId: 'k1' },
      { id: 't2', type: 'text', text: 'Beete  im\nFrühjahr' },
    ];
    const text = boardText(elemente);
    const vorJson = text.slice(0, text.indexOf('%% openany-board'));
    expect(vorJson).toContain('Beete im Frühjahr');
    expect(vorJson).not.toContain('Einkauf Notiz');
  });

  it('liefert bei kaputtem Block leer statt Fehler', () => {
    expect(boardLesen('---\nopenany: board\n---\n%% openany-board\n```json\n{kaputt\n```\n')).toEqual([]);
  });
});

describe('zusammenfuehren', () => {
  it('nimmt je Element die neuere Fassung und behält, was nur eine Seite hat', async () => {
    const { zusammenfuehren } = await import('./boardnotiz');
    const eigene = [{ id: 'a', version: 3 }, { id: 'b', version: 1 }];
    const andere = [{ id: 'a', version: 2 }, { id: 'b', version: 2, isDeleted: true }, { id: 'c', version: 1 }];
    const aus = zusammenfuehren(eigene, andere);
    expect(Object.fromEntries(aus.map((e) => [e.id, e.version]))).toEqual({ a: 3, b: 2, c: 1 });
    expect(aus.find((e) => e.id === 'b').isDeleted).toBe(true);
  });
});

describe('durchsuchbar', () => {
  it('nimmt bei einem Board nur Verweise und Texte', async () => {
    const { durchsuchbar, boardText } = await import('./boardnotiz');
    const text = boardText([{ id: 't', type: 'text', text: 'Beete im Frühjahr' }, { id: 'r', type: 'rectangle' }]);
    expect(durchsuchbar(text)).toContain('Beete im Frühjahr');
    expect(durchsuchbar(text)).not.toContain('rectangle');
    expect(durchsuchbar('# Notiz mit rectangle')).toBe('# Notiz mit rectangle');
  });
});
