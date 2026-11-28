<script setup>
// Kalender: lädt Kalender/Termine, rahmt Toolbar und Raster und koordiniert
// die Modals. Die Rechnerei steckt in useCalendarGrid (Monat) bzw.
// useCalendarWeek (Woche), die Ansichten liegen daneben in kalender/.
//
// IM GEMEINSAMEN PAKET, mit einer Datenquelle statt der API – dasselbe
// Muster wie NotesWorkspace. Das Programm reicht seine lokale SQLite hinein.
//
// Was OPTIONAL ist, fehlt mit seinem Knopf, wenn die Datenquelle es nicht
// anbietet: Abo-URL abgleichen (`syncCalendar`) und ICS-Import/-Export
// (`importICS`, `exportICS`).
import { ref, computed, watch, onMounted, provide } from 'vue';
import { useI18n } from 'vue-i18n';
import { Calendar, ChevronLeft, ChevronRight, Plus, CalendarDays, AlertCircle, X } from 'lucide-vue-next';
import { useConfirm } from '@oberflaeche/composables/useConfirm';
import { useToast } from '@oberflaeche/composables/useToast';
import { useCalendarGrid } from '@oberflaeche/composables/useCalendarGrid';
import { useCalendarWeek } from '@oberflaeche/composables/useCalendarWeek';
import { formatDateRangeShort, getLocalDateString } from '@oberflaeche/shared/date';
import { useBlaettern, useWischen } from './useWischen';
import { RASTER_FEST } from './useRestHoehe';
import ModuleHeader from '@oberflaeche/base/ModuleHeader.vue';
import ModulePage from '@oberflaeche/base/ModulePage.vue';
import CalendarSidebar from './CalendarSidebar.vue';
import CalendarMonthGrid from './CalendarMonthGrid.vue';
import CalendarWeekGrid from './CalendarWeekGrid.vue';
import CalendarEventModal from './CalendarEventModal.vue';
import CalendarEventDetail from './CalendarEventDetail.vue';
import CalendarCreateModal from './CalendarCreateModal.vue';
import CalendarEditModal from './CalendarEditModal.vue';
import CalendarImportModal from './CalendarImportModal.vue';
import BaseButton from '@oberflaeche/base/BaseButton.vue';

const props = defineProps({
  // Datenquelle mit den Methodennamen des api-Service (getCalendars,
  // getEvents, createEvent …). Siehe Kopf: einige sind optional.
  dataSource: { type: Object, required: true },
  // Ein Kalender, der beim Öffnen sichtbar sein soll -- etwa ein geteilter,
  // den man unter Freigaben eines Hubs angetippt hat.
  fokusKalender: { type: String, default: null },
});
const api = props.dataSource;

// Was diese Datenquelle kann – die Seitenleiste blendet danach aus.
/*
 * IN EIN ABO WIRD NICHT GESCHRIEBEN.
 *
 * Jeder Abruf schreibt ALLE Termine eines Abos aus dem Feed neu -- die
 * fremde Quelle gewinnt, und das ist richtig so. Ein hier angelegter Termin
 * waere beim naechsten Abruf spurlos fort. Was nicht geht, soll nicht
 * angeboten werden.
 *
 * Ein in einem Hub geteilter Kalender (`nur_lesen`) nimmt Termine an, wenn
 * er mit „bearbeiten" geteilt ist (`termine_schreiben`) -- Name, Farbe und
 * der Kalender selbst bleiben beim Besitzer.
 */
const termineSchreibbar = (c) => Boolean(c) && !c.sync_url && (!c.nur_lesen || Boolean(c.termine_schreiben));
const beschreibbare = computed(() => calendars.value.filter(termineSchreibbar));

/** Eigene Kalender (auch Abos) -- ohne die aus Projekten geteilten (4c). */
const eigene = computed(() => calendars.value.filter((c) => !c.nur_lesen));

/** Der Kalender eines Termins -- fuer die Frage, ob er aus einem Abo stammt. */
const kalenderVon = (termin) => calendars.value.find((c) => c.id === termin?.calendar_id);

