<script setup>
// Mehrere PDFs einer Akte zu einem zusammenführen (Mehrfachauswahl →
// „Zusammenführen“). Reihenfolge ändern, Namen vergeben, auf Wunsch die
// einzelnen in den Papierkorb. Gerechnet wird auf dem Gerät
// (pdfZusammenfuehren.js); das neue PDF landet in derselben Akte.
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { ArrowUp, ArrowDown, Loader2 } from 'lucide-vue-next';
import BaseModal from '../base/BaseModal.vue';
import BaseButton from '../base/BaseButton.vue';
import { useToast } from '../composables/useToast';
import { pdfsZusammenfuehren } from './pdfZusammenfuehren';

const props = defineProps({
  dateien: { type: Array, required: true },
  quelle: { type: Object, required: true },
  zone: { type: String, required: true },
  ordnerId: { type: [Number, String], default: null },
});
const emit = defineEmits(['close', 'fertig']);
const { t } = useI18n();
const toast = useToast();

const reihe = ref([...props.dateien]);
const ohneEndung = (name) => name.replace(/\.pdf$/i, '');
const name = ref(t('documents.zusammenfuehren.vorgabe', { name: ohneEndung(props.dateien[0]?.name ?? '') }));
const wegwerfen = ref(false);
const arbeitet = ref(false);

const schieben = (i, um) => {
  const neu = [...reihe.value];
  [neu[i], neu[i + um]] = [neu[i + um], neu[i]];
  reihe.value = neu;
};

async function los() {
  const titel = name.value.trim().replace(/[/\\?%*:|"<>]/g, '');
  if (!titel || arbeitet.value) return;
  arbeitet.value = true;
  try {
    const bytes = [];
    for (const d of reihe.value) bytes.push((await props.quelle.downloadFileContent(d.id)).data);
    let ergebnis;
    try {
      ergebnis = await pdfsZusammenfuehren(bytes);
    } catch (e) {
      if (e?.geschuetzt !== undefined) {
        toast.error(t('documents.zusammenfuehren.geschuetzt', { name: reihe.value[e.geschuetzt].name }));
        return;
      }
      throw e;
    }
    const datei = new File([ergebnis], `${titel}.pdf`, { type: 'application/pdf' });
    await props.quelle.uploadFile(props.ordnerId, datei, props.zone, {});
    if (wegwerfen.value) {
      for (const d of reihe.value) {
        try { await props.quelle.deleteFileOrFolder(d.id); } catch { /* das neue liegt schon da */ }
      }
    }
    toast.success(t('documents.zusammenfuehren.fertig', { name: datei.name }));
    emit('fertig');
  } catch (e) {
    console.error(e);
    toast.error(t('documents.zusammenfuehren.fehler'));
  } finally {
    arbeitet.value = false;
  }
}
</script>

<template>
  <BaseModal :title="t('documents.zusammenfuehren.titel')" :persistent="arbeitet" @close="!arbeitet && emit('close')">
    <form class="space-y-5" @submit.prevent="los">
      <div class="space-y-2">
        <span class="block text-sm font-bold text-fliess">{{ t('documents.zusammenfuehren.reihenfolge') }}</span>
        <ol class="rounded-xl border border-linie divide-y divide-linie">
          <li v-for="(d, i) in reihe" :key="d.id" class="flex items-center gap-3 px-3 py-2">
            <span class="w-5 text-right text-xs font-bold text-leise shrink-0">{{ i + 1 }}</span>
            <span class="flex-1 min-w-0 truncate text-sm font-semibold text-schrift">{{ d.name }}</span>
            <button type="button" :disabled="i === 0 || arbeitet" :title="t('documents.zusammenfuehren.hoch')" :aria-label="t('documents.zusammenfuehren.hoch')"
                    class="p-1.5 rounded-lg text-leise hover:bg-auflage disabled:opacity-30 cursor-pointer disabled:cursor-default" @click="schieben(i, -1)">
              <ArrowUp class="w-4 h-4" />
            </button>
            <button type="button" :disabled="i === reihe.length - 1 || arbeitet" :title="t('documents.zusammenfuehren.runter')" :aria-label="t('documents.zusammenfuehren.runter')"
                    class="p-1.5 rounded-lg text-leise hover:bg-auflage disabled:opacity-30 cursor-pointer disabled:cursor-default" @click="schieben(i, 1)">
              <ArrowDown class="w-4 h-4" />
            </button>
          </li>
        </ol>
      </div>

      <label class="block space-y-1.5">
        <span class="block text-sm font-bold text-fliess">{{ t('documents.zusammenfuehren.name') }}</span>
        <input v-model="name" type="text" required :disabled="arbeitet"
               class="w-full px-4 py-3 bg-vertieft border border-linie rounded-xl focus:ring-2 focus:ring-marke text-schrift font-medium text-sm" />
      </label>

      <label class="flex items-center gap-2 text-sm text-fliess cursor-pointer">
        <input v-model="wegwerfen" type="checkbox" :disabled="arbeitet" />
        {{ t('documents.zusammenfuehren.wegwerfen') }}
      </label>

      <div class="flex justify-end gap-2">
        <BaseButton type="button" variant="secondary" :disabled="arbeitet" @click="emit('close')">{{ t('common.cancel') }}</BaseButton>
        <BaseButton type="submit" :disabled="arbeitet || !name.trim()">
          <Loader2 v-if="arbeitet" class="w-4 h-4 animate-spin" />
          {{ arbeitet ? t('documents.zusammenfuehren.arbeitet') : t('documents.zusammenfuehren.los') }}
        </BaseButton>
      </div>
    </form>
  </BaseModal>
</template>
