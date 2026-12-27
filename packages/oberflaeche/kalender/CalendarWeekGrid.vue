<script setup>
// Wochenansicht: sieben Spalten Mo–So über einer Stundenachse, darüber das
// Band für Ganztägiges. Wo das Monatsraster zählt („da ist etwas"), zeigt die
// Woche die Lage im Tag – und damit das, was sich mit dem Stundenplan
// überschneidet. Die Rechnerei steckt in useCalendarWeek; hier wird nur
// gezeichnet.
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { formatTime, formatWeekday, isoWoche } from '@oberflaeche/shared/date';
import { useRestHoehe } from './useRestHoehe';

const props = defineProps({
  weekDays: { type: Array, required: true },   // Tageszellen Mo–So, in der Tagesansicht einer
  hours: { type: Array, required: true },      // sichtbare Stunden, z. B. 7…18
  allDayMap: { type: Map, required: true },    // dateString -> Einträge
  timedMap: { type: Map, required: true },     // dateString -> Einträge mit Lage
});
const emit = defineEmits(['add', 'open', 'open-day', 'mehr', 'platz']);

const { t } = useI18n();

// Höhe einer Stundenzeile in Pixeln. Die Lage der Einträge kommt in Prozent
// aus dem Composable – hier wird nur festgelegt, wovon.
const STUNDE_PX = 48;

// DIE ACHSE TRAEGT 24 STUNDEN, ZU SEHEN IST EIN AUSSCHNITT.
//
// Der Tag steht vollstaendig im Raster (useCalendarWeek), aber ein Kasten von
// 1152 px Hoehe fuellt jeden Schirm und schiebt alles andere aus dem Bild.
// Der Ausschnitt reicht deshalb bis zum Menü (useRestHoehe) und beginnt bei
// 7 Uhr; wer früher oder später braucht, scrollt hin. Ohne Messung (noch
// nicht gezeichnet) sind es zwölf Stunden.
const SICHTBARE_STUNDEN = 12;
const START_STUNDE = 7;
// Unter diese Höhe schrumpft der Ausschnitt nicht, auch wenn wenig Platz ist.
const MINDEST_PX = 4 * STUNDE_PX;

const stundenBereich = ref(null);
const { rest, messen: hoeheMessen } = useRestHoehe(stundenBereich);
// Abzüglich des unteren Rands der Karte (eine Linie), höchstens der ganze Tag.
const ausschnitt = computed(() => Math.min(
  props.hours.length * STUNDE_PX,
  rest.value ? Math.max(MINDEST_PX, rest.value - 1) : SICHTBARE_STUNDEN * STUNDE_PX,
));

// Nach dem Zeichnen an den Anfang des Tages ruecken, den man ueblicherweise
// sucht. Nicht per CSS zu machen: Ein scrollbarer Kasten beginnt immer oben.
onMounted(() => {
  // Ein paar Pixel früher, damit die Beschriftung „7:00“ nicht angeschnitten ist.
  if (stundenBereich.value) stundenBereich.value.scrollTop = START_STUNDE * STUNDE_PX - 8;
});

const isToday = (date) => {
  const heute = new Date();
  return date.getDate() === heute.getDate()
    && date.getMonth() === heute.getMonth()
    && date.getFullYear() === heute.getFullYear();
};

// Verstrichenes wird ausgegraut – wie im Monatsraster. Der Tag kommt aus dem
// Eintrag, die Minute aus seiner Endzeit; das trägt beide Quellen.
const istVergangen = (e) => {
  const d = new Date(`${e.startTag}T00:00:00`);
  d.setMinutes(e.bisMinute);
  return d.getTime() < Date.now();
};

const stundenLabel = (h) => formatTime(new Date(2024, 0, 1, h, 0));

const oeffne = (e) => emit('open', e.eintrag);
// Ein Kasten für mehrere führt in den Tag, wo sie einzeln stehen.
const oeffneOderTag = (e, cell) => (e.weitere ? emit('mehr', cell.date) : oeffne(e));

// So schmal darf ein Tag werden und ein Termin neben einem anderen; darunter
// sagt der Titel nichts mehr aus.
const MINDEST_BREITE = 44;

