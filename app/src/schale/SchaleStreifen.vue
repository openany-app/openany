<script setup>
/*
 * Die Streifen über dem Kopf: was gerade nicht geht (offline, gesperrt, kein
 * Platz) oder am Konto ansteht -- und die Dialoge, die sie öffnen.
 */
import { AlertTriangle, CloudOff } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
import BaseModal from '@oberflaeche/base/BaseModal.vue';
import UnbestaetigtHinweis from '../ansichten/UnbestaetigtHinweis.vue';
import KontoEntscheidung from '../einstellungen/KontoEntscheidung.vue';
import Nutzungsbedingungen from '../einstellungen/Nutzungsbedingungen.vue';
import { useMindestversion } from '../mindestversion';

const props = defineProps({
    lage: { type: Object, default: null },
    /** Aus `useKonto` (konto.js). */
    konto: { type: Object, required: true },
    offline: Boolean,
    zurueckgezogen: Boolean,
    /** Die offene Ansicht. */
    offen: { type: String, required: true },
    /** Ist ein eigenes Gerät in der Nähe gekoppelt? */
    hatGekoppelte: Boolean,
});
defineEmits(['gehzu']);

const { t } = useI18n();
const mindestversion = useMindestversion();
const {
    fristen, agbOffen, zugestimmt, datum, kontoBehalten,
    sicherungFaellig, sicherungSpaeter, zurSicherung,
    sperreOffen, abschied, abschiedVerstanden,
} = props.konto;
</script>

<template>
  <!-- Offline: nur dann. Der Streifen ist eine Auskunft, kein Dauerzustand. -->
  <!-- Ein Tipp führt zum Grund (Einstellungen → Abgleich, K6-6). -->
  <button v-if="offline" type="button" class="sticky z-50 w-full" :style="{ top: 'var(--rand-oben)' }" @click="$emit('gehzu', 'settings')">
    <span class="flex items-center justify-center gap-2 px-4 py-2 bg-flaeche text-marke text-sm font-bold">
      <CloudOff class="w-4 h-4 shrink-0" />
      <span>{{ mindestversion ? `${t('help.aktualisierenTitel', { version: mindestversion })} ${t('help.aktualisieren')}` : t('app.schale.offline') }}</span>
    </span>
  </button>
  <button v-else-if="zurueckgezogen" type="button" class="sticky z-50 w-full" :style="{ top: 'var(--rand-oben)' }" @click="$emit('gehzu', 'settings')">
    <span class="flex items-center justify-center gap-2 px-4 py-2 bg-flaeche text-marke text-sm font-bold">
      <CloudOff class="w-4 h-4 shrink-0" />
      <span>{{ t('app.schale.zurueckgezogen') }}</span>
    </span>
  </button>

  <!-- Nicht bestätigte Geräte, schmal: Hier gibt es keinen Kopf. Breit
       steht dasselbe als Schild im Kopf. -->
  <div v-if="lage?.gekoppelt" class="md:hidden sticky z-50" :style="{ top: 'var(--rand-oben)' }">
    <UnbestaetigtHinweis art="streifen" @oeffnen="$emit('gehzu', 'settings')" />
  </div>

  <!-- Bleibt stehen, bis wieder Platz ist. Vor der ersten Bestätigung gibt
       es noch keinen Speicher -- dafür steht der Streifen darunter. -->
  <button v-if="lage?.kontingent_voll && !fristen?.erste_offen" type="button" class="sticky z-50 w-full flex items-center justify-center gap-2 px-4 py-3 bg-rose-600 text-white text-sm font-bold text-left"
          :style="{ top: 'var(--rand-oben)' }" @click="$emit('gehzu', 'settings')">
    <AlertTriangle class="w-5 h-5 shrink-0" />
    <span>{{ t('app.abgleich.kontingentVoll') }}</span>
  </button>

  <!-- Von der Verwaltung gesperrt: steht vor allem anderen. -->
  <button v-if="fristen?.sperre" type="button"
          class="sticky z-50 w-full flex flex-wrap items-center justify-center gap-2 px-4 py-3 bg-rose-600 text-white text-sm font-bold"
          :style="{ top: 'var(--rand-oben)' }" @click="sperreOffen = true">
    <AlertTriangle class="w-5 h-5 shrink-0" />
    <span>{{ t('app.entscheidung.gesperrtStreifen') }}</span>
    <span class="underline">{{ t('app.entscheidung.grundAnsehen') }}</span>
  </button>
  <BaseModal v-if="sperreOffen && fristen?.sperre" :title="t('app.entscheidung.gesperrtTitel')" @close="sperreOffen = false">
    <KontoEntscheidung art="sperre" :daten="fristen.sperre" @verstanden="sperreOffen = false" />
  </BaseModal>
  <BaseModal v-if="abschied" :title="t('app.entscheidung.geloeschtTitel')" @close="abschiedVerstanden">
    <KontoEntscheidung art="abschied" :daten="abschied" @verstanden="abschiedVerstanden" />
  </BaseModal>

  <!--
    Fristen am Konto. Ein Streifen, bis bestätigt ist (A3/A4): erst die
    Nutzungsbedingungen, dann die zweite Bestätigung, dann die Warnung.
  -->
  <div v-if="!fristen?.sperre && (fristen?.erste_offen || (fristen?.zweite_offen && fristen?.zweite_frist) || fristen?.warnung)"
       class="sticky z-50 w-full flex flex-wrap items-center justify-center gap-2 px-4 py-3 bg-amber-500 text-white text-sm font-bold"
       :style="{ top: 'var(--rand-oben)' }">
    <AlertTriangle class="w-5 h-5 shrink-0" />
    <template v-if="fristen.erste_offen">
      <span>{{ t('app.konto.ersteOffen') }}</span>
      <button type="button" class="underline" @click="agbOffen = true">{{ t('app.konto.ansehen') }}</button>
    </template>
    <template v-else-if="fristen.warnung">
      <span>{{ t('app.konto.warnung', { datum: datum(fristen.loeschung_am) }) }}</span>
      <button type="button" class="underline" @click="kontoBehalten('aktiv')">{{ t('app.konto.behalten') }}</button>
    </template>
    <template v-else>
      <span>{{ t('app.konto.zweiteOffen', { datum: datum(fristen.zweite_frist) }) }}</span>
      <button type="button" class="underline" @click="kontoBehalten('zweite')">{{ t('app.konto.behalten') }}</button>
    </template>
  </div>
  <!-- Ein in der Nähe gekoppeltes Gerät hat alles, auch die Zugänge: Es
       ist ein Weg zurück, das Banner entfällt (docs/plan-koppeln.md, K8). -->
  <div v-else-if="sicherungFaellig && !sicherungSpaeter && offen !== 'settings' && !hatGekoppelte"
       class="sticky z-50 w-full flex flex-wrap items-center justify-center gap-2 px-4 py-3 bg-flaeche text-schrift text-sm font-bold border-b border-linie"
       :style="{ top: 'var(--rand-oben)' }">
    <span>{{ t('app.konto.sicherungFaellig') }}</span>
    <button type="button" class="underline" @click="zurSicherung">{{ t('app.kontoAnlegen.sicherungKnopf') }}</button>
    <button type="button" class="text-leise underline" @click="sicherungSpaeter = true">{{ t('app.kontoAnlegen.spaeter') }}</button>
  </div>
  <BaseModal v-if="agbOffen" :title="t('app.kontoAnlegen.agbTitel')" size="lg" @close="agbOffen = false">
    <Nutzungsbedingungen @zugestimmt="zugestimmt" />
  </BaseModal>
</template>
