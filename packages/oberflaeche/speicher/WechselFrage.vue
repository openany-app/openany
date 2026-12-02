<script setup>
/*
 * Die gesammelte Frage (S5): Ordner, die schon vor diesem Schritt oben in
 * „Dateien“ lagen und nur Medien bzw. nur Dokumente enthalten. Einmal in der
 * Übersicht, mit allen auf einen Blick; jeder lässt sich einzeln oder alle
 * zusammen verschieben. Was hier bleibt, fragt nicht wieder (hierLassen.js);
 * „Später“ schließt die Frage, und jeder Ordner fragt dann selbst, wenn man
 * ihn öffnet.
 */
import { onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Images, Archive, X } from 'lucide-vue-next';
import BaseButton from '../base/BaseButton.vue';
import { useToast } from '../composables/useToast';
import { hierGelassen, hierLassen, gesammeltGefragt, gesammeltErledigt } from './hierLassen';

const props = defineProps({ quelle: { type: Object, required: true } });
const emit = defineEmits(['gewechselt']);

const { t } = useI18n();
const toast = useToast();

const liste = ref([]);
const laeuft = ref(false);

onMounted(async () => {
  if (gesammeltGefragt() || typeof props.quelle.wechselVorschlaege !== 'function') return;
  try {
    liste.value = (await props.quelle.wechselVorschlaege()).filter((v) => !hierGelassen(v.id));
  } catch { /* dann ohne Frage */ }
  if (!liste.value.length) gesammeltErledigt();
});

function fort(v) {
  liste.value = liste.value.filter((x) => x.id !== v.id);
  if (!liste.value.length) gesammeltErledigt();
}

async function verschieben(v) {
  try {
    await props.quelle.bereichWechseln(v.id);
    fort(v);
    emit('gewechselt');
  } catch (e) {
    toast.error(t('files.wechsel.fehler', { grund: String(e) }));
  }
}

async function alle() {
  laeuft.value = true;
  try {
    for (const v of [...liste.value]) await verschieben(v);
  } finally {
    laeuft.value = false;
  }
}

function lassen(v) {
  hierLassen(v.id);
  fort(v);
}

function spaeter() {
  liste.value = [];
  gesammeltErledigt();
}
</script>

<template>
  <div v-if="liste.length" class="karte kasten-randlos p-4 space-y-3">
    <div class="flex items-start gap-2">
      <div class="flex-1 min-w-0 space-y-1">
        <h3 class="text-sm font-extrabold text-schrift">{{ t('files.wechsel.gesammeltTitel') }}</h3>
        <p class="text-sm text-leise">{{ t('files.wechsel.gesammeltText') }}</p>
      </div>
      <button type="button" class="p-1.5 -m-1.5 text-leise hover:text-schrift rounded-xl cursor-pointer" :title="t('files.wechsel.spaeter')" :aria-label="t('files.wechsel.spaeter')" @click="spaeter">
        <X class="w-4 h-4" />
      </button>
    </div>
    <ul class="divide-y divide-linie">
      <li v-for="v in liste" :key="v.id" class="py-2 flex flex-wrap items-center gap-x-3 gap-y-1.5">
        <component :is="v.nach === 'galerie' ? Images : Archive" class="w-4 h-4 text-marke shrink-0" />
        <span class="flex-1 min-w-[10rem] text-sm text-fliess">
          <strong class="text-schrift">{{ v.name }}</strong> · {{ t(v.nach === 'galerie' ? 'files.wechsel.nachMedien' : 'files.wechsel.nachDokumente') }}
        </span>
        <span class="flex gap-3 shrink-0">
          <button type="button" class="text-xs font-bold text-marke hover:underline cursor-pointer" :disabled="laeuft" @click="verschieben(v)">{{ t('files.wechsel.verschieben') }}</button>
          <button type="button" class="text-xs font-bold text-leise hover:underline cursor-pointer" :disabled="laeuft" @click="lassen(v)">{{ t('files.wechsel.hierLassen') }}</button>
        </span>
      </li>
    </ul>
    <div class="flex gap-2">
      <BaseButton groesse="kopf" :disabled="laeuft" @click="alle">{{ t('files.wechsel.alleVerschieben') }}</BaseButton>
      <BaseButton groesse="kopf" variant="secondary" :disabled="laeuft" @click="spaeter">{{ t('files.wechsel.spaeter') }}</BaseButton>
    </div>
  </div>
</template>