const kann = {
  sync: Boolean(api.syncCalendar),
  import: Boolean(api.importICS),
  export: Boolean(api.exportICS),
};

const { t, tm, locale } = useI18n();
const { confirmDelete } = useConfirm();
const toast = useToast();

const MONTH_NAMES = tm('calendar.calendar.months');

const focusedDate = ref(new Date());
// 'month' oder 'week'. Die Woche ist keine zweite Seite, sondern dieselbe mit
// anderer Auflösung: derselbe fokussierte Tag, dieselben Daten, dasselbe
// Zeitfenster beim Laden.
const ANSICHTEN = ['month', 'week', 'day'];
const ANSICHT_TEXT = { month: 'calendar.calendar.viewMonth', week: 'calendar.calendar.viewWeek', day: 'calendar.calendar.viewDay' };
const viewMode = ref('month');
const calendars = ref([]);
const visibleCalendarIds = ref(new Set());
const events = ref([]);
const isLoading = ref(false);
const errorMessage = ref('');

// UI/Modal-Zustand
const isSidebarOpen = ref(false);
const wischFlaeche = ref(null);
const { blaettern, laeuft: blaettertGerade } = useBlaettern(wischFlaeche);
// Solange die Liste offen ist oder geblättert wird, behält das Raster seine
// Höhe (useRestHoehe).
provide(RASTER_FEST, computed(() => isSidebarOpen.value || blaettertGerade.value));
const eventModal = ref(null);   // { initialDate, editEvent }
const detailEvent = ref(null);
const createOpen = ref(false);
const editCal = ref(null);
const importOpen = ref(false);
// Lade-/Speicher-Anzeigen
const isSaving = ref(false);
const isCreating = ref(false);
const isUpdatingColor = ref(false);
const isSyncing = ref(false);
const isImporting = ref(false);

const { calendarGrid, gridEventsMap } = useCalendarGrid(focusedDate, events, visibleCalendarIds);
const { weekDays, hours, allDayMap, timedMap } = useCalendarWeek(focusedDate, events, visibleCalendarIds, viewMode);

const monatJahr = computed(() => `${MONTH_NAMES[focusedDate.value.getMonth()]} ${focusedDate.value.getFullYear()}`);
// In der Tagesansicht das ganze Datum: „Sonntag, 1. November 2026“.
const tagVoll = computed(() => new Intl.DateTimeFormat(locale.value, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).format(focusedDate.value));

const viewHeaderLabel = computed(() => {
  if (viewMode.value === 'week') return formatDateRangeShort(weekDays.value[0].date, weekDays.value[6].date);
  if (viewMode.value === 'day') return tagVoll.value;
  return monatJahr.value;
});

/*
 * Auf Handy und Tablet (unter `md`, wo die Leiste unten steht) zeigt der Kopf
 * statt der Pfeile nur Monat und Jahr; geblättert wird durch Wischen
 * (useWischen): im Monat hoch und runter, in Woche und Tag zur Seite.
 */
useWischen(wischFlaeche, (richtung) => {
  const schritt = viewMode.value === 'month' ? { hoch: 1, runter: -1 }[richtung] : { links: 1, rechts: -1 }[richtung];
  if (schritt) blaettern(richtung, () => changeFocus(schritt));
});

async function loadData() {
  isLoading.value = true;
  errorMessage.value = '';
  try {
    const calRes = await api.getCalendars();
    calendars.value = calRes.data;

    ausgeblendet = ausgeblendetLesen(calendars.value);
    visibleCalendarIds.value = new Set(
      calendars.value.map(c => c.id).filter(id => !ausgeblendet.has(id)),
    );
    if (props.fokusKalender && !visibleCalendarIds.value.has(props.fokusKalender)) {
      visibleCalendarIds.value = new Set([...visibleCalendarIds.value, props.fokusKalender]);
      persistVisible();
    }
    await loadEvents();
  } catch (err) {
    errorMessage.value = t('calendar.calendar.loadDataFailed');
    console.error(err);
  } finally {
    isLoading.value = false;
  }
}

