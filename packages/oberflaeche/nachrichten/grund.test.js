import { describe, it, expect } from 'vitest';
import { grundText } from './grund';

const t = (k, { name }) => (k === 'settings.messages.grund.anfrage_voll' ? `voll ${name}` : k);

describe('grundText', () => {
  it('findet die Kennung in der Meldung des Rust-Teils', () => {
    expect(grundText('openany refused (422 Unprocessable Entity): grund:anfrage_voll', t, 'Anna')).toBe('voll Anna');
  });

  it('lässt andere Fehler und unbekannte Kennungen stehen', () => {
    expect(grundText('Network error: timeout', t, 'Anna')).toBe(null);
    expect(grundText('grund:gibt_es_nicht', t, 'Anna')).toBe(null);
    expect(grundText(null, t, 'Anna')).toBe(null);
  });
});
