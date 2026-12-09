// Ein Dokumentfoto entzerren: vier Ecken, die jemand im Bearbeiten-Schritt
// gesetzt hat, auf ein gerades Rechteck bringen (docs/plan-dokument-
// zuschnitt.md).
//
// Reine Rechnerei ohne Canvas, damit sie sich an synthetischen Bildern mit
// bekanntem Ergebnis pruefen laesst; prepareImage.js bringt die Pixel hin und
// zurueck.
//
// DIE ECKEN STEHEN IM GEDREHTEN BILD -- so, wie es im Dialog zu sehen ist:
// nach der EXIF-Drehung, den 90°-Schritten (`viertel`, je eine Vierteldrehung
// nach links) und der Feindrehung (`fein`, Grad, positiv = im Uhrzeigersinn
// wie `ctx.rotate`). Gerechnet wird aber im Original: Jedes Zielpixel wird
// ueber EINE Matrix (Homographie mal Drehung) ins Originalfoto zurueckverfolgt
// und dort einmal bilinear gelesen. Ein Zwischenbild der Drehung waere ein
// zweites Weichzeichnen und bei einem 12-Megapixel-Foto ein zweites Mal
// fuenfzig Megabyte.

import { rotatedBounds } from './imageMath';

/** Der ganze Drehwinkel in Grad: Vierteldrehungen nach links plus fein. */
export function drehwinkel({ viertel = 0, fein = 0 } = {}) {
  return -90 * (((viertel % 4) + 4) % 4) + fein;
}

/** Groesse des gedrehten Bildes -- das, was der Dialog zeigt. */
export function gedrehteGroesse(width, height, einstellung) {
  return rotatedBounds(width, height, drehwinkel(einstellung));
}

/**
 * Wie gross das entzerrte Blatt wird, in Pixeln des Originals: je Achse die
 * laengere der beiden gegenueberliegenden Kanten. Die kuerzere naehme dem
 * Blatt an der weiter entfernten Seite Aufloesung weg.
 *
 * @param {{x:number,y:number}[]} ecken  oben links, oben rechts, unten rechts, unten links
 */
export function zielGroesse(ecken) {
  const [ol, or, ur, ul] = ecken;
  const abstand = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
  return {
    width: Math.max(1, Math.round(Math.max(abstand(ol, or), abstand(ul, ur)))),
    height: Math.max(1, Math.round(Math.max(abstand(ol, ul), abstand(or, ur)))),
  };
}

/**
 * Loest A·x = b (n×n) nach Gauss mit Spaltenpivot. Gibt `null` zurueck, wenn
 * das System keine eindeutige Loesung hat -- bei drei Ecken auf einer Linie.
 */
function loesen(a, b) {
  const n = b.length;
  const m = a.map((zeile, i) => [...zeile, b[i]]);
  for (let s = 0; s < n; s++) {
    let p = s;
    for (let z = s + 1; z < n; z++) if (Math.abs(m[z][s]) > Math.abs(m[p][s])) p = z;
    if (Math.abs(m[p][s]) < 1e-12) return null;
    [m[s], m[p]] = [m[p], m[s]];
    for (let z = 0; z < n; z++) {
      if (z === s) continue;
      const f = m[z][s] / m[s][s];
      for (let k = s; k <= n; k++) m[z][k] -= f * m[s][k];
    }
  }
  return m.map((zeile, i) => zeile[n] / zeile[i]);
}

/**
 * Die Homographie, die die vier Punkte `von` auf die vier Punkte `nach`
 * abbildet, als 3×3-Matrix in Zeilen (h33 = 1). `null` bei einem entarteten
 * Viereck.
 */
export function homographie(von, nach) {
  const a = [];
  const b = [];
  for (let i = 0; i < 4; i++) {
    const { x, y } = von[i];
    const { x: u, y: v } = nach[i];
    a.push([x, y, 1, 0, 0, 0, -u * x, -u * y]);
    b.push(u);
    a.push([0, 0, 0, x, y, 1, -v * x, -v * y]);
    b.push(v);
  }
  const h = loesen(a, b);
  if (!h) return null;
  return [
    [h[0], h[1], h[2]],
    [h[3], h[4], h[5]],
    [h[6], h[7], 1],
  ];
}

