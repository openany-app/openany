import { describe, it, expect } from 'vitest';
import {
  drehwinkel, gedrehteGroesse, zielGroesse, homographie, abbilden,
  abbildung, entzerren, volleEcken, insGedrehte, insOriginal, eckenFuerAbbildung,
} from './entzerren';

/** Ein RGBA-Bild aus einer Farbfunktion. */
function bild(width, height, farbe) {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const [r, g, b] = farbe(x, y);
      const o = (y * width + x) * 4;
      data[o] = r; data[o + 1] = g; data[o + 2] = b; data[o + 3] = 255;
    }
  }
  return { data, width, height };
}

const pixel = (data, width, x, y) => {
  const o = (y * width + x) * 4;
  return [data[o], data[o + 1], data[o + 2]];
};

const nah = (p, q, eps = 1e-6) => {
  expect(p.x).toBeCloseTo(q.x, 6);
  expect(p.y).toBeCloseTo(q.y, 6);
  return eps;
};

describe('Drehwinkel und Groesse', () => {
  it('eine Vierteldrehung nach links ist −90°, vier sind keine', () => {
    expect(drehwinkel({ viertel: 1, fein: 0 })).toBe(-90);
    expect(drehwinkel({ viertel: 4, fein: 0.3 })).toBeCloseTo(0.3);
    expect(drehwinkel({ viertel: 3, fein: -1 })).toBe(-271);
  });

  it('eine Vierteldrehung tauscht Breite und Hoehe', () => {
    const g = gedrehteGroesse(400, 300, { viertel: 1, fein: 0 });
    expect(Math.round(g.width)).toBe(300);
    expect(Math.round(g.height)).toBe(400);
  });

  it('die Zielgroesse nimmt je Achse die laengere Kante', () => {
    const z = zielGroesse([{ x: 10, y: 0 }, { x: 90, y: 0 }, { x: 100, y: 50 }, { x: 0, y: 50 }]);
    expect(z).toEqual({ width: 100, height: 51 });
  });
});

describe('Homographie', () => {
  it('bildet die vier Ecken genau aufeinander ab', () => {
    const von = [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 100, y: 140 }, { x: 0, y: 140 }];
    const nach = [{ x: 12, y: 30 }, { x: 410, y: 8 }, { x: 440, y: 600 }, { x: 3, y: 580 }];
    const h = homographie(von, nach);
    von.forEach((p, i) => nah(abbilden(h, p.x, p.y), nach[i]));
  });

  it('gibt bei drei Ecken auf einer Linie auf', () => {
    const von = [{ x: 0, y: 0 }, { x: 1, y: 0 }, { x: 1, y: 1 }, { x: 0, y: 1 }];
    const nach = [{ x: 0, y: 0 }, { x: 1, y: 0 }, { x: 2, y: 0 }, { x: 3, y: 0 }];
    expect(homographie(von, nach)).toBeNull();
  });
});

