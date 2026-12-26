import { describe, it, expect, vi } from 'vitest';
import { effectScope, ref } from 'vue';
import { mapSaveError, AUTOSAVE_MS, useNoteAutosave } from '@oberflaeche/composables/useNoteAutosave';

// Ohne Dokument: die Haken an Fenster und Seite bleiben aus.
vi.mock('vue', async (echt) => ({ ...(await echt()), onMounted: () => {}, onUnmounted: () => {} }));
vi.mock('vue-i18n', () => ({ useI18n: () => ({ t: (k) => k }) }));
vi.mock('@oberflaeche/composables/useToast', () => ({ useToast: () => ({ error: () => {} }) }));

// Die Deutung eines fehlgeschlagenen Speicherversuchs ist der einzige Teil des
// Autosave, in dem stilles Weitermachen Daten kostet — deshalb steht sie als
// eigene Funktion da und wird hier festgenagelt.
describe('mapSaveError', () => {
  const err = (status, data) => ({ response: { status, data } });

  it('erkennt die Fremdaenderung (409) und meldet sie als solche', () => {
    // Ohne dieses Flag laesst der naechste Tastendruck die fremde Fassung
    // ueberschreiben — der Grund, warum 409 nicht wie ein Fehler unter vielen
    // behandelt werden darf.
    expect(mapSaveError(err(409, { message: 'Datei wurde extern geaendert' }))).toEqual({
      external: true,
      message: 'Datei wurde extern geaendert',
    });
  });

  it('nimmt bei 409 auch eine fehlende Meldung hin', () => {
    expect(mapSaveError(err(409, {}))).toEqual({ external: true, message: '' });
  });

  it('zeigt den Validierungsfehler aus errors.content (422, z. B. 1-MB-Limit)', () => {
    const e = err(422, { errors: { content: ['Notiz zu gross'] }, message: 'Ungueltig' });

    expect(mapSaveError(e)).toEqual({ external: false, message: 'Notiz zu gross' });
  });

  it('faellt bei 422 ohne Feldfehler auf die allgemeine Meldung zurueck', () => {
    expect(mapSaveError(err(422, { message: 'Ungueltig' }))).toEqual({
      external: false,
      message: 'Ungueltig',
    });
  });

  it('laesst andere Fehler ohne Zusatztext (der Status genuegt der Anzeige)', () => {
    expect(mapSaveError(err(500, { message: 'Serverfehler' }))).toEqual({
      external: false,
      message: '',
    });
  });

  it('kommt mit einem Fehler ohne response klar (Netzwerkabbruch)', () => {
    expect(mapSaveError(new Error('Network Error'))).toEqual({ external: false, message: '' });
    expect(mapSaveError(undefined)).toEqual({ external: false, message: '' });
  });
});

describe('AUTOSAVE_MS', () => {
  it('bleibt bei 10 Sekunden', () => {
    // Bewusst traeger als die urspruenglichen 2 Sekunden: Seit Notizen als
    // Dateien liegen, schreibt jede Ausloesung die ganze Datei samt fsync.
    // Gegen Verlust bei laengerem Takt sichern die Sofort-Speicherungen beim
    // Tab-Wechsel und beim Verlassen der Seite.
    expect(AUTOSAVE_MS).toBe(10000);
  });
});

// Die Quelle erkennt an `stand`, ob seit dem Laden jemand anders geschrieben
// hat. Ein veralteter Stand ergäbe eine Konfliktkopie, die keine ist; gar
// keiner überschriebe die fremde Fassung.
describe('Stand beim Speichern', () => {
  function editor(updateNote) {
    const openNote = ref({ id: 'n', title: 'T', content: 'a', stand: 'S0' });
    const raum = effectScope();
    const autosave = raum.run(() => useNoteAutosave({
      api: { updateNote }, openNote, noteReadOnly: ref(false), applySaved: () => {}, reopenNote: () => {},
    }));
    return { openNote, autosave, ende: () => raum.stop() };
  }

  it('nennt erst den geladenen, dann den zuletzt gespeicherten', async () => {
    let n = 0;
    const updateNote = vi.fn(async () => ({ data: { stand: `S${++n}` } }));
    const { openNote, autosave, ende } = editor(updateNote);

    await autosave.saveNote(openNote.value);
    await autosave.saveNote(openNote.value);

    expect(updateNote.mock.calls.map(([, d]) => d.stand)).toEqual(['S0', 'S1']);

    // Neu geöffnet gilt wieder der geladene.
    openNote.value = { id: 'n', title: 'T', content: 'b', stand: 'S9' };
    await autosave.saveNote(openNote.value);
    expect(updateNote.mock.calls.at(-1)[1].stand).toBe('S9');
    ende();
  });

  it('speichert nacheinander, auch wenn das erste noch laeuft', async () => {
    const offen = [];
    const updateNote = vi.fn(() => new Promise((r) => { offen.push(r); }));
    const { openNote, autosave, ende } = editor(updateNote);

    const eins = autosave.saveNote(openNote.value);
    const zwei = autosave.saveNote(openNote.value);
    await Promise.resolve();
    expect(updateNote).toHaveBeenCalledTimes(1);

    offen[0]({ data: { stand: 'S1' } });
    await eins;
    await vi.waitFor(() => expect(updateNote).toHaveBeenCalledTimes(2));
    expect(updateNote.mock.calls[1][1].stand).toBe('S1');
    offen[1]({ data: { stand: 'S2' } });
    await zwei;
    ende();
  });

  it('laesst das Feld weg, wenn die Quelle keinen Stand nennt', async () => {
    const updateNote = vi.fn(async () => ({ data: {} }));
    const { autosave, ende } = editor(updateNote);
    await autosave.saveNote({ id: 'x', title: 'T', content: 'a' });
    expect(updateNote).toHaveBeenCalledWith('x', { title: 'T', content: 'a' });
    ende();
  });
});
