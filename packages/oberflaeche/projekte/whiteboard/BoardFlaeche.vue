<script setup>
// Die Fläche eines Boards -- für das Board eines Hubs (WhiteboardAnsicht.vue)
// und für Boards unter den Notizen (notizen/NotizBoard.vue), dieselbe
// Kopfzeile, dieselbe Werkzeugleiste (BoardWerkzeuge.vue), dasselbe Speichern.
// Was je Ort verschieden ist, reicht der Aufrufer herein:
//
//   anfang          die gespeicherten Elemente
//   schreiben       (inhalt, sitzung) => Promise -- inhalt: { elements } mit
//                   Grabsteinen (zeichnung.js); in einer Sitzung speichert
//                   über sie der Schreiber
//   sitzungOeffnen  (ausgangstext) => Promise<Sitzung> | null -- gemeinsam
//                   zeichnen vor Ort (W3b); `ausgangstext` legt eine leere
//                   Sitzung aus dem gespeicherten Text an
//   sitzungsText    (text) => Elemente -- wie der gespeicherte Text gelesen wird
//   bildHolen       (verweis) => Promise<{ dataURL, mimeType }> | null
//   nurAnsehen      nichts ändern
//
// Slots: `einbinden` ({ einfuegen, schliessen }) -- der Dialog hinter
// „Einbinden“; `verweis` ({ verweis, schliessen }) -- was eine angetippte
// Karte über dem Board öffnet.
//
// Jedes Gerät speichert kurz nach jeder Änderung und beim Verlassen, samt
// gelöschter Elemente; zusammengeführt wird je Element.
//
// Excalidraw samt React wird erst hier geladen (excalidraw.js).
import { ref, shallowRef, computed, watch, onMounted, onBeforeUnmount, useSlots } from 'vue';
import { useI18n } from 'vue-i18n';
import { ArrowLeft, Loader2, Check, Lock, LockOpen } from 'lucide-vue-next';
import Anwesende from '@oberflaeche/editor/Anwesende.vue';
import BoardWerkzeuge from './BoardWerkzeuge.vue';
import {
  eintragen as rahmenEintragen, nochOffen, austragen,
} from '@oberflaeche/composables/verlaufsrahmen';
import { useToast } from '@oberflaeche/composables/useToast';
import {
  zumSpeichern, fassung, excalidrawSprache, alsLink, istVerweisLink, bildVerweise, dateiId, platzhalter, eingepasst,
} from './zeichnung';
import { ELEMENTE, LOKAL, eintragen, anlegen, zusammenfuehren, elementeVon, mitzeichner } from './yBindung';

const props = defineProps({
  titel: { type: String, default: '' },
  anfang: { type: Array, default: () => [] },
  schreiben: { type: Function, required: true },
  sitzungOeffnen: { type: Function, default: null },
  sitzungsText: { type: Function, default: (text) => { try { return JSON.parse(text || '{}').elements ?? []; } catch { return []; } } },
  bildHolen: { type: Function, default: null },
  nurAnsehen: { type: Boolean, default: false },
});
const emit = defineEmits(['zurueck']);
const slots = useSlots();

const { t, locale } = useI18n();
const toast = useToast();

const feld = ref(null);
const laedt = ref(true);
const status = ref(''); // '' | 'speichert' | 'gespeichert' | 'fehler'
const sitzung = shallowRef(null); // die Sitzung vor Ort, sonst null
// Zeichnen: alle -- außer in einer Sitzung, deren Knoten weg ist.
const darfZeichnen = computed(() => !props.nurAnsehen && !sitzung.value?.aus.value);
// Speichern: in der Sitzung ihr Schreiber, sonst dieses Gerät.
const speichertHier = computed(() => (sitzung.value ? sitzung.value.ichSpeichere.value && !sitzung.value.aus.value : true));
const einbindenOffen = ref(false);
const verweisOffen = ref(null); // die Karte, deren Inhalt gerade darüber offen ist

const SPEICHERN_NACH = 1500;
let flaeche = null;
let excalidraw = null;
let letzte = fassung(props.anfang);
let ausstehend = null;
let zeitgeber = null;
let speichertGerade = null;
let weg = false;