// Sichtbares Fenster: Monat des fokussierten Tages ± 1. Das deckt die im
// Monatsraster gezeigten Nachbarmonats-Tage ab – und jede Woche, die diesen
// Tag enthält, ohne dafür einen zweiten Fall zu brauchen. Die Grenzen laufen
// über getLocalDateString: toISOString hätte den Monatsersten östlich von
// Greenwich auf den Vortag gezogen.
const ladeFenster = computed(() => {
  const y = focusedDate.value.getFullYear();
  const m = focusedDate.value.getMonth();
  return {
    from: getLocalDateString(new Date(y, m - 1, 1)),
    to: getLocalDateString(new Date(y, m + 2, 0)),
  };
});

async function loadEvents() {
  try {
    const { from, to } = ladeFenster.value;
    events.value = (await api.getEvents(from, to)).data;
  } catch (err) {
    console.error(err);
  }
}

// Nachgeladen wird, wenn sich das FENSTER ändert – nicht bei jedem
// fokussierten Tag. Sieben Schritte durch die Woche innerhalb desselben
// Monats wären sonst sieben Anfragen für dieselben Daten.
watch(() => `${ladeFenster.value.from}|${ladeFenster.value.to}`, () => loadEvents());
onMounted(() => {
  const gemerkteAnsicht = localStorage.getItem('openany_calendar_view');
  if (ANSICHTEN.includes(gemerkteAnsicht)) viewMode.value = gemerkteAnsicht;
  loadData();
});

// ---------- Navigation ----------
// Ein Pfeilpaar, zwei Schrittweiten: In der Wochenansicht wäre ein
// Monatssprung ein Verlust der Stelle, an der man gerade liest.
function changeFocus(delta) {
  const d = new Date(focusedDate.value);
  if (viewMode.value === 'week') d.setDate(d.getDate() + delta * 7);
  else if (viewMode.value === 'day') d.setDate(d.getDate() + delta);
  else {
    // Auf den Ersten, sonst springt der 31. Januar über den Februar.
    d.setDate(1);
    d.setMonth(d.getMonth() + delta);
  }
  focusedDate.value = d;
}

function setViewMode(modus) {
  viewMode.value = modus;
  localStorage.setItem('openany_calendar_view', modus);
}
// ---------- Kalender-Sichtbarkeit ----------
// Gemerkt wird, was AUSGEBLENDET ist: Ein Kalender, der neu dazukommt – etwa
// einer, den ein Mitglied im Hub teilt –, ist so von selbst zu sehen.
const AUSGEBLENDET = 'openany_hidden_calendars';
// Früher stand hier, was eingeblendet war; einmal umgerechnet.
const EINGEBLENDET_ALT = 'openany_visible_calendars';
let ausgeblendet = new Set();

function ausgeblendetLesen(alle) {
  try {
    const gemerkt = localStorage.getItem(AUSGEBLENDET);
    if (gemerkt) return new Set(JSON.parse(gemerkt));
    const alt = localStorage.getItem(EINGEBLENDET_ALT);
    if (alt) {
      const sichtbar = new Set(JSON.parse(alt));
      const aus = new Set(alle.map(c => c.id).filter(id => !sichtbar.has(id)));
      localStorage.setItem(AUSGEBLENDET, JSON.stringify(Array.from(aus)));
      localStorage.removeItem(EINGEBLENDET_ALT);
      return aus;
    }
  } catch {
    // Ohne lesbaren Speicher ist alles zu sehen.
  }
  return new Set();
}

function persistVisible() {
  // Ausgeblendet bleibt, was es war, auch wenn der Kalender gerade nicht in
  // der Liste steht (etwa ein Hub-Kalender ohne Netz).
  for (const c of calendars.value) {
    if (visibleCalendarIds.value.has(c.id)) ausgeblendet.delete(c.id);
    else ausgeblendet.add(c.id);
  }
  try {
    localStorage.setItem(AUSGEBLENDET, JSON.stringify(Array.from(ausgeblendet)));
  } catch {
    // Dann gilt es nur bis zum nächsten Öffnen.
  }
}
function toggleCalendarVisibility(id) {
  const s = visibleCalendarIds.value;
  if (s.has(id)) s.delete(id); else s.add(id);
  visibleCalendarIds.value = new Set(s); // Ersatz statt Mutation für Reaktivität
  persistVisible();
}