describe('Abbildung ins Original', () => {
  it('ohne Drehung und mit vollen Ecken ist es das Bild selbst', () => {
    const q = bild(6, 4, (x, y) => [x * 40, y * 60, 7]);
    const e = { viertel: 0, fein: 0, ecken: [{ x: 0, y: 0 }, { x: 6, y: 0 }, { x: 6, y: 4 }, { x: 0, y: 4 }] };
    const m = abbildung(6, 4, e, 6, 4);
    const aus = entzerren(q, m, 6, 4);
    expect(Array.from(aus)).toEqual(Array.from(q.data));
  });

  it('eine Vierteldrehung nach links legt die rechte Spalte nach oben', () => {
    // 3×2: links rot, Mitte gruen, rechts blau.
    const farben = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
    const q = bild(3, 2, (x) => farben[x]);
    const e = { viertel: 1, fein: 0, ecken: [{ x: 0, y: 0 }, { x: 2, y: 0 }, { x: 2, y: 3 }, { x: 0, y: 3 }] };
    const m = abbildung(3, 2, e, 2, 3);
    const aus = entzerren(q, m, 2, 3);
    // Nach links gedreht: oben steht, was rechts war.
    expect(pixel(aus, 2, 0, 0)).toEqual([0, 0, 255]);
    expect(pixel(aus, 2, 1, 1)).toEqual([0, 255, 0]);
    expect(pixel(aus, 2, 0, 2)).toEqual([255, 0, 0]);
  });

  it('ein schraeges Blatt wird zum vollen Rechteck', () => {
    // Weisses Trapez auf schwarzem Grund -- nach dem Entzerren nur noch Weiss.
    const ecken = [{ x: 20, y: 10 }, { x: 80, y: 14 }, { x: 90, y: 90 }, { x: 10, y: 86 }];
    const innen = (x, y) => {
      // Punkt im konvexen Viereck? (alle Kreuzprodukte gleiches Vorzeichen)
      let pos = 0;
      for (let i = 0; i < 4; i++) {
        const a = ecken[i];
        const b = ecken[(i + 1) % 4];
        if ((b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x) > 0) pos++;
      }
      return pos === 4;
    };
    const q = bild(100, 100, (x, y) => (innen(x + 0.5, y + 0.5) ? [255, 255, 255] : [0, 0, 0]));
    const e = { viertel: 0, fein: 0, ecken };
    const z = zielGroesse(ecken);
    const aus = entzerren(q, abbildung(100, 100, e, z.width, z.height), z.width, z.height, { grau: true });
    let dunkel = 0;
    // Den aeussersten Pixelring auslassen: Dort mischt das Bilineare die Kante mit.
    for (let y = 2; y < z.height - 2; y++) {
      for (let x = 2; x < z.width - 2; x++) if (pixel(aus, z.width, x, y)[0] < 200) dunkel++;
    }
    expect(dunkel).toBe(0);
  });

  it('was ausserhalb des Fotos liegt, wird weiss', () => {
    const q = bild(4, 4, () => [0, 0, 0]);
    const e = { viertel: 0, fein: 0, ecken: [{ x: -10, y: -10 }, { x: -2, y: -10 }, { x: -2, y: -2 }, { x: -10, y: -2 }] };
    const aus = entzerren(q, abbildung(4, 4, e, 4, 4), 4, 4);
    expect(pixel(aus, 4, 1, 1)).toEqual([255, 255, 255]);
  });
});

describe('Vorschlaege fuer den Dialog', () => {
  it('volle Ecken liegen etwas innerhalb des gedrehten Bildes', () => {
    const [ol, , ur] = volleEcken(400, 300, { viertel: 1, fein: 0 });
    expect(ol.x).toBeGreaterThan(0);
    expect(ur.x).toBeLessThan(300.0001);
    expect(ur.y).toBeLessThan(400.0001);
  });

  it('insGedrehte ist die Umkehrung der Abbildung zurueck ins Original', () => {
    const e = { viertel: 1, fein: 2.3, ecken: null };
    const punkte = [{ x: 30, y: 40 }, { x: 370, y: 20 }, { x: 390, y: 280 }, { x: 10, y: 260 }];
    const gedreht = insGedrehte(400, 300, e, punkte);
    // Mit diesen Ecken und einem Ziel gleich dem gedrehten Viereck muss die
    // Abbildung die Zielecken wieder auf die Originalpunkte bringen.
    const m = abbildung(400, 300, { ...e, ecken: gedreht }, 100, 100);
    const zurueck = [abbilden(m, 0, 0), abbilden(m, 100, 0), abbilden(m, 100, 100), abbilden(m, 0, 100)];
    zurueck.forEach((p, i) => nah(p, punkte[i]));
  });
});

describe('Ecken zwischen Original und Dialog', () => {
  it('insOriginal hebt insGedrehte auf', () => {
    const e = { viertel: 3, fein: -4.2 };
    const p = [{ x: 12, y: 340 }, { x: 250, y: 7 }];
    insOriginal(400, 300, e, insGedrehte(400, 300, e, p)).forEach((q, i) => nah(q, p[i]));
  });

  it('nach einer Vierteldrehung links ist die Ecke oben rechts die neue oben links', () => {
    const original = [{ x: 0, y: 0 }, { x: 400, y: 0 }, { x: 400, y: 300 }, { x: 0, y: 300 }];
    const [ol, or, ur, ul] = eckenFuerAbbildung(400, 300, { viertel: 1, fein: 0 }, original);
    nah(ol, { x: 0, y: 0 });
    nah(or, { x: 300, y: 0 });
    nah(ur, { x: 300, y: 400 });
    nah(ul, { x: 0, y: 400 });
  });
});
