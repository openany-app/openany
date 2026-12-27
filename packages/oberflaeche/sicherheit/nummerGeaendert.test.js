import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { nummerGeaendert } from './nummerGeaendert';

describe('nummerGeaendert', () => {
  it('erkennt den Wortlaut der Schale', () => {
    const rust = readFileSync(new URL('../../../app/src-tauri/src/nachrichten/direktpost.rs', import.meta.url), 'utf8');
    const satz = rust.match(/const NUMMER_GEAENDERT: &str = "([^"]+)"/)[1];
    expect(nummerGeaendert(`The response could not be read: ${satz}`)).toBe(true);
    expect(nummerGeaendert(new Error(satz))).toBe(true);
  });
  it('lässt andere Fehler und keinen Fehler stehen', () => {
    expect(nummerGeaendert('Network error')).toBe(false);
    expect(nummerGeaendert(null)).toBe(false);
  });
});
