<script setup>
/*
 * SUCHE ÜBER DEN GANZEN SPEICHER -- Dateien, Medien, Dokumente. Wer sucht,
 * weiß meist nicht mehr, wo es liegt. Darum steht bei jedem Treffer sein
 * Weg (Bereich › Ordner …), und der führt dorthin.
 *
 *   suchen(q)  → { results: [{ bereich, id, name, type, size, parent_id,
 *                              pfad, ausschnitt }] }
 *   leser      Inhaltsleser (inhaltsleser.js): Solange sie noch lesen, sagt
 *              die Suche, wie viele Dateien vorerst nur nach Namen gefunden
 *              werden.
 *
 * Ein Tipp auf den Treffer öffnet ihn (`oeffnen`), einer auf den Weg den
 * Ordner oder das Album, in dem er liegt (`ordner`).
 */
import { ref, computed, watch, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { Search, X, Loader2, Images } from 'lucide-vue-next';
import { fileIcon, fileIconColor } from '../shared/fileIcons';
import { trefferTeile } from '../nachrichten/treffer';

const props = defineProps({
  suchen: { type: Function, required: true },
  leser: { type: Array, default: () => [] },
});
const emit = defineEmits(['oeffnen', 'ordner', 'schliessen']);
const { t } = useI18n();

const BEREICH = {
  files: () => t('files.title'),
  gallery: () => t('albums.albums.title'),
  documents: () => t('documents.title'),
};

const suchText = ref('');
const treffer = ref([]);
const sucht = ref(false);
const fehler = ref('');
const suchFeld = ref(null);
let uhr = null;
let nr = 0;

onMounted(() => suchFeld.value?.focus());

watch(suchText, (q) => {
  clearTimeout(uhr);
  fehler.value = '';
  if (q.trim().length < 2) { treffer.value = []; return; }
  uhr = setTimeout(async () => {
    const meine = ++nr;
    sucht.value = true;
    try {
      const res = await props.suchen(q.trim());
      if (meine === nr) treffer.value = res.results ?? [];
    } catch (e) {
      if (meine === nr) fehler.value = String(e);
    } finally {
      if (meine === nr) sucht.value = false;
    }
  }, 250);
});

const nochOffen = computed(() => props.leser.reduce((n, l) => n + l.offen.value, 0));
const liest = computed(() => props.leser.some((l) => l.laeuft.value));

const wegText = (f) => [BEREICH[f.bereich](), ...(f.pfad ?? [])].join(' › ');
const teile = (text) => trefferTeile(text, suchText.value);
// Alben mit ihrem eigenen Symbol, sonst wie in der Dateiliste.
const symbol = (f) => (f.bereich === 'gallery' && f.type === 'folder' ? Images : fileIcon(f.type, f.bereich === 'documents'));
</script>

<template>
  <div class="karte p-3 sm:p-4 space-y-3">
    <div class="relative">
      <Search class="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-leise pointer-events-none" />
      <input ref="suchFeld" v-model="suchText" type="text" inputmode="search" enterkeyhint="search" autocomplete="off" autocorrect="off"
             :placeholder="t('files.searchPlaceholder')" :aria-label="t('files.search')"
             @keydown.esc="emit('schliessen')"
             class="w-full pl-9 pr-10 py-2.5 bg-vertieft border border-linie rounded-xl text-sm font-medium focus:outline-none focus:ring-2 focus:ring-marke text-schrift" />
      <button type="button" @click="emit('schliessen')" :aria-label="t('files.searchClose')" :title="t('files.searchClose')"
              class="absolute right-2 top-1/2 -translate-y-1/2 p-1.5 text-leise hover:bg-auflage rounded-lg cursor-pointer">
        <X class="w-4 h-4" />
      </button>
    </div>

    <p v-if="nochOffen > 0" class="flex items-center gap-1.5 text-xs text-leise px-1">
      <Loader2 v-if="liest" class="w-3.5 h-3.5 animate-spin" />
      {{ t('files.searchLiest', { n: nochOffen }) }}
    </p>

    <div v-if="sucht" class="flex justify-center py-6"><Loader2 class="w-5 h-5 animate-spin text-leise" /></div>
    <p v-else-if="fehler" class="text-sm text-rose-600 dark:text-rose-400 px-1">{{ fehler }}</p>
    <p v-else-if="suchText.trim().length >= 2 && !treffer.length" class="text-sm text-leise px-1">{{ t('files.searchNone') }}</p>
    <ul v-else-if="treffer.length" class="divide-y divide-linie">
      <li v-for="f in treffer" :key="f.bereich + f.id" class="flex items-center gap-3 py-2">
        <button type="button" class="flex items-center gap-3 min-w-0 flex-1 text-left cursor-pointer" @click="emit('oeffnen', f)">
          <component :is="symbol(f)" class="w-6 h-6 shrink-0" :class="fileIconColor(f.type)" />
          <span class="min-w-0">
            <span class="block font-bold text-schrift truncate"><template v-for="(h, k) in teile(f.name)" :key="k"><mark v-if="h.treffer" class="treffer">{{ h.t }}</mark><template v-else>{{ h.t }}</template></template></span>
            <!-- Im Inhalt gefunden: die Stelle, sonst die Größe. -->
            <span v-if="f.ausschnitt" class="block text-xs text-fliess line-clamp-2"><template v-for="(h, k) in teile(f.ausschnitt)" :key="k"><mark v-if="h.treffer" class="treffer">{{ h.t }}</mark><template v-else>{{ h.t }}</template></template></span>
            <span v-else class="block text-xs text-leise">{{ f.size }}</span>
          </span>
        </button>
        <button type="button" class="shrink-0 max-w-[45%] text-xs font-bold text-marke hover:underline truncate cursor-pointer"
                :title="wegText(f)" @click="emit('ordner', f)">
          {{ wegText(f) }}
        </button>
      </li>
    </ul>
  </div>
</template>
<style scoped>
/* Ein Suchtreffer im Text -- wie im Nachrichtenmodul. */
.treffer {
  background: color-mix(in srgb, var(--color-marke, #0d9488) 25%, transparent);
  color: inherit;
  border-radius: 0.2em;
  padding: 0 0.05em;
}
</style>
