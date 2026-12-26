<template>
  <div class="karte p-6 shadow-sm space-y-4">
    <h3 class="text-lg font-extrabold text-schrift flex items-center gap-2">
      <KeyRound class="w-5 h-5 text-marke" /> {{ t('app.nachrichtenschluessel.titel') }}
      <HilfeLink ziel="settings-meineGeraete" />
    </h3>

    <p v-if="fehler" class="text-sm text-leise">{{ fehlerText }}</p>
    <p v-else-if="!lage" class="text-sm text-leise flex items-center gap-2"><Loader2 class="w-4 h-4 animate-spin" /> …</p>

    <template v-else>
      <p class="text-sm text-fliess">{{ t('app.nachrichtenschluessel.hinweis') }}</p>
      <p v-if="lage.ohne_schluesselbund" class="text-sm text-warnung flex items-start gap-2">
        <ShieldAlert class="w-4 h-4 shrink-0 mt-0.5" /> {{ t('app.nachrichtenschluessel.ohneSchluesselbund') }}
      </p>

      <div v-if="lage.stand === 'wartet'" class="rounded-xl bg-vertieft p-4 space-y-1">
        <p class="text-sm font-bold text-schrift">{{ t('app.nachrichtenschluessel.wartet') }}</p>
        <p v-if="lage.kiste_erwartet" class="text-sm text-fliess flex items-center gap-2">
          <Loader2 class="w-4 h-4 animate-spin" /> {{ t('app.freischalten.kommtGleich') }}
        </p>
        <template v-else>
          <p class="text-sm text-fliess">{{ t('app.nachrichtenschluessel.wartetHinweis') }}</p>
          <FreischaltungNeu nur-schluessel @lage-geaendert="laden" />
        </template>
      </div>
      <template v-else>
        <p class="text-sm font-bold text-marke flex items-center gap-1.5">
          <Check class="w-4 h-4" /> {{ t('app.nachrichtenschluessel.bereit') }}
        </p>
        <FreischaltAnfragen eingebettet @freigeschaltet="spaeterLaden" />
      </template>
    </template>

    <!--
      EINE LISTE (docs/plan-koppeln.md, K1): die Geräte des Kontos und die
      gepaarten in der Nähe. Ein Gerät, das beides ist, steht einmal da --
      zusammengeführt über den Fingerabdruck, den es gültig an seinen
      Eintrag im Konto gebunden hat.
    -->
    <ul v-if="zeilen.length" class="divide-y divide-linie border border-linie rounded-xl overflow-hidden">
      <li v-for="z in getrennt.oben" :key="z.schluessel" class="px-3 py-2.5 space-y-1.5">
        <div class="flex flex-wrap items-center gap-2">
          <Smartphone class="w-4 h-4 text-leise shrink-0" />
          <span class="text-sm font-semibold text-schrift flex-1 min-w-32 break-words">
            {{ z.name || t('app.nachrichtenschluessel.ohneName') }}
            <span v-if="z.dieses" class="text-leise font-normal">({{ t('app.nachrichtenschluessel.dieses') }})</span>
          </span>
          <span v-if="z.seit" class="text-xs text-leise">{{ t('app.nachrichtenschluessel.seit', { datum: datum(z.seit) }) }}</span>
          <span v-if="z.konto && stand(z.konto) !== 'freigegeben'" class="text-xs text-leise">{{ t(`app.nachrichtenschluessel.stand.${stand(z.konto)}`) }}</span>
          <!-- Vom Konto nicht gesiegelt (docs/plan-geraete-vertrauen.md). -->
          <span v-if="z.konto?.aktiv && z.konto.freigegeben && !z.konto.bestaetigt" class="text-xs text-warnung flex items-center gap-1">
            <ShieldAlert class="w-3.5 h-3.5" /> {{ t('app.nachrichtenschluessel.unbestaetigt') }}
          </span>
        </div>
        <p v-if="z.nah" class="text-xs text-leise pl-6">
          <!-- Neben Geräten im Konto: Diese Zeile ist nur die Kopplung vor Ort. -->
          <template v-if="!z.konto && lage?.geraete?.length">{{ t('app.nachrichtenschluessel.nurInDerNaehe') }} · </template>{{ !nah?.laeuft ? t('app.nah.ausHier') : z.nah.da ? t('app.nah.inDerNaehe') : t('app.nah.nichtInDerNaehe') }}<template v-if="z.nah.letzter_lauf"> · {{ t('app.nah.zuletzt', { zeit: zeitpunkt(z.nah.letzter_lauf) }) }}</template>
        </p>
        <div v-if="!z.dieses" class="flex flex-wrap items-center gap-2 pl-6">
          <BaseButton v-if="z.nah" groesse="klein" :disabled="!!nahLaeuft || !nah?.laeuft" @click="nahAbgleichen(z)">
            {{ nahLaeuft === z.nah.fingerabdruck ? t('app.allgemein.laeuft') : t('app.allgemein.jetztAbgleichen') }}
          </BaseButton>
          <!-- Freigegeben wird nur über die 6 Ziffern (oben); ablehnen geht weiter. -->
          <BaseButton v-if="z.konto?.wartet && lage?.stand === 'bereit'" groesse="klein" variant="secondary" :disabled="arbeitet" @click="ablehnen(z.konto)">
            <X class="w-4 h-4" /> {{ t('app.nachrichtenschluessel.ablehnen') }}
          </BaseButton>
          <BaseButton v-else-if="zurueckziehbar(z)" groesse="klein" variant="ghost" :disabled="arbeitet || !!nahLaeuft" @click="zurueckziehen(z)">
            {{ t('app.nachrichtenschluessel.zurueckziehen') }}
          </BaseButton>
        </div>
        <div v-if="z.nah && nahBerichte[z.nah.fingerabdruck]" class="pl-6 text-sm text-fliess">
          {{ t('app.nah.bericht', { geholt: nahBerichte[z.nah.fingerabdruck].gezogen, geschickt: nahBerichte[z.nah.fingerabdruck].geschoben }) }}<template v-if="nahBerichte[z.nah.fingerabdruck].konflikte"> · {{ t('app.nah.berichtKonflikte', { count: nahBerichte[z.nah.fingerabdruck].konflikte, name: z.name }, nahBerichte[z.nah.fingerabdruck].konflikte) }}</template>
          <p v-for="(anzahl, grund) in nahBerichte[z.nah.fingerabdruck].uebersprungen_weil ?? {}" :key="grund" class="mt-1 text-leise">
            {{ t('app.nah.uebersprungen', { grund, anzahl }) }}
          </p>
          <p v-for="f in nahBerichte[z.nah.fingerabdruck].fehler" :key="f" class="mt-1 text-rose-600 dark:text-rose-400">{{ nahFehlerText(f, t, z.name) }}</p>
        </div>
        <p v-else-if="z.nah?.letzter_fehler" class="pl-6 text-sm text-rose-600 dark:text-rose-400">{{ nahFehlerText(z.nah.letzter_fehler, t, z.name) }}</p>
      </li>
      <!-- Zurückgezogene zugeklappt am Ende (meineGeraete.js). -->
      <li v-if="getrennt.zurueckgezogen.length">
        <button
          type="button"
          class="w-full flex items-center gap-2 px-3 py-2.5 text-sm text-leise hover:text-schrift"
          :aria-expanded="zurueckgezogenOffen"
          @click="zurueckgezogenOffen = !zurueckgezogenOffen"
        >
          <ChevronRight class="w-4 h-4 shrink-0 transition-transform" :class="{ 'rotate-90': zurueckgezogenOffen }" />
          {{ t('app.nachrichtenschluessel.zurueckgezogenGruppe', { count: getrennt.zurueckgezogen.length }) }}
        </button>
        <div v-if="zurueckgezogenOffen" class="px-3 pb-2.5 pl-9 space-y-2">
          <p class="text-xs text-leise">{{ t('app.nachrichtenschluessel.zurueckgezogenErklaerung') }}</p>
          <p v-for="z in getrennt.zurueckgezogen" :key="z.schluessel" class="flex flex-wrap items-center gap-2 text-sm text-leise">
            <Smartphone class="w-4 h-4 shrink-0" />
            <span class="flex-1 min-w-32 break-words">{{ z.name || t('app.nachrichtenschluessel.ohneName') }}</span>
            <span v-if="z.seit" class="text-xs">{{ t('app.nachrichtenschluessel.seit', { datum: datum(z.seit) }) }}</span>
          </p>
        </div>
      </li>
    </ul>
    <p v-if="nahFehler" class="text-sm text-rose-600 dark:text-rose-400">{{ nahFehlerText(nahFehler, t) }}</p>

    <div class="flex flex-wrap gap-2">
      <BaseButton variant="secondary" @click="hinzufuegenOffen = !hinzufuegenOffen">
        <Plus class="w-4 h-4" /> {{ t('app.nachrichtenschluessel.hinzufuegen') }}
      </BaseButton>
      <BaseButton v-if="lage?.stand === 'bereit'" variant="secondary" :disabled="arbeitet" @click="wechseln">
        <Loader2 v-if="arbeitet" class="w-4 h-4 animate-spin" /><RefreshCw v-else class="w-4 h-4" />
        {{ t('app.nachrichtenschluessel.wechseln') }}
      </BaseButton>
    </div>
    <p v-if="hinzufuegenOffen" class="text-sm text-fliess rounded-xl bg-vertieft p-4">{{ t('app.nachrichtenschluessel.hinzufuegenHinweis') }}</p>
  </div>
