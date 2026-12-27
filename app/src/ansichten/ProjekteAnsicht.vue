<script setup>
/*
 * Projekte -- mit der Projektseite aus dem gemeinsamen Paket
 * (packages/oberflaeche/projekte/ProjektSeite.vue). Ihr `api` beantwortet
 * die App aus dem lokalen Speicher (quellen/projektApi.js); was nur ohne
 * Server geht (Mitglieder vor Ort, Chat vor Ort, Freigaben vor Ort), setzt
 * sie in die Reiter ein (./projekt/).
 *
 * Server-Projekte: Mitglieder und Chat über den Server, der Chat
 * Ende-zu-Ende verschlüsselt (docs/plan-projektchat-e2e.md).
 */
import { ref, computed, watch, onMounted, onBeforeUnmount, inject, provide } from 'vue';
import { useI18n } from 'vue-i18n';
import { Orbit, ArrowDownUp, Plus, Radar, Crown, Loader2, AlertTriangle, Cloud } from 'lucide-vue-next';
import ModulePage from '@oberflaeche/base/ModulePage.vue';
import ModuleHeader from '@oberflaeche/base/ModuleHeader.vue';
import BaseButton from '@oberflaeche/base/BaseButton.vue';
import BaseModal from '@oberflaeche/base/BaseModal.vue';
import Willkommen from '@oberflaeche/base/Willkommen.vue';
import ProjektSeite from '@oberflaeche/projekte/ProjektSeite.vue';
import { useToast } from '@oberflaeche/composables/useToast';
import { useZurueckEineEbene } from '@oberflaeche/composables/useZurueckEineEbene';
import { nachDemSchliessen } from '@oberflaeche/composables/verlaufsrahmen';
import { projekteQuelle as quelle } from '../quellen/projekte';
import LokaleMitglieder from './projekt/LokaleMitglieder.vue';
import LokaleInhalte from './projekt/LokaleInhalte.vue';
import NeueSchluessel from './projekt/NeueSchluessel.vue';
import ServerInhalte from './projekt/ServerInhalte.vue';
import { useNahAbgleich } from '../nahAbgleich';

const toast = useToast();
const { t } = useI18n();
// start: { projekt } -- gleich diesen Hub öffnen (Kachel auf der Startseite).
const props = defineProps({ lage: { type: Object, default: null }, start: { type: Object, default: null } });
const emit = defineEmits(['oeffnen', 'start-verbraucht']);

const projekte = ref(null);
const offenes = ref(null); // Eintrag aus projekte_liste
// Nach einem Abgleich baut sich die Seite neu auf (frische Zähler, Listen).
const stand = ref(0);
const laeuft = ref(false);
// Lokale Projekte: bin ich (noch) Mitglied?
const binMitglied = ref(true);
const seite = ref(null);

// Kam eine Chat-Nachricht vor Ort an, zieht der Zähler am Reiter nach.
const { nah } = useNahAbgleich();
watch(() => nah.value?.chat, (jetzt, vorher) => {
  if (vorher !== undefined && jetzt !== vorher) seite.value?.zaehlerAktualisieren();
});

async function laden() {
  try {
    projekte.value = await quelle.liste();
  } catch (e) {
    projekte.value = [];
    toast.error(String(e));
  }
  if (props.start?.projekt) {
    const p = projekte.value.find((x) => x.id === props.start.projekt);
    emit('start-verbraucht');
    if (p) {
      ausDerListe.value = false;
      oeffnen(p);
    }
  }
}
onMounted(laden);

function oeffnen(p) {
  offenes.value = p;
  binMitglied.value = true;
  if (p.lokal) quelle.mitglieder(p.id).then((m) => { binMitglied.value = Boolean(m.fehler || m.bin_mitglied); }).catch(() => {});
}

async function zurueck() {
  offenes.value = null;
  await laden();
}

// Zurück führt dorthin, woher man kam: aus der Liste in die Liste, von der
// Startseite zur Startseite -- dort braucht der Hub keine eigene Ebene.
const ausDerListe = ref(true);
function ausListeOeffnen(p) {
  ausDerListe.value = true;
  oeffnen(p);
}
useZurueckEineEbene(() => (offenes.value && ausDerListe.value ? 1 : 0), zurueck);

/*
 * LOKALE PROJEKTE (docs/konzept-lokale-mitgliedschaften.md):
 * ohne Konto, nur auf diesem Gerät, mit einer unterschriebenen
 * Mitgliederliste. Eingeladen wird vor Ort.
 */
