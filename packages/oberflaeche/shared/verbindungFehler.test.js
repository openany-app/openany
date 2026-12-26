import { describe, it, expect } from 'vitest';
import { einmalMelden, nurVerbindung, serverGrund, serverGruende } from './verbindungFehler.js';

const t = (key) => key;
const netz = (pfad) => `Network error: error sending request for url (https://openany.de/api/${pfad}): client error (Connect): dns error`;

describe('nurVerbindung', () => {
  it('erkennt fehlendes Netz und ein Gerät, das nicht da ist', () => {
    expect(nurVerbindung(netz('delta?since=1'))).toBe(true);
    expect(nurVerbindung(new Error(netz('delta')))).toBe(true);
    expect(nurVerbindung('Not found. Is openany open there and the device unlocked?')).toBe(true);
  });

  it('verdeckt nicht, dass ein anderes Gerät antwortet', () => {
    expect(nurVerbindung('Network error: error sending request for url (https://192.0.2.1:53318/): The other device does not have the expected fingerprint.')).toBe(false);
    expect(nurVerbindung('Network error: error sending request for url (https://openany.de/): invalid peer certificate: UnknownIssuer')).toBe(false);
  });

  it('lässt Antworten des Servers stehen', () => {
    for (const f of ['openany refused (403): Forbidden', 'This device key is no longer valid.', 'Not connected to openany.de.', '', null]) {
      expect(nurVerbindung(f)).toBe(false);
    }
  });
});

describe('serverGrund', () => {
  it('nennt die fehlende Verbindung, sonst den Fehler', () => {
    expect(serverGrund(netz('delta'), t)).toBe('app.abgleich.keineVerbindung');
    expect(serverGrund('openany refused (500): x', t)).toBe('openany refused (500): x');
  });

  it('nennt sie in einer Liste nur einmal', () => {
    expect(serverGruende([netz('a'), netz('b'), 'The response could not be read: x'], t))
      .toEqual(['app.abgleich.keineVerbindung', 'The response could not be read: x']);
    expect(serverGruende(undefined, t)).toEqual([]);
  });
});

describe('einmalMelden', () => {
  it('zeigt denselben Satz je Abgleich nur einmal', () => {
    const gezeigt = [];
    const melden = einmalMelden({ error: (s) => gezeigt.push(s) });
    ['a', 'a', 'b', 'a'].forEach(melden);
    expect(gezeigt).toEqual(['a', 'b']);
  });
});
