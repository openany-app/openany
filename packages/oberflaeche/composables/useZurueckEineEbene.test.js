import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';

// Ein Verlauf wie im Browser: Jedes Zurück kommt erst später an, eins nach
// dem anderen, und meldet sich mit `popstate`.
let zustaende;
const gleich = () => new Promise((r) => setTimeout(r, 0));
const gehen = (n) => setTimeout(() => {
  zustaende.splice(n);
  window.dispatchEvent(new Event('popstate'));
}, 0);

// Vue ohne Browser: Elemente, die nichts anzeigen.
const knoten = () => ({ kinder: [] });
const ohneBrowser = {
  createElement: knoten, createText: knoten, createComment: knoten,
  insert: (k, eltern) => { k.eltern = eltern; }, remove: () => {}, patchProp: () => {},
  setText: () => {}, setElementText: () => {}, parentNode: (k) => k.eltern, nextSibling: () => null,
};

describe('useZurueckEineEbene', () => {
  beforeEach(() => {
    vi.resetModules();
    vi.stubGlobal('window', new EventTarget());
    zustaende = [{ offen: 'projects' }, { offen: 'notes' }];
    vi.stubGlobal('history', {
      get state() { return zustaende.at(-1); },
      pushState: (s) => zustaende.push(s),
      back: () => gehen(-1),
      go: gehen,
    });
  });

  afterEach(() => vi.unstubAllGlobals());

  const ruhe = async () => { for (let i = 0; i < 8; i += 1) await gleich(); };

  const aufbauen = async () => {
    const { createRenderer, h, nextTick, ref } = await import('vue');
    const { useZurueckEineEbene } = await import('@oberflaeche/composables/useZurueckEineEbene');
    const { lebt } = await import('@oberflaeche/composables/verlaufsrahmen');
    const { useZurueckSchliesst } = await import('@oberflaeche/composables/useZurueckSchliesst');
    const tiefe = ref(0);
    const dialog = ref(false);
    const Dialog = { setup() { useZurueckSchliesst(() => { dialog.value = false; }); return () => h('i'); } };
    const app = createRenderer(ohneBrowser).createApp({
      setup() {
        useZurueckEineEbene(() => tiefe.value, () => { tiefe.value -= 1; });
        return () => (dialog.value ? h(Dialog) : h('b'));
      },
    });
    app.mount(knoten());
    // Wie App.vue: über Einträge hinweg, deren Rahmen schon zu ist.
    const hinweg = () => { if (history.state?.dialog && !lebt(history.state.dialog)) history.back(); };
    window.addEventListener('popstate', hinweg);
    // Auch das Zurück aus dem Abbau noch ankommen lassen.
    const fertig = async () => { app.unmount(); await ruhe(); };
    return { tiefe, dialog, nextTick, fertig };
  };
  it('eine Mappe löschen: Dialog und Ebene schließen zugleich, die Ansicht bleibt', async () => {
    const { tiefe, dialog, nextTick, fertig } = await aufbauen();
    tiefe.value = 2;
    await nextTick();
    dialog.value = true;
    await nextTick();
    expect(zustaende).toHaveLength(5);

    dialog.value = false;
    tiefe.value = 0;
    await nextTick();
    await ruhe();
    expect(history.state.offen).toBe('notes');
    expect(history.state.dialog).toBeUndefined();
    await fertig();
  });

  it('über den Pfad nach oben: räumt die übersprungenen Ebenen ab', async () => {
    const { tiefe, nextTick, fertig } = await aufbauen();
    tiefe.value = 3;
    await nextTick();
    tiefe.value = 1;
    await nextTick();
    await ruhe();
    expect(zustaende).toHaveLength(3);
    expect(tiefe.value).toBe(1);
    await fertig();
  });
});
