import { describe, it, expect, beforeEach, vi } from 'vitest';
import { ausgeblendetLesen, ausgeblendetMerken } from './ausgeblendet';

// Die Tests laufen ohne Browser; ein Speicher genügt.
function speicher() {
  const m = new Map();
  return {
    getItem: (k) => (m.has(k) ? m.get(k) : null),
    setItem: (k, v) => m.set(k, String(v)),
    removeItem: (k) => m.delete(k),
  };
}

describe('ausgeblendet', () => {
  beforeEach(() => vi.stubGlobal('localStorage', speicher()));

  it('ist ohne Merker leer', () => {
    expect(ausgeblendetLesen([{ id: 'a' }])).toEqual(new Set());
  });

  it('liest, was die Kalenderansicht gemerkt hat', () => {
    ausgeblendetMerken(new Set(['probe']));
    expect(ausgeblendetLesen()).toEqual(new Set(['probe']));
  });

  // Früher stand im Speicher, was EINGEBLENDET war.
  it('rechnet den alten Merker einmal um', () => {
    localStorage.setItem('openany_visible_calendars', JSON.stringify(['a']));
    expect(ausgeblendetLesen([{ id: 'a' }, { id: 'b' }])).toEqual(new Set(['b']));
    expect(localStorage.getItem('openany_visible_calendars')).toBeNull();
    expect(ausgeblendetLesen()).toEqual(new Set(['b']));
  });
});
