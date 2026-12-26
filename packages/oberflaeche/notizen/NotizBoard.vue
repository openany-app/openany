<script setup>
/*
 * Ein Board unter den Notizen -- eine Notiz, deren Text das Board trägt
 * (boardnotiz.js). Die Fläche ist dieselbe wie im Hub (BoardFlaeche.vue).
 *
 * EINBINDEN: die Notizen derselben Mappe, als Karte. So hat jeder, mit dem
 * die Mappe in einem Hub geteilt ist, auch die Notizen, auf die das Board
 * zeigt. Eine Karte antippen öffnet die Notiz über dem Board.
 *
 * SPEICHERN: Vor dem Schreiben wird mit dem gespeicherten Stand je Element
 * zusammengeführt -- hat ein anderes Gerät inzwischen etwas dazugezeichnet,
 * geht es nicht verloren. Gemeinsam zeichnen vor Ort über die Sitzung der
 * Notiz, wo die Quelle sie anbietet (`sitzungOeffnen`).
 */
import { computed, defineAsyncComponent } from 'vue';
import { useI18n } from 'vue-i18n';
import { ArrowLeft } from 'lucide-vue-next';
import BoardFlaeche from '../projekte/whiteboard/BoardFlaeche.vue';
import NotizEinbinden from './NotizEinbinden.vue';
import { boardLesen, boardText, istBoard, zusammenfuehren } from './boardnotiz';

// Erst beim Antippen einer Karte -- und ohne Ring der Importe
// (NotesWorkspace öffnet diese Ansicht).
const NotesWorkspace = defineAsyncComponent(() => import('./NotesWorkspace.vue'));

const props = defineProps({
  dataSource: { type: Object, required: true },
  // Die volle Notiz: { id, title, content, note_folder_id, access }
  notiz: { type: Object, required: true },
  // id -> aktueller Titel (für die Verweise im Text)
  titelVon: { type: Function, default: () => null },
});
const emit = defineEmits(['zurueck']);
const { t } = useI18n();
const api = props.dataSource;

const nurAnsehen = computed(() => props.notiz.access === 'read');
const titel = computed(() => props.notiz.title || t('notes.untitled'));

async function schreiben(inhalt, sitzung) {
  let elemente = inhalt.elements;
  if (sitzung) {
    await sitzung.speichern(props.notiz.title ?? '', boardText(elemente, props.titelVon));
    return;
  }
  let stand;
  try {
    const dort = (await (api.getNoteFrisch ?? api.getNote)(props.notiz.id)).data;
    if (istBoard(dort?.content)) elemente = zusammenfuehren(elemente, boardLesen(dort.content));
    stand = dort?.stand;
  } catch {
    // Nicht zu lesen: Dann schreibt die eigene Fassung.
  }
  await api.updateNote(props.notiz.id, { content: boardText(elemente, props.titelVon), ...(stand && { stand }) });
}

const sitzungOeffnen = api.sitzungOeffnen && !nurAnsehen.value
  ? (ausgangstext) => api.sitzungOeffnen(props.notiz, { ausgangstext })
  : null;

</script>

<template>
  <BoardFlaeche :titel="titel" :anfang="boardLesen(notiz.content)" :nur-ansehen="nurAnsehen"
    :schreiben="schreiben" :sitzung-oeffnen="sitzungOeffnen" :sitzungs-text="boardLesen"
    @zurueck="emit('zurueck')">
    <template #einbinden="{ einfuegen, schliessen }">
      <NotizEinbinden :data-source="dataSource" :notiz="notiz" @einfuegen="einfuegen" @close="schliessen" />
    </template>
    <template #verweis="{ verweis, schliessen }">
      <div class="rahmen-ueber-leiste z-[95] bg-boden overflow-y-auto" :style="{ paddingLeft: 'var(--rand-links)', paddingRight: 'var(--rand-rechts)' }">
        <div class="sticky top-0 z-10 flex items-center gap-2 px-4 py-3 bg-boden border-b border-linie" :style="{ paddingTop: 'calc(0.75rem + var(--rand-oben, 0px))' }">
          <button type="button" class="p-2 rounded-xl hover:bg-auflage" :title="t('common.back')" :aria-label="t('common.back')" @click="schliessen">
            <ArrowLeft class="w-5 h-5" />
          </button>
          <span class="font-bold text-schrift truncate">{{ titel }}</span>
        </div>
        <div class="p-4">
          <NotesWorkspace :data-source="dataSource" embedded :initial-folder-id="notiz.note_folder_id ?? null" :initial-note-id="verweis.uuid" />
        </div>
      </div>
    </template>
  </BoardFlaeche>
</template>
