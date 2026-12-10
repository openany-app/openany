/*
 * FORMELN IN NOTIZ-TABELLEN -- rechnen, ohne Tabellenkalkulation zu werden.
 *
 * Eine Zelle, deren Text mit „=“ beginnt, ist eine Formel. Gespeichert wird
 * die Formel (die Notiz bleibt Markdown, Zettlr und andere Programme zeigen
 * sie als Text); das Ergebnis rechnen der Editor (FormelAnzeige.js) und die
 * Druckfassung (druck/markdownZuTypst.js) jedes Mal hieraus.
 *
 * Zellbezüge wie in einer Tabellenkalkulation: Spalten A, B, C …, Zeilen ab 1
 * -- die Kopfzeile ist Zeile 1. Bereiche mit Doppelpunkt (B2:B5), Argumente
 * mit Semikolon (oder Komma zwischen Bezügen). Dazu + − * / ^ und Klammern.
 *
 *   =SUMME(B2:B5)   =MITTELWERT(B2:B5)   =B2*C2   =RUNDEN(B6/3; 2)
 *
 * Zahlen in Zellen dürfen deutsch oder englisch geschrieben sein (1.234,50
 * oder 1,234.50) und Einheiten tragen (12 €, 3 kg) -- gerechnet wird mit der
 * Zahl darin.
 */

/** Fehler, wie Tabellenkalkulationen sie zeigen -- in jeder Sprache gleich. */
export const FEHLER = {
  bezug: '#REF!',
  wert: '#VALUE!',
  null: '#DIV/0!',
  name: '#NAME?',
  zyklus: '#CYCLE!',
  syntax: '#ERROR!',
};

class Formelfehler extends Error {
  constructor(art) {
    super(art);
    this.art = art;
  }
}

/** Ist dieser Zelltext eine Formel? */
export const istFormel = (text) => /^\s*=/.test(String(text ?? ''));

/** „B“ → 1, „AA“ → 26. */
export function spaltenIndex(buchstaben) {
  let n = 0;
  for (const z of buchstaben.toUpperCase()) n = n * 26 + (z.charCodeAt(0) - 64);
  return n - 1;
}

/**
 * Die Zahl in einem Zelltext, sonst null. Leer zählt als null (nicht 0):
 * Leere Zellen fallen aus MITTELWERT und ANZAHL heraus.
 */
