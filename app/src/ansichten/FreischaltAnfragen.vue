<script setup>
/*
 * Das ALTE Gerät bei der Freischaltung (docs/plan-zero-knowledge.md): „‚Telefon' möchte sich anmelden" -- die 6
 * Ziffern vom anderen Bildschirm eintippen, freischalten.
 *
 * Dazu die Anmeldungen anderer Apps, die dieses Gerät bestätigen darf (etwa
 * anyitem): Code vergleichen, Ja oder Nein. Welche das sind, sagt anyid; eine
 * neue App erscheint hier ohne neue Fassung.
 *
 * Steht oben in der App und in der Kachel
 * „Meine Geräte" (`eingebettet`). Gefragt wird nur, solange das Fenster
 * sichtbar ist -- eine Anfrage gilt ohnehin nur zehn Minuten.
 *
 * Nach dem Freischalten kommt die Kiste mit dem Kontoschlüssel von selbst,
 * sobald sich das neue Gerät gemeldet hat (direktpost.rs,
 * `freigeschaltete_bedienen`). Damit das nicht erst beim nächsten Blick
 * passiert, fragt diese Ansicht danach eine Weile nach dem Stand.
 */
import { ref, onMounted, onUnmounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { KeyRound, Check, X, Loader2 } from 'lucide-vue-next';
import BaseButton from '@oberflaeche/base/BaseButton.vue';
import { useToast } from '@oberflaeche/composables/useToast';
import { koppelnAbfrage, nichtBestaetigt } from '../nahAbgleich';

defineProps({ eingebettet: { type: Boolean, default: false } });
const emit = defineEmits(['freigeschaltet']);
const { t } = useI18n();
const toast = useToast();

const anfragen = ref([]);
const ziffern = ref({});
const arbeitet = ref(null);
const fehler = ref({});
let takt = null;
let nachlauf = null;

async function laden() {
    try {
        anfragen.value = await invoke('freischaltanfragen');
    } catch {
        anfragen.value = [];
    }
}

async function freischalten(a) {
    fehler.value = { ...fehler.value, [a.anfrage]: '' };
    arbeitet.value = a.anfrage;
    try {
        // Fragt vorher nach Fingerabdruck, Gesicht oder Gerätecode (K3).
        const abfrage = koppelnAbfrage(a.geraet, t);
        const ergebnis = await invoke('anfrage_freischalten', {
            anfrage: a.anfrage, ziffern: ziffern.value[a.anfrage] ?? '', abfrage,
        });
        toast.success(t('app.freischalten.erledigt', { name: a.geraet }));
        if (ergebnis === 'ohne_sperre') toast.info(t('app.bestaetigen.ohneSperre'));
        emit('freigeschaltet');
        nachlaufen();
    } catch (e) {
        fehler.value = {
            ...fehler.value,
            [a.anfrage]: nichtBestaetigt(e) ? t('app.bestaetigen.koppelnAbgebrochen') : String(e),
        };
    } finally {
        arbeitet.value = null;
        await laden();
    }
}

/*
 * Die Anmeldung einer anderen App (etwa „Mit openany anmelden“ in anyitem):
 * Der Mensch vergleicht den Code, dann sagt dieses Gerät anyid „das bin ich“.
 * Kein PAKE und keine Ziffern -- es geht kein Schlüssel weiter.
 */
async function fremdBestaetigen(a) {
    fehler.value = { ...fehler.value, [a.anfrage]: '' };
    arbeitet.value = a.anfrage;
    try {
        await invoke('fremde_anmeldung_bestaetigen', { anfrage: a.anfrage });
        toast.success(t('app.freischalten.erledigtAndere', { anwendung: a.anwendung, name: a.geraet }));
    } catch (e) {
        fehler.value = { ...fehler.value, [a.anfrage]: String(e) };
    } finally {
        arbeitet.value = null;
        await laden();
    }
}

async function ablehnen(a) {
    arbeitet.value = a.anfrage;
    try {
        await invoke('anfrage_ablehnen', { anfrage: a.anfrage });
    } catch (e) {
        toast.error(String(e));
    } finally {
        arbeitet.value = null;
        await laden();
    }
}

/*
 * Zwei Minuten lang alle fünf Sekunden auf den Schlüsselstand schauen: Dabei
 * legt die Schale die Kiste, sobald das neue Gerät im Verzeichnis steht.
 */
function nachlaufen() {
    clearInterval(nachlauf);
    let runden = 24;
    nachlauf = setInterval(async () => {
        runden -= 1;
        try { await invoke('nachrichtenschluessel_lage'); } catch { /* später */ }
        if (runden <= 0) { clearInterval(nachlauf); nachlauf = null; }
    }, 5000);
}

function taktSetzen() {
    clearInterval(takt);
    takt = document.visibilityState === 'visible' ? setInterval(laden, 15000) : null;
}

function beiSichtbarkeit() {
    taktSetzen();
    if (document.visibilityState === 'visible') laden();
}

onMounted(() => {
    laden();
    taktSetzen();
    document.addEventListener('visibilitychange', beiSichtbarkeit);
});

onUnmounted(() => {
    clearInterval(takt);
    document.removeEventListener('visibilitychange', beiSichtbarkeit);
});
</script>

<template>
  <div v-if="anfragen.length" :class="eingebettet ? 'space-y-3' : 'mb-4 karte p-4 space-y-3 border-marke'">
    <template v-for="a in anfragen" :key="a.anfrage">
    <div v-if="a.anwendung" class="space-y-2">
      <p class="text-sm font-bold text-schrift flex items-center gap-2">
        <KeyRound class="w-4 h-4 text-marke shrink-0" />
        {{ t('app.freischalten.anfrageAndere', { anwendung: a.anwendung, name: a.geraet }) }}
      </p>
      <p class="text-sm text-fliess">{{ t('app.freischalten.vergleichen') }}</p>
      <p class="font-mono text-lg tracking-widest text-schrift">{{ a.code }}</p>
      <p class="text-sm text-fliess">{{ t('app.freischalten.wennNicht') }}</p>
      <div class="flex flex-wrap items-center gap-2">
        <BaseButton type="button" groesse="klein" :disabled="arbeitet !== null" @click="fremdBestaetigen(a)">
          <Loader2 v-if="arbeitet === a.anfrage" class="w-4 h-4 animate-spin" /><Check v-else class="w-4 h-4" />
          {{ arbeitet === a.anfrage ? t('app.freischalten.laeuft') : t('app.freischalten.jaAnmelden') }}
        </BaseButton>
        <BaseButton type="button" groesse="klein" variant="secondary" :disabled="arbeitet !== null" @click="ablehnen(a)">
          <X class="w-4 h-4" /> {{ t('app.freischalten.nein') }}
        </BaseButton>
      </div>
      <p v-if="fehler[a.anfrage]" class="text-sm text-rose-600 dark:text-rose-400">{{ fehler[a.anfrage] }}</p>
    </div>
    <form v-else class="space-y-2" @submit.prevent="freischalten(a)">
      <p class="text-sm font-bold text-schrift flex items-center gap-2">
        <KeyRound class="w-4 h-4 text-marke shrink-0" />
        {{ a.art === 'schluessel' ? t('app.freischalten.anfrageSchluessel', { name: a.geraet }) : t('app.freischalten.anfrageAnmelden', { name: a.geraet }) }}
      </p>
      <p class="text-sm text-fliess">{{ t('app.freischalten.eintippen', { name: a.geraet }) }}</p>
      <p class="text-sm text-fliess">{{ t('app.bestaetigen.zugangZuAllem', { name: a.geraet }) }}</p>
      <div class="flex flex-wrap items-center gap-2">
        <input v-model="ziffern[a.anfrage]" type="text" inputmode="numeric" autocomplete="one-time-code" maxlength="7"
               placeholder="000 000" class="feld w-32 font-mono text-lg tracking-widest text-center">
        <BaseButton type="submit" groesse="klein" :disabled="arbeitet !== null">
          <Loader2 v-if="arbeitet === a.anfrage" class="w-4 h-4 animate-spin" /><Check v-else class="w-4 h-4" />
          {{ arbeitet === a.anfrage ? t('app.freischalten.laeuft') : t('app.freischalten.freischalten') }}
        </BaseButton>
        <BaseButton type="button" groesse="klein" variant="secondary" :disabled="arbeitet !== null" @click="ablehnen(a)">
          <X class="w-4 h-4" /> {{ t('app.freischalten.nein') }}
        </BaseButton>
      </div>
      <p v-if="fehler[a.anfrage]" class="text-sm text-rose-600 dark:text-rose-400">{{ fehler[a.anfrage] }}</p>
    </form>
    </template>
  </div>
</template>
