<script setup>
/*
 * Die Schale des Programms — aus denselben Teilen wie die Webapp.
 *
 * KEINE ABSCHRIFT. Zeichen, Kopfzeile, Leiste, Menü-Blatt, Hell/Dunkel und
 * die Modul-Liste kommen aus `packages/oberflaeche` — denselben Dateien, die
 * die Webapp benutzt. Eine Abschrift veraltete sichtbar, ohne dass irgendetwas
 * fehlschlägt.
 *
 * DIE LEISTE TRÄGT ORTE, DAS MENÜ-BLATT TRÄGT WERKZEUGE — wie drüben.
 *
 * ═══ WO DIESES PROGRAMM ABWEICHT, UND WARUM ═══
 *
 * Kein Router: Die Schale bekommt Einträge ohne `to` und meldet `waehlen`.
 *
 * Der Puls heißt „der letzte Abgleich lief durch", nicht „der Browser ist
 * online". Drei Zustände, und der erste ist kein Fehler:
 *
 *   keine Gegenstelle  ruhig, kein Streifen  — allein arbeiten ist gewählt
 *   verbunden          Zeichen pulsiert      — der letzte Lauf lief durch
 *   eingerichtet+Fehler Streifen „offline"   — der Stand ist womöglich alt
 */
import { ref, computed, watch, onMounted, h, defineAsyncComponent, provide } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { Mail, Settings as SettingsIcon, Trash2, LifeBuoy, RefreshCw, Menu as MenuIcon } from 'lucide-vue-next';

import KopfZeile from '@oberflaeche/schale/KopfZeile.vue';
import LeisteUnten from '@oberflaeche/schale/LeisteUnten.vue';
import MenueBlatt from '@oberflaeche/schale/MenueBlatt.vue';
import MenuEintrag from '@oberflaeche/schale/MenuEintrag.vue';
import ToastHost from '@oberflaeche/base/ToastHost.vue';
import ConfirmHost from '@oberflaeche/base/ConfirmHost.vue';
import { useHelligkeit } from '@oberflaeche/composables/useHelligkeit';
import { einsetzen } from '@oberflaeche/shared/webspeicher';
import { useDesign } from '@oberflaeche/composables/useDesign';
import { useToast } from '@oberflaeche/composables/useToast';

import { ANSICHTEN, ORTE, KACHELN } from './module';
import StartAnsicht from './ansichten/StartAnsicht.vue';
import NochNicht from './ansichten/NochNicht.vue';
// Erst beim Öffnen geladen, wie die Ansichten in module.js.
const EinstellungenAnsicht = defineAsyncComponent(() => import('./ansichten/EinstellungenAnsicht.vue'));
const PapierkorbAnsicht = defineAsyncComponent(() => import('./ansichten/PapierkorbAnsicht.vue'));
const HilfeSeite = defineAsyncComponent(() => import('@oberflaeche/hilfe/HilfeSeite.vue'));
const SupportFormular = defineAsyncComponent(() => import('./ansichten/SupportFormular.vue'));
const UeberAnsicht = defineAsyncComponent(() => import('./ansichten/UeberAnsicht.vue'));
const ImpressumAbschnitt = defineAsyncComponent(() => import('./ansichten/ImpressumAbschnitt.vue'));
// Die Nummer DIESER Plattform (tauri.android.conf.json usw.) -- jede zählt
// für sich, deshalb fragt die Seite Tauri und liest keine Datei.
import { getVersion } from '@tauri-apps/api/app';
import { useMindestversion, mindestversionFragen } from './mindestversion';
import KopplungsDialog from './KopplungsDialog.vue';
import EinladungsDialog from './EinladungsDialog.vue';
import FreischaltAnfragen from './ansichten/FreischaltAnfragen.vue';
import UnbestaetigtHinweis from './ansichten/UnbestaetigtHinweis.vue';
import GeteiltBlatt from './ansichten/GeteiltBlatt.vue';
import { useNahAbgleich } from './nahAbgleich';
import SchaleStreifen from './schale/SchaleStreifen.vue';
import { useAbgleich } from './schale/abgleich';
import { useKonto } from './schale/konto';
import { useLage } from './schale/lage';
import { useUngelesen } from './schale/ungelesen';
import { useWege } from './schale/wege';
import { regelmaessig } from '@oberflaeche/shared/takt';

