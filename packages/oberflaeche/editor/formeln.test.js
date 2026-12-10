import { describe, it, expect } from 'vitest';
import { auswerten, formatieren, zahlAus, spaltenIndex } from './formeln';

const wert = (raster, z, s) => {
  const e = auswerten(raster)[z][s];
  return e.fehler ?? e.wert;
};

describe('Formeln in Tabellen', () => {
  const einkauf = [
    ['Ding', 'Preis', 'Menge', 'Summe'],
    ['Brot', '3,50 €', '2', '=B2*C2'],
    ['Milch', '1.20', '3', '=B3*C3'],
    ['', '', '', '=SUMME(D2:D3)'],
  ];

  it('rechnet mit Bezügen und Bereichen', () => {
    expect(wert(einkauf, 1, 3)).toBe(7);
    expect(wert(einkauf, 2, 3)).toBeCloseTo(3.6);
    expect(wert(einkauf, 3, 3)).toBeCloseTo(10.6);
  });

  it('kennt die Funktionen, auch englisch und mit Komma zwischen Bezügen', () => {
    const r = [['1', '2', '3', ''], ['=MITTELWERT(A1:C1)', '=max(A1;C1)', '=COUNT(A1:D1)', '=RUNDEN(10/3; 2)'], ['=SUM(A1,B1)', '=PRODUKT(A1:C1)', '=ABS(-4)', '=2^3+(1-3)*2']];
    expect(wert(r, 1, 0)).toBe(2);
    expect(wert(r, 1, 1)).toBe(3);
    expect(wert(r, 1, 2)).toBe(3);
    expect(wert(r, 1, 3)).toBe(3.33);
    expect(wert(r, 2, 0)).toBe(3);
    expect(wert(r, 2, 1)).toBe(6);
    expect(wert(r, 2, 2)).toBe(4);
    expect(wert(r, 2, 3)).toBe(4);
  });

  it('meldet Fehler statt zu raten', () => {
    const r = [['=A2', '=Z9', '=1/0', '=FOO(1)', '=1+', '=A1+1'], ['=A1', '', '', '', '', '']];
    expect(wert(r, 0, 0)).toBe('#CYCLE!');
    expect(wert(r, 1, 0)).toBe('#CYCLE!');
    expect(wert(r, 0, 1)).toBe('#REF!');
    expect(wert(r, 0, 2)).toBe('#DIV/0!');
    expect(wert(r, 0, 3)).toBe('#NAME?');
    expect(wert(r, 0, 4)).toBe('#ERROR!');
    expect(wert(r, 0, 5)).toBe('#CYCLE!');
  });

  it('liest Zahlen deutsch, englisch und mit Einheit', () => {
    expect(zahlAus('1.234,50')).toBe(1234.5);
    expect(zahlAus('1,234.50')).toBe(1234.5);
    expect(zahlAus('3,5 kg')).toBe(3.5);
    expect(zahlAus('€ 12')).toBe(12);
    expect(zahlAus('−2')).toBe(-2);
    expect(zahlAus('Brot')).toBe(null);
    expect(zahlAus('')).toBe(null);
    expect(spaltenIndex('AA')).toBe(26);
  });

  it('zeigt Ergebnisse in der Schreibweise der Sprache', () => {
    expect(formatieren({ formel: true, wert: 0.1 + 0.2 }, 'de')).toBe('0,3');
    expect(formatieren({ formel: true, wert: 1234.5 }, 'en')).toBe('1,234.5');
    expect(formatieren({ formel: true, fehler: '#REF!' }, 'de')).toBe('#REF!');
    expect(formatieren({ formel: false }, 'de')).toBe('');
  });
});
