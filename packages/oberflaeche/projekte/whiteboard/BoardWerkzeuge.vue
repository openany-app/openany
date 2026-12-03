<script setup>
/*
 * Die Werkzeugleiste des Boards -- von openany gezeichnet, nicht von
 * Excalidraw. Excalidraw lässt keine eigenen Knöpfe in seine Leiste und
 * stellt Hand und Schloss auf schmalen Bildschirmen an den Rand; hier steht
 * alles in einer Reihe (Tiffy, 27.11.2026): Auswählen und Hand vorn, dann
 * die Zeichenwerkzeuge, Weitere Werkzeuge, zuletzt Einbinden. Das Schloss
 * steht rechts in der Kopfzeile (BoardFlaeche.vue) -- in der Leiste
 * wurde es auf dem Tablet zu eng.
 * Sie steht als eigene Zeile direkt unter der Kopfzeile, ohne Lücke.
 *
 * Excalidraws eigene Leiste blendet BoardFlaeche.vue aus; gewählt wird
 * über `setActiveTool`, was gerade gilt, kommt aus dessen `appState`.
 */
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import {
  MousePointer2, Hand, Square, Diamond, Circle, MoveRight, Minus, Pencil, Type, Eraser,
  Shapes, Frame, Pointer, Workflow, ImagePlus,
} from 'lucide-vue-next';

defineProps({
  // Excalidraws `activeTool.type`
  aktiv: { type: String, default: 'selection' },
  // „Einbinden“ nur, wo es etwas einzubinden gibt.
  einbinden: { type: Boolean, default: true },
});
const emit = defineEmits(['waehlen', 'mermaid', 'einbinden']);
const { t } = useI18n();

const vorn = [
  { typ: 'selection', symbol: MousePointer2, text: 'auswaehlen' },
  { typ: 'hand', symbol: Hand, text: 'hand' },
];
const zeichnen = [
  { typ: 'rectangle', symbol: Square, text: 'rechteck' },
  { typ: 'diamond', symbol: Diamond, text: 'raute' },
  { typ: 'ellipse', symbol: Circle, text: 'ellipse' },
  { typ: 'arrow', symbol: MoveRight, text: 'pfeil' },
  { typ: 'line', symbol: Minus, text: 'linie' },
  { typ: 'freedraw', symbol: Pencil, text: 'stift' },
  { typ: 'text', symbol: Type, text: 'text' },
  { typ: 'eraser', symbol: Eraser, text: 'radierer' },
];
const weitere = [
  { typ: 'frame', symbol: Frame, text: 'rahmen' },
  { typ: 'laser', symbol: Pointer, text: 'laser' },
];

const weitereOffen = ref(false);

function waehlen(typ) {
  weitereOffen.value = false;
  emit('waehlen', typ);
}

function mermaid() {
  weitereOffen.value = false;
  emit('mermaid');
}

const knopf = 'p-2 rounded-lg text-fliess hover:bg-auflage transition-colors cursor-pointer shrink-0';
const an = 'bg-marke-leise text-marke';
</script>

<template>
  <div class="relative">
  <div class="board-werkzeuge flex items-center justify-center gap-0.5 px-1 py-1 overflow-x-auto">
    <button v-for="w in vorn" :key="w.typ" type="button" :class="[knopf, aktiv === w.typ && an]"
      :title="t(`planning.whiteboard.werkzeug.${w.text}`)" :aria-label="t(`planning.whiteboard.werkzeug.${w.text}`)"
      :aria-pressed="aktiv === w.typ" @click="waehlen(w.typ)">
      <component :is="w.symbol" class="w-4 h-4" />
    </button>
    <span class="w-px h-5 bg-linie mx-0.5 shrink-0" />
    <button v-for="w in zeichnen" :key="w.typ" type="button" :class="[knopf, aktiv === w.typ && an]"
      :title="t(`planning.whiteboard.werkzeug.${w.text}`)" :aria-label="t(`planning.whiteboard.werkzeug.${w.text}`)"
      :aria-pressed="aktiv === w.typ" @click="waehlen(w.typ)">
      <component :is="w.symbol" class="w-4 h-4" />
    </button>
    <span class="w-px h-5 bg-linie mx-0.5 shrink-0" />
    <div class="relative shrink-0">
      <button type="button" :class="[knopf, weitere.some((w) => w.typ === aktiv) && an]"
        :title="t('planning.whiteboard.werkzeug.weitere')" :aria-label="t('planning.whiteboard.werkzeug.weitere')"
        :aria-expanded="weitereOffen" @click="weitereOffen = !weitereOffen">
        <Shapes class="w-4 h-4" />
      </button>
    </div>
    <span v-if="einbinden" class="w-px h-5 bg-linie mx-0.5 shrink-0" />
    <button v-if="einbinden" type="button" :class="[knopf, 'text-marke']"
      :title="t('planning.whiteboard.einbinden')" :aria-label="t('planning.whiteboard.einbinden')"
      @click="emit('einbinden')">
      <ImagePlus class="w-4 h-4" />
    </button>
  </div>
  <!-- Neben der Leiste, nicht in ihr: Sie scrollt auf schmalen Bildschirmen,
       das Menü soll nicht mit abgeschnitten werden. -->
  <div v-if="weitereOffen" class="absolute top-full left-1/2 -translate-x-1/2 z-20 mt-1 flex flex-col p-1 rounded-xl border border-linie bg-flaeche shadow-sm">
    <button v-for="w in weitere" :key="w.typ" type="button"
      :class="['flex items-center gap-2 px-3 py-2 rounded-lg text-sm text-fliess hover:bg-auflage text-left cursor-pointer', aktiv === w.typ && an]"
      @click="waehlen(w.typ)">
      <component :is="w.symbol" class="w-4 h-4" /> {{ t(`planning.whiteboard.werkzeug.${w.text}`) }}
    </button>
    <button type="button" class="flex items-center gap-2 px-3 py-2 rounded-lg text-sm text-fliess hover:bg-auflage text-left cursor-pointer"
      @click="mermaid">
      <Workflow class="w-4 h-4" /> {{ t('planning.whiteboard.werkzeug.mermaid') }}
    </button>
  </div>
  </div>
</template>
