<script setup>
/*
 * Die PGP-Schlüssel eines Kontakts, je E-Mail-Adresse (docs/plan-pgp-am-kontakt.md).
 *
 * Sie liegen am Kontakt und reisen mit dem Adressbuch Ende-zu-Ende
 * verschlüsselt auf alle eigenen Geräte. Von selbst kommen sie aus Mails, die
 * sie mitschicken (Autocrypt), und vom Mailanbieter (WKD); hier sucht man
 * sie oder liest sie aus einer Datei ein. keys.openpgp.org nur nach
 * Rückfrage: Der Server erführe, nach wem gefragt wird.
 *
 * Ein anderer Schlüssel ersetzt den bisherigen nie still. Er steht als
 * Hinweis da, bis man ihn übernimmt oder verwirft.
 */
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { KeyRound, ShieldCheck, AlertTriangle, Search, Upload, Loader2 } from 'lucide-vue-next';
import { useToast } from '@oberflaeche/composables/useToast';
import { useConfirm } from '@oberflaeche/composables/useConfirm';
import { fingerabdruckLesbar } from '@oberflaeche/shared/fingerabdruck';
import HilfeLink from '@oberflaeche/base/HilfeLink.vue';

const props = defineProps({
  kontakt: { type: Object, required: true },
  api: { type: Object, required: true },
});
const emit = defineEmits(['geaendert']);

const { t } = useI18n();
const toast = useToast();
const { confirmDialog, confirmDelete } = useConfirm();

const adressen = computed(() => (props.kontakt.channels ?? []).filter((w) => w.kind === 'email' && w.value?.trim()));
const QUELLEN = ['autocrypt', 'wkd', 'keyserver', 'datei'];
const quelleText = (q) => (QUELLEN.includes(q) ? t(`contacts.pgp.quelle.${q}`) : '');

const arbeitet = ref(null); // Adresse, an der gerade gesucht wird

async function tun(weg) {
  try {
    await weg();
    emit('geaendert');
  } catch (e) {
    toast.error(String(e));
  }
}

async function suchen(adresse, schluesselserver) {
  if (schluesselserver && !(await confirmDialog(t('contacts.pgp.keyserverFrage')))) return;
  arbeitet.value = adresse;
  try {
    const gefunden = await props.api.pgpSuchen(adresse, schluesselserver);
    if (gefunden) {
      toast.success(t('contacts.pgp.gefunden', { adresse }));
      emit('geaendert');
    } else {
      toast.error(t(schluesselserver ? 'contacts.pgp.nirgends' : 'contacts.pgp.nichtBeimAnbieter', { adresse }));
    }
  } catch (e) {
    toast.error(String(e));
  } finally {
    arbeitet.value = null;
  }
}

async function datei(adresse, ereignis) {
  const f = ereignis.target.files?.[0];
  ereignis.target.value = '';
  if (!f) return;
  await tun(async () => {
    await props.api.pgpDatei(await f.text(), adresse);
    toast.success(t('contacts.pgp.eingelesen'));
  });
}

async function entfernen(adresse) {
  if (!(await confirmDelete(t('contacts.pgp.entfernenFrage', { adresse })))) return;
  await tun(() => props.api.pgpHandeln(adresse, 'entfernen'));
}

const knopf = 'text-xs font-bold text-marke hover:underline cursor-pointer';
</script>

<template>
  <div v-if="adressen.length" class="pt-2 mt-2 border-t border-linie space-y-2">
    <div class="flex items-center">
      <p class="text-[11px] font-extrabold uppercase tracking-wider text-leise">{{ t('contacts.pgp.abschnitt') }}</p>
      <HilfeLink ziel="contacts-schluessel" />
    </div>
    <div v-for="weg in adressen" :key="weg.value" class="space-y-1 min-w-0">
      <div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-sm min-w-0">
        <component :is="weg.pgp?.checked ? ShieldCheck : KeyRound" class="w-4 h-4 shrink-0"
          :class="weg.pgp?.checked ? 'text-marke' : weg.pgp ? 'text-fliess' : 'text-slate-400'" />
        <span class="text-fliess truncate">{{ weg.value }}</span>
        <template v-if="weg.pgp">
          <span class="text-xs text-leise shrink-0">
            {{ weg.pgp.checked ? t('contacts.pgp.bestaetigt') : t('contacts.pgp.unbestaetigt') }}<template v-if="quelleText(weg.pgp.source)"> · {{ quelleText(weg.pgp.source) }}</template>
          </span>
        </template>
        <span v-else class="text-xs text-leise shrink-0">{{ t('contacts.pgp.ohne') }}</span>
      </div>

      <div class="pl-6 space-y-1">
        <template v-if="weg.pgp">
          <p class="font-mono text-xs text-fliess break-all">{{ fingerabdruckLesbar(weg.pgp.fingerprint) }}</p>
          <p v-if="!weg.pgp.checked" class="text-xs text-leise">{{ t('contacts.pgp.vergleichenHinweis') }}</p>
          <div class="flex flex-wrap gap-x-3 gap-y-1">
            <button v-if="!weg.pgp.checked" type="button" :class="knopf" @click="tun(() => api.pgpHandeln(weg.value, 'bestaetigen'))">{{ t('contacts.pgp.bestaetigen') }}</button>
            <button v-else type="button" :class="knopf" @click="tun(() => api.pgpHandeln(weg.value, 'aufheben'))">{{ t('contacts.pgp.aufheben') }}</button>
            <button type="button" class="text-xs font-bold text-rose-600 dark:text-rose-400 hover:underline cursor-pointer" @click="entfernen(weg.value)">{{ t('contacts.pgp.entfernen') }}</button>
          </div>
          <div v-if="weg.pgp.new" class="mt-1 p-2 rounded-xl border border-amber-300 dark:border-amber-800 text-xs text-amber-800 dark:text-amber-300 space-y-1">
            <p class="flex items-start gap-1.5">
              <AlertTriangle class="w-4 h-4 shrink-0" />
              <span class="min-w-0 break-words">{{ t('contacts.pgp.neu', { fingerabdruck: fingerabdruckLesbar(weg.pgp.new.fingerprint) }) }}</span>
            </p>
            <div class="flex gap-3 pl-5">
              <button type="button" :class="knopf" @click="tun(() => api.pgpHandeln(weg.value, 'uebernehmen'))">{{ t('contacts.pgp.uebernehmen') }}</button>
              <button type="button" :class="knopf" @click="tun(() => api.pgpHandeln(weg.value, 'verwerfen'))">{{ t('contacts.pgp.verwerfen') }}</button>
            </div>
          </div>
        </template>
        <div v-else class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <button type="button" :class="knopf" class="flex items-center gap-1" :disabled="arbeitet === weg.value" @click="suchen(weg.value, false)">
            <Loader2 v-if="arbeitet === weg.value" class="w-3.5 h-3.5 animate-spin" /><Search v-else class="w-3.5 h-3.5" /> {{ t('contacts.pgp.suchen') }}
          </button>
          <button type="button" :class="knopf" :disabled="arbeitet === weg.value" @click="suchen(weg.value, true)">{{ t('contacts.pgp.keyserver') }}</button>
          <label :class="knopf" class="flex items-center gap-1">
            <Upload class="w-3.5 h-3.5" /> {{ t('contacts.pgp.ausDatei') }}
            <input type="file" accept=".asc,.gpg,.key,.pgp,text/plain,application/pgp-keys" class="hidden" @change="datei(weg.value, $event)" />
          </label>
        </div>
      </div>
    </div>
  </div>
</template>