const dunkel = () => document.documentElement.classList.contains('dark');
const helligkeit = new MutationObserver(() => flaeche?.setzen({ theme: dunkel() ? 'dark' : 'light' }));

// Was in der eigenen Werkzeugleiste (BoardWerkzeuge.vue) als gewählt steht.
const werkzeug = ref('selection');
const gesperrt = ref(false);

function werkzeugWaehlen(typ) {
  excalidraw?.setActiveTool({ type: typ, locked: gesperrt.value });
}

function sperren(an) {
  excalidraw?.setActiveTool({ type: werkzeug.value, locked: an });
}

function mermaidOeffnen() {
  excalidraw?.updateScene({ appState: { openDialog: { name: 'ttd', tab: 'mermaid' } } });
}

function beiAenderung(elemente, appState) {
  const aktiv = appState?.activeTool;
  if (aktiv) {
    if (aktiv.type !== werkzeug.value) werkzeug.value = aktiv.type;
    if (Boolean(aktiv.locked) !== gesperrt.value) gesperrt.value = Boolean(aktiv.locked);
  }
  const s = sitzung.value;
  if (s && !s.aus.value && excalidraw) eintragen(s.editor.doc, excalidraw.getSceneElementsIncludingDeleted());
  if (!speichertHier.value || fassung(elemente) === letzte) return;
  ausstehend = excalidraw ? excalidraw.getSceneElementsIncludingDeleted() : elemente;
  clearTimeout(zeitgeber);
  zeitgeber = setTimeout(speichern, SPEICHERN_NACH);
}

async function speichern() {
  clearTimeout(zeitgeber);
  zeitgeber = null;
  if (speichertGerade) return speichertGerade;
  if (!ausstehend) return null;
  const elemente = ausstehend;
  ausstehend = null;
  status.value = 'speichert';
  speichertGerade = (async () => {
    try {
      // In einer Sitzung über den Knoten: Er speichert seine Fassung.
      await props.schreiben(zumSpeichern(elemente), sitzung.value);
      letzte = fassung(elemente);
      status.value = 'gespeichert';
    } catch {
      // Der nächste Strich versucht es wieder, mit der ganzen Zeichnung.
      status.value = 'fehler';
    } finally {
      speichertGerade = null;
    }
    if (ausstehend && !weg) zeitgeber = setTimeout(speichern, SPEICHERN_NACH);
  })();
  return speichertGerade;
}

// --- Öffnen ---

// `scrollToContent` in den Anfangsdaten rückt die Zeichnung nur in die Mitte,
// der Zoom bleibt bei 100 %. Auf dem Telefon ragt ein Beetplan dann über alle
// Ränder. Hier wird sie eingepasst: Was zu groß ist, wird verkleinert, bis
// alles zu sehen ist; was schon passt, bleibt bei 100 % (maxZoom) -- ein
// einzelner Kasten soll nicht bildschirmfüllend aufgeblasen werden.
// Zwei Bildwechsel abwarten: Die API kommt, bevor die Fläche ihre Maße hat.
function einpassen() {
  requestAnimationFrame(() => requestAnimationFrame(() => {
    if (weg || !excalidraw) return;
    const elemente = excalidraw.getSceneElements();
    if (!elemente.length) return;
    excalidraw.scrollToContent(elemente, {
      fitToViewport: true, viewportZoomFactor: 0.9, maxZoom: 1, animate: false,
    });
  }));
}

// --- Einbinden ---

const KARTE = { breite: 280, hoehe: 76 };

// Die Mitte des sichtbaren Ausschnitts, in Koordinaten der Zeichnung.
function mitte() {
  const a = excalidraw.getAppState();
  const z = a.zoom?.value ?? 1;
  return { x: a.width / 2 / z - a.scrollX, y: a.height / 2 / z - a.scrollY };
}

const groesseVon = (dataURL) => new Promise((gut) => {
  const img = new Image();
  img.onload = () => gut(eingepasst(img.naturalWidth, img.naturalHeight));
  img.onerror = () => gut(eingepasst(0, 0));
  img.src = dataURL;
});