const mal = (a, b) => a.map((zeile) => [0, 1, 2].map((j) => zeile[0] * b[0][j] + zeile[1] * b[1][j] + zeile[2] * b[2][j]));

/** Einen Punkt durch eine 3×3-Matrix schicken (mit perspektivischer Teilung). */
export function abbilden(m, x, y) {
  const w = m[2][0] * x + m[2][1] * y + m[2][2];
  return {
    x: (m[0][0] * x + m[0][1] * y + m[0][2]) / w,
    y: (m[1][0] * x + m[1][1] * y + m[1][2]) / w,
  };
}

/**
 * Die Matrix vom Pixel des Ergebnisses (Groesse `zielBreite`×`zielHoehe`)
 * zurueck ins Originalfoto (`width`×`height`).
 *
 * Erst die Homographie vom Zielrechteck auf die Ecken im gedrehten Bild, dann
 * die Drehung zurueck: Der Dialog dreht um die Mitte und legt das Ergebnis in
 * die Mitte seiner (groesseren) Huelle -- genau so wie `renderRotated`.
 */
export function abbildung(width, height, einstellung, zielBreite, zielHoehe) {
  const h = homographie(
    [
      { x: 0, y: 0 },
      { x: zielBreite, y: 0 },
      { x: zielBreite, y: zielHoehe },
      { x: 0, y: zielHoehe },
    ],
    einstellung.ecken,
  );
  if (!h) return null;

  const grad = drehwinkel(einstellung);
  const g = gedrehteGroesse(width, height, einstellung);
  const rad = (-grad * Math.PI) / 180;
  const c = Math.cos(rad);
  const s = Math.sin(rad);
  // p_o = Rot(-grad) · (p_r − Mitte_r) + Mitte_o
  const zurueck = [
    [c, -s, width / 2 - (c * g.width) / 2 + (s * g.height) / 2],
    [s, c, height / 2 - (s * g.width) / 2 - (c * g.height) / 2],
    [0, 0, 1],
  ];
  return mal(zurueck, h);
}

/**
 * Das Ergebnis malen: jedes Zielpixel ueber `m` im Original nachschlagen und
 * bilinear lesen. Was ausserhalb des Fotos liegt, wird weiss -- auf einem
 * Dokument sieht Schwarz nach Fehler aus, und Tesseract haelt es fuer Inhalt.
 *
 * @param {{data: Uint8ClampedArray, width: number, height: number}} quelle  RGBA
 * @param {number[][]} m  aus `abbildung` (Ziel -> Quelle, in Pixeln der Quelle)
 * @param {boolean} grau  Graustufen fuers Arbeitsbild der Erkennung
 * @returns {Uint8ClampedArray}  RGBA, zielBreite×zielHoehe
 */
