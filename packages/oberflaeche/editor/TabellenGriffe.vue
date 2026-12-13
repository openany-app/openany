<script setup>
/*
 * Griffe an der Tabelle, in der der Cursor steht: ein „+“ auf der unteren
 * Kante (Zeile anfügen), eines auf der rechten (Spalte anfügen) und an der
 * Zelle ein „⋯“ mit Einfügen und Löschen und „Formel einfügen“
 * (editor/formeln.js). Die Befehle kommen aus
 * @tiptap/extension-table; hier steht nur, WO sie wirken.
 *
 * Die Griffe liegen im scrollenden Inhalt (`behaelter`), damit sie mit der
 * Tabelle wandern. Gemessen wird nach jeder Änderung und Auswahl.
 *
 * Markdown-Tabellen kennen keine verbundenen Zellen: Jede Zeile hat gleich
 * viele Zellen, die Positionen lassen sich einfach abzählen.
 */
import { ref, watch, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { Plus, Ellipsis, ChevronRight, ChevronDown } from 'lucide-vue-next';

const props = defineProps({
  editor: { type: Object, default: null },
  behaelter: { type: Object, default: null }, // das scrollende Element
});
const { t, locale } = useI18n();
const L = (key) => t(`editor.tabelle.${key}`);

const lage = ref(null); // { tabelle: Kasten, zelle: Kasten }
const menue = ref(false);
const formelnOffen = ref(false);

/** Die Tabelle und Zelle unter dem Cursor: Positionen und Indizes. */
function amCursor(state) {
  const $from = state.selection.$from;
  for (let d = $from.depth; d > 0; d -= 1) {
    if ($from.node(d).type.name !== 'table') continue;
    if ($from.depth < d + 2) return null;
    return {
      knoten: $from.node(d),
      pos: $from.before(d),
      start: $from.start(d),
      zeile: $from.index(d),
      spalte: $from.index(d + 1),
      zellePos: $from.before(d + 2),
    };
  }
  return null;
}

/** Position jeder Zelle, je Zeile: [[pos, …], …]. */
function zellen(info) {
  const zeilen = [];
  let pos = info.start;
  info.knoten.forEach((zeile) => {
    const reihe = [];
    let p = pos + 1;
    zeile.forEach((zelle) => { reihe.push(p); p += zelle.nodeSize; });
    zeilen.push(reihe);
    pos += zeile.nodeSize;
  });
  return zeilen;
}

function messen() {
  const ed = props.editor;
  const b = props.behaelter;
  const info = ed && b && ed.isEditable && ed.isFocused ? amCursor(ed.state) : null;
  if (!info) {
    lage.value = null;
    menue.value = false;
    return;
  }
  const dom = ed.view.nodeDOM(info.pos);
  const tabelle = dom?.tagName === 'TABLE' ? dom : dom?.querySelector?.('table');
  const zelle = ed.view.nodeDOM(info.zellePos);
  if (!tabelle || !zelle?.getBoundingClientRect) {
    lage.value = null;
    return;
  }
  const c = b.getBoundingClientRect();
  const kasten = (el) => {
    const r = el.getBoundingClientRect();
    return { top: r.top - c.top + b.scrollTop, left: r.left - c.left + b.scrollLeft, width: r.width, height: r.height };
  };
  const vorher = lage.value;
  lage.value = { tabelle: kasten(tabelle), zelle: kasten(zelle), zellePos: info.zellePos };
  if (vorher?.zellePos !== info.zellePos) menue.value = false;
}

// Erst nach dem Zeichnen messen; ein Blur kommt auch beim Tipp auf einen
// Griff an, der den Fokus gleich zurückgibt.
let geplant = 0;
const spaeter = () => {
  cancelAnimationFrame(geplant);
  geplant = requestAnimationFrame(messen);
};
const nachBlur = () => setTimeout(messen, 150);
// Woanders hingetippt oder geschrieben: das Menü zu.
const geaendert = () => {
  menue.value = false;
  spaeter();
};
const HOERER = [['selectionUpdate', geaendert], ['update', geaendert], ['focus', spaeter], ['blur', nachBlur]];

let groesse = null;
watch(() => props.editor, (ed, alt) => {
  for (const [e, f] of HOERER) {
    alt?.off(e, f);
    ed?.on(e, f);
  }
  spaeter();
}, { immediate: true });
watch(() => props.behaelter, (b) => {
  groesse?.disconnect();
  if (b && typeof ResizeObserver !== 'undefined') {
    groesse = new ResizeObserver(spaeter);
    groesse.observe(b);
  }
}, { immediate: true });
onBeforeUnmount(() => {
  for (const [e, f] of HOERER) props.editor?.off(e, f);
  groesse?.disconnect();
  cancelAnimationFrame(geplant);
});

/* ---- Befehle ------------------------------------------------------------ */

// Den Cursor in eine Zelle setzen (Zelle + Absatz öffnen = +2), dann den
// Befehl -- und danach in die neue Zelle.
function inZelle(pos, befehl, danach) {
  const kette = props.editor.chain().focus().setTextSelection(pos + 2);
  kette[befehl]();
  if (danach) kette[danach]();
  kette.run();
  menue.value = false;
}

function zeileAnfuegen() {
  const info = amCursor(props.editor.state);
  if (!info) return;
  const alle = zellen(info);
  const letzte = alle[alle.length - 1];
  // In die letzte Zelle, Zeile darunter, dann eins weiter: erste neue Zelle.
  inZelle(letzte[letzte.length - 1], 'addRowAfter', 'goToNextCell');
}

function spalteAnfuegen() {
  const info = amCursor(props.editor.state);
  if (!info) return;
  const reihe = zellen(info)[info.zeile];
  inZelle(reihe[reihe.length - 1], 'addColumnAfter', 'goToNextCell');
}

function hier(befehl) {
  props.editor.chain().focus()[befehl]().run();
  menue.value = false;
}

/*
 * FORMEL EINFÜGEN: über die Zellen darüber in derselben Spalte, ab Zeile 2
 * (unter der Kopfzeile). Die Namen in der Sprache der Oberfläche -- beide
 * Schreibweisen rechnet formeln.js.
 */
const FORMELN = [
  ['summe', 'SUMME', 'SUM'],
  ['mittelwert', 'MITTELWERT', 'AVERAGE'],
  ['minimum', 'MIN', 'MIN'],
  ['maximum', 'MAX', 'MAX'],
  ['anzahl', 'ANZAHL', 'COUNT'],
];

/** 0 → „A“, 26 → „AA“. */
function spaltenName(i) {
  let n = i + 1;
  let s = '';
  while (n > 0) {
    s = String.fromCharCode(65 + ((n - 1) % 26)) + s;
    n = Math.floor((n - 1) / 26);
  }
  return s;
}

function formelEinfuegen([, deutsch, englisch]) {
  const ed = props.editor;
  const info = amCursor(ed.state);
  if (!info) return;
  const spalte = spaltenName(info.spalte);
  const zeile = info.zeile + 1; // 1 = Kopfzeile
  // Darüber ab Zeile 2; in Zeile 2 nur die Kopfzeile; in der Kopfzeile
  // die ganze Spalte darunter.
  const anzahl = info.knoten.childCount;
  const [von, bis] = zeile > 2 ? [2, zeile - 1] : zeile === 2 ? [1, 1] : [2, Math.max(2, anzahl)];
  const name = String(locale.value).startsWith('de') ? deutsch : englisch;
  const formel = `=${name}(${spalte}${von}:${spalte}${bis})`;
  const zelle = ed.state.doc.nodeAt(info.zellePos);
  // Den Inhalt der Zelle ersetzen (Zelle und Absatz öffnen bzw. schließen = 2).
  ed.chain().focus()
    .setTextSelection({ from: info.zellePos + 2, to: info.zellePos + zelle.nodeSize - 2 })
    .insertContent(formel)
    .run();
  menue.value = false;
  formelnOffen.value = false;
}

const EINTRAEGE = [
  ['zeileDarueber', 'addRowBefore'],
  ['zeileDarunter', 'addRowAfter'],
  ['spalteLinks', 'addColumnBefore'],
  ['spalteRechts', 'addColumnAfter'],
  null,
  ['zeileLoeschen', 'deleteRow'],
  ['spalteLoeschen', 'deleteColumn'],
  ['tabelleLoeschen', 'deleteTable'],
];
</script>

<template>
  <template v-if="lage">
    <!-- Mitten auf der unteren Kante: Zeile anfügen -->
    <button
      type="button" class="griff" :title="L('zeileAnfuegen')" :aria-label="L('zeileAnfuegen')"
      :style="{ top: `${lage.tabelle.top + lage.tabelle.height - 12}px`, left: `${lage.tabelle.left + lage.tabelle.width / 2 - 12}px` }"
      @mousedown.prevent.stop @click="zeileAnfuegen"
    >
      <Plus class="w-3.5 h-3.5" />
    </button>
    <!-- Mitten auf der rechten Kante: Spalte anfügen -->
    <button
      type="button" class="griff" :title="L('spalteAnfuegen')" :aria-label="L('spalteAnfuegen')"
      :style="{ top: `${lage.tabelle.top + lage.tabelle.height / 2 - 12}px`, left: `${lage.tabelle.left + lage.tabelle.width - 12}px` }"
      @mousedown.prevent.stop @click="spalteAnfuegen"
    >
      <Plus class="w-3.5 h-3.5" />
    </button>
    <!-- Oben rechts in der Zelle: alles Weitere -->
    <button
      type="button" class="griff griff-zelle" :title="L('bearbeiten')" :aria-label="L('bearbeiten')" :aria-expanded="menue"
      :style="{ top: `${lage.zelle.top + 3}px`, left: `${lage.zelle.left + lage.zelle.width - 23}px` }"
      @mousedown.prevent.stop @click="menue = !menue; formelnOffen = false"
    >
      <Ellipsis class="w-3.5 h-3.5" />
    </button>
    <div
      v-if="menue" role="menu"
      class="absolute z-40 w-52 karte shadow-xl py-1"
      :style="{ top: `${lage.zelle.top + 26}px`, left: `${Math.max(4, lage.zelle.left + lage.zelle.width - 208)}px` }"
      @mousedown.prevent.stop
    >
      <!-- Formel einfügen: klappt die fünf häufigen auf. -->
      <button type="button" role="menuitem" :aria-expanded="formelnOffen"
              class="w-full flex items-center justify-between px-3 py-1.5 text-sm text-schrift cursor-pointer hover:bg-auflage"
              @click="formelnOffen = !formelnOffen">
        {{ L('formelEinfuegen') }}
        <component :is="formelnOffen ? ChevronDown : ChevronRight" class="w-4 h-4 text-leise" />
      </button>
      <template v-if="formelnOffen">
        <button v-for="f in FORMELN" :key="f[0]" type="button" role="menuitem"
                class="w-full text-left pl-6 pr-3 py-1.5 text-sm text-fliess cursor-pointer hover:bg-auflage"
                @click="formelEinfuegen(f)">
          {{ L(`formel.${f[0]}`) }}
        </button>
      </template>
      <div class="my-1 border-t border-linie" />
      <template v-for="(e, i) in EINTRAEGE" :key="i">
        <div v-if="!e" class="my-1 border-t border-linie" />
        <button
          v-else type="button" role="menuitem"
          class="w-full text-left px-3 py-1.5 text-sm cursor-pointer hover:bg-auflage"
          :class="e[1].startsWith('delete') ? 'text-rose-600 dark:text-rose-400' : 'text-schrift'"
          @click="hier(e[1])"
        >
          {{ L(e[0]) }}
        </button>
      </template>
    </div>
  </template>
</template>

<style scoped>
.griff {
  position: absolute; z-index: 30; width: 1.5rem; height: 1.5rem; border-radius: 9999px;
  display: flex; align-items: center; justify-content: center; cursor: pointer;
  background: var(--color-flaeche); color: var(--color-marke);
  border: 1px solid var(--color-linie); box-shadow: 0 1px 2px rgb(0 0 0 / 0.08);
}
.griff:hover { background: var(--color-marke); color: #fff; border-color: var(--color-marke); }
.griff-zelle { width: 1.25rem; height: 1.25rem; border-radius: 0.375rem; color: var(--color-leise, #64748b); box-shadow: none; }
</style>
