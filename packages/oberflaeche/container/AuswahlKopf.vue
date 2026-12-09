<script setup>
// Die Kopfzeile während einer Mehrfachauswahl: Sie steht an der Stelle der
// Pfadleiste (ContainerBreadcrumbs, gleicher Rahmen) – ✕, wie viele gewählt
// sind, „Auswählen ▾“ und rechts die Aktionen der Liste.
//
//   aktionen  [{ key, icon, label, onClick, danger?, disabled? }]
// Am Desktop mit Beschriftung, schmal nur das Symbol. Esc und die
// Zurück-Taste beenden die Auswahl.
import { onMounted, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { X } from 'lucide-vue-next';
import AuswahlMenue from '../base/AuswahlMenue.vue';
import ZurueckSchliesst from '../base/ZurueckSchliesst.vue';

const props = defineProps({
  auswahl: { type: Object, required: true },
  filter: { type: Array, default: () => [] },
  aktionen: { type: Array, default: () => [] },
  attached: { type: Boolean, default: true },
  // In einer Karte (Papierkorb): ohne eigenen Rahmen.
  rahmenlos: { type: Boolean, default: false },
});
// Zwei Wurzeln (ZurueckSchliesst + Leiste): Klassen von außen gehen an die Leiste.
defineOptions({ inheritAttrs: false });
const { t } = useI18n();

const taste = (e) => { if (e.key === 'Escape' && !e.defaultPrevented) props.auswahl.ende(); };
onMounted(() => document.addEventListener('keydown', taste));
onBeforeUnmount(() => document.removeEventListener('keydown', taste));
</script>

<template>
  <ZurueckSchliesst @schliessen="auswahl.ende()" />
  <div v-bind="$attrs" class="flex items-center gap-2 bg-flaeche border border-linie transition-colors duration-300"
       :class="rahmenlos ? '!border-0 !bg-transparent' : attached ? 'p-2 sm:p-2.5 rounded-t-xl rounded-b-none border-b-0' : 'p-2.5 sm:p-4 rounded-xl shadow-sm'">
    <button type="button" class="p-1.5 text-slate-400 hover:bg-auflage rounded-xl shrink-0 cursor-pointer"
            :title="t('common.close')" :aria-label="t('common.close')" @click="auswahl.ende()">
      <X class="w-5 h-5" />
    </button>
    <span class="text-sm font-bold text-schrift whitespace-nowrap">{{ t('common.auswahl.anzahl', { count: auswahl.auswahl.size }) }}</span>
    <AuswahlMenue :auswahl="auswahl" :filter="filter" class="ml-1" />
    <span class="flex-1"></span>
    <button v-for="a in aktionen" :key="a.key" type="button" :disabled="a.disabled || !auswahl.auswahl.size"
            :title="a.label" :aria-label="a.label"
            class="flex items-center gap-1.5 p-2 sm:px-3 rounded-xl text-sm font-bold shrink-0 disabled:opacity-40 cursor-pointer disabled:cursor-default"
            :class="a.danger ? 'text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-900/20' : 'text-fliess hover:bg-auflage'"
            @click="a.onClick()">
      <component :is="a.icon" class="w-4 h-4" />
      <span class="hidden md:inline">{{ a.label }}</span>
    </button>
  </div>
</template>
