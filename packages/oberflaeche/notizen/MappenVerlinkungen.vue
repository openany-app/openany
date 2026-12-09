<script setup>
/*
 * Der Abschnitt „Verlinkt“ unter den Notizen einer Mappe
 * (docs/plan-verlinkungen-in-mappen.md): Bilder und Dateien, die Notizen
 * dieser Mappe einbinden, dazu PDF- und Markdown-Fassungen der Notizen.
 *
 * Ein Tipp öffnet das Element hier, über der Mappe -- ein PDF im
 * PdfBetrachter, ein Bild groß, alles andere mit einem anderen Programm.
 * Schließen führt in die Mappe zurück; die Liste bleibt dabei stehen.
 *
 * Die Quelle muss `getFolderLinks` können, sonst erscheint der Abschnitt
 * nicht (Webapp, geteilte Mappe in einem Hub).
 *
 * Ausdrückliche Verlinkungen (PDF- und Markdown-Fassungen) haben ein Menü:
 * „Verlinkung entfernen“ lässt die Datei unter Dokumente liegen, „Löschen“
 * legt sie in den Papierkorb. Die aus dem Text verschwinden mit dem Text.
 */
import { ref, watch, onMounted, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { Image as ImageIcon, File as FileIcon, Link2, Unlink, Trash2 } from 'lucide-vue-next';
import IconPdf from '@oberflaeche/icons/IconPdf.vue';
import PdfBetrachter from '@oberflaeche/speicher/PdfBetrachter.vue';
import BildBetrachter from './BildBetrachter.vue';
import ZeilenAktionen from '@oberflaeche/container/ZeilenAktionen.vue';
import { useToast } from '@oberflaeche/composables/useToast';
import { useConfirm } from '@oberflaeche/composables/useConfirm';
import { VERLINKUNGEN_GEAENDERT } from '@oberflaeche/shared/ablage';

const props = defineProps({
  api: { type: Object, required: true },
  folderId: { type: [Number, String], default: null },
});

const { t } = useI18n();
const toast = useToast();
const { confirmDialog } = useConfirm();

const liste = ref([]);
const offen = ref(null); // die geöffnete Verlinkung (PDF oder Bild)

async function laden() {
  try {
    liste.value = (await props.api.getFolderLinks(props.folderId)).data ?? [];
  } catch (e) {
    // Ohne Liste fehlt nur der Abschnitt; die Mappe selbst funktioniert.
    console.error('Verlinkungen nicht geladen', e);
    liste.value = [];
  }
}
watch(() => props.folderId, laden, { immediate: true });
// Eine neue Fassung (auch die Druckfassung aus dieser Mappe heraus) soll
// gleich hier stehen.
onMounted(() => window.addEventListener(VERLINKUNGEN_GEAENDERT, laden));
onBeforeUnmount(() => window.removeEventListener(VERLINKUNGEN_GEAENDERT, laden));

async function entfernen(v, loeschen) {
  if (loeschen) {
    const ja = await confirmDialog(t('notes.verlinkt.loeschenFrage', { name: v.name }), {
      title: t('notes.verlinkt.loeschen'),
      confirmLabel: t('notes.verlinkt.loeschen'),
      danger: true,
    });
    if (!ja) return;
  }
  try {
    await props.api.verlinkungEntfernen(props.folderId, v, loeschen);
    await laden();
  } catch (e) {
    toast.error(e?.message || String(e));
  }
}

const aktionen = (v) => (v.verlinkt && props.api.verlinkungEntfernen
  ? [
      { key: 'unlink', icon: Unlink, title: t('notes.verlinkt.entfernen'), onClick: () => entfernen(v, false) },
      { key: 'trash', icon: Trash2, title: t('notes.verlinkt.loeschen'), onClick: () => entfernen(v, true), danger: true },
    ]
  : []);

const symbol = (v) => (v.art === 'pdf' ? IconPdf : (v.art === 'image' ? ImageIcon : FileIcon));
const farbe = (v) => (v.art === 'pdf' ? 'text-rose-600 dark:text-rose-400' : (v.art === 'image' ? 'text-sky-600 dark:text-sky-400' : 'text-leise'));

async function oeffnen(v) {
  if (v.art === 'pdf' || v.art === 'image') {
    offen.value = v;
    return;
  }
  try {
    await props.api.verlinkungExtern(v);
  } catch (e) {
    toast.error(e?.message || t('notes.verlinkt.oeffnenFehler'));
  }
}

const bytes = () => props.api.verlinkungBytes(offen.value);
</script>

<template>
  <div v-if="liste.length" class="border-t border-linie">
    <div class="flex items-center gap-2 px-3 pt-4 pb-2 sm:px-6 text-xs font-bold text-leise uppercase tracking-wider">
      <Link2 class="w-3.5 h-3.5" />
      {{ t('notes.verlinkt.titel') }}
    </div>
    <div class="divide-y divide-slate-100 dark:divide-slate-800/50">
      <div
        v-for="v in liste"
        :key="v.id"
        role="button"
        tabindex="0"
        class="w-full flex items-center gap-3 sm:gap-4 px-3 py-2.5 sm:px-6 sm:py-3 text-left hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors cursor-pointer group"
        :title="v.name"
        @click="oeffnen(v)"
        @keydown.enter="oeffnen(v)"
      >
        <component :is="symbol(v)" class="w-6 h-6 shrink-0" :class="farbe(v)" />
        <span class="text-sm font-extrabold text-schrift truncate group-hover:text-marke transition-colors flex-1 min-w-0">{{ v.name }}</span>
        <Link2 class="w-4 h-4 shrink-0 text-leise" :aria-label="t('notes.verlinkt.titel')" />
        <ZeilenAktionen v-if="aktionen(v).length" :actions="aktionen(v)" :titel="v.name" />
      </div>
    </div>

    <PdfBetrachter v-if="offen?.art === 'pdf'" :key="offen.id" :name="offen.name" :laden="bytes" @close="offen = null" />
    <BildBetrachter v-else-if="offen?.art === 'image'" :key="offen.id" :name="offen.name" :mime="offen.mime" :laden="bytes" @close="offen = null" />
  </div>
</template>