</template>

<script setup>
/*
 * Die Kachel „Meine Geräte" (docs/plan-direktnachrichten-e2e.md,
 * docs/plan-zero-knowledge.md, docs/plan-koppeln.md K1).
 *
 * Konto-Modell: Ein Schlüssel für alle eigenen Geräte. Ein neues Gerät zeigt
 * 6 Ziffern, ein freigegebenes tippt sie ein (SPAKE2 -- zwei verglichene
 * Codes könnte ein lügender Server fälschen). Ein
 * verlorenes Gerät wird zurückgezogen; dabei wechselt der Schlüssel, und die
 * übrigen Geräte bekommen den neuen (direktpost.rs).
 *
 * Dazu die gepaarten Geräte in der Nähe: abgleichen und zurückziehen hier,
 * finden und paaren in der Kachel „Geräte in der Nähe".
 */
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { KeyRound, Loader2, Check, X, RefreshCw, Smartphone, ShieldAlert, Plus, ChevronRight } from 'lucide-vue-next';
import BaseButton from '@oberflaeche/base/BaseButton.vue';
import { useToast } from '@oberflaeche/composables/useToast';
import { useConfirm } from '@oberflaeche/composables/useConfirm';
import FreischaltungNeu from './FreischaltungNeu.vue';
import FreischaltAnfragen from '../ansichten/FreischaltAnfragen.vue';
import HilfeLink from '@oberflaeche/base/HilfeLink.vue';
import { useNahAbgleich, nahFehlerText } from '../nahAbgleich';
import { geraeteZusammenfuehren, zurueckgezogeneTrennen } from '@oberflaeche/shared/meineGeraete';

