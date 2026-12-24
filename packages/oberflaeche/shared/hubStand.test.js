import { describe, it, expect } from 'vitest';
import { hubStandMerken, hubStandLesen, ohneVerbindung, HUB_STAND } from './hubStand.js';
import { einsammeln } from './webspeicher.js';

function speicher() {
  const m = new Map();
  return {
    get length() { return m.size; },
    key: (i) => [...m.keys()][i] ?? null,
    getItem: (k) => (m.has(k) ? m.get(k) : null),
    setItem: (k, v) => m.set(k, String(v)),
    removeItem: (k) => m.delete(k),
    clear: () => m.clear(),
  };
}

describe('hubStand', () => {
  it('merkt sich den letzten Stand je Hub und Teil', () => {
    const s = speicher();
    hubStandMerken(s, 'p1', 'mappen', [{ uuid: 'a', name: 'Garten' }], new Date('2026-12-20T07:21:00Z'));
    expect(hubStandLesen(s, 'p1', 'mappen')).toEqual({ wert: [{ uuid: 'a', name: 'Garten' }], zeit: '2026-12-20T07:21:00.000Z' });
    expect(hubStandLesen(s, 'p1', 'projekt')).toBeNull();
    expect(hubStandLesen(s, 'p2', 'mappen')).toBeNull();
  });

  it('kommt nicht mit in die Sicherung', () => {
    const s = speicher();
    s.setItem('openany_theme', 'dunkel');
    hubStandMerken(s, 'p1', 'projekt', { members: [] });
    expect(Object.keys(einsammeln(s))).toEqual(['openany_theme']);
    expect(s.key(1).startsWith(HUB_STAND)).toBe(true);
  });

  it('erkennt fehlendes Netz', () => {
    expect(ohneVerbindung('Not connected to openany.de.')).toBe(true);
    expect(ohneVerbindung(new Error('Network error: error sending request for url'))).toBe(true);
    expect(ohneVerbindung('openany refused (403): Forbidden')).toBe(false);
  });
});
