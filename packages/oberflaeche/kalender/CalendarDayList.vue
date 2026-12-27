<script setup>
// Tagesliste unter dem gestauchten Monat (nur am Telefon): die Termine des
// gewählten Tages untereinander, Ganztägiges zuerst. Sie reicht bis über die
// untere Leiste und scrollt in sich; zur Seite gewischt wechselt der Tag
// (das übernimmt die Arbeitsfläche, erkennbar an data-tagesliste).
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Plus } from 'lucide-vue-next';
import { formatTime, getLocalDateString } from '@oberflaeche/shared/date';
import { useRestHoehe } from './useRestHoehe';

const props = defineProps({
  tag: { type: Date, required: true },
  termine: { type: Array, required: true },   // Termine dieses Tages, ungeordnet
});
const emit = defineEmits(['open', 'add']);

const { t, locale } = useI18n();

const liste = ref(null);
const { rest } = useRestHoehe(liste);

const tagString = computed(() => getLocalDateString(props.tag));
const ueberschrift = computed(() => new Intl.DateTimeFormat(locale.value, { weekday: 'long', day: 'numeric', month: 'long' }).format(props.tag));

// Ganztägig heißt hier auch: Der Termin beginnt vor diesem Tag oder endet
// danach. Eine Uhrzeit von gestern wäre in der Tagesliste irreführend.
const ganztaegig = (e) => e.is_all_day
  || getLocalDateString(new Date(e.start_date)) < tagString.value
  || getLocalDateString(new Date(e.end_date)) > tagString.value;

const geordnet = computed(() => [...props.termine].sort((a, b) => {
  const ga = ganztaegig(a), gb = ganztaegig(b);
  if (ga !== gb) return ga ? -1 : 1;
  return a.start_date.localeCompare(b.start_date);
}));

const isPast = (e) => new Date(e.end_date).getTime() < Date.now();
</script>

<template>
  <div ref="liste" data-tagesliste class="karte kasten-randlos shadow-md mt-2 flex flex-col overflow-hidden touch-pan-y" :style="rest ? { height: `${rest}px` } : {}">
    <div class="flex items-center justify-between px-4 py-2 border-b border-linie">
      <span class="text-sm font-extrabold text-schrift truncate">{{ ueberschrift }}</span>
      <button @click="emit('add', tagString)" :title="t('calendar.monthGrid.addEventTitle')" class="p-1.5 rounded-xl text-leise hover:text-marke hover:bg-marke-leise shrink-0"><Plus class="w-4 h-4" /></button>
    </div>
    <div class="flex-1 overflow-y-auto overscroll-contain">
      <p v-if="!geordnet.length" class="px-4 py-6 text-sm text-leise text-center">{{ t('calendar.dayList.empty') }}</p>
      <button
        v-for="e in geordnet" :key="e.id"
        @click="emit('open', e)"
        class="w-full flex items-center gap-3 px-4 py-2.5 text-left border-b border-linie last:border-b-0 hover:bg-auflage"
        :class="isPast(e) ? 'opacity-50' : ''"
      >
        <span class="w-1 self-stretch rounded-full shrink-0" :style="{ backgroundColor: e.color }"></span>
        <span class="w-24 shrink-0 text-xs font-bold text-leise">
          <template v-if="ganztaegig(e)">{{ t('calendar.weekGrid.allDay') }}</template>
          <template v-else>{{ formatTime(e.start_date) }}–{{ formatTime(e.end_date) }}</template>
        </span>
        <span class="text-sm font-bold text-schrift truncate">{{ e.title }}</span>
      </button>
    </div>
  </div>
</template>
