<script setup>
/*
 * „Einbinden“ in einem Board unter den Notizen: die Notizen derselben Mappe
 * (ohne Boards). Antippen fügt sie als Karte ein.
 */
import { ref, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { Loader2, FileText } from 'lucide-vue-next';
import BaseModal from '../base/BaseModal.vue';

const props = defineProps({
  dataSource: { type: Object, required: true },
  // Das Board selbst: { id, note_folder_id }
  notiz: { type: Object, required: true },
});
// einfuegen: { verweis: { art: 'notiz', uuid, name } }
const emit = defineEmits(['einfuegen', 'close']);
const { t } = useI18n();

const auswahl = ref(null); // null = lädt
const mappe = props.notiz.note_folder_id ?? null;

onMounted(async () => {
  try {
    // Seitenweise (50 je Seite); eine Mappe kann mehr haben.
    const items = [];
    let seite = 1;
    for (let schutz = 0; schutz < 200 && seite != null; schutz++) {
      const { data } = await props.dataSource.getNotes(mappe, seite);
      items.push(...(data?.items ?? []));
      seite = data?.next_page ?? null;
    }
    auswahl.value = items
      .filter((n) => n.id !== props.notiz.id && !n.board && (n.note_folder_id ?? null) === mappe)
      .sort((a, b) => String(a.title).localeCompare(String(b.title)));
  } catch {
    auswahl.value = [];
  }
});

const name = (n) => n.title || t('notes.untitled');
</script>

<template>
  <BaseModal :title="t('notes.board.einbindenTitel')" @close="emit('close')">
    <div v-if="!auswahl" class="flex justify-center py-8">
      <Loader2 class="w-6 h-6 animate-spin text-leise" />
    </div>
    <p v-else-if="!auswahl.length" class="py-6 text-center text-sm text-leise">{{ t('notes.board.keineNotizen') }}</p>
    <ul v-else class="divide-y divide-linie -mx-2">
      <li v-for="n in auswahl" :key="n.id">
        <button type="button" class="w-full flex items-center gap-3 px-2 py-2.5 text-left rounded-xl hover:bg-auflage cursor-pointer"
          @click="emit('einfuegen', { verweis: { art: 'notiz', uuid: String(n.id), name: name(n) } })">
          <FileText class="w-5 h-5 shrink-0 text-amber-600 dark:text-amber-400" />
          <span class="flex-1 min-w-0 truncate text-sm font-bold text-schrift">{{ name(n) }}</span>
        </button>
      </li>
    </ul>
    <p class="mt-3 text-xs text-leise">{{ t('notes.board.einbindenHinweis') }}</p>
  </BaseModal>
</template>
