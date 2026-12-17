import { describe, it, expect } from 'vitest';
import { geraeteZusammenfuehren } from './meineGeraete.js';

describe('geraeteZusammenfuehren', () => {
  const konto = [
    { geraet: 1, name: 'Mac', dieses: false, seit: '2026-09-12T10:00:00+00:00', fingerabdruck: 'aa' },
    { geraet: 2, name: 'Tablet', dieses: true, seit: '2026-10-08T10:00:00+00:00', fingerabdruck: 'bb' },
    { geraet: 3, name: 'Altes Telefon', dieses: false, seit: null, fingerabdruck: null },
  ];
  const gepaarte = [
    { fingerabdruck: 'aa', name: 'Mac', da: false, seit: '2026-09-01T10:00:00+00:00' },
    { fingerabdruck: 'cc', name: 'Probe-Laptop', da: true, seit: null },
  ];

  it('führt ein Gerät aus Konto und Nähe zu einer Zeile zusammen', () => {
    const zeilen = geraeteZusammenfuehren(konto, gepaarte);
    expect(zeilen.map((z) => z.name)).toEqual(['Tablet', 'Mac', 'Altes Telefon', 'Probe-Laptop']);
    const mac = zeilen.find((z) => z.name === 'Mac');
    expect(mac.konto.geraet).toBe(1);
    expect(mac.nah.fingerabdruck).toBe('aa');
  });

  it('nimmt das frühere Datum', () => {
    const mac = geraeteZusammenfuehren(konto, gepaarte).find((z) => z.name === 'Mac');
    expect(mac.seit).toBe('2026-09-01T10:00:00+00:00');
  });

  it('zeigt Geräte nur in der Nähe ohne Konto', () => {
    const laptop = geraeteZusammenfuehren(konto, gepaarte).find((z) => z.name === 'Probe-Laptop');
    expect(laptop.konto).toBeNull();
    expect(laptop.dieses).toBe(false);
  });

  it('kommt ohne Konto aus', () => {
    expect(geraeteZusammenfuehren([], gepaarte).map((z) => z.name)).toEqual(['Mac', 'Probe-Laptop']);
  });
});