// Sieben Spalten in der Woche, eine am Tag.
const spalten = computed(() => ({ gridTemplateColumns: `repeat(${props.weekDays.length}, minmax(${MINDEST_BREITE}px, 1fr))` }));

// Wie viele Termine nebeneinander in einen Tag passen, hängt an der Breite.
const raster = ref(null);
let beobachter = null;
const breiteMessen = () => {
  if (raster.value) emit('platz', Math.max(1, Math.floor(raster.value.clientWidth / props.weekDays.length / MINDEST_BREITE)));
};
onMounted(() => {
  breiteMessen();
  if (typeof ResizeObserver !== 'undefined') {
    beobachter = new ResizeObserver(breiteMessen);
    beobachter.observe(raster.value);
  }
});
onUnmounted(() => beobachter?.disconnect());

// Zwischen Woche und Tag wechselt die Kopfzeile und die Zahl der Spalten, das
// Raster selbst wird dabei nicht breiter: Darauf, dass sich ein Beobachter
// meldet, ist kein Verlass.
watch(() => props.weekDays.length, () => {
  hoeheMessen();
  breiteMessen();
}, { flush: 'post' });

const hoehe = () => `${props.hours.length * STUNDE_PX}px`;
</script>

<template>
  <div class="karte kasten-randlos shadow-md overflow-hidden">
    <!-- DIE MINDESTBREITE STEHT AN DER SPALTE, NICHT AN DER SUMME.
         Eine von Hand gerechnete Summe aus Stundenachse plus sieben Spalten
         würde bei jeder Änderung an der Achse still falsch. Das Raster sagt
         es selbst: `minmax(44px, 1fr)` (MINDEST_BREITE). Die Spalten
         fuellen, was da ist, und unterschreiten 44 px nicht; darunter setzt
         `overflow-x-auto` das Wischen fort. Der Browser rechnet, nicht ich.

         WARUM 44. Neben der Stundenachse (40 px) passen damit alle sieben
         Tage auf ein Telefon mit 360 CSS-Pixeln, ohne zu wischen (nicht zu
         verwechseln mit der Display-Aufloesung). Vom Titel bleiben rund
         sechs Zeichen; darunter sagte er nichts mehr aus. -->
    <div class="overflow-x-auto">
      <!-- `min-w-max`: Der Kasten ist mindestens so breit wie das Raster
           darin verlangt. Ohne ihn naehmen die drei Zeilen nur die Breite des
           Fensters ein, waehrend ihr Inhalt darueber hinausragt -- beim
           Wischen brechen dann Hintergrund und Trennlinien mittendrin ab. -->
      <div class="min-w-max">

        <!-- Kopfzeile: Wochentag und Datum. In der Tagesansicht nicht -- dort
             steht das ganze Datum schon im Kopf der Seite. -->
        <div v-if="weekDays.length > 1" class="flex">
          <!-- Die Ecke über der Stundenachse trägt die Kalenderwoche. -->
          <div class="w-10 shrink-0 py-2 flex flex-col items-center justify-center text-leise">
            <span class="text-[10px] font-medium">{{ t('calendar.weekGrid.kw') }}</span>
            <span class="text-xs font-bold tabular-nums">{{ weekDays.length ? isoWoche(weekDays[0].date) : '' }}</span>
          </div>
          <div class="flex-1 grid" :style="spalten">
            <div v-for="cell in weekDays" :key="cell.dateString" class="py-2 text-center">
              <div class="text-xs font-medium text-leise">{{ formatWeekday(cell.date) }}</div>
              <!-- Wie im Monatsraster: Die Tageszahl führt in die Durchsicht
                   dieses Tages. -->
              <button @click="emit('open-day', cell.dateString)" :title="t('calendar.monthGrid.openDayTitle')"
                class="mt-0.5 mx-auto text-[13px] font-bold w-6 h-6 flex items-center justify-center hover:ring-2 hover:ring-marke"
                :class="isToday(cell.date) ? 'heute-marke' : 'rounded-full text-schrift'">
                {{ cell.date.getDate() }}
              </button>
            </div>
          </div>
        </div>

        <!-- Band für Ganztägiges und Mehrtägiges -->
        <div class="flex border-y border-linie">
          <!-- Die Spalte bleibt leer, aber sie bleibt: Sie haelt die Flucht
               mit der Stundenachse darunter, die ebenfalls w-10 breit ist.
               Die Beschriftung steht nur noch fuer Screenreader da - im Bild
               sagt die Lage ueber der Stundenachse, worum es geht, und der
               Platz gehoert den sieben Spalten. -->
          <div class="w-10 shrink-0 py-1.5">
            <span class="sr-only">{{ t('calendar.weekGrid.allDay') }}</span>
          </div>
          <div class="flex-1 grid" :style="spalten">
            <div v-for="cell in weekDays" :key="cell.dateString"
              @click="emit('add', cell.dateString)"
              class="min-w-0 min-h-[28px] p-1 space-y-1 cursor-pointer hover:bg-slate-50 dark:hover:bg-slate-800/50">
              <!-- `contain`: Ein langer Titel darf die Spalte nicht verbreitern,
                   sonst passen die sieben Tage nicht mehr nebeneinander. -->
              <div v-for="entry in allDayMap.get(cell.dateString) || []" :key="entry.id"
                @click.stop="oeffne(entry)"
                class="termin [contain:inline-size] h-[20px] flex items-center px-1 text-[10.5px]"
                :class="istVergangen(entry) ? 'termin-vorbei' : ''"
                :style="{ '--termin': entry.color || '#6366f1' }">
                <span class="truncate">{{ entry.title }}</span>
              </div>
            </div>
          </div>
        </div>

        <!-- Stundenachse: der ganze Tag, sichtbar ein Ausschnitt.
             `overscroll-contain` haelt den Wisch hier fest -- sonst scrollt am
             Ende der Achse die ganze Seite weiter, und man verliert die
             Wochenansicht aus dem Blick. -->
        <div ref="stundenBereich" class="flex overflow-y-auto overscroll-contain ohne-scrollbalken"
             :style="{ height: `${ausschnitt}px` }">
          <div class="w-10 shrink-0">
            <!-- Die Beschriftung sitzt an der oberen Kante ihrer Zeile, damit
                 sie mit der Linie fluchtet, an der die Stunde beginnt. -->
            <div v-for="h in hours" :key="h" class="relative" :style="{ height: `${STUNDE_PX}px` }">
              <span class="absolute -top-1.5 right-1 text-[10px] font-medium text-leise tabular-nums">{{ stundenLabel(h) }}</span>
            </div>
          </div>

          <div ref="raster" class="flex-1 grid" :style="spalten">
            <div v-for="cell in weekDays" :key="cell.dateString" class="relative" :style="{ height: hoehe() }">
              <!-- Stundenzeilen: gleichzeitig Trennlinie und Klickfläche für
                   einen neuen Termin an diesem Tag. -->
              <div v-for="h in hours" :key="h"
                @click="emit('add', cell.dateString)"
                class="border-t border-linie hover:bg-slate-50 dark:hover:bg-slate-800/50 cursor-pointer"
                :style="{ height: `${STUNDE_PX}px` }"></div>

              <div v-for="entry in timedMap.get(cell.dateString) || []" :key="entry.id"
                @click.stop="oeffneOderTag(entry, cell)"
                :title="entry.weitere ? t('calendar.monthGrid.moreTitle') : undefined"
                class="termin absolute px-1 py-0.5 text-[10.5px] leading-tight"
                :class="{ 'termin-vorbei': istVergangen(entry), 'termin-darueber': entry.einzug }"
                :style="{
                  top: `${entry.top}%`,
                  height: `${entry.height}%`,
                  left: `calc(${entry.left}% + ${2 + entry.einzug}px)`,
                  width: `calc(${entry.width}% - ${4 + entry.einzug}px)`,
                  '--termin': entry.color || '#6366f1',
                }">
                <div class="truncate">{{ entry.title }}</div>
                <div v-if="entry.weitere" class="text-[9px] font-bold">+{{ entry.weitere }}</div>
                <div v-else class="truncate opacity-75 text-[9px]">{{ formatTime(entry.zeitQuelle) }}</div>
              </div>
            </div>
          </div>
        </div>

      </div>
    </div>
  </div>
</template>