const { t } = useI18n();
defineEmits(['lage-geaendert']);
const toast = useToast();
const { confirmDialog } = useConfirm();

const lage = ref(null);
const fehler = ref('');
const arbeitet = ref(false);
const hinzufuegenOffen = ref(false);

const {
    nah, fehler: nahFehler, laeuft: nahLaeuft, berichte: nahBerichte,
    lesen: nahLesen, vergessen, abgleichen: mitGeraetAbgleichen,
} = useNahAbgleich();

const zeilen = computed(() => geraeteZusammenfuehren(lage.value?.geraete ?? [], nah.value?.gepaarte ?? []));
const getrennt = computed(() => zurueckgezogeneTrennen(zeilen.value));
const zurueckgezogenOffen = ref(false);

/*
 * NICHT JEDER FEHLER HEISST „NICHT VERBUNDEN“: Gleich nach dem Koppeln kann
 * ein Schritt scheitern, der beim nächsten Versuch geht. Dann den Fehler
 * nennen und nach fünf Sekunden noch einmal laden.
 */
const NICHT_VERBUNDEN = 'Not connected to openany.de.';
let nochmal = null;
const fehlerText = computed(() => (fehler.value === NICHT_VERBUNDEN
    ? t('app.nachrichtenschluessel.nichtVerbunden')
    : t('app.nachrichtenschluessel.ladeFehler', { fehler: fehler.value })));

async function laden() {
    fehler.value = '';
    clearTimeout(nochmal);
    try {
        lage.value = await invoke('nachrichtenschluessel_lage');
    } catch (e) {
        fehler.value = String(e);
        if (fehler.value !== NICHT_VERBUNDEN) nochmal = setTimeout(laden, 5000);
    }
}

// Jeder Befehl steht wörtlich als Aufruf da: Die Verdrahtungsprüfung
// (src-tauri/tests/verdrahtung.rs) findet ihn sonst nicht.
async function tun(aufruf, erfolg = null) {
    arbeitet.value = true;
    try {
        lage.value = await aufruf();
        if (erfolg) toast.success(erfolg);
        return true;
    } catch (e) {
        toast.error(String(e));
        return false;
    } finally {
        arbeitet.value = false;
    }
}

const ablehnen = (g) => tun(() => invoke('nachrichtenschluessel_ablehnen', { geraet: g.geraet }));

/** Was sich zurückziehen lässt: ein freigegebenes Gerät im Konto, oder eines nur in der Nähe. */
function zurueckziehbar(z) {
    if (z.konto) return z.konto.aktiv && z.konto.freigegeben && lage.value?.stand === 'bereit';
    return Boolean(z.nah);
}

