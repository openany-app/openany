import { describe, it, expect } from 'vitest';
import { einsammeln, einsetzen } from './webspeicher.js';

function speicher(anfang = {}) {
  const m = new Map(Object.entries(anfang));
  return {
    get length() { return m.size; },
    key: (i) => [...m.keys()][i] ?? null,
    getItem: (k) => (m.has(k) ? m.get(k) : null),
    setItem: (k, v) => m.set(k, String(v)),
    clear: () => m.clear(),
    alles: () => Object.fromEntries(m),
  };
}

describe('webspeicher', () => {
  it('sammelt alles außer dem Zwischengespeicherten', () => {
    const s = speicher({
      openany_theme: 'dark',
      openany_brief_absender: '{"absender":"Beispiel Probe"}',
      openany_rechtstext_datenschutz: 'lang',
    });
    expect(einsammeln(s)).toEqual({
      openany_theme: 'dark',
      openany_brief_absender: '{"absender":"Beispiel Probe"}',
    });
  });

  it('ersetzt den Bestand ganz', () => {
    const s = speicher({ openany_theme: 'light', openany_locale: 'en' });
    einsetzen(s, { openany_theme: 'dark' });
    expect(s.alles()).toEqual({ openany_theme: 'dark' });
  });

  it('leert bei einer leeren Liste', () => {
    const s = speicher({ openany_theme: 'dark' });
    einsetzen(s, {});
    expect(s.alles()).toEqual({});
  });
});
