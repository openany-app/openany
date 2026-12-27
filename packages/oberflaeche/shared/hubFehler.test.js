import { describe, it, expect } from 'vitest';
import { hubNahFehlerText } from './hubFehler.js';

const t = (key, werte) => `${key} ${JSON.stringify(werte)}`;

describe('hubNahFehlerText', () => {
  it('übersetzt, was das andere Gerät meldet', () => {
    const lauf = { name: 'Vor Ort Probe', mit: 'Tablet', fehler: 'Network error: This project does not exist here.' };
    expect(hubNahFehlerText(lauf, t)).toBe('app.projekte.nahFehlt {"name":"Vor Ort Probe","mit":"Tablet"}');
    expect(hubNahFehlerText({ ...lauf, fehler: 'Not a member of this project.' }, t)).toMatch(/^app\.projekte\.nahNichtMitglied /);
    expect(hubNahFehlerText({ ...lauf, fehler: 'This list does not continue the one here.' }, t)).toMatch(/^app\.projekte\.nahListePasstNicht /);
    expect(hubNahFehlerText({ ...lauf, fehler: 'Not a local project.' }, t)).toMatch(/^app\.projekte\.nahOhneListe /);
  });

  it('nennt nur das Gerät, wenn es nicht erreichbar ist', () => {
    const lauf = { name: 'Garten', mit: 'Laptop', fehler: 'Network error: error sending request for url (https://192.0.2.1:53318/)' };
    expect(hubNahFehlerText(lauf, t)).toBe('app.schale.nichtErreichbar {"name":"Laptop"}');
  });

  it('lässt Unbekanntes stehen', () => {
    const lauf = { name: 'Garten', mit: 'Laptop', fehler: 'timeout' };
    expect(hubNahFehlerText(lauf, t)).toBe('app.projekte.laufNahFehler {"name":"Garten","mit":"Laptop","fehler":"timeout"}');
  });
});