// ---------- Kalender verwalten ----------
async function syncAllCalendars() {
  const syncable = calendars.value.filter(c => c.sync_url);
  isSyncing.value = true;
  try {
    for (const c of syncable) await api.syncCalendar(c.id);
    await loadData();
  } catch (err) {
    toast.error(t('calendar.calendar.syncFailed'));
  } finally {
    isSyncing.value = false;
  }
}

function openImport() {
  if (calendars.value.length === 0) {
    toast.error(t('calendar.calendar.createCalendarFirst'));
    return;
  }
  importOpen.value = true;
}

async function importFile({ calendarId, file }) {
  isImporting.value = true;
  try {
    await api.importICS(calendarId, file);
    importOpen.value = false;
    await loadEvents();
  } catch (err) {
    toast.error(t('calendar.calendar.importFileFailed'));
  } finally {
    isImporting.value = false;
  }
}

async function importUrl({ calendarId, url }) {
  isImporting.value = true;
  try {
    await api.updateCalendar(calendarId, { sync_url: url });
    await api.syncCalendar(calendarId);
    await loadData();
    importOpen.value = false;
  } catch (err) {
    toast.error(t('calendar.calendar.importUrlFailed'));
  } finally {
    isImporting.value = false;
  }
}

async function createCalendar(form) {
  isCreating.value = true;
  try {
    const res = await api.createCalendar(form);
    createOpen.value = false;
    await loadData();
    if (!visibleCalendarIds.value.has(res.data.id)) {
      visibleCalendarIds.value.add(res.data.id);
      visibleCalendarIds.value = new Set(visibleCalendarIds.value);
      persistVisible();
    }
  } catch (err) {
    toast.error(t('calendar.calendar.createCalendarFailed'));
  } finally {
    isCreating.value = false;
  }
}

/*
 * Name, Farbe und Abo-Adresse in einem Zug -- der Dialog schickt alle drei.
 *
 * Vorher ging nur die Farbe. Die Abo-Adresse liess sich einmal eintragen und
 * danach nie wieder ansehen; bei einem Tippfehler blieb nur, den Kalender zu
 * loeschen und neu anzulegen -- mit allen Terminen darin.
 */
async function updateCalendar(felder) {
  if (!editCal.value) return;
  isUpdatingColor.value = true;
  try {
    await api.updateCalendar(editCal.value.id, felder);
    editCal.value = null;
    await loadData();
  } catch (err) {
    // Die Meldung des Servers, wenn er eine hat: Bei einer abgelehnten
    // Adresse ("Nur HTTPS-URLs sind erlaubt") ist sie die eigentliche
    // Auskunft, und "Speichern fehlgeschlagen" verschweigt sie.
    const fehler = err?.response?.data;
    const genauer = fehler?.errors?.sync_url?.[0] ?? fehler?.message;
    toast.error(genauer || t('calendar.calendar.updateColorFailed'));
  } finally {
    isUpdatingColor.value = false;
  }
}

async function deleteCalendar(cal) {
  try {
    await api.deleteCalendar(cal.id);
    await loadData();
  } catch (err) {
    toast.error(t('calendar.calendar.deleteCalendarFailed'));
  }
}

function exportCal(cal) { api.exportICS(cal.id); }

// Abo-Link geändert (erzeugt/erneuert/widerrufen): Kalenderliste frisch
// ziehen, damit das Token im Sidebar-Zustand stimmt.

// ---------- Termine ----------
function openAdd(dateStr = '') {
  eventModal.value = { initialDate: dateStr, editEvent: null };
}
function openDetail(event) { detailEvent.value = event; }

function editFromDetail(event) {
  detailEvent.value = null;
  eventModal.value = { initialDate: '', editEvent: event };
}

async function saveEvent({ payload, eventId }) {
  isSaving.value = true;
  try {
    if (eventId) await api.updateEvent(eventId, payload);
    else await api.createEvent(payload);
    eventModal.value = null;
    await loadEvents();
  } catch (err) {
    console.error(err);
    toast.error(t('calendar.calendar.saveEventFailed'));
  } finally {
    isSaving.value = false;
  }
}