// Die Hilfe zeigt hier, was nur das Programm kann (`nur: 'app'` in der
// Gliederung).
const appVersion = ref('');
getVersion().then((v) => { appVersion.value = v; }).catch(() => {});
const mindestversion = useMindestversion();
// Am Ende der Hilfe: Support, verschlüsselt an die Verwalter (docs/plan-support.md).
const HilfeImProgramm = () => h(HilfeSeite, { version: appVersion.value, aktualisieren: mindestversion.value, anker: gepaeck.value?.anker ?? '' }, { ende: () => h(SupportFormular, { onUeber: () => gehZu('ueber') }), impressum: () => h(ImpressumAbschnitt) });

const { t } = useI18n();
const helligkeit = useHelligkeit(t);
// Aufrufen genügt: Der Import setzt die Design-Klasse am <html>-Element.
useDesign();

const toast = useToast();
const { lage, lageLesen } = useLage();
const nahAbgleich = useNahAbgleich();
const {
    offen, gepaeck, menueOffen, menueUmschalten, neuAufbau, neuAufbauen, vonSelbstNeuAufbauen, gehZu,
} = useWege({ abgleichen: () => abgleichenAlle() });
const {
    serverLaeuft, kannAbgleichen, laeuftAbgleich, beimOeffnenAbgleichen, hubLeiseAbgleichen, abgleichenAlle,
} = useAbgleich({ lage, lageLesen, nahAbgleich, neuAufbauen });
// Ein Abgleich für alles -- auch der Knopf in den Hubs ruft diesen.
provide('openany:abgleichen', abgleichenAlle);
provide('openany:hub-leise', hubLeiseAbgleichen);
const ungelesen = useUngelesen({ offen, nah: nahAbgleich.nah });
provide('openany:ungelesen', ungelesen);

const orte = computed(() => ORTE.map((m) => ({ id: m.id, label: t(m.label), icon: m.icon })));

// Dieselben Werkzeuge wie im Blatt der Webapp, in derselben Reihenfolge.
// Abmelden gibt es nicht, weil es kein Konto gibt, von dem man sich abmelden
// könnte.
const werkzeuge = computed(() => [
    ...(kannAbgleichen.value ? [{ id: 'sync', label: laeuftAbgleich.value ? t('app.schale.gleichtAb') : t('app.schale.abgleichen'), icon: RefreshCw, dreht: laeuftAbgleich.value }] : []),
    { id: 'messages', label: t('shell.header.messages'), icon: Mail, zaehler: ungelesen.value || null },
    { id: 'settings', label: t('shell.header.settings'), icon: SettingsIcon },
    { id: 'help', label: t('shell.footer.help'), icon: LifeBuoy },
    { id: 'trash', label: t('common.trash'), icon: Trash2 },
]);

// Am Kopf stehen Abgleich und Nachrichten für sich; was selten gebraucht
// wird, steckt hinter „⋯".
const kopfSichtbar = computed(() => werkzeuge.value.filter((w) => ['sync', 'messages'].includes(w.id)));
const kopfMenue = computed(() => werkzeuge.value.filter((w) => !['sync', 'messages'].includes(w.id)));
const kopfMenueOffen = ref(false);
function ausKopfMenue(id) {
    kopfMenueOffen.value = false;
    gehZu(id);
}

const helligkeitEintrag = computed(() => ({
    id: 'theme', label: helligkeit.name.value, icon: helligkeit.symbol.value,
}));

/** Was in der Mitte steht. */
const ansicht = computed(() => {
    if (offen.value === 'start') return { bau: StartAnsicht };
    if (offen.value === 'settings') return { bau: EinstellungenAnsicht, titel: t('shell.header.settings') };
    if (offen.value === 'trash') return { bau: PapierkorbAnsicht };
    if (offen.value === 'help') return { bau: HilfeImProgramm };
    if (offen.value === 'ueber') return { bau: UeberAnsicht };

    const eintrag = ANSICHTEN[offen.value];
    const modul = [...ORTE, ...KACHELN].find((m) => m.id === offen.value);
    const titel = offen.value === 'messages' ? t('shell.header.messages') : modul ? t(modul.label) : '';

    return eintrag ? { ...eintrag, titel } : { bau: NochNicht, titel };
});

/*
 * RANDLOS AUF DEM TELEFON: Die Arbeitsflächen bringen ihren
 * Rahmen selbst mit (ModulePage) und reichen dort bis an den Bildschirmrand.
 * Ebenso die Startseite: Ihre Kacheln bringen einen schmalen Rand selbst
 * mit (HomeDashboard). Hilfe und „Noch nicht" sind Fließtext und behalten
 * ihren Abstand.
 */
const randlos = computed(() => !['help', 'ueber'].includes(offen.value) && ansicht.value.bau !== NochNicht);