export function zahlAus(text) {
  const t = String(text ?? '').replace(/[\s\u00a0\u202f]/g, '');
  const m = t.match(/[-+−]?\d[\d.,']*/);
  if (!m) return null;
  let z = m[0].replace('−', '-').replace(/'/g, '');
  const komma = z.lastIndexOf(',');
  const punkt = z.lastIndexOf('.');
  if (komma >= 0 && punkt >= 0) {
    // Das letzte der beiden trennt die Nachkommastellen.
    z = komma > punkt ? z.replace(/\./g, '').replace(',', '.') : z.replace(/,/g, '');
  } else if (komma >= 0) {
    // Ein einzelnes Komma trennt Nachkommastellen (3,5), mehrere Tausender.
    z = z.match(/,/g).length > 1 ? z.replace(/,/g, '') : z.replace(',', '.');
  } else if ((z.match(/\./g) || []).length > 1) {
    z = z.replace(/\./g, '');
  }
  const n = Number(z);
  return Number.isFinite(n) ? n : null;
}

/* ---- Zerlegen ------------------------------------------------------------ */

const ZEICHEN = /\s*(?:(\d+(?:[.,]\d+)?)|([A-Za-z]{1,3}\d{1,5}(?::[A-Za-z]{1,3}\d{1,5})?)(?![A-Za-zÄÖÜäöü(])|([A-Za-zÄÖÜäöü]+)(?=\s*\()|([-+*/^();,:−×÷]))/y;

function zerlegen(formel) {
  const aus = [];
  ZEICHEN.lastIndex = 0;
  while (!/^\s*$/.test(formel.slice(ZEICHEN.lastIndex))) {
    const m = ZEICHEN.exec(formel);
    if (!m) throw new Formelfehler('syntax');
    if (m[1] !== undefined) aus.push({ art: 'zahl', wert: Number(m[1].replace(',', '.')) });
    else if (m[2] !== undefined) aus.push({ art: 'bezug', wert: m[2].toUpperCase() });
    else if (m[3] !== undefined) aus.push({ art: 'name', wert: m[3].toUpperCase() });
    else aus.push({ art: 'op', wert: { '−': '-', '×': '*', '÷': '/' }[m[4]] ?? m[4] });
  }
  return aus;
}

/* ---- Funktionen ---------------------------------------------------------- */

const zahlen = (args) => args.flat().filter((x) => typeof x === 'number');
const eine = (args) => {
  const z = zahlen(args);
  if (z.length !== 1) throw new Formelfehler('wert');
  return z[0];
};

const FUNKTIONEN = {
  SUMME: (a) => zahlen(a).reduce((s, x) => s + x, 0),
  MITTELWERT: (a) => {
    const z = zahlen(a);
    if (!z.length) throw new Formelfehler('null');
    return z.reduce((s, x) => s + x, 0) / z.length;
  },
  MIN: (a) => (zahlen(a).length ? Math.min(...zahlen(a)) : 0),
  MAX: (a) => (zahlen(a).length ? Math.max(...zahlen(a)) : 0),
  ANZAHL: (a) => zahlen(a).length,
  PRODUKT: (a) => zahlen(a).reduce((s, x) => s * x, 1),
  ABS: (a) => Math.abs(eine(a)),
  RUNDEN: (a) => {
    const [x, stellen = 0] = a.map((v) => (Array.isArray(v) ? eine([v]) : v));
    if (typeof x !== 'number' || typeof stellen !== 'number') throw new Formelfehler('wert');
    const f = 10 ** Math.trunc(stellen);
    return Math.round(x * f) / f;
  },
};
// Andere Namen derselben Funktionen (englisch, kurz).
Object.assign(FUNKTIONEN, {
  SUM: FUNKTIONEN.SUMME,
  MITTEL: FUNKTIONEN.MITTELWERT,
  AVERAGE: FUNKTIONEN.MITTELWERT,
  AVG: FUNKTIONEN.MITTELWERT,
  COUNT: FUNKTIONEN.ANZAHL,
  PRODUCT: FUNKTIONEN.PRODUKT,
  ROUND: FUNKTIONEN.RUNDEN,
});

/* ---- Rechnen ------------------------------------------------------------- */

/**
 * Die Tabelle auswerten. `raster`: die Zelltexte, Zeile für Zeile (die
 * Kopfzeile zuerst). Zurück dasselbe Raster mit je
 *   { formel: false }                      -- gewöhnliche Zelle
 *   { formel: true, wert: Zahl }           -- gerechnet
 *   { formel: true, art, fehler: '#REF!' } -- nicht zu rechnen
 */
export function auswerten(raster) {
  const ergebnis = raster.map((zeile) => zeile.map(() => null));
  const inArbeit = new Set();

  // Der Wert einer Zelle als Zahl, null (leer/Text) -- oder ein Fehler.
  function zelle(z, s) {
    if (z < 0 || s < 0 || z >= raster.length || s >= (raster[z]?.length ?? 0)) throw new Formelfehler('bezug');
    const text = raster[z][s];
    if (!istFormel(text)) return zahlAus(text);
    const e = formelZelle(z, s);
    if (e.fehler) throw new Formelfehler(e.art);
    return e.wert;
  }

  function bezug(b) {
    const m = b.match(/^([A-Z]+)(\d+)$/);
    return [Number(m[2]) - 1, spaltenIndex(m[1])];
  }

  function bereich(b) {
    const [von, bis] = b.split(':').map(bezug);
    const werte = [];
    for (let z = Math.min(von[0], bis[0]); z <= Math.max(von[0], bis[0]); z++) {
      for (let s = Math.min(von[1], bis[1]); s <= Math.max(von[1], bis[1]); s++) {
        werte.push(zelle(z, s));
      }
    }
    return werte;
  }

  function rechnen(formel) {
    const z = zerlegen(formel);
    let i = 0;
    const nimm = (op) => {
      if (z[i]?.art === 'op' && z[i].wert === op) { i++; return true; }
      return false;
    };
    const zahl = (v) => {
      if (Array.isArray(v)) throw new Formelfehler('wert');
      return v ?? 0;
    };

    function ausdruck() {
      let v = produkt();
      for (;;) {
        if (nimm('+')) v = zahl(v) + zahl(produkt());
        else if (nimm('-')) v = zahl(v) - zahl(produkt());
        else return v;
      }
    }
    function produkt() {
      let v = potenz();
      for (;;) {
        if (nimm('*')) v = zahl(v) * zahl(potenz());
        else if (nimm('/')) {
          const d = zahl(potenz());
          if (d === 0) throw new Formelfehler('null');
          v = zahl(v) / d;
        } else return v;
      }
    }
    function potenz() {
      const v = vorzeichen();
      if (nimm('^')) return zahl(v) ** zahl(potenz());
      return v;
    }
    function vorzeichen() {
      if (nimm('-')) return -zahl(vorzeichen());
      if (nimm('+')) return zahl(vorzeichen());
      return einfach();
    }
    function einfach() {
      const t = z[i];
      if (!t) throw new Formelfehler('syntax');
      i++;
      if (t.art === 'zahl') return t.wert;
      if (t.art === 'bezug') return t.wert.includes(':') ? bereich(t.wert) : zelle(...bezug(t.wert));
      if (t.art === 'name') {
        const f = FUNKTIONEN[t.wert];
        if (!f) throw new Formelfehler('name');
        if (!nimm('(')) throw new Formelfehler('syntax');
        const args = [];
        if (!nimm(')')) {
          do args.push(ausdruck()); while (nimm(';') || nimm(','));
          if (!nimm(')')) throw new Formelfehler('syntax');
        }
        return f(args);
      }
      if (t.art === 'op' && t.wert === '(') {
        const v = ausdruck();
        if (!nimm(')')) throw new Formelfehler('syntax');
        return v;
      }
      throw new Formelfehler('syntax');
    }

    const v = ausdruck();
    if (i < z.length) throw new Formelfehler('syntax');
    const n = zahl(v);
    if (!Number.isFinite(n)) throw new Formelfehler('wert');
    return n;
  }

  function formelZelle(z, s) {
    if (ergebnis[z][s]) return ergebnis[z][s];
    const schluessel = `${z}:${s}`;
    if (inArbeit.has(schluessel)) throw new Formelfehler('zyklus');
    inArbeit.add(schluessel);
    let e;
    try {
      e = { formel: true, wert: rechnen(String(raster[z][s]).replace(/^\s*=/, '')) };
    } catch (f) {
      // Ein Fehler in einer Zelle, auf die sich diese bezieht, ist auch
      // hier einer -- so tragen alle Zellen eines Zyklus „#CYCLE!“.
      const art = f instanceof Formelfehler ? f.art : 'syntax';
      e = { formel: true, art, fehler: FEHLER[art] };
    }
    inArbeit.delete(schluessel);
    ergebnis[z][s] = e;
    return e;
  }

  raster.forEach((zeile, z) => zeile.forEach((text, s) => {
    if (ergebnis[z][s]) return;
    ergebnis[z][s] = istFormel(text) ? formelZelle(z, s) : { formel: false };
  }));
  return ergebnis;
}

/** Ein Ergebnis zum Anzeigen -- in der Schreibweise der Sprache. */
export function formatieren(e, sprache = 'de') {
  if (!e?.formel) return '';
  if (e.fehler) return e.fehler;
  const rund = Number(e.wert.toPrecision(12));
  return new Intl.NumberFormat(sprache, { maximumFractionDigits: 10 }).format(rund);
}
