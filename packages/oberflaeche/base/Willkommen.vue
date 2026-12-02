<script setup>
// Willkommen in einem leeren Bereich: in zwei, drei Sätzen, was ihn ausmacht,
// und der Weg zur passenden Stelle der Hilfe. Ob er steht, entscheidet die
// Ansicht: nur, solange im Bereich noch nichts liegt.
//
// `text` ist ein Schlüssel unter common.willkommen. `kasten` legt ihn in eine
// eigene Karte (wo sonst nichts steht), `klein` ist die Fassung für eine
// Zeile in einer Liste (Speicher-Übersicht): ohne Symbol, linksbündig.
import { useI18n } from 'vue-i18n';
import HilfeLink from './HilfeLink.vue';

defineProps({
  icon: { type: [Object, Function], default: null },
  text: { type: String, required: true },
  ziel: { type: String, required: true },
  kasten: { type: Boolean, default: false },
  klein: { type: Boolean, default: false },
});

const { t } = useI18n();
</script>

<template>
  <div v-if="klein" class="px-3 sm:px-4 md:px-6 lg:px-8 py-3 space-y-1.5">
    <p class="text-sm text-fliess leading-relaxed">{{ t(`common.willkommen.${text}`) }}</p>
    <HilfeLink :ziel="ziel">{{ t('common.howItWorks') }} →</HilfeLink>
  </div>
  <div v-else class="flex flex-col items-center text-center gap-3" :class="{ 'karte shadow-sm px-6 py-10': kasten }">
    <span v-if="icon" class="w-14 h-14 rounded-full bg-marke-leise text-marke flex items-center justify-center">
      <component :is="icon" class="w-7 h-7" />
    </span>
    <p class="max-w-xl text-sm sm:text-base text-fliess leading-relaxed">{{ t(`common.willkommen.${text}`) }}</p>
    <slot />
    <HilfeLink :ziel="ziel">{{ t('common.howItWorks') }} →</HilfeLink>
  </div>
</template>