async function einfuegen({ verweis, bild }) {
  einbindenOffen.value = false;
  if (!excalidraw || !flaeche) return;
  const m = mitte();
  let gerippe;
  if (verweis.art === 'bild') {
    try {
      const b = bild ?? (await props.bildHolen(verweis));
      const fileId = dateiId(verweis);
      excalidraw.addFiles([{ id: fileId, dataURL: b.dataURL, mimeType: b.mimeType, created: Date.now() }]);
      const g = await groesseVon(b.dataURL);
      gerippe = { type: 'image', fileId, x: m.x - g.width / 2, y: m.y - g.height / 2, width: g.width, height: g.height, customData: { verweis } };
    } catch {
      toast.error(t('planning.whiteboard.nichtMehrGeteilt'));
      return;
    }
  } else {
    const art = verweis.art === 'notiz' ? t('planning.whiteboard.karteNotiz')
      : verweis.mime === 'application/pdf' ? t('planning.whiteboard.kartePdf') : t('planning.whiteboard.karteDatei');
    gerippe = {
      type: 'rectangle',
      x: m.x - KARTE.breite / 2,
      y: m.y - KARTE.hoehe / 2,
      width: KARTE.breite,
      height: KARTE.hoehe,
      backgroundColor: verweis.art === 'notiz' ? '#e7f5ff' : '#fff5f5',
      fillStyle: 'solid',
      roundness: { type: 3 },
      link: alsLink(verweis),
      customData: { verweis },
      label: { text: `${verweis.name}\n${art}`, fontSize: 18 },
    };
  }
  const neu = flaeche.bauen([gerippe]);
  excalidraw.updateScene({ elements: [...excalidraw.getSceneElementsIncludingDeleted(), ...neu] });
}

// Beim Öffnen: die Bilder aus ihren Freigaben holen; was nicht mehr geteilt
// ist, bekommt einen Platzhalter. Jedes Bild einmal -- in einer Sitzung
// kommen neue von den anderen dazu.
const geladen = new Set();
async function bilderLaden(elemente) {
  for (const { fileId, verweis } of bildVerweise(elemente)) {
    if (weg) return;
    if (geladen.has(fileId)) continue;
    geladen.add(fileId);
    let datei;
    try {
      if (!props.bildHolen) throw new Error('keine Bilder');
      const b = await props.bildHolen(verweis);
      datei = { id: fileId, dataURL: b.dataURL, mimeType: b.mimeType, created: Date.now() };
    } catch {
      datei = { id: fileId, dataURL: platzhalter(t('planning.whiteboard.nichtMehrGeteilt')), mimeType: 'image/svg+xml', created: Date.now() };
    }
    excalidraw?.addFiles([datei]);
  }
}

// Eine Karte antippen: ihren Inhalt über dem Whiteboard öffnen.
function beiLink(element, ereignis) {
  const verweis = element?.customData?.verweis;
  if (!istVerweisLink(element?.link) || !verweis) return;
  ereignis?.preventDefault?.();
  if (slots.verweis) verweisOffen.value = verweis;
}

// --- Gemeinsam zeichnen (W3b) ---

// Ausgangsstand einer leeren Sitzung: die gespeicherte Zeichnung.
const sitzungsAnfang = (doc, inhalt) => anlegen(doc, props.sitzungsText(inhalt));

// Fremde Änderungen: einmal je Bild in die Szene (requestAnimationFrame
// fasst viele kleine zusammen).
let szeneGeplant = false;
function fremdesZeigen() {
  if (szeneGeplant) return;
  szeneGeplant = true;
  requestAnimationFrame(() => {
    szeneGeplant = false;
    const s = sitzung.value;
    if (!s || !excalidraw || weg) return;
    const elemente = zusammenfuehren(excalidraw.getSceneElementsIncludingDeleted(), s.editor.doc);
    excalidraw.updateScene({ elements: elemente });
    bilderLaden(elemente);
  });
}

const zeigerZeigen = () => {
  const s = sitzung.value;
  if (s && excalidraw) excalidraw.updateScene({ collaborators: mitzeichner(s.editor.awareness, s.editor.doc.clientID) });
};