/*
 * ZURÜCKZIEHEN IST EIN SCHRITT: fürs Konto sperren (der Schlüssel wechselt)
 * und in der Nähe vergessen. Ein Gerät nur in der Nähe wird vergessen.
 */
async function zurueckziehen(gewaehlt) {
    // Erst neu laden: Hat ein anderes Gerät es schon zurückgezogen, stünde
    // hier noch der alte Stand -- und der Tipp träfe ins Leere.
    await laden();
    const z = zeilen.value.find((x) => x.schluessel === gewaehlt.schluessel);
    if (!z || (z.konto && !z.konto.aktiv)) {
        toast.info(t('app.nachrichtenschluessel.schonZurueckgezogen', { name: gewaehlt.name }));
        return;
    }
    let frage = z.konto
        ? t('app.nachrichtenschluessel.zurueckziehenFrage', { name: z.name })
        : t('app.nachrichtenschluessel.zurueckziehenNahFrage', { name: z.name });
    // Kennt dieses Gerät seine Matrix-Sitzungen (aus dem Abgleich in der
    // Nähe), meldet es sie mit ab (docs/plan-koppeln.md, K7).
    const sitzungen = z.nah
        ? await invoke('matrix_sitzungen_von', { fingerabdruck: z.nah.fingerabdruck }).catch(() => 0)
        : 0;
    if (sitzungen) frage += ` ${t('app.nachrichtenschluessel.matrixAbmeldenZusatz')}`;
    if (!(await confirmDialog(frage, {
        title: t('app.nachrichtenschluessel.zurueckziehen'), confirmLabel: t('app.nachrichtenschluessel.zurueckziehen'),
    }))) return;
    if (z.konto) {
        const ok = await tun(() => invoke('nachrichtenschluessel_zurueckziehen', { geraet: z.konto.geraet }), t('app.nachrichtenschluessel.gewechselt'));
        if (!ok) return;
    }
    // Vor dem Vergessen: Danach wären die Sitzungen nicht mehr gemerkt.
    if (sitzungen) {
        try {
            for (const a of await invoke('matrix_sitzungen_abmelden', { fingerabdruck: z.nah.fingerabdruck })) {
                if (a.fehler) toast.error(t('app.nachrichtenschluessel.matrixNichtAbgemeldet', { name: z.name, fehler: a.fehler }));
                else toast.success(t('app.nachrichtenschluessel.matrixAbgemeldet', { name: z.name }));
            }
        } catch (e) {
            toast.error(t('app.nachrichtenschluessel.matrixNichtAbgemeldet', { name: z.name, fehler: String(e) }));
        }
    }
    if (z.nah) {
        try {
            await vergessen(z.nah.fingerabdruck);
        } catch (e) {
            nahFehler.value = String(e);
        }
    }
}

async function nahAbgleichen(z) {
    nahFehler.value = '';
    try {
        await mitGeraetAbgleichen(z.nah.fingerabdruck);
    } catch (e) {
        nahFehler.value = nahFehlerText(e, t, z.name);
    }
}

async function wechseln() {
    if (!(await confirmDialog(t('app.nachrichtenschluessel.wechselnFrage'), {
        title: t('app.nachrichtenschluessel.wechseln'), confirmLabel: t('app.nachrichtenschluessel.wechseln'),
    }))) return;
    await tun(() => invoke('nachrichtenschluessel_wechseln'), t('app.nachrichtenschluessel.gewechselt'));
}

function datum(iso) {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString([], { dateStyle: 'medium' });
}
function zeitpunkt(iso) {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? '' : d.toLocaleString([], { dateStyle: 'short', timeStyle: 'short' });
}

/*
 * Solange dieses Gerät eine Kiste erwartet (eben freigeschaltet), alle fünf
 * Sekunden nachsehen; nach dem Freischalten eines anderen ein paar Mal.
 */
let takt = null;
watch(lage, (l) => {
    clearInterval(takt);
    takt = l?.stand === 'wartet' && l?.kiste_erwartet ? setInterval(laden, 5000) : null;
});
onUnmounted(() => { clearInterval(takt); clearTimeout(nochmal); });

function spaeterLaden() {
    [5000, 15000, 30000, 60000].forEach((ms) => setTimeout(laden, ms));
}

const stand = (g) => (!g.aktiv ? 'zurueckgezogen' : g.freigegeben ? 'freigegeben' : g.wartet ? 'wartet' : 'abgelehnt');

onMounted(() => {
    laden();
    nahLesen();
});
</script>
