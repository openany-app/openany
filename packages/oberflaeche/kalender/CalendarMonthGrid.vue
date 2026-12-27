<script setup>
// Monatsraster: Tageszellen mit gepackten Termin-Balken. Klick auf eine
// Zelle legt einen Termin an, Klick auf einen Balken öffnet die Details.
// Die Belegung (eventsMap) berechnet useCalendarGrid.
//
// Gestaucht (oberhalb der Tagesliste am Telefon) zeigt jede Zelle nur Zahl
// und Farbpunkte, und Tippen wählt den Tag, statt einen Termin anzulegen.
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Plus } from 'lucide-vue-next';
import { getLocalDateString } from '@oberflaeche/shared/date';
import { formatTime } from '@oberflaeche/shared/date';
import { useRestHoehe } from './useRestHoehe';

const props = defineProps({
  grid: { type: Array, required: true },       // Tageszellen
  eventsMap: { type: Map, required: true },     // dateString -> Slot-Array
  gestaucht: { type: Boolean, default: false },
  gewaehlt: { type: String, default: null },    // dateString des gewählten Tages
});
const emit = defineEmits(['add', 'open', 'open-day', 'waehlen', 'mehr']);

const { t, tm } = useI18n();

const WEEKDAYS = tm('calendar.monthGrid.weekdays');

// Das Raster füllt den Platz bis zum Menü; die Wochen teilen ihn sich.
// Reicht er nicht (kleine Zellen), wächst es und die Seite scrollt.
const raster = ref(null);
const kopf = ref(null);
const { rest } = useRestHoehe(raster);
const hoehe = computed(() => (rest.value && !props.gestaucht ? { minHeight: `${rest.value}px` } : {}));

const breite = ref(typeof window !== 'undefined' ? window.innerWidth : 1024);
const breiteMessen = () => { breite.value = window.innerWidth; };
onMounted(() => window.addEventListener('resize', breiteMessen));
onUnmounted(() => window.removeEventListener('resize', breiteMessen));

/*
 * Wie viele Balken passen in eine Zelle? Höchstens drei; ist der Bildschirm
 * niedrig (Laptop, sechs Wochen im Monat), weniger -- der Monat soll ganz zu
 * sehen sein, statt dass die Seite scrollt. Was nicht passt, zählt „+N“,
 * wobei leere Platzhalter-Zeilen (null) nicht mitzählen.
 *
 * Die Maße MÜSSEN zu den Klassen unten passen (Zellrand p-1 bzw. ab md
 * p-0.5 samt Trennlinie, Zahlzeile, Balken samt Abstand), je Bereich: unter
 * sm, sm bis md (Tablet hochkant), ab md.
 */
const MASS = {
  klein: { rand: 9, zahl: 24, balken: 17, abstand: 2 },
  mittel: { rand: 9, zahl: 32, balken: 24, abstand: 4 },
  breit: { rand: 5, zahl: 20, balken: 20, abstand: 2 },
};
const HOECHSTENS = 3;
const zeilen = computed(() => {
  if (!rest.value) return HOECHSTENS;
  const m = breite.value >= 768 ? MASS.breit : breite.value >= 640 ? MASS.mittel : MASS.klein;
  const wochen = Math.max(1, props.grid.length / 7);
  const zelle = (rest.value - (kopf.value?.offsetHeight || 0)) / wochen;
  // n Balken brauchen n·balken + n·abstand (der erste Abstand ist der
  // Rand unter der Zahlzeile).
  const n = Math.floor((zelle - m.rand - m.zahl) / (m.balken + m.abstand));
  return Math.min(HOECHSTENS, Math.max(1, n));
});
const alle = (cell) => props.eventsMap.get(cell.dateString) || [];
const sichtbar = (cell) => alle(cell).slice(0, zeilen.value);
const verborgen = (cell) => alle(cell).slice(zeilen.value).filter(Boolean).length;
// Gestaucht: ein Punkt je Termin, höchstens drei.
const punkte = (cell) => alle(cell).filter(Boolean).slice(0, HOECHSTENS);