/** Steht die Verbindung? Ohne Gegenstelle ist die Frage nicht gestellt. */
const verbunden = computed(() =>
    Boolean(lage.value?.verbunden && lage.value?.gekoppelt && !lage.value?.letzter_fehler
        && lage.value?.letzter_lauf));

/** Gekoppelt, und der letzte Lauf kam nicht durch -- und es läuft auch
 *  keiner. Noch nie gelaufen (eben verbunden, eben ein Konto angelegt) ist
 *  „noch nicht", nicht „offline"; ebenso eine eingetragene Adresse ohne
 *  Kopplung, etwa während man ein Konto anlegt. */
const offline = computed(() => Boolean(lage.value?.verbunden && lage.value?.gekoppelt && lage.value?.letzter_fehler && !konto.fristen.value?.sperre)
    && !serverLaeuft.value && !lage.value?.abgleich_laeuft);

/** openany.de hat den Schlüssel abgewiesen: Dieses Gerät wurde zurückgezogen
 *  (oder ein neuerer Zugang hat es abgelöst). Es hat seine Ausweise
 *  vergessen; helfen tut nur neu koppeln, nicht warten -- deshalb ein
 *  eigener Streifen statt „offline". */
const zurueckgezogen = computed(() => Boolean(lage.value?.verbunden && lage.value?.zurueckgezogen));

const konto = useKonto({ lage, lageLesen, zurueckgezogen, gehZu });

/* Abgewiesen, weil die App zu alt ist? Dann sagt das der Streifen. */
watch(() => lage.value?.letzter_fehler, (fehler) => { if (fehler) mindestversionFragen(); });

watch(nahAbgleich.stand, vonSelbstNeuAufbauen);

/*
 * DER AUFFRISCHER hat im Hintergrund abgeglichen (Android, WorkManager),
 * während dieses Fenster offen war: Lage neu lesen; neu aufgebaut wird nur die
 * Startseite (`vonSelbstNeuAufbauen`).
 */
function aufgefrischt() {
    lageLesen();
    vonSelbstNeuAufbauen();
}

onMounted(() => {
    // Hat dieser Start das Gerät geleert oder eine Sicherung eingespielt,
    // bekommt der Webspeicher den Stand dazu (sicherungsbefehle.rs,
    // webspeicher_abholen) -- und neu laden, damit Sprache und Aussehen
    // nicht mehr das vorher Gelesene halten.
    invoke('webspeicher_abholen').then((werte) => {
        if (!werte) return;
        try { einsetzen(localStorage, werte); sessionStorage.clear(); } catch { /* gesperrt: nichts drin */ }
        location.reload();
    }).catch(() => {});
    helligkeit.anwenden();
    lageLesen();
    document.addEventListener('visibilitychange', () => {
        if (document.visibilityState === 'visible') beimOeffnenAbgleichen();
    });
    beimOeffnenAbgleichen();
    nahAbgleich.starten();
    window.addEventListener('openany-aufgefrischt', aufgefrischt);
    // Schreibtisch: Beim Start fand aktualisierung.rs eine neue Fassung.
    window.addEventListener('openany-aktualisierung', (e) => toast.info(t('app.aktualisierung.toast', { version: e.detail })));
    // Auch die Lage: Läuft ein Abgleich im Hintergrund an oder endet er, soll
    // der Streifen oben das mitbekommen.
    regelmaessig(lageLesen, 15000);
    // Nachrichten, die nur auf Netz warten, gehen bei offener App bald hinaus.
    setInterval(() => { invoke('nachrichten_nachsenden').catch(() => {}); }, 60 * 1000);
});
</script>