async function deleteEvent(event) {
  if (!(await confirmDelete(t('calendar.calendar.confirmDeleteEvent')))) return;
  try {
    const eventId = event.real_id || event.id;
    await api.deleteEvent(eventId);
    detailEvent.value = null;
    await loadEvents();
  } catch (err) {
    toast.error(t('calendar.calendar.deleteEventFailed'));
  }
}
</script>

<template>
  <ModulePage>

    <!-- Titel + Toolbar -->
    <ModuleHeader :icon="Calendar" icon-nur-breit>
      <!-- Monatsauswahl, Kalender-Umschalter und Termin – in einer Zeile (auch mobil) -->
      <!--
        EINE ZEILE, UND DER PLATZ KOMMT VON DEN KNÖPFEN.

        Auf 390 Pixeln stehen hier vier Gruppen nebeneinander. Vorher gewann
        in dieser Enge immer dasselbe: Die Beschriftung schrumpfte oder
        verschwand hinter den Knöpfen, obwohl sie die Angabe ist, wegen der
        die Zeile da ist.

        Drei Stellen geben den Platz her, und alle drei kosten nichts:
        „Termin" wird auf dem Telefon zum reinen Plus (der Knopf bleibt in
        seiner Farbe erkennbar), die Innenabstände der Knöpfe schrumpfen um
        ein paar Pixel, und die Beschriftung verliert ihre MINDESTBREITE –
        die war es, die den Abstand zwischen Pfeil und Monatsname erzeugte,
        weil der Text darin zentriert stand statt zu passen.

        `shrink-0` überall außer an der Beschriftung: Wenn es doch einmal
        eng wird (eine lange Wochenangabe auf einem schmalen Telefon), gibt
        genau eine Stelle nach, und zwar die mit den drei Punkten – nicht
        ein Knopf, der dann halb abgeschnitten dasteht.
      -->
      <!-- Monat und Jahr links, die Bedienelemente bleiben rechts. -->
      <div class="flex-1 flex items-center justify-end gap-1.5 sm:gap-3 min-w-0">
        <span class="md:hidden mr-auto px-1 text-sm font-extrabold text-schrift truncate min-w-0">{{ viewMode === 'day' ? tagVoll : monatJahr }}</span>
        <div class="hidden md:flex items-center h-9 bg-auflage rounded-xl p-0.5 sm:p-1 border border-slate-200/60 dark:border-slate-700 min-w-0">
          <button @click="changeFocus(-1)" :aria-label="t('common.previous')" class="p-0.5 sm:p-1 hover:bg-white dark:hover:bg-slate-900 rounded-xl text-fliess shrink-0"><ChevronLeft class="w-4 h-4" /></button>
          <span class="px-4 text-xs font-extrabold text-schrift text-center min-w-[150px] truncate">{{ viewHeaderLabel }}</span>
          <button @click="changeFocus(1)" :aria-label="t('common.next')" class="p-0.5 sm:p-1 hover:bg-white dark:hover:bg-slate-900 rounded-xl text-fliess shrink-0"><ChevronRight class="w-4 h-4" /></button>
        </div>

        <!-- Monat/Woche: zwei Knöpfe statt eines Umschalters, damit die
             gezeigte Auflösung ablesbar ist, ohne sie zu betätigen. -->
        <div class="flex items-center h-9 bg-auflage rounded-xl p-0.5 sm:p-1 border border-slate-200/60 dark:border-slate-700 shrink-0">
          <button v-for="modus in ANSICHTEN" :key="modus" @click="setViewMode(modus)"
            class="px-1.5 sm:px-3 h-7 text-xs font-extrabold rounded-lg"
            :class="viewMode === modus
              ? 'bg-flaeche text-marke shadow-sm'
              : 'text-leise'">
            {{ t(ANSICHT_TEXT[modus]) }}
          </button>
        </div>

        <button @click="isSidebarOpen = !isSidebarOpen" :title="t('calendar.calendar.calendars')" class="flex items-center justify-center h-9 gap-1.5 px-2 sm:px-4 py-2 border border-linie bg-flaeche text-fliess text-sm font-bold rounded-xl shadow-sm hover:bg-auflage shrink-0" :class="isSidebarOpen ? 'ring-2 ring-marke' : ''"><CalendarDays class="w-4 h-4 shrink-0" /> <span class="hidden sm:inline">{{ t('calendar.calendar.calendars') }}</span></button>
        <BaseButton @click="openAdd()" :title="t('calendar.calendar.newEvent')" class="shrink-0" groesse="kopf"><Plus class="w-4 h-4 shrink-0" /> <span class="hidden sm:inline">{{ t('calendar.calendar.newEvent') }}</span></BaseButton>
      </div>
    </ModuleHeader>

    <div v-if="errorMessage" class="flex items-start gap-3 bg-rose-50 border border-rose-200 text-rose-700 rounded-xl px-4 py-3 text-sm font-medium">
      <AlertCircle class="w-5 h-5 text-rose-500" /> <span>{{ errorMessage }}</span>
      <button @click="errorMessage = ''" :aria-label="t('common.close')" class="ml-auto"><X class="w-4 h-4" /></button>
    </div>

    <CalendarSidebar
      v-if="isSidebarOpen"
      :calendars="calendars"
      :visible-calendar-ids="visibleCalendarIds"
      :is-syncing="isSyncing"
      :is-loading="isLoading"
      :kann="kann"
      @toggle="toggleCalendarVisibility"
      @sync="syncAllCalendars"
      @import="openImport"
      @create="createOpen = true"
      @edit-color="editCal = $event"
      @export="exportCal"
      @delete="deleteCalendar"
    />

    <!-- Wischfläche: Der Monat nimmt senkrechte Gesten selbst (blättern),
         Woche und Tag waagrechte; die andere Richtung bleibt dem Scrollen.
         Der äußere Kasten schneidet die hinausgleitende Seite ab, damit sie
         weder den Kopf überdeckt noch die Seite scrollbar macht. -->
    <div class="max-md:overflow-clip">
    <div ref="wischFlaeche" :class="viewMode === 'month' ? 'touch-pan-x md:touch-auto' : 'touch-pan-y md:touch-auto'">
    <CalendarWeekGrid
      v-if="viewMode !== 'month'"
      :week-days="weekDays"
      :hours="hours"
      :all-day-map="allDayMap"
      :timed-map="timedMap"
      @add="openAdd"
      @open="openDetail"
      @open-day="openAdd"
    />
    <CalendarMonthGrid v-else :grid="calendarGrid" :events-map="gridEventsMap" @add="openAdd" @open="openDetail" @open-day="openAdd" />
    </div>
    </div>
  </ModulePage>

  <!-- Modals -->
  <CalendarEventModal
    v-if="eventModal"
    :calendars="beschreibbare"
    :initial-date="eventModal.initialDate"
    :edit-event="eventModal.editEvent"
    :saving="isSaving"
    @save="saveEvent"
    @close="eventModal = null"
  />
  <CalendarEventDetail
    v-if="detailEvent"
    :event="detailEvent"
    :abo="kalenderVon(detailEvent)?.sync_url ? kalenderVon(detailEvent).name : null"
    :geteilt="kalenderVon(detailEvent)?.nur_lesen && !termineSchreibbar(kalenderVon(detailEvent)) ? kalenderVon(detailEvent) : null"
    @close="detailEvent = null"
    @edit="editFromDetail"
    @delete="deleteEvent"
  />
  <CalendarCreateModal
    v-if="createOpen"
    :saving="isCreating"
    @save="createCalendar"
    @close="createOpen = false"
  />
  <CalendarEditModal
    v-if="editCal"
    :calendar="editCal"
    :saving="isUpdatingColor"
    :kann-abo="Boolean(kann.sync)"
    @save="updateCalendar"
    @close="editCal = null"
  />
  <CalendarImportModal
    v-if="importOpen"
    :calendars="eigene"
    :loading="isImporting"
    @import-file="importFile"
    @import-url="importUrl"
    @close="importOpen = false"
  />
</template>
