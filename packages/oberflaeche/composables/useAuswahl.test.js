import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { ref, nextTick } from 'vue';
import { useAuswahl } from './useAuswahl';

const liste = () => ref([{ id: 1 }, { id: 2 }, { id: 3 }]);

describe('useAuswahl', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('öffnet beim Tipp, solange nicht gewählt wird', () => {
    const oeffnen = vi.fn();
    const a = useAuswahl({ eintraege: liste(), oeffnen });
    a.tipp({ id: 1 });
    expect(oeffnen).toHaveBeenCalledWith({ id: 1 });
    expect(a.waehlt.value).toBe(false);
  });

  it('halten startet die Auswahl, der Tipp danach wird geschluckt, weitere Tipps ergänzen', () => {
    const oeffnen = vi.fn();
    const a = useAuswahl({ eintraege: liste(), oeffnen });
    a.haltenBeginn({ id: 1 });
    vi.advanceTimersByTime(500);
    expect(a.waehlt.value).toBe(true);
    a.tipp({ id: 1 }); // der Tipp, der das Halten beendet
    expect(a.hat({ id: 1 })).toBe(true);
    a.tipp({ id: 2 });
    expect([...a.auswahl.value]).toEqual([1, 2]);
    expect(oeffnen).not.toHaveBeenCalled();
  });

  it('kurzes Drücken wählt nicht aus', () => {
    const a = useAuswahl({ eintraege: liste() });
    a.haltenBeginn({ id: 1 });
    vi.advanceTimersByTime(200);
    a.haltenEnde();
    vi.advanceTimersByTime(500);
    expect(a.waehlt.value).toBe(false);
  });

  it('nichts geht, wo nicht gewählt werden darf', () => {
    const a = useAuswahl({ eintraege: liste(), kannWaehlen: () => false });
    a.haltenBeginn({ id: 1 });
    vi.advanceTimersByTime(500);
    expect(a.waehlt.value).toBe(false);
  });

  it('das Letzte abwählen beendet die Auswahl', () => {
    const a = useAuswahl({ eintraege: liste() });
    a.haltenBeginn({ id: 1 });
    vi.advanceTimersByTime(500);
    a.tipp({ id: 1 }); // geschluckt
    a.tipp({ id: 1 });
    expect(a.waehlt.value).toBe(false);
  });

  it('alle und gewaehlte folgen der Liste', async () => {
    const eintraege = liste();
    const a = useAuswahl({ eintraege });
    a.alle();
    expect(a.gewaehlte.value.map((e) => e.id)).toEqual([1, 2, 3]);
    a.waehlt.value = true;
    eintraege.value = [{ id: 2 }];
    await nextTick();
    expect([...a.auswahl.value]).toEqual([2]);
    eintraege.value = [];
    await nextTick();
    expect(a.waehlt.value).toBe(false);
  });

  it('ende leert alles', () => {
    const a = useAuswahl({ eintraege: liste() });
    a.waehlt.value = true;
    a.alle();
    a.ende();
    expect(a.waehlt.value).toBe(false);
    expect(a.auswahl.value.size).toBe(0);
  });

  it('kaestchen wählt ohne Halten, start beginnt leer, stand zählt', () => {
    const a = useAuswahl({ eintraege: liste() });
    a.start();
    expect(a.waehlt.value).toBe(true);
    expect(a.stand.value).toBe('keine');
    a.kaestchen({ id: 2 });
    expect(a.stand.value).toBe('einige');
    a.alle();
    expect(a.stand.value).toBe('alle');
  });

  it('umkehren und nur', () => {
    const a = useAuswahl({ eintraege: liste() });
    a.kaestchen({ id: 1 });
    a.umkehren();
    expect([...a.auswahl.value]).toEqual([2, 3]);
    a.nur((e) => e.id === 3);
    expect([...a.auswahl.value]).toEqual([3]);
    a.nur(() => false);
    expect(a.waehlt.value).toBe(false);
  });

  it('nicht wählbare bleiben außen vor, der Schlüssel trennt gleiche Nummern', () => {
    const eintraege = ref([{ type: 'folder', id: 1 }, { type: 'note', id: 1 }, { type: 'note', id: 2 }]);
    const a = useAuswahl({ eintraege, waehlbar: (e) => e.type !== 'folder', schluessel: (e) => `${e.type}-${e.id}` });
    a.alle();
    expect(a.hat({ type: 'folder', id: 1 })).toBe(false);
    expect(a.hat({ type: 'note', id: 1 })).toBe(true);
    a.kaestchen({ type: 'folder', id: 1 });
    expect(a.gewaehlte.value.map((e) => e.type)).toEqual(['note', 'note']);
  });
});