<template>
  <!-- Unten Platz für die Leiste, die um den Geräterand wächst — nur dort, wo
       es sie gibt (unter `md`). -->
  <div class="min-h-screen flex flex-col font-sans transition-colors duration-300 chat-bg pb-[calc(4rem+var(--rand-unten))] md:pb-0"
       :style="{ paddingTop: 'var(--rand-oben)', paddingLeft: 'var(--rand-links)', paddingRight: 'var(--rand-rechts)' }">

    <!-- Unter der Statusleiste: eine feste Fläche, damit gescrollter Inhalt
         nicht hinter Uhr und Akku durchläuft. -->
    <div class="fixed top-0 inset-x-0 z-[55] bg-flaeche transition-colors duration-300"
         :style="{ height: 'var(--rand-oben)' }"></div>

    <SchaleStreifen :lage="lage" :konto="konto" :offline="offline" :zurueckgezogen="zurueckgezogen"
                    :offen="offen" :hat-gekoppelte="Boolean(nahAbgleich.nah.value?.gepaarte?.length)" @gehzu="gehZu" />

    <KopfZeile
      :orte="orte"
      :aktiv="offen"
      :verbunden="verbunden"
      :start-label="t('shell.header.home')"
      @start="gehZu('start')"
      @waehlen="gehZu"
    >
      <template #rechts>
        <UnbestaetigtHinweis v-if="lage?.gekoppelt" @oeffnen="gehZu('settings')" />
        <button
          @click="helligkeit.weiterschalten()"
          class="pille flex items-center justify-center w-9 h-9 cursor-pointer"
          :title="t('shell.header.themeLabel', { mode: helligkeit.name.value })"
        >
          <component :is="helligkeit.symbol.value" class="w-4 h-4" />
        </button>
        <!-- Die Pille trägt nur Abgleichen und Nachrichten; das Menü mit dem
             Übrigen steht als eigener Knopf daneben. -->
        <div v-if="kopfSichtbar.length" class="pille flex items-center gap-0.5 p-0.5">
          <button
            v-for="w in kopfSichtbar"
            :key="w.id"
            @click="gehZu(w.id)"
            :title="w.label"
            class="relative flex items-center justify-center w-8 h-8 rounded-full cursor-pointer hover:bg-marke-leise"
            :class="offen === w.id ? 'ring-2 ring-marke' : ''"
          >
            <component :is="w.icon" class="w-4 h-4" :class="w.dreht ? 'animate-spin' : ''" />
            <span v-if="w.zaehler"
                  class="absolute -top-1 -right-1 min-w-[1.1rem] h-[1.1rem] px-1 flex items-center justify-center text-[10px] font-extrabold bg-rose-500 text-white rounded-full">{{ w.zaehler }}</span>
          </button>
        </div>
        <div class="relative">
          <button
            @click="kopfMenueOffen = !kopfMenueOffen"
            :title="t('shell.footer.menu')"
            :aria-label="t('shell.footer.menu')"
            class="flex items-center justify-center w-9 h-9 rounded-xl cursor-pointer text-marke hover:bg-marke-leise"
            :class="kopfMenue.some((w) => w.id === offen) ? 'ring-2 ring-marke' : ''"
          >
            <MenuIcon class="w-5 h-5" />
          </button>
          <template v-if="kopfMenueOffen">
            <div class="fixed inset-0 z-40" @click="kopfMenueOffen = false" />
            <div class="absolute right-0 top-full mt-2 z-50 min-w-[12rem] py-1 rounded-xl bg-flaeche border border-linie shadow-lg overflow-hidden">
              <MenuEintrag v-for="w in kopfMenue" :key="w.id" :eintrag="w" variante="menue" @click="ausKopfMenue(w.id)" />
            </div>
          </template>
        </div>
      </template>
    </KopfZeile>

    <!-- Die Kopfleiste der offenen Ansicht (KopfLeiste.vue): fest unter dem
         Menü, über die volle Breite. -->
    <div id="kopfleiste" class="sticky z-40" :style="{ top: 'calc(var(--rand-oben) + var(--menue-hoehe))' }" />

    <main class="flex-1 max-w-seite w-full mx-auto"
          :class="randlos ? '' : 'px-4 sm:px-6 lg:px-8 py-5'">
      <!-- Ein neues eigenes Gerät will freigeschaltet werden (Z4). In den
           Einstellungen steht dasselbe in „Meine Geräte". -->
      <FreischaltAnfragen v-if="lage?.gekoppelt && offen !== 'settings'" />
      <component
        :is="ansicht.bau"
        :key="offen + ':' + neuAufbau"
        :titel="ansicht.titel"
        :grund="ansicht.grund"
        :lage="lage"
        :kacheln="KACHELN"
        :start="gepaeck"
        @lage-geaendert="lageLesen"
        @oeffnen="gehZu"
        @start-verbraucht="gepaeck = null"
      />
    </main>

    <MenueBlatt
      v-if="menueOffen"
      :eintraege="werkzeuge"
      :helligkeit="helligkeitEintrag"
      :verbunden="verbunden"
      @schliessen="menueUmschalten"
      @marke="gehZu('start')"
      @eintrag="gehZu"
      @helligkeit="helligkeit.weiterschalten()"
    />

    <LeisteUnten
      :orte="orte"
      :aktiv="offen"
      :menue-offen="menueOffen"
      :menue-label="t('shell.footer.menu')"
      :zaehler="ungelesen"
      @menue="menueUmschalten"
      @waehlen="gehZu"
    />

    <KopplungsDialog />
    <EinladungsDialog />
    <GeteiltBlatt />
    <ToastHost />
    <ConfirmHost />
  </div>
</template>
