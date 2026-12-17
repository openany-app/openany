<script setup>
/*
 * Eine offene Kopplung in der Nähe (docs/plan-koppeln.md, K4) — über jeder
 * Seite, nicht nur in den Einstellungen.
 *
 * Zwei Seiten: Wer „Koppeln" getippt hat, zeigt die 6 Ziffern (`zeigt`);
 * das andere Gerät tippt sie ein (`tippt`). Ob sie passen, zeigt sich erst,
 * wenn das zeigende Gerät nachsieht — bis dahin „Einen Moment …".
 *
 * ALS DIALOG und nicht als Kasten in einer Liste: Ein Kasten, der mitten im
 * Tippen erscheint, schiebt den Rest nach unten. Ein Dialog verschiebt
 * nichts und legt sich über alles, was man gerade treffen wollte.
 */
import { ref, watch, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { Loader2 } from 'lucide-vue-next';
import BaseModal from '@oberflaeche/base/BaseModal.vue';
import BaseButton from '@oberflaeche/base/BaseButton.vue';
import { useNahAbgleich, koppelnAbfrage, nichtBestaetigt } from './nahAbgleich';

const { t } = useI18n();
const {
    offeneKopplung: k, koppelnGesperrt, eintippen, koppelnSchliessen, uebernommenVon, kontoVon, ohneSperre,
} = useNahAbgleich();

const ziffern = ref('');
const fehler = ref('');
const sendet = ref(false);
watch(() => k.value?.fingerabdruck, () => { ziffern.value = ''; fehler.value = ''; });

const titel = computed(() => (k.value?.rolle === 'tippt'
    ? t('app.dialog.kopplungsanfrage')
    : t('app.dialog.koppelnMit', { name: k.value?.name })));

/**
 * „Übernommen: 2 Postfächer, 1 Matrix-Konto.“ — nur, was wirklich dazukam.
 * Kam nichts dazu (oder ist der Stand noch nicht geholt), keine Zeile.
 */
// Ein Gerät ohne Konto meldet sich über das gekoppelte an (K5-6).
const konto = computed(() => (k.value ? kontoVon(k.value.fingerabdruck) : null));

const uebernommen = computed(() => {
    const u = k.value ? uebernommenVon(k.value.fingerabdruck) : null;
    if (!u) return '';
    const teile = [
        [u.postfaecher, 'app.dialog.uebernommenPostfaecher'],
        [u.matrix, 'app.dialog.uebernommenMatrix'],
        [u.kontakte, 'app.dialog.uebernommenKontakte'],
    ].filter(([n]) => n > 0).map(([n, schluessel]) => t(schluessel, n));
    return teile.length ? t('app.dialog.uebernommen', { liste: teile.join(', ') }) : '';
});

/** Ist der Dialog fertig — gekoppelt oder gescheitert? Dann nur noch Schließen. */
const ende = computed(() => ['fertig', 'falsch', 'abgelehnt', 'fremdes_konto'].includes(k.value?.schritt));

async function absenden() {
    fehler.value = '';
    sendet.value = true;
    try {
        await eintippen(k.value.fingerabdruck, ziffern.value, koppelnAbfrage(k.value.name, t));
    } catch (e) {
        if (String(e) === 'koppeln_ziffern') fehler.value = t('app.dialog.koppelnSechsZiffern');
        else if (nichtBestaetigt(e)) fehler.value = t('app.bestaetigen.koppelnAbgebrochen');
        else fehler.value = String(e);
    } finally {
        sendet.value = false;
    }
}
</script>

<template>
  <BaseModal v-if="k" :title="titel" persistent @close="koppelnSchliessen(k.fingerabdruck)">
    <div class="space-y-3 text-center">
      <!-- Ergebnis, auf beiden Seiten -->
      <template v-if="k.schritt === 'fertig'">
        <p class="text-sm text-fliess">{{ t('app.dialog.gekoppelt', { name: k.name }) }}</p>
        <p v-if="uebernommen" class="text-sm text-leise">{{ uebernommen }}</p>
        <p v-if="konto?.stand === 'laeuft'" class="text-sm text-leise flex items-center justify-center gap-2">
          <Loader2 class="w-4 h-4 animate-spin" />{{ t('app.dialog.kontoNahLaeuft') }}
        </p>
        <p v-else-if="konto?.stand === 'angemeldet'" class="text-sm text-fliess">{{ t('app.dialog.kontoNahAngemeldet', { name: konto.name }) }}</p>
        <p v-else-if="konto?.stand === 'fehler'" class="text-sm text-warnung">{{ t('app.dialog.kontoNahFehler', { fehler: konto.fehler }) }}</p>
      </template>
      <template v-else-if="k.schritt === 'falsch'">
        <p class="text-sm text-rose-600 dark:text-rose-400">
          {{ k.rolle === 'tippt' ? t('app.dialog.koppelnFalsch', { name: k.name }) : t('app.dialog.koppelnFalschHier') }}
        </p>
        <p v-if="k.rolle === 'tippt' && koppelnGesperrt" class="text-sm text-leise">{{ t('app.dialog.koppelnGesperrt') }}</p>
      </template>
      <template v-else-if="k.schritt === 'fremdes_konto'">
        <p class="text-sm text-rose-600 dark:text-rose-400">{{ t('app.dialog.koppelnFremdesKonto', { name: k.name }) }}</p>
      </template>
      <template v-else-if="k.schritt === 'abgelehnt'">
        <p class="text-sm text-fliess">{{ t('app.dialog.koppelnAbgelehnt', { name: k.name }) }}</p>
      </template>

      <!-- Dieses Gerät zeigt die Ziffern -->
      <template v-else-if="k.rolle === 'zeigt'">
        <p class="text-sm text-fliess">{{ t('app.dialog.koppelnTippeEin', { name: k.name }) }}</p>
        <p class="font-mono text-4xl tracking-[0.2em] text-marke">{{ k.ziffern }}</p>
        <p class="text-sm text-leise">{{ t('app.dialog.koppelnGilt') }}</p>
        <p class="text-sm text-fliess">{{ t('app.bestaetigen.zugangZuAllem', { name: k.name }) }}</p>
      </template>

      <!-- Dieses Gerät tippt sie ein -->
      <template v-else-if="k.schritt === 'eingetippt'">
        <p class="text-sm text-leise flex items-center justify-center gap-2">
          <Loader2 class="w-4 h-4 animate-spin" />{{ t('app.dialog.koppelnMoment') }}
        </p>
      </template>
      <form v-else class="space-y-3" @submit.prevent="absenden">
        <p class="text-sm text-fliess">{{ t('app.dialog.moechteKoppeln', { name: k.name }) }}</p>
        <p class="text-sm text-fliess">{{ t('app.bestaetigen.zugangZuAllem', { name: k.name }) }}</p>
        <input v-model="ziffern" type="text" inputmode="numeric" autocomplete="one-time-code" maxlength="7"
               placeholder="000 000" class="feld w-40 mx-auto font-mono text-2xl tracking-widest text-center"
               :aria-label="t('app.dialog.koppelnZiffern')">
        <p class="text-sm text-leise">{{ t('app.dialog.koppelnKeineZiffern', { name: k.name }) }}</p>
        <p v-if="fehler" class="text-sm text-rose-600 dark:text-rose-400">{{ fehler }}</p>
      </form>
      <!-- Keine Sperre, also nichts abgefragt (K3): Weiter geht es trotzdem. -->
      <p v-if="ohneSperre" class="text-sm text-warnung">{{ t('app.bestaetigen.ohneSperre') }}</p>
    </div>
    <template #footer>
      <template v-if="ende">
        <BaseButton @click="koppelnSchliessen(k.fingerabdruck)">{{ t('common.close') }}</BaseButton>
      </template>
      <template v-else-if="k.rolle === 'zeigt'">
        <BaseButton variant="secondary" @click="koppelnSchliessen(k.fingerabdruck)">{{ t('common.cancel') }}</BaseButton>
      </template>
      <template v-else-if="k.schritt === 'wartet'">
        <BaseButton variant="secondary" @click="koppelnSchliessen(k.fingerabdruck)">{{ t('app.dialog.ablehnen') }}</BaseButton>
        <BaseButton :disabled="sendet" @click="absenden">{{ t('app.dialog.koppeln') }}</BaseButton>
      </template>
    </template>
  </BaseModal>
</template>
