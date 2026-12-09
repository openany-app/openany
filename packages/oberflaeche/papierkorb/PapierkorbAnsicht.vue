<script setup>
// Zentraler Papierkorb (/papierkorb): EINE gemischte, chronologische Liste
// über alle Inhaltstypen (Notizen, Dateien, Dokumente, Alben, Bilder,
// Projekte, Kalender, Termine). Erreichbar über Profil-Dropdown bzw.
// Burgermenü – die Module selbst haben keine eigenen Papierkorb-Ansichten.
//
// IM GEMEINSAMEN PAKET, mit einer Datenquelle
// (getTrash, restoreTrashItem, forceDeleteTrashItem): in der App die lokale
// SQLite, mit den Arten, die sie trägt.
import { onMounted, reactive } from 'vue';
import { useI18n } from 'vue-i18n';
import {
  Trash2, RotateCcw, StickyNote, File, FileText, Images, Image as ImageIcon,
  Orbit, Vote, Calendar as CalendarIcon,
  CalendarClock, Contact as ContactIcon, Square, SquareCheck,
} from 'lucide-vue-next';
import AuswahlKopf from '@oberflaeche/container/AuswahlKopf.vue';
import AuswahlMenue from '@oberflaeche/base/AuswahlMenue.vue';
import { useAuswahl } from '@oberflaeche/composables/useAuswahl';
import { useTrash } from '@oberflaeche/composables/useTrash';
import { formatDate } from '@oberflaeche/shared/date';
import ModulePage from '@oberflaeche/base/ModulePage.vue';

const props = defineProps({
  dataSource: { type: Object, required: true },
});
const api = props.dataSource;

const { t } = useI18n();

const TYPE_ICONS = {
  note: StickyNote,
  file: File,
  document: FileText,
  album: Images,
  album_image: ImageIcon,
  gallery_image: ImageIcon,
  project: Orbit,
  poll: Vote,
  calendar: CalendarIcon,
  event: CalendarClock,
  contact: ContactIcon,
};

const {
  items,
  nextPage,
  isLoading,
  loadingMore,
  load,
  loadMore,
  restoreItem,
  forceDeleteItem,
  restoreMany,
  forceDeleteMany,
} = useTrash({
  fetchPage: (page) => api.getTrash(page).then((r) => ({ items: r.data.items, next_page: r.data.next_page })),
  restore: (item) => api.restoreTrashItem(item.type, item.id),
  forceDelete: (item) => api.forceDeleteTrashItem(item.type, item.id),
  label: (item) => item.name || t('trash.unnamed'),
});

// Typ-Label + optionaler Kontext (z. B. Projekt-/Album-/Kalendername) in
// einer Zeile: "Kanban-Board · Umzug".
const contextLine = (item) => {
  const type = t(`trash.types.${item.type}`);
  const context = item.type === 'gallery_image' ? t('trash.contextGallery') : item.context;
  return context ? `${type} · ${context}` : type;
};


/*
 * MEHRFACHAUSWAHL (useAuswahl): Kästchen am Desktop immer, schmal nach
 * Halten. Kein ⋯-Menü hier, darum steht „Auswählen ▾“ auch schmal im Kopf.
 * Typ + Id als Schlüssel: Ids verschiedener Arten kollidieren.
 */
const auswahl = reactive(useAuswahl({ eintraege: items, schluessel: (i) => `${i.type}-${i.id}` }));
const auswahlAktionen = [
  { key: 'restore', icon: RotateCcw, label: t('common.restore'), onClick: async () => { await restoreMany([...auswahl.gewaehlte]); auswahl.ende(); } },
  { key: 'force', icon: Trash2, label: t('common.auswahl.endgueltig'), danger: true, onClick: async () => { if (await forceDeleteMany([...auswahl.gewaehlte])) auswahl.ende(); } },
];

onMounted(load);
</script>

