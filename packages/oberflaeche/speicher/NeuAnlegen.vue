<script setup>
/*
 * „+ NEU“ IN DER ÜBERSICHT DES SPEICHERS: einen Namen geben, auf Wunsch
 * gleich Dateien wählen. Was entsteht, folgt aus den Dateien (einordnen.js):
 * nur Medien → ein Album, nur Dokumente → eine Akte, sonst -- auch ohne
 * Dateien -- ein Ordner unter Dateien. Der Dialog sagt es, bevor man anlegt.
 *
 * Meldet `anlegen` mit `{ name, dateien, bereich }` (bereich wie die Reiter:
 * `files`, `gallery`, `documents`); anlegen tut der Aufrufer.
 */
import { ref, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { Upload, X } from 'lucide-vue-next';
import BaseModal from '../base/BaseModal.vue';
import BaseButton from '../base/BaseButton.vue';
import { bereichFuerAlle } from './einordnen';

defineProps({ laeuft: { type: Boolean, default: false } });
const emit = defineEmits(['anlegen', 'close']);
const { t } = useI18n();

const name = ref('');
const dateien = ref([]);
const feld = ref(null);

const REITER = { galerie: 'gallery', documents: 'documents', files: 'files' };
const bereich = computed(() => REITER[bereichFuerAlle(dateien.value)]);
const wird = computed(() => {
  if (!dateien.value.length) return t('app.speicherAnsicht.neu.wirdLeer');
  return t(`app.speicherAnsicht.neu.wird.${bereich.value}`);
});

function gewaehlt(event) {
  dateien.value = Array.from(event.target.files || []);
  event.target.value = null;
  // Eine einzelne Datei schlägt ihren Namen vor, ohne Endung.
  if (!name.value.trim() && dateien.value.length === 1) {
    name.value = dateien.value[0].name.replace(/\.[^.]+$/, '');
  }
}

function anlegen() {
  if (!name.value.trim()) return;
  emit('anlegen', { name: name.value.trim(), dateien: dateien.value, bereich: bereich.value });
}
</script>

<template>
  <BaseModal :title="t('app.speicherAnsicht.neu.titel')" @close="emit('close')">
    <form class="space-y-4" @submit.prevent="anlegen">
      <div>
        <label class="block text-sm font-bold text-fliess mb-1.5" for="neu-name">{{ t('app.speicherAnsicht.neu.name') }}</label>
        <input id="neu-name" v-model="name" type="text" required autofocus autocomplete="off"
               class="w-full bg-vertieft border border-linie rounded-xl px-4 py-2.5 text-sm focus:ring-2 focus:ring-marke focus:border-marke outline-none text-schrift" />
      </div>

      <div class="space-y-2">
        <BaseButton type="button" variant="secondary" @click="feld.click()">
          <Upload class="w-4 h-4" /> {{ t('app.speicherAnsicht.neu.dateienWaehlen') }}
        </BaseButton>
        <input ref="feld" type="file" multiple class="hidden" @change="gewaehlt" />
        <p v-if="dateien.length" class="flex items-center gap-2 text-sm text-fliess">
          <span>{{ t('app.speicherAnsicht.neu.gewaehlt', dateien.length) }}</span>
          <button type="button" class="p-1 text-leise hover:bg-auflage rounded-lg cursor-pointer"
                  :title="t('app.speicherAnsicht.neu.abwaehlen')" :aria-label="t('app.speicherAnsicht.neu.abwaehlen')"
                  @click="dateien = []">
            <X class="w-4 h-4" />
          </button>
        </p>
      </div>

      <p class="text-sm text-leise">{{ wird }}</p>

      <div class="pt-2 flex justify-end gap-3">
        <BaseButton type="button" variant="ghost" @click="emit('close')">{{ t('common.cancel') }}</BaseButton>
        <BaseButton type="submit" :loading="laeuft" :disabled="!name.trim()">{{ t('app.speicherAnsicht.neu.anlegen') }}</BaseButton>
      </div>
    </form>
  </BaseModal>
</template>
