<script setup>
// Der Knopf „Auswählen ▾“ zur Mehrfachauswahl (useAuswahl).
//
// Das Kästchen vorn zeigt den Stand (keins, einige, alle); ein Klick darauf
// wählt alle bzw. keine. Der Rest des Knopfs öffnet das Menü: Alle, Keine,
// Umkehren und darunter, was die Liste an Filtern mitgibt („Nur PDFs“ …).
//
//   auswahl  reactive(useAuswahl(...))
//   filter   [{ key, label, passt: (eintrag) => Boolean }]
import { ref, watch, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { ChevronDown, Square, SquareCheck, SquareMinus } from 'lucide-vue-next';

const props = defineProps({
  auswahl: { type: Object, required: true },
  filter: { type: Array, default: () => [] },
  // In einer Leiste am unteren Rand öffnet das Menü nach oben.
  oben: { type: Boolean, default: false },
});

const { t } = useI18n();
const offen = ref(false);
const wurzel = ref(null);

const schliessen = () => { offen.value = false; };
const aussen = (e) => { if (wurzel.value && !wurzel.value.contains(e.target)) schliessen(); };
// preventDefault: Esc schließt nur das Menü, nicht die ganze Auswahl (AuswahlKopf).
const taste = (e) => { if (e.key === 'Escape') { e.preventDefault(); schliessen(); } };
watch(offen, (jetzt) => {
  const an = jetzt ? 'addEventListener' : 'removeEventListener';
  document[an]('pointerdown', aussen);
  // capture: vor dem Esc-Hörer des AuswahlKopfs, der auch am document hängt.
  document[an]('keydown', taste, true);
});
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', aussen);
  document.removeEventListener('keydown', taste, true);
});

const kaestchenKlick = () => {
  if (props.auswahl.stand === 'keine') props.auswahl.alle();
  else props.auswahl.ende();
};
const waehlen = (tun) => {
  schliessen();
  tun();
};
</script>

<template>
  <div ref="wurzel" class="relative flex">
    <div class="flex items-stretch rounded-xl border border-linie bg-flaeche text-sm font-bold text-fliess overflow-hidden">
      <button type="button" class="px-2.5 flex items-center hover:bg-auflage cursor-pointer"
              :title="auswahl.stand === 'keine' ? t('common.auswahl.alle') : t('common.auswahl.keine')"
              :aria-label="auswahl.stand === 'keine' ? t('common.auswahl.alle') : t('common.auswahl.keine')"
              @click="kaestchenKlick">
        <SquareCheck v-if="auswahl.stand === 'alle'" class="w-4 h-4 text-marke" />
        <SquareMinus v-else-if="auswahl.stand === 'einige'" class="w-4 h-4 text-marke" />
        <Square v-else class="w-4 h-4 text-leise" />
      </button>
      <button type="button" class="pl-1 pr-2.5 py-2 flex items-center gap-1.5 hover:bg-auflage cursor-pointer"
              :class="offen ? 'text-marke' : ''"
              :aria-expanded="offen" aria-haspopup="menu" :title="t('common.auswahl.auswaehlen')"
              @click="offen = !offen">
        <span class="hidden sm:inline">{{ t('common.auswahl.auswaehlen') }}</span>
        <ChevronDown class="w-3.5 h-3.5 opacity-70" />
      </button>
    </div>

    <div v-if="offen" role="menu" class="absolute left-0 z-30 min-w-48 karte shadow-lg py-1 text-sm" :class="oben ? 'bottom-11' : 'top-11'">
      <button type="button" role="menuitem" class="w-full text-left px-3 py-2 font-semibold text-fliess hover:bg-auflage cursor-pointer"
              @click="waehlen(auswahl.alle)">{{ t('common.auswahl.alle') }}</button>
      <button type="button" role="menuitem" class="w-full text-left px-3 py-2 font-semibold text-fliess hover:bg-auflage cursor-pointer"
              @click="waehlen(auswahl.ende)">{{ t('common.auswahl.keine') }}</button>
      <button type="button" role="menuitem" class="w-full text-left px-3 py-2 font-semibold text-fliess hover:bg-auflage cursor-pointer"
              @click="waehlen(auswahl.umkehren)">{{ t('common.auswahl.umkehren') }}</button>
      <template v-if="filter.length">
        <div class="my-1 border-t border-linie"></div>
        <button v-for="f in filter" :key="f.key" type="button" role="menuitem"
                class="w-full text-left px-3 py-2 font-semibold text-fliess hover:bg-auflage cursor-pointer"
                @click="waehlen(() => auswahl.nur(f.passt))">{{ f.label }}</button>
      </template>
    </div>
  </div>
</template>