const neuOffen = ref(false);
const neuName = ref('');
const legtAn = ref(false);
/*
 * EINE ART PROJEKT (E3, docs/plan-projekte-eine-art.md): keine Wahl mehr beim
 * Anlegen. Das Projekt entsteht auf dem Gerät; ist es gekoppelt, kommt es
 * gleich auf openany.de. Ausschalten lässt es sich unter Einstellungen →
 * Abgleich.
 */
const amServer = computed(() => Boolean(props.lage?.verbunden && props.lage?.gekoppelt));
function neuBeginnen() {
  neuOffen.value = true;
}
async function anlegen() {
  legtAn.value = true;
  try {
    const { id, fehler } = await quelle.anlegen(neuName.value);
    // Angelegt ist es in jedem Fall -- nur nicht auf openany.de.
    if (fehler) toast.error(t('app.projekte.nichtAufServer', { name: neuName.value, fehler }));
    neuOffen.value = false;
    neuName.value = '';
    await laden();
    const neu = projekte.value.find((p) => p.id === id);
    // Erst ist der Dialog ganz zu, dann kommt die Ebene des Hubs.
    await nachDemSchliessen();
    if (neu) ausListeOeffnen(neu);
  } catch (e) {
    toast.error(String(e));
  } finally {
    legtAn.value = false;
  }
}

/*
 * DER OFFENE HUB GLEICHT SICH SELBST AB, leise (App.vue `hubLeiseAbgleichen`):
 * beim Öffnen, jede Minute, solange er offen und zu sehen ist, und kurz
 * nach einer eigenen Handlung darin (`openany:hub-angestossen`, etwa Teilen).
 * Danach ziehen Freigaben, Chat und Zähler nach (HUB_AUFGEFRISCHT). Lokale
 * Hubs gleichen sich vor Ort ab (nahtakt.rs).
 */
const HUB_TAKT_MS = 60 * 1000;
const HUB_AUFGEFRISCHT = 'openany:hub-aufgefrischt';
const hubLeise = inject('openany:hub-leise', null);
let takt = null;
let anstoss = null;

async function leiseAbgleichen() {
  const p = offenes.value;
  if (!p || p.lokal || !hubLeise || document.visibilityState !== 'visible') return;
  if (await hubLeise(p.id)) window.dispatchEvent(new CustomEvent(HUB_AUFGEFRISCHT, { detail: { projekt: p.id } }));
}
provide('openany:hub-angestossen', () => {
  clearTimeout(anstoss);
  anstoss = setTimeout(leiseAbgleichen, 1500);
});
watch(() => offenes.value?.id, () => {
  clearInterval(takt);
  takt = null;
  if (offenes.value && !offenes.value.lokal) {
    leiseAbgleichen();
    takt = setInterval(leiseAbgleichen, HUB_TAKT_MS);
  }
});
onBeforeUnmount(() => {
  clearInterval(takt);
  clearTimeout(anstoss);
});

// Derselbe Abgleich wie im Menü: Konto, alle Hubs, Geräte in der Nähe.
const abgleichenAlle = inject('openany:abgleichen');

async function abgleichen() {
  laeuft.value = true;
  try {
    await abgleichenAlle();
    await laden();
    if (offenes.value) {
      const noch = projekte.value.find((p) => p.id === offenes.value.id);
      if (noch) oeffnen(noch);
      else offenes.value = null;
    }
    stand.value += 1;
  } catch (e) {
    toast.error(String(e));
  } finally {
    laeuft.value = false;
  }
}
</script>