const tippen = (cell) => (props.gestaucht ? emit('waehlen', cell.date) : emit('add', cell.dateString));
const zahlTippen = (cell) => (props.gestaucht ? emit('waehlen', cell.date) : emit('open-day', cell.dateString));

const isToday = (date) => {
  const today = new Date();
  return date.getDate() === today.getDate() && date.getMonth() === today.getMonth() && date.getFullYear() === today.getFullYear();
};

// Verstrichene Termine (Ende liegt in der Vergangenheit) werden ausgegraut.
const isPast = (event) => new Date(event.end_date).getTime() < Date.now();

// Mehrtägige Balken laufen über die Tage durch: Zwischentage reichen einen
// Pixel über den Zellrand hinaus (p-1, ab md p-0.5), damit keine Fuge bleibt.
// Den Strich in der Kalenderfarbe trägt nur der Anfang (`termin-weiter`).
const getEventClasses = (event, cell) => {
  const startStr = getLocalDateString(new Date(event.start_date));
  const endStr = getLocalDateString(new Date(event.end_date));
  const isMulti = endStr !== startStr;

  let classes = '';
  if (!isMulti) return classes + 'px-1';

  const isStart = cell.dateString === startStr;
  const isEnd = cell.dateString === endStr;

  if (isStart) {
    classes += 'pl-1 rounded-r-none ';
  } else {
    classes += 'termin-weiter -ml-[5px] md:-ml-[3px] pl-1.5 rounded-l-none ';
  }

  if (isEnd) {
    classes += 'pr-1';
  } else {
    classes += '-mr-1 md:-mr-0.5 rounded-r-none ';
  }
  return classes;
};

// Titel nur am Starttag und montags wiederholen (Balken laufen sonst
// wortlos über die Woche).
const showEventText = (event, cell) => {
  const startStr = getLocalDateString(new Date(event.start_date));
  const endStr = getLocalDateString(new Date(event.end_date));
  const isMulti = endStr !== startStr;
  if (!isMulti) return true;
  return (cell.dateString === startStr) || (cell.date.getDay() === 1);
};
</script>

