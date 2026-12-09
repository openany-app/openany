<script setup>
// Die schwebende Leiste während einer Mehrfachauswahl in einem langen Raster
// (Medien): schließen, wie viele gewählt sind, „Auswählen ▾“ – und rechts die
// Aktionen als Slot. Die Zurück-Taste beendet die Auswahl. Listen mit
// Pfadleiste nehmen statt dessen den AuswahlKopf.
import { useI18n } from 'vue-i18n';
import { X } from 'lucide-vue-next';
import ZurueckSchliesst from './ZurueckSchliesst.vue';
import AuswahlMenue from './AuswahlMenue.vue';

defineProps({
  auswahl: { type: Object, required: true },
  filter: { type: Array, default: () => [] },
});
const { t } = useI18n();
</script>

<template>
  <ZurueckSchliesst @schliessen="auswahl.ende()" />
  <div class="fixed left-2 right-2 bottom-20 md:bottom-4 z-[60] karte shadow-lg px-3 py-2 flex items-center gap-2 max-w-xl mx-auto">
    <button type="button" class="p-1.5 text-slate-400 hover:bg-auflage rounded-xl shrink-0" :aria-label="t('common.close')" @click="auswahl.ende()"><X class="w-5 h-5" /></button>
    <span class="text-sm font-bold text-schrift whitespace-nowrap">{{ t('common.auswahl.anzahl', { count: auswahl.auswahl.size }) }}</span>
    <AuswahlMenue :auswahl="auswahl" :filter="filter" oben class="ml-1" />
    <span class="flex-1"></span>
    <slot />
  </div>
</template>
