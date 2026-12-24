import { describe, it, expect } from 'vitest';
import { doppelname, FAEHNCHEN } from './doppelname.js';

describe('doppelname', () => {
  it('nennt Person und Gerät', () => {
    expect(doppelname({ name: 'Anna', geraetename: 'Redmi' })).toBe('Anna · Redmi');
  });

  it('nimmt den einen, wenn der andere fehlt oder gleich ist', () => {
    expect(doppelname({ name: 'Tiffy', geraetename: '' })).toBe('Tiffy');
    expect(doppelname({ name: '', geraetename: 'Tablet' })).toBe('Tablet');
    expect(doppelname({ name: 'Tablet', geraetename: 'Tablet' })).toBe('Tablet');
    expect(doppelname({ name: ' ', geraetename: undefined })).toBe('');
  });

  it('kürzt für die Fähnchen', () => {
    const lang = doppelname({ name: 'Anna', geraetename: 'Redmi Note 13 Pro 5G' }, FAEHNCHEN);
    expect(lang).toBe('Anna · Redmi Note 1…');
    expect(lang.length).toBeLessThanOrEqual(FAEHNCHEN);
    expect(doppelname({ name: 'Tiffy', geraetename: 'S7' }, FAEHNCHEN)).toBe('Tiffy · S7');
  });
});