<template>
  <div ref="raster" class="karte kasten-randlos shadow-md overflow-hidden flex flex-col" :style="hoehe">
    <div ref="kopf" class="grid grid-cols-7 text-center" :class="gestaucht ? 'py-1.5' : 'py-2 md:py-1.5'">
      <div v-for="day in WEEKDAYS" :key="day" class="text-xs font-medium text-leise">{{ day }}</div>
    </div>
    <!-- Zeilenzahl ergibt sich aus dem Monat (4–6 Wochen) – keine feste
         grid-rows-6, sonst bleibt bei 5-Wochen-Monaten eine leere Zeile. -->
    <!-- Nur waagrechte Linien, je Woche eine; die Tage trennt der Abstand. -->
    <div class="flex-1 grid grid-cols-7 auto-rows-fr">
      <div
        v-for="(cell, idx) in grid" :key="idx"
        @click="tippen(cell)"
        class="flex flex-col p-1 md:p-0.5 min-w-0 border-t border-linie hover:bg-slate-50 dark:hover:bg-slate-800/50 cursor-pointer group"
        :class="[
          gestaucht ? 'h-11 items-center' : 'min-h-[72px] md:min-h-0',
          gestaucht && cell.dateString === gewaehlt ? 'bg-marke-leise/60 dark:bg-slate-700/60' : '',
        ]"
      >
        <!-- Gestaucht: Zahl und darunter ein Farbpunkt je Termin. -->
        <template v-if="gestaucht">
          <button @click.stop="zahlTippen(cell)"
            class="text-[13px] font-bold w-6 h-6 flex items-center justify-center"
            :class="[isToday(cell.date) ? 'heute-marke' : cell.dateString === gewaehlt ? 'rounded-md text-schrift ring-2 ring-marke' : 'rounded-full text-schrift', cell.isCurrentMonth ? '' : 'opacity-40']">{{ cell.date.getDate() }}</button>
          <div class="flex gap-0.5 mt-0.5 h-1.5" :class="cell.isCurrentMonth ? '' : 'opacity-40'">
            <span v-for="event in punkte(cell)" :key="event.id" class="w-1.5 h-1.5 rounded-full" :class="isPast(event) ? 'opacity-40' : ''" :style="{ backgroundColor: event.color }"></span>
          </div>
        </template>
        <template v-else>
        <div class="relative flex items-center justify-center p-0.5 sm:max-md:p-1 md:p-0">
          <!-- Die Tageszahl öffnet die Durchsicht dieses Tages („was braucht
               das Kind morgen?"), die Zelle daneben weiterhin einen neuen
               Termin. Zwei Ziele in einer Zelle, aber das kleinere Ziel ist
               das seltenere. -->
          <button @click.stop="zahlTippen(cell)" :title="t('calendar.monthGrid.openDayTitle')"
            class="text-[13px] font-bold w-5 h-5 sm:w-6 sm:h-6 md:w-5 md:h-5 shrink-0 flex items-center justify-center hover:ring-2 hover:ring-marke"
            :class="[isToday(cell.date) ? 'heute-marke' : 'rounded-full text-schrift', cell.isCurrentMonth ? '' : 'opacity-40']">{{ cell.date.getDate() }}</button>
          <!-- Bleibt beim Überfahren verborgen, anders als die Knöpfe im Chat
               und in der Kalenderliste: Die ganze Zelle löst dasselbe aus
               (@click am Zellen-div), das Plus ist nur ein Hinweis darauf.
               Ein Dutzend dauerhaft sichtbarer Pluszeichen je Monat wäre Lärm
               für eine Funktion, die ohnehin erreichbar ist. Verstecken ist
               vertretbar für einen HINWEIS, nicht für den einzigen Weg. -->
          <!-- „+N“ neben der Zahl statt in einer eigenen Zeile darunter: Am
               Telefon öffnet es den Tag unter dem gestauchten Monat, breit
               die Tagesansicht. -->
          <button v-if="verborgen(cell)" @click.stop="emit('mehr', cell.date)" :title="t('calendar.monthGrid.moreTitle')"
            class="absolute right-0 md:right-5 sm:px-1 rounded-lg text-[10px] sm:text-xs font-bold text-leise hover:text-marke hover:bg-marke-leise">+{{ verborgen(cell) }}</button>
          <button @click.stop="emit('add', cell.dateString)" class="hidden md:block absolute right-0 opacity-0 group-hover:opacity-100 p-0.5 hover:bg-marke-leise rounded-xl transition-all text-slate-400 hover:text-marke cursor-pointer" :title="t('calendar.monthGrid.addEventTitle')"><Plus class="w-3.5 h-3.5" /></button>
        </div>
        <div class="mt-0.5 sm:max-md:mt-1 flex-1 overflow-visible space-y-0.5 sm:max-md:space-y-1" :class="cell.isCurrentMonth ? '' : 'opacity-40'">
          <template v-for="(event, i) in sichtbar(cell)" :key="event ? event.id : 'empty-'+i">
            <div
              v-if="event"
              @click.stop="emit('open', event)"
              class="termin h-[17px] sm:h-[24px] md:h-5 flex items-center text-[10.5px] sm:text-xs md:text-[11px]"
              :class="[getEventClasses(event, cell), isPast(event) ? 'termin-vorbei' : '']"
              :style="{ '--termin': event.color || '#6366f1' }"
            >
              <span :class="{'opacity-0': !showEventText(event, cell)}" class="flex items-center gap-1 min-w-0">
                <!-- Die Uhrzeit erst, wo die Zelle breit genug ist: am Telefon
                     ginge sie auf Kosten des Namens. -->
                <span v-if="!event.is_all_day" class="hidden sm:inline opacity-75 shrink-0 text-[10px]">
                  {{ formatTime(event.start_date) }}
                </span>
                <span class="truncate">{{ event.title }}</span>
              </span>
            </div>
            <div v-else class="h-[17px] sm:h-[24px] md:h-5"></div>
          </template>
        </div>
        </template>
      </div>
    </div>
  </div>
</template>
