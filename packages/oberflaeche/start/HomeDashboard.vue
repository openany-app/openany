<script setup>
// Widget-Startseite: kompakte Kacheln (Kalender, Notizen, Speicher,
// Nachrichten, Adressbuch, Projekte) statt der vollen Modul-Ansichten. Welche
// Kacheln erscheinen, gibt die Anwendung über `moduleIds` vor; die Daten
// kommen gebündelt aus `getDashboard()`.
import { ref, computed, watch, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { expandRecurringEvents } from '@oberflaeche/shared/expandEvents';
import { formatTime, getLocalDateString } from '@oberflaeche/shared/date';
import { formatBytes } from '@oberflaeche/shared/format';
import { DEFAULT_CALENDAR_COLOR } from '@oberflaeche/shared/calendarColors';
import { ausgeblendetLesen } from '@oberflaeche/kalender/ausgeblendet';
import { formatDateKurz } from '@oberflaeche/shared/date';
import { passt } from '@oberflaeche/shared/textsuche';
import {
  CalendarDays, FileText, HardDrive, Orbit, ArrowRight, Loader2,
  Folder, Archive, Image as ImageIcon, Users, Mail, Contact, UserPlus, Search,
} from 'lucide-vue-next';

const { t } = useI18n();
const props = defineProps({
  // Ids der Module mit Kachel (Reihenfolge der Registry).
  moduleIds: { type: Array, required: true },
  // getDashboard() – dieselbe Antwort wie /api/dashboard. Das Programm
  // liefert sie aus seiner SQLite, und nur für die Module, die es trägt.
  // Optional getContacts() für die Treffer unter der Adressbuch-Suche.
  dataSource: { type: Object, required: true },
});
// Wohin ein Klick führt, meldet die Kachel als Ziel; die Anwendung
// übersetzt es in ihren Ort.
const emit = defineEmits(['oeffnen']);
const api = props.dataSource;

const loading = ref(true);
const error = ref('');
const data = ref(null);

const load = async () => {
  loading.value = true; error.value = '';
  try {
    data.value = (await api.getDashboard()).data;
  } catch (e) {
    error.value = t('home.dashboard.loadFailed');
  } finally { loading.value = false; }
};
onMounted(load);

// Fehlen einer Kachel die Daten (eine Quelle, die das Modul nicht trägt),
// bleibt sie weg -- statt die ganze Startseite mitzureißen.
const DATEN = { calendar: 'events', notes: 'notes', contacts: 'contacts', files: 'files', messages: 'messages', projects: 'projects' };
const show = (id) => props.moduleIds.includes(id) && data.value?.[DATEN[id]] != null;

// Kalender-Widget: die Termine von heute, Ganztägiges zuerst, dann nach
// Beginn. Serien werden aufgefaltet. Was im Kalender ausgeblendet ist, steht
// auch hier nicht.
const heute = computed(() => {
  if (!data.value) return [];
  const tag = getLocalDateString(new Date());
  const aus = ausgeblendetLesen(data.value.calendars ?? []);
  return expandRecurringEvents(data.value.events)
    .filter((e) => !aus.has(e.calendar_id))
    .filter((e) => getLocalDateString(new Date(e.start_date)) <= tag && getLocalDateString(new Date(e.end_date)) >= tag)
    .sort((a, b) => (b.is_all_day - a.is_all_day) || a.start_date.localeCompare(b.start_date));
});
// So viele Einträge je Kachel -- die Startseite ist ein Überblick.
const DREI = 3;
const calendarColor = (calendarId) =>
  data.value?.calendars.find((c) => c.id === calendarId)?.color || DEFAULT_CALENDAR_COLOR;

const eventTime = (e) => (e.is_all_day ? '' : formatTime(e.start_date));

// Ein Termin führt in den Kalender, an seinen Tag, und schlägt ihn auf.
const terminZiel = (e) => ({ path: '/calendar', query: { termin: String(e.id), tag: getLocalDateString(new Date(e.start_date)) } });

const zoneIcon = (zone) => ({ documents: Archive, galerie: ImageIcon })[zone] ?? Folder;
const zoneHash = (zone) => ({ documents: 'dokumente', galerie: 'mediathek' })[zone] ?? 'dateien';
// Eine Datei führt in ihren Ordner (ihre Akte, ihr Album) und öffnet sich dort.
const dateiZiel = (f) => ({
  path: '/files',
  hash: zoneHash(f.zone),
  query: { datei: String(f.id), ...(f.folder_id != null ? { ordner: String(f.folder_id) } : {}) },
});

// Nachrichten: Absender ist bei eingegangenen Matrix-Nachrichten kein Konto
// hier – dann steht die fremde Kennung in `peer`.
const senderName = (m) => m.sender?.name || m.peer || t('home.dashboard.unknownSender');

// Adressbuch: Die Kachel zeigt keine Kontakte, bis man tippt -- dann wie
// die Suche im Adressbuch die passenden Namen darunter. Geladen wird beim
// ersten Buchstaben, nicht mit der Startseite.
const kontaktSuche = ref('');
const alleKontakte = ref(null);
let kontakteLaden = null;
const TREFFER = 5;
const kontaktTreffer = computed(() => {
  const q = kontaktSuche.value.trim();
  if (!q || !alleKontakte.value) return [];
  return alleKontakte.value.filter((k) => passt(k.display_name, q));
});
watch(kontaktSuche, (q) => {
  if (!q.trim() || alleKontakte.value || kontakteLaden || !api.getContacts) return;
  kontakteLaden = api.getContacts()
    .then((res) => { alleKontakte.value = res.data ?? []; })
    .catch(() => { alleKontakte.value = []; });
});
const kontakteSuchen = () => {
  // Ein Formular: Die Kachel meldet das Ziel samt Suche, die Anwendung navigiert.
  emit('oeffnen', { path: '/contacts', query: { suche: kontaktSuche.value.trim() } });
};
const kontaktOeffnen = (k) => {
  emit('oeffnen', { path: '/contacts', query: { suche: kontaktSuche.value.trim(), kontakt: String(k.id) } });
};
const initialen = (name) => (name || '?').split(/\s+/).filter(Boolean).slice(0, 2).map((w) => w[0]).join('').toUpperCase();
</script>

<template>
  <div class="max-w-seite mx-auto p-[3px]">
    <div v-if="loading" class="flex justify-center py-20"><Loader2 class="w-8 h-8 text-marke animate-spin" /></div>
    <p v-else-if="error" class="py-20 text-center text-sm font-medium text-rose-500">{{ error }}</p>

    <!-- CSS-Spaltenlayout statt Zeilen-Raster: unterschiedlich hohe
         Kacheln schließen lückenlos aneinander an (Masonry-Effekt). -->
    <div v-else class="columns-1 md:columns-2 gap-px">

      <!-- Kalender: nächste Termine -->
      <section v-if="show('calendar')" class="kachel karte p-4 transition-colors mb-px break-inside-avoid">
        <div class="flex items-center justify-between mb-2">
          <h2 class="flex items-center gap-2.5 font-extrabold text-schrift">
            <span class="kachel-symbol w-9 h-9 rounded-xl bg-marke-leise text-marke flex items-center justify-center"><CalendarDays class="w-4.5 h-4.5" /></span>
            {{ t('home.dashboard.todayTitle') }}
          </h2>
          <button type="button" @click="emit('oeffnen', '/calendar')" class="flex items-center gap-1 text-xs font-bold text-marke hover:underline">{{ t('home.dashboard.showAll') }} <ArrowRight class="kachel-pfeil w-3.5 h-3.5" /></button>
        </div>
        <p v-if="!heute.length" class="py-3 text-center text-sm text-slate-400">{{ t('home.dashboard.noEventsToday') }}</p>
        <ul v-else class="kachel-liste space-y-1">
          <li v-for="e in heute" :key="e.id">
            <button type="button" @click="emit('oeffnen', terminZiel(e))"
              class="w-full text-left flex items-center gap-3 px-2 py-2 rounded-xl hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors">
              <span class="w-2 h-2 rounded-full shrink-0" :style="{ backgroundColor: calendarColor(e.calendar_id) }"></span>
              <span class="flex-1 min-w-0 text-sm font-bold text-schrift truncate">{{ e.title }}</span>
              <span class="text-xs font-semibold text-slate-400 shrink-0">{{ eventTime(e) || t('home.dashboard.allDay') }}</span>
            </button>
          </li>
        </ul>
      </section>

      <!-- Adressbuch: Suchfeld, Anzahl, neuer Kontakt -->
      <section v-if="show('contacts')" class="kachel karte p-4 transition-colors mb-px break-inside-avoid">
        <div class="flex items-center justify-between mb-2">
          <h2 class="flex items-center gap-2.5 font-extrabold text-schrift">
            <span class="kachel-symbol w-9 h-9 rounded-xl bg-marke-leise text-marke flex items-center justify-center"><Contact class="w-4.5 h-4.5" /></span>
            {{ t('home.dashboard.contactsTitle') }}
          </h2>
          <button type="button" @click="emit('oeffnen', '/contacts')" class="flex items-center gap-1 text-xs font-bold text-marke hover:underline">{{ t('home.dashboard.showAll') }} <ArrowRight class="kachel-pfeil w-3.5 h-3.5" /></button>
        </div>
        <p v-if="data.contacts.total === 0" class="py-3 text-center text-sm text-slate-400">{{ t('home.dashboard.noContacts') }}</p>
        <!-- Namen erst, wenn man tippt: darunter die Treffer, Enter führt
             mit der Suche ins Adressbuch. -->
        <form v-else role="search" class="relative" @submit.prevent="kontakteSuchen">
          <Search class="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-400 pointer-events-none" />
          <input v-model="kontaktSuche" type="search" :placeholder="t('contacts.searchPlaceholder')"
            :aria-label="t('contacts.search')"
            autocapitalize="none" autocorrect="off" spellcheck="false"
            class="w-full pl-9 pr-10 py-2 rounded-xl border border-linie bg-flaeche text-schrift text-sm" />
          <button type="submit" :aria-label="t('contacts.search')"
            class="absolute right-1.5 top-1/2 -translate-y-1/2 p-1.5 rounded-lg text-marke hover:bg-marke-leise cursor-pointer">
            <ArrowRight class="w-4 h-4" />
          </button>
        </form>
        <template v-if="kontaktSuche.trim() && alleKontakte">
          <p v-if="!kontaktTreffer.length" class="pt-3 text-center text-sm text-slate-400">{{ t('contacts.noMatch', { suche: kontaktSuche.trim() }) }}</p>
          <ul v-else class="mt-2 space-y-1">
            <li v-for="k in kontaktTreffer.slice(0, TREFFER)" :key="k.id">
              <button type="button" @click="kontaktOeffnen(k)" class="w-full text-left flex items-center gap-3 px-2 py-2 rounded-xl hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors">
                <img v-if="k.photo?.url" :src="k.photo.url" alt="" class="w-7 h-7 shrink-0 rounded-full object-cover bg-auflage" />
                <span v-else class="w-7 h-7 shrink-0 rounded-full bg-marke-leise text-marke flex items-center justify-center text-[10px] font-extrabold">{{ initialen(k.display_name) }}</span>
                <span class="flex-1 min-w-0 text-sm font-bold text-schrift truncate">{{ k.display_name }}</span>
              </button>
            </li>
            <li v-if="kontaktTreffer.length > TREFFER">
              <button type="button" @click="kontakteSuchen" class="w-full text-left px-2 py-1.5 text-xs font-bold text-marke hover:underline">{{ t('home.dashboard.moreContacts', { count: kontaktTreffer.length - TREFFER }) }}</button>
            </li>
          </ul>
        </template>
        <div class="mt-3 pt-3 border-t border-linie flex items-center justify-between text-xs font-bold text-leise">
          <span>{{ t('home.dashboard.contactsTotal', { count: data.contacts.total }, data.contacts.total) }}</span>
          <button type="button" @click="emit('oeffnen', { path: '/contacts', query: { neu: '1' } })" class="flex items-center gap-1 text-marke hover:underline"><UserPlus class="w-3.5 h-3.5" /> {{ t('home.dashboard.newContact') }}</button>
        </div>
      </section>

      <!-- Notizen: zuletzt bearbeitet -->
      <section v-if="show('notes')" class="kachel karte p-4 transition-colors mb-px break-inside-avoid">
        <div class="flex items-center justify-between mb-2">
          <h2 class="flex items-center gap-2.5 font-extrabold text-schrift">
            <span class="kachel-symbol w-9 h-9 rounded-xl bg-marke-leise text-marke flex items-center justify-center"><FileText class="w-4.5 h-4.5" /></span>
            {{ t('home.dashboard.notesTitle') }}
          </h2>
          <button type="button" @click="emit('oeffnen', '/notes')" class="flex items-center gap-1 text-xs font-bold text-marke hover:underline">{{ t('home.dashboard.showAll') }} <ArrowRight class="kachel-pfeil w-3.5 h-3.5" /></button>
        </div>
        <p v-if="data.notes.length === 0" class="py-3 text-center text-sm text-slate-400">{{ t('home.dashboard.noNotes') }}</p>
        <ul v-else class="kachel-liste space-y-1">
          <li v-for="n in data.notes.slice(0, DREI)" :key="n.id">
            <button type="button" @click="emit('oeffnen', `/notes?note=${n.id}`)" class="w-full text-left flex items-center gap-3 px-2 py-2 rounded-xl hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors">
              <FileText class="w-4 h-4 text-slate-400 shrink-0" />
              <span class="flex-1 min-w-0 text-sm font-bold text-schrift truncate">{{ n.title || t('home.dashboard.untitledNote') }}</span>
              <span class="text-xs font-semibold text-slate-400 shrink-0">{{ formatDateKurz(n.updated_at) }}</span>
            </button>
          </li>
        </ul>
      </section>

      <!-- Speicher: zuletzt geänderte Einträge -->
      <section v-if="show('files')" class="kachel karte p-4 transition-colors mb-px break-inside-avoid">
        <div class="flex items-center justify-between mb-2">
          <h2 class="flex items-center gap-2.5 font-extrabold text-schrift">
            <span class="kachel-symbol w-9 h-9 rounded-xl bg-marke-leise text-marke flex items-center justify-center"><HardDrive class="w-4.5 h-4.5" /></span>
            {{ t('home.dashboard.storageTitle') }}
          </h2>
          <button type="button" @click="emit('oeffnen', '/files')" class="flex items-center gap-1 text-xs font-bold text-marke hover:underline">{{ t('home.dashboard.showAll') }} <ArrowRight class="kachel-pfeil w-3.5 h-3.5" /></button>
        </div>
        <p v-if="data.files.length === 0" class="py-3 text-center text-sm text-slate-400">{{ t('home.dashboard.noFiles') }}</p>
        <ul v-else class="kachel-liste space-y-1">
          <li v-for="f in data.files.slice(0, DREI)" :key="f.id">
            <button type="button" @click="emit('oeffnen', dateiZiel(f))" class="w-full text-left flex items-center gap-3 px-2 py-2 rounded-xl hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors">
              <component :is="zoneIcon(f.zone)" class="w-4 h-4 text-slate-400 shrink-0" />
              <span class="flex-1 min-w-0 text-sm font-bold text-schrift truncate">{{ f.name }}</span>
              <span class="text-xs font-semibold text-slate-400 shrink-0">{{ formatBytes(f.size) }}</span>
            </button>
          </li>
        </ul>
      </section>

      <!-- Nachrichten: Posteingang mit Ungelesen-Zähler -->
      <section v-if="show('messages')" class="kachel karte p-4 transition-colors mb-px break-inside-avoid">
        <div class="flex items-center justify-between mb-2">
          <h2 class="flex items-center gap-2.5 font-extrabold text-schrift">
            <span class="kachel-symbol w-9 h-9 rounded-xl bg-marke-leise text-marke flex items-center justify-center"><Mail class="w-4.5 h-4.5" /></span>
            {{ t('home.dashboard.messagesTitle') }}
            <span v-if="data.messages.unread > 0" class="px-1.5 py-0.5 text-[10px] font-extrabold bg-rose-500 text-white rounded-full leading-none">{{ t('home.dashboard.unreadCount', { count: data.messages.unread }) }}</span>
          </h2>
          <button type="button" @click="emit('oeffnen', '/messages')" class="flex items-center gap-1 text-xs font-bold text-marke hover:underline">{{ t('home.dashboard.showAll') }} <ArrowRight class="kachel-pfeil w-3.5 h-3.5" /></button>
        </div>
        <p v-if="data.messages.latest.length === 0" class="py-3 text-center text-sm text-slate-400">{{ t('home.dashboard.noMessages') }}</p>
        <ul v-else class="kachel-liste space-y-1">
          <li v-for="m in data.messages.latest" :key="m.id">
            <button type="button" @click="emit('oeffnen', '/messages')" class="w-full text-left flex items-start gap-3 px-2 py-2 rounded-xl hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors">
              <span class="w-2 h-2 mt-1.5 rounded-full shrink-0" :class="m.read_at ? 'bg-transparent' : 'bg-rose-500'"></span>
              <span class="flex-1 min-w-0">
                <span class="flex items-center gap-2 min-w-0">
                  <span class="flex-1 min-w-0 text-sm truncate" :class="m.read_at ? 'font-bold text-fliess' : 'font-extrabold text-schrift'">{{ senderName(m) }}</span>
                  <span class="text-xs font-semibold text-slate-400 shrink-0">{{ formatDateKurz(m.created_at) }}</span>
                </span>
                <span class="block text-xs text-leise truncate">{{ m.body }}</span>
              </span>
            </button>
          </li>
        </ul>
      </section>


      <!-- Projekte: Ungelesenes + Aktivität -->
      <section v-if="show('projects')" class="kachel karte p-4 transition-colors mb-px break-inside-avoid">
        <div class="flex items-center justify-between mb-2">
          <h2 class="flex items-center gap-2.5 font-extrabold text-schrift">
            <span class="kachel-symbol w-9 h-9 rounded-xl bg-marke-leise text-marke flex items-center justify-center"><Orbit class="w-4.5 h-4.5" /></span>
            {{ t('home.dashboard.projectsTitle') }}
          </h2>
          <button type="button" @click="emit('oeffnen', '/projects')" class="flex items-center gap-1 text-xs font-bold text-marke hover:underline">{{ t('home.dashboard.showAll') }} <ArrowRight class="kachel-pfeil w-3.5 h-3.5" /></button>
        </div>
        <p v-if="data.projects.length === 0" class="py-3 text-center text-sm text-slate-400">{{ t('home.dashboard.noProjects') }}</p>
        <ul v-else class="kachel-liste space-y-1">
          <li v-for="p in data.projects.slice(0, DREI)" :key="p.id">
            <button type="button" @click="emit('oeffnen', `/projects/${p.id}`)" class="w-full text-left flex items-center gap-3 px-2 py-2 rounded-xl hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors">
              <span class="flex-1 min-w-0 text-sm font-bold text-schrift truncate">{{ p.name }}</span>
              <span v-if="p.unread_messages > 0" class="px-1.5 py-0.5 text-[10px] font-extrabold bg-rose-500 text-white rounded-full leading-none shrink-0">{{ p.unread_messages }}</span>
              <span v-if="p.members_count != null" class="flex items-center gap-1 text-xs font-semibold text-slate-400 shrink-0"><Users class="w-3.5 h-3.5" /> {{ p.members_count }}</span>
            </button>
          </li>
        </ul>
      </section>

    </div>
  </div>
</template>