export function entzerren(quelle, m, zielBreite, zielHoehe, { grau = false } = {}) {
  const { data, width, height } = quelle;
  const aus = new Uint8ClampedArray(zielBreite * zielHoehe * 4);
  const [[a, b, c], [d, e, f], [g, h, i]] = m;
  const px = [0, 0, 0];

  for (let y = 0; y < zielHoehe; y++) {
    // Pixelmitten: Ziel (x+0.5, y+0.5) -> Quelle, dann wieder auf Ecken.
    const yy = y + 0.5;
    for (let x = 0; x < zielBreite; x++) {
      const xx = x + 0.5;
      const w = g * xx + h * yy + i;
      const sx = (a * xx + b * yy + c) / w - 0.5;
      const sy = (d * xx + e * yy + f) / w - 0.5;
      const o = (y * zielBreite + x) * 4;

      if (sx < -0.5 || sy < -0.5 || sx > width - 0.5 || sy > height - 0.5) {
        aus[o] = aus[o + 1] = aus[o + 2] = 255;
        aus[o + 3] = 255;
        continue;
      }

      const x0 = Math.max(0, Math.min(width - 1, Math.floor(sx)));
      const y0 = Math.max(0, Math.min(height - 1, Math.floor(sy)));
      const x1 = Math.min(width - 1, x0 + 1);
      const y1 = Math.min(height - 1, y0 + 1);
      const fx = Math.max(0, Math.min(1, sx - x0));
      const fy = Math.max(0, Math.min(1, sy - y0));
      const i00 = (y0 * width + x0) * 4;
      const i10 = (y0 * width + x1) * 4;
      const i01 = (y1 * width + x0) * 4;
      const i11 = (y1 * width + x1) * 4;
      for (let k = 0; k < 3; k++) {
        const oben = data[i00 + k] + (data[i10 + k] - data[i00 + k]) * fx;
        const unten = data[i01 + k] + (data[i11 + k] - data[i01 + k]) * fx;
        px[k] = oben + (unten - oben) * fy;
      }
      if (grau) {
        const l = 0.299 * px[0] + 0.587 * px[1] + 0.114 * px[2];
        aus[o] = aus[o + 1] = aus[o + 2] = l;
      } else {
        aus[o] = px[0];
        aus[o + 1] = px[1];
        aus[o + 2] = px[2];
      }
      aus[o + 3] = 255;
    }
  }
  return aus;
}

/**
 * Ecken im gedrehten Bild, die nichts wegschneiden: das ganze gedrehte Bild,
 * ein wenig nach innen gerueckt, damit die Griffe nicht am Rand kleben. Der
 * Vorschlag, wenn die Blatterkennung nichts findet.
 */
export function volleEcken(width, height, einstellung, rand = 0.04) {
  const g = gedrehteGroesse(width, height, einstellung);
  const dx = g.width * rand;
  const dy = g.height * rand;
  return [
    { x: dx, y: dy },
    { x: g.width - dx, y: dy },
    { x: g.width - dx, y: g.height - dy },
    { x: dx, y: g.height - dy },
  ];
}

/**
 * Punkte aus dem Original ins gedrehte Bild bringen -- fuer den Vorschlag der
 * Blatterkennung, die auf dem ungedrehten Foto sucht.
 */
export function insGedrehte(width, height, einstellung, punkte) {
  const grad = drehwinkel(einstellung);
  const g = gedrehteGroesse(width, height, einstellung);
  const rad = (grad * Math.PI) / 180;
  const c = Math.cos(rad);
  const s = Math.sin(rad);
  return punkte.map(({ x, y }) => {
    const dx = x - width / 2;
    const dy = y - height / 2;
    return { x: g.width / 2 + c * dx - s * dy, y: g.height / 2 + s * dx + c * dy };
  });
}

/** Die Umkehrung von `insGedrehte`: ein Punkt im gedrehten Bild zurueck ins Original. */
export function insOriginal(width, height, einstellung, punkte) {
  const grad = drehwinkel(einstellung);
  const g = gedrehteGroesse(width, height, einstellung);
  const rad = (-grad * Math.PI) / 180;
  const c = Math.cos(rad);
  const s = Math.sin(rad);
  return punkte.map(({ x, y }) => {
    const dx = x - g.width / 2;
    const dy = y - g.height / 2;
    return { x: width / 2 + c * dx - s * dy, y: height / 2 + s * dx + c * dy };
  });
}

/**
 * Die Ecken fuer `abbildung`: aus dem Original ins gedrehte Bild, und in die
 * Reihenfolge, die dort gilt. Eine Vierteldrehung nach links macht aus der
 * Ecke oben rechts die Ecke oben links -- die Reihenfolge rueckt also um
 * `viertel` weiter. Die Feindrehung (±5°) aendert daran nichts.
 */
export function eckenFuerAbbildung(width, height, einstellung, eckenImOriginal) {
  const gedreht = insGedrehte(width, height, einstellung, eckenImOriginal);
  const v = (((einstellung.viertel ?? 0) % 4) + 4) % 4;
  return [0, 1, 2, 3].map((i) => gedreht[(i + v) % 4]);
}