function beiZeiger({ pointer, button }) {
  const s = sitzung.value;
  if (!s || s.aus.value || !pointer) return;
  s.editor.awareness.setLocalStateField('zeiger', { x: pointer.x, y: pointer.y, knopf: button });
}

async function sitzungStarten() {
  if (!props.sitzungOeffnen || props.nurAnsehen) return;
  try {
    const s = await props.sitzungOeffnen(sitzungsAnfang);
    if (weg) { s.schliessen(); return; }
    s.editor.awareness.setLocalStateField('user', s.editor.ich);
    s.editor.doc.getMap(ELEMENTE).observe((_e, tr) => { if (tr.origin !== LOKAL) fremdesZeigen(); });
    s.editor.awareness.on('change', zeigerZeigen);
    sitzung.value = s;
  } catch {
    // Keine Sitzung: Dieses Gerät zeichnet und speichert allein.
  }
}

let geschlossen = false;
async function schliessen() {
  if (geschlossen) return;
  geschlossen = true;
  // Was seit dem letzten Speichern gezeichnet wurde, noch mitnehmen.
  if (speichertHier.value && excalidraw) {
    const elemente = excalidraw.getSceneElementsIncludingDeleted();
    if (fassung(elemente) !== letzte) ausstehend = elemente;
  }
  if (speichertGerade) await speichertGerade;
  await speichern();
  await sitzung.value?.schliessen().catch(() => {});
  emit('zurueck');
}

// Zurück (Android-Taste) schließt das Whiteboard statt die Seite -- wie
// BaseModal, mit einem Eintrag im gemeinsamen Verlaufsstapel. Ein Dialog
// darüber (Einbinden) legt seinen eigenen darauf; schließt er, steht das
// Whiteboard wieder oben und bleibt offen.
const eintrag = `whiteboard-${Math.random().toString(36).slice(2)}`;
const onPopstate = () => {
  if (nochOffen(eintrag)) return;
  // Ist eine Karte offen, schließt Zurück erst sie -- das Whiteboard bleibt.
  if (verweisOffen.value) {
    verweisOffen.value = null;
    rahmenEintragen(eintrag);
    return;
  }
  schliessen();
};

onMounted(async () => {
  rahmenEintragen(eintrag);
  window.addEventListener('popstate', onPopstate);
  helligkeit.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });

  window.EXCALIDRAW_ASSET_PATH ??= '/excalidraw/';
  try {
    const [{ anbringen }] = await Promise.all([import('./excalidraw.js'), sitzungStarten()]);
    if (weg) return;
    const ausSitzung = sitzung.value ? elementeVon(sitzung.value.editor.doc) : [];
    const anfang = ausSitzung.length ? ausSitzung : props.anfang;
    flaeche = anbringen(feld.value, {
      initialData: { elements: anfang, scrollToContent: true },
      viewModeEnabled: !darfZeichnen.value,
      theme: dunkel() ? 'dark' : 'light',
      langCode: excalidrawSprache(locale.value),
      UIOptions: {
        tools: { image: false },
        canvasActions: { loadScene: false, saveToActiveFile: false, export: false, toggleTheme: false },
      },
      excalidrawAPI: (a) => {
        excalidraw = a;
        bilderLaden(anfang);
        einpassen();
      },
      onChange: beiAenderung,
      onLinkOpen: beiLink,
      onPointerUpdate: beiZeiger,
    });
  } catch {
    toast.error(t('planning.whiteboard.ladenFehler'));
    emit('zurueck');
  } finally {
    laedt.value = false;
  }
});

// Fällt der Knoten weg, wird nur noch angesehen.
watch(darfZeichnen, (ja) => flaeche?.setzen({ viewModeEnabled: !ja }));

onBeforeUnmount(() => {
  weg = true;
  sitzung.value?.schliessen().catch(() => {});
  clearTimeout(zeitgeber);
  helligkeit.disconnect();
  window.removeEventListener('popstate', onPopstate);
  austragen(eintrag);
  flaeche?.abbauen();
});
</script>

