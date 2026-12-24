<script setup>
/*
 * Die Kachel „Geräte in der Nähe" — finden und paaren im selben WLAN oder
 * Hotspot, ganz ohne Server. Dazu der Name dieses Geräts und der eigene Name,
 * unter dem man vor Ort eingeladen wird. Die gepaarten Geräte stehen in
 * „Meine Geräte" (docs/plan-koppeln.md, K1).
 */
import { ref, computed, watch, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { Radar } from 'lucide-vue-next';
import { useNahAbgleich, nahFehlerText, koppelnAbfrage } from '../nahAbgleich';
import HilfeLink from '@oberflaeche/base/HilfeLink.vue';

const props = defineProps({ lage: { type: Object, default: null } });
const emit = defineEmits(['lage-geaendert']);
const { t } = useI18n();

const form = ref({ geraetename: '' });
const fehler = ref('');

/*
 * Geraete in der Naehe (APK 0.1): Wer ist im selben WLAN oder Hotspot?
 * Finden, paaren, abgleichen — ohne Server. Der Zustand gehört der Schale
 * (`nahAbgleich.js`); der Paarungsdialog steht dort auch, damit eine Anfrage
 * auf jeder Seite erscheint.
 */
const {
    nah, fehler: nahFehler, lesen: nahLesen, suchen: nahSuchen, koppeln, koppelnFehler, offenMit,
} = useNahAbgleich();

/** Scheitert schon die Anfrage, sagt das die Kennung aus `koppeln::grund`. */
const KOPPELN_FEHLER = {
    koppeln_gesperrt: 'app.dialog.koppelnDruebenGesperrt',
    koppeln_aelter: 'app.dialog.koppelnAelter',
    'grund:nicht_bestaetigt': 'app.bestaetigen.koppelnAbgebrochen',
};
const koppelnFehlerText = computed(() => {
    const f = koppelnFehler.value;
    if (!f) return '';
    return KOPPELN_FEHLER[f.grund] ? t(KOPPELN_FEHLER[f.grund], { name: f.name }) : f.grund;
});

/*
 * DU ALS PERSON (lokale Mitgliedschaften). Hinter
 * jedem Gerät steht eine Person; eigene, gepaarte Geräte sind dieselbe. Wer
 * dich später vor Ort in ein Projekt einlädt, lädt die Person ein -- dann
 * sind alle deine Geräte dabei. Der Name gilt für alle, sobald sie sich
 * abgleichen.
 */
/*
 * ANFRAGEN VON UNBEKANNTEN: Vorgabe aus. Dann kommt von
 * Geräten, deren Person hier weder bekannt noch per 6 Ziffern bestätigt ist,
 * nichts an. An: höchstens drei Nachrichten zu je 500 Zeichen, im
 * Anfragen-Ordner der Nachrichten (direktbefehle.rs).
 */
const anfragenErlaubt = ref(false);
async function anfragenLesen() {
    try { anfragenErlaubt.value = Boolean((await invoke('nah_anfragen')).erlaubt); } catch { /* bleibt aus */ }
}
// Ein gekoppeltes Gerät kann die Einstellung mitgebracht haben
// (geheimnisse.rs); dann wächst der Zähler `direkt`.
watch(() => nah.value?.direkt, (jetzt, vorher) => {
    if (vorher !== undefined && jetzt !== vorher) anfragenLesen();
});
async function anfragenSetzen(e) {
    const an = Boolean(e.target.checked);
    try {
        await invoke('nah_anfragen_erlauben', { an });
        anfragenErlaubt.value = an;
    } catch (err) {
        nahFehler.value = String(err);
        e.target.checked = anfragenErlaubt.value;
    }
}

const personenname = ref('');
let personennameBearbeitet = false;
watch(() => nah.value?.person?.name, (name) => {
    if (!personennameBearbeitet) personenname.value = name ?? '';
}, { immediate: true });
async function personennameSpeichern() {
    nahFehler.value = '';
    try {
        await invoke('nah_person_name', { name: personenname.value });
        personennameBearbeitet = false;
        await nahLesen();
    } catch (e) {
        nahFehler.value = String(e);
    }
}

/** Den Namen dieses Geräts speichern (Abschnitt „Geräte in der Nähe"). */
async function speichern() {
    fehler.value = '';

    try {
        await invoke('einstellungen_speichern', { geraetename: form.value.geraetename });
        emit('lage-geaendert');
    } catch (e) {
        fehler.value = String(e);
    }
}

function ausLage() {
    if (props.lage) form.value = { geraetename: props.lage.geraetename };
}

onMounted(() => {
    ausLage();
    nahLesen();
    anfragenLesen();
});
</script>

<template>
  <div class="karte p-6 shadow-sm space-y-4 lg:col-span-2">
    <h3 class="text-lg font-extrabold text-schrift flex items-center gap-2">
      <Radar class="w-5 h-5 text-marke" /> {{ t('app.nah.titel') }}
      <HilfeLink ziel="settings-geraeteNah" />
    </h3>
    <p class="text-sm text-leise">{{ t('app.nah.hinweis') }}</p>
    <label class="flex items-start gap-3 text-sm text-fliess md:max-w-[460px]">
      <input type="checkbox" class="mt-0.5" :checked="anfragenErlaubt" @change="anfragenSetzen">
      <span>
        <span class="font-bold">{{ t('app.nah.anfragenErlauben') }}</span> — {{ t('app.nah.anfragenHinweis') }}
      </span>
    </label>
    <!-- Der Name gilt auch ohne Server, und hier sieht man ihn gleich in der
         Liste der anderen. Ein neuer Name gilt sofort, ohne Neustart. -->
    <label class="block md:max-w-[460px]">
      <span class="block text-xs font-bold text-leise mb-1">{{ t('app.nah.geraetename') }}</span>
      <span class="flex items-center gap-2">
        <input v-model="form.geraetename" class="feld" :placeholder="lage?.geraetename_vorgabe || t('app.nah.geraetenamePlatzhalter')" autocorrect="off">
        <button class="knopf-wichtig shrink-0" @click="speichern">{{ t('common.save') }}</button>
      </span>
    </label>
    <p v-if="nah?.fingerabdruck" class="text-xs text-leise">
      {{ t('app.nah.fingerabdruck') }} <span class="font-mono">{{ nah.fingerabdruck }}</span>
    </p>

    <template v-if="nah?.person">
      <label class="block md:max-w-[460px] mt-2">
        <span class="block text-xs font-bold text-leise mb-1">{{ t('app.nah.deinName') }}</span>
        <span class="flex items-center gap-2">
          <input v-model="personenname" class="feld" :placeholder="t('app.nah.deinNamePlatzhalter')" autocorrect="off"
                 @input="personennameBearbeitet = true">
          <button class="knopf-wichtig shrink-0" @click="personennameSpeichern">{{ t('common.save') }}</button>
        </span>
      </label>
      <p class="text-xs text-leise">{{ t('app.nah.deinNameHinweis') }}</p>
      <p class="text-xs text-leise">
        {{ t('app.nah.deineGeraete') }} <span class="font-bold text-fliess">{{ nah.person.geraete.map((g) => g.name || '?').join(' · ') }}</span>
        · {{ t('app.nah.personenId') }} <span class="font-mono">{{ nah.person.personen_id }}</span>
      </p>
    </template>
    <p v-if="nah?.fehler" class="text-sm text-rose-600 dark:text-rose-400">{{ nah.fehler === 'grund:port_belegt' ? nahFehlerText(nah.fehler, t) : t('app.nah.ausMit', { fehler: nah.fehler }) }}</p>
    <p v-else-if="nah && !nah.laeuft" class="text-sm text-leise">{{ t('app.nah.startet') }}</p>
    <p v-if="nahFehler" class="text-sm text-rose-600 dark:text-rose-400">{{ nahFehler }}</p>

    <ul v-if="nah?.geraete?.length" class="karte divide-y divide-linie">
      <li v-for="g in nah.geraete" :key="g.fingerabdruck" class="px-4 py-3 flex items-center gap-3">
        <span class="w-2 h-2 rounded-full shrink-0" :class="g.openany ? 'bg-marke' : 'bg-slate-400'"></span>
        <span class="min-w-0 flex-1">
          <span class="block font-bold text-schrift truncate">{{ g.name }}</span>
          <span class="block text-xs text-leise truncate">
            {{ g.openany ? 'openany' : (g.modell || 'LocalSend') }} · {{ g.adresse }} · <span class="font-mono">{{ g.fingerabdruck.slice(0, 12) }}</span>
          </span>
        </span>
        <!-- Zurückgezogen: Die anderen haben die Kopplung vergessen, auch wenn
             sie hier noch steht. Dann muss sich neu koppeln lassen. -->
        <span v-if="g.gepaart && !lage?.zurueckgezogen" class="text-xs font-bold text-marke shrink-0">{{ t('app.nah.gepaart') }}</span>
        <button v-else-if="g.openany && !offenMit(g.fingerabdruck)" class="knopf shrink-0" @click="koppeln(g.fingerabdruck, g.name, koppelnAbfrage(g.name, t))">{{ t('app.nah.koppeln') }}</button>
      </li>
    </ul>
    <p v-else-if="nah?.laeuft" class="text-sm text-leise">{{ t('app.nah.niemand') }}</p>
    <p v-if="koppelnFehlerText" class="text-sm text-rose-600 dark:text-rose-400">{{ koppelnFehlerText }}</p>
    <div class="flex items-center gap-2">
      <button class="knopf" :disabled="!nah?.laeuft" @click="nahSuchen">{{ t('app.nah.suchen') }}</button>
    </div>

    <p v-if="fehler" class="text-sm text-rose-600 dark:text-rose-400">{{ fehler }}</p>
  </div>
</template>
