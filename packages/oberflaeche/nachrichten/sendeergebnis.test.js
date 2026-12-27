import { describe, expect, it } from 'vitest';
import { sendeergebnis } from './sendeergebnis';

describe('sendeergebnis', () => {
  it('meldet nur als gesendet, was hinausging', () => {
    expect(sendeergebnis({ transport: 'openany', wartet: false, fehler: null }).art).toBe('success');
    expect(sendeergebnis({ transport: 'nah', wartet: false, fehler: null }).art).toBe('success');
    // Matrix und E-Mail nennen nicht alle Felder.
    expect(sendeergebnis(null).art).toBe('success');
  });
  it('sagt, worauf eine Nachricht wartet', () => {
    expect(sendeergebnis({ transport: 'openany', wartet: true })).toEqual({ art: 'info', text: 'settings.messages.wartetNetzHinweis' });
    expect(sendeergebnis({ transport: 'nah', wartet: true })).toEqual({ art: 'info', text: 'settings.messages.nahWartetHinweis' });
    expect(sendeergebnis({ transport: 'openany', wartet: false, fehler: 'Ben cannot receive messages yet: …' }))
      .toEqual({ art: 'info', text: 'app.sicherheit.schluesselFehltWartet' });
  });
  it('meldet eine Ablehnung vor Ort als Fehler', () => {
    expect(sendeergebnis({ transport: 'nah', wartet: false, fehler: 'nicht-angenommen' })).toEqual({ art: 'error', text: null });
  });
});