<template>
  <div class="rahmen-ueber-leiste z-[90] flex flex-col bg-boden"
    :style="{ paddingTop: 'var(--rand-oben, 0px)' }">
    <div class="flex items-center gap-2 px-2 py-1.5 border-b border-linie bg-flaeche shrink-0 min-w-0">
      <button @click="schliessen" class="p-2 text-leise hover:bg-auflage rounded-xl" :title="t('common.back')" :aria-label="t('common.back')">
        <ArrowLeft class="w-5 h-5" />
      </button>
      <h3 class="font-extrabold text-schrift truncate min-w-0">{{ titel }}</h3>
      <span class="ml-auto text-xs font-medium shrink-0 flex items-center gap-1"
        :class="status === 'fehler' ? 'text-rose-500' : 'text-leise'">
        <template v-if="status === 'speichert'"><Loader2 class="w-3.5 h-3.5 animate-spin" /> {{ t('planning.whiteboard.speichert') }}</template>
        <template v-else-if="status === 'gespeichert'"><Check class="w-3.5 h-3.5" /> {{ t('planning.whiteboard.gespeichert') }}</template>
        <template v-else-if="status === 'fehler'">{{ t('planning.whiteboard.nichtGespeichert') }}</template>
      </span>
      <!-- Das Schloss (Werkzeug behalten): hier statt in der Leiste, dort
           wurde es auf dem Tablet zu eng. -->
      <button v-if="darfZeichnen && !laedt" type="button" @click="sperren(!gesperrt)"
        class="p-2 rounded-xl shrink-0 hover:bg-auflage" :class="gesperrt ? 'bg-marke-leise text-marke' : 'text-leise'"
        :aria-pressed="gesperrt"
        :title="t(gesperrt ? 'planning.whiteboard.werkzeug.entsperren' : 'planning.whiteboard.werkzeug.sperren')"
        :aria-label="t(gesperrt ? 'planning.whiteboard.werkzeug.entsperren' : 'planning.whiteboard.werkzeug.sperren')">
        <Lock v-if="gesperrt" class="w-4 h-4" />
        <LockOpen v-else class="w-4 h-4" />
      </button>
    </div>
    <div v-if="darfZeichnen && !laedt" class="shrink-0 border-b border-linie bg-flaeche">
      <BoardWerkzeuge :aktiv="werkzeug" :einbinden="Boolean(slots.einbinden)"
        @waehlen="werkzeugWaehlen" @mermaid="mermaidOeffnen" @einbinden="einbindenOffen = true" />
    </div>
    <!-- Wer mitzeichnet (W3b) -- allein und mit Knoten: nichts. -->
    <div v-if="sitzung && (sitzung.aus.value || sitzung.anwesende.value.length > 1)" class="px-3 py-1.5 border-b border-linie bg-flaeche shrink-0">
      <Anwesende :teilnehmer="sitzung.anwesende.value" :ich="sitzung.kennung" :aus="sitzung.aus.value" />
    </div>
    <div class="relative flex-1 min-h-0">
      <div ref="feld" class="board-flaeche absolute inset-0"></div>
      <div v-if="laedt" class="absolute inset-0 flex flex-col items-center justify-center gap-2 text-leise text-sm">
        <Loader2 class="w-6 h-6 animate-spin" />
        {{ t('planning.whiteboard.laedt') }}
      </div>
    </div>

    <slot v-if="einbindenOffen" name="einbinden" :einfuegen="einfuegen" :schliessen="() => { einbindenOffen = false; }" />
    <slot v-if="verweisOffen" name="verweis" :verweis="verweisOffen" :schliessen="() => { verweisOffen = null; }" />
  </div>
</template>

<style>
/* Excalidraws eigene Werkzeugleiste, Hand und Schloss am Rand und die
   Bibliothek: Die Leiste zeichnet openany selbst (BoardWerkzeuge.vue), die
   Bibliothek lädt in der App nichts nach und merkt sich nichts (Tiffy,
   27.11.2026). */
.board-flaeche .App-toolbar-container,
.board-flaeche .mobile-misc-tools-container,
.board-flaeche .default-sidebar-trigger {
  display: none !important;
}
</style>