<template>
  <ProjektSeite v-if="offenes" ref="seite" :key="`${offenes.id}:${stand}`" :project-id="offenes.id"
                :ohne="offenes.lokal ? ['umbenennen'] : []" @zurueck="zurueck">
    <template #kopf>
      <button type="button" :disabled="laeuft" :title="t('app.projekte.abgleichen')" @click="abgleichen"
        class="flex items-center justify-center h-8 gap-1.5 px-2.5 py-1.5 bg-marke text-white text-sm font-bold rounded-xl transition-colors disabled:opacity-50">
        <ArrowDownUp class="w-4 h-4" :class="laeuft ? 'animate-pulse' : ''" />
      </button>
    </template>

    <template #hinweis>
      <div v-if="offenes.lokal" class="my-3 space-y-2 md:max-w-[720px]">
        <p class="text-sm text-leise flex items-start gap-2">
          <Radar class="w-4 h-4 shrink-0 mt-0.5 text-marke" />
          <span>{{ t('app.projekte.nurVorOrtHinweis') }}</span>
        </p>
        <p v-if="!binMitglied"
           class="p-3 rounded-xl border border-rose-300 dark:border-rose-800 text-sm text-rose-700 dark:text-rose-300 flex items-start gap-2">
          <AlertTriangle class="w-4 h-4 shrink-0 mt-0.5" />
          <span>{{ t('app.projekte.nichtMehrMitglied') }}</span>
        </p>
      </div>
      <NeueSchluessel v-else :projekt="offenes.id" @angenommen="leiseAbgleichen" />
    </template>

    <!-- Der Chat ist für alle Projekte derselbe (ProjectChat aus dem
         Paket, chateinheit.rs); die Mitglieder vor Ort bleiben eigen. -->

    <template v-if="offenes.lokal" #mitglieder="{ project }">
      <LokaleMitglieder :project="project" @weg="zurueck" />
    </template>

    <template #inhalte="{ project }">
      <LokaleInhalte v-if="project.lokal" :project="project" />
      <ServerInhalte v-else :project="project" @oeffnen="(...a) => emit('oeffnen', ...a)" />
    </template>
  </ProjektSeite>

  <ModulePage v-else>
    <ModuleHeader>
      <BaseButton variant="secondary" groesse="kopf" class="shrink-0" :disabled="laeuft" @click="abgleichen">
        <ArrowDownUp class="w-4 h-4" :class="laeuft ? 'animate-pulse' : ''" />
        <span>{{ t('app.projekte.abgleichen') }}</span>
      </BaseButton>
      <BaseButton variant="secondary" groesse="kopf" class="shrink-0" @click="neuBeginnen">
        <Plus class="w-4 h-4" />
        <span>{{ t('app.projekte.projekt') }}</span>
      </BaseButton>
    </ModuleHeader>

    <div v-if="projekte === null" class="py-20 flex justify-center">
      <Loader2 class="w-6 h-6 animate-spin text-leise" />
    </div>

    <!-- Noch nichts da: Das ist kein Fehler, sondern der Zustand vor dem
         ersten Abgleich. -->
    <Willkommen v-else-if="!projekte.length" kasten :icon="Orbit" text="hubs" ziel="projects-grundlagen">
      <p class="text-sm text-leise max-w-md">{{ t('app.projekte.keineHinweis') }}</p>
    </Willkommen>

    <div v-else class="hubs grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
      <button
        v-for="p in projekte" :key="p.id" type="button"
        class="hub text-left karte shadow-sm p-6 space-y-3 hover:border-marke hover:shadow-md transition-all cursor-pointer"
        @click="ausListeOeffnen(p)"
      >
        <!-- Online: liegt (auch) auf openany.de. Ohne das Zeichen gleicht er nur vor Ort ab. -->
        <div class="hub-kopf flex items-center gap-2">
          <h3 class="flex-1 min-w-0 font-extrabold text-lg text-schrift truncate">{{ p.name }}</h3>
          <span v-if="!p.lokal" :title="t('app.projekte.ortServer')"
            class="hub-schild shrink-0 inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-extrabold uppercase tracking-wider bg-marke/10 text-marke"
          ><Cloud class="w-3 h-3" /> {{ t('app.projekte.online') }}</span>
          <span v-if="p.rolle === 'owner'"
            class="hub-schild shrink-0 inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-extrabold uppercase tracking-wider bg-amber-100 text-amber-700 dark:bg-amber-900/30 dark:text-amber-400"
          ><Crown class="w-3 h-3" /> {{ t('app.projekte.eigentuemer') }}</span>
        </div>
      </button>
    </div>

    <!-- Ein Projekt anlegen -->
    <BaseModal v-if="neuOffen" :title="t('app.projekte.neuTitel')" @close="neuOffen = false">
      <form class="space-y-3" @submit.prevent="anlegen">
        <label class="block">
          <span class="block text-xs font-bold text-leise mb-1">{{ t('app.projekte.name') }}</span>
          <input v-model="neuName" class="feld" :placeholder="t('app.projekte.namePlatzhalter')" autocorrect="off" required>
        </label>
        <p class="text-sm text-leise flex items-start gap-2">
          <Cloud v-if="amServer" class="w-4 h-4 shrink-0 mt-0.5 text-marke" />
          <span>{{ amServer ? t('app.projekte.neuHinweisServer') : t('app.projekte.neuHinweis') }}</span>
        </p>
        <div class="flex justify-end gap-2">
          <BaseButton variant="secondary" type="button" @click="neuOffen = false">{{ t('common.cancel') }}</BaseButton>
          <BaseButton type="submit" :disabled="legtAn || !neuName.trim()">{{ t('app.projekte.anlegen') }}</BaseButton>
        </div>
      </form>
    </BaseModal>
  </ModulePage>
</template>