<template>
  <ModulePage>
    <div class="karte shadow-sm overflow-hidden transition-colors duration-300">
      <div class="border-b border-linie bg-rose-50/50 dark:bg-rose-900/10">
        <AuswahlKopf v-if="auswahl.waehlt" :auswahl="auswahl" :aktionen="auswahlAktionen" rahmenlos class="px-1.5 py-1 sm:px-4 sm:py-2.5" />
        <div v-else class="flex items-center gap-3 px-3 py-2.5 sm:px-6 sm:py-4">
          <Trash2 class="w-5 h-5 text-rose-500 shrink-0" />
          <div class="flex-1 min-w-0">
            <h3 class="font-extrabold text-schrift">{{ t('common.trash') }}</h3>
            <p class="text-xs text-leise font-medium">{{ t('trash.hint') }}</p>
          </div>
          <AuswahlMenue v-if="items.length" :auswahl="auswahl" class="shrink-0" />
        </div>
      </div>

      <div v-if="isLoading" class="flex justify-center py-20">
        <div class="animate-spin rounded-full h-8 w-8 border-b-2 border-marke"></div>
      </div>

      <div v-else-if="items.length > 0" class="divide-y divide-slate-100 dark:divide-slate-800/50">
        <div
          v-for="item in items"
          :key="item.type + '-' + item.id"
          class="flex items-center gap-3 sm:gap-4 px-3 py-2.5 sm:px-6 sm:py-4 hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors select-none"
          :class="auswahl.hat(item) ? 'bg-marke-leise' : ''"
          @click="auswahl.tipp(item)"
          @pointerdown="auswahl.haltenBeginn(item)"
          @pointerup="auswahl.haltenEnde()"
          @pointerleave="auswahl.haltenEnde()"
          @pointercancel="auswahl.haltenEnde()"
          @contextmenu.prevent
        >
          <button type="button" role="checkbox" :aria-checked="auswahl.hat(item)" :aria-label="item.name || t('trash.unnamed')"
                  class="shrink-0 p-1 -m-1 rounded-md cursor-pointer" :class="auswahl.waehlt ? 'flex' : 'hidden md:flex'"
                  @click.stop="auswahl.kaestchen(item)" @pointerdown.stop>
            <SquareCheck v-if="auswahl.hat(item)" class="w-5 h-5 text-marke" />
            <Square v-else class="w-5 h-5 text-slate-300 dark:text-slate-600 hover:text-marke" />
          </button>
          <component :is="TYPE_ICONS[item.type] || File" class="w-6 h-6 shrink-0 text-slate-400 dark:text-slate-500" />
          <div class="flex-1 min-w-0">
            <div class="text-sm font-extrabold text-schrift truncate">{{ item.name || t('trash.unnamed') }}</div>
            <div class="text-xs text-leise font-medium truncate">
              {{ contextLine(item) }} · {{ t('trash.deletedOn', { date: formatDate(item.deleted_at) }) }}
            </div>
          </div>
          <div class="flex items-center gap-2 shrink-0" @click.stop @pointerdown.stop>
            <button
              @click="restoreItem(item)"
              class="flex items-center gap-1.5 px-3 py-1.5 text-xs font-bold text-emerald-600 dark:text-emerald-400 bg-emerald-50 dark:bg-emerald-900/20 hover:bg-emerald-100 dark:hover:bg-emerald-900/40 rounded-xl transition-colors cursor-pointer"
              :title="t('common.restore')"
            >
              <RotateCcw class="w-3.5 h-3.5" /> <span class="hidden sm:inline">{{ t('common.restore') }}</span>
            </button>
            <button
              @click="forceDeleteItem(item)"
              class="flex items-center gap-1.5 px-3 py-1.5 text-xs font-bold text-rose-600 dark:text-rose-400 bg-rose-50 dark:bg-rose-900/20 hover:bg-rose-100 dark:hover:bg-rose-900/40 rounded-xl transition-colors cursor-pointer"
              :title="t('common.reallyDeleteTitle')"
            >
              <Trash2 class="w-3.5 h-3.5" /> <span class="hidden sm:inline">{{ t('common.forceDelete') }}</span>
            </button>
          </div>
        </div>
        <div v-if="nextPage" class="p-4 text-center">
          <button
            @click="loadMore"
            :disabled="loadingMore"
            class="px-5 py-2 text-sm font-bold text-marke hover:bg-marke-leise rounded-xl disabled:opacity-50 cursor-pointer"
          >{{ t('common.more') }}</button>
        </div>
      </div>

      <div v-else class="py-20 text-center space-y-4 max-w-sm mx-auto">
        <div class="w-16 h-16 rounded-full bg-slate-50 dark:bg-slate-800 text-slate-400 flex items-center justify-center mx-auto">
          <Trash2 class="w-8 h-8" />
        </div>
        <h4 class="text-lg font-extrabold text-schrift">{{ t('common.trashEmptyTitle') }}</h4>
        <p class="text-sm text-leise">{{ t('trash.emptyHint') }}</p>
      </div>
    </div>
  </ModulePage>
</template>
