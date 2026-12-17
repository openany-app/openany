<template>
  <!-- Konto löschen: abgesetzt, erst auf Knopfdruck offen. -->
  <div class="mt-6 pt-4 border-t border-linie space-y-2">
    <button v-if="!offen" class="text-sm text-rose-600 dark:text-rose-400 underline" @click="offen = true">
      {{ t('settings.konto.loeschen') }}
    </button>
    <form v-else class="rounded-xl border border-rose-300 dark:border-rose-800 p-4 space-y-2" @submit.prevent="loeschen">
      <p class="text-sm font-bold text-schrift">{{ t('settings.konto.loeschen') }}</p>
      <p class="text-sm text-fliess">{{ t('settings.konto.hinweis') }}</p>
      <label class="block text-sm text-fliess">
        {{ t('settings.konto.nameFrage') }}
        <input v-model="name" type="text" autocomplete="off" autocapitalize="off" class="feld w-full mt-1">
      </label>
      <div class="flex flex-wrap gap-2">
        <BaseButton type="submit" variant="danger" :disabled="laeuft || !name.trim()">
          <Loader2 v-if="laeuft" class="w-4 h-4 animate-spin" />
          {{ t('settings.konto.endgueltig') }}
        </BaseButton>
        <BaseButton type="button" variant="secondary" :disabled="laeuft" @click="offen = false; fehler = ''">
          {{ t('common.cancel') }}
        </BaseButton>
      </div>
      <p v-if="fehler" class="text-sm text-rose-600 dark:text-rose-400">{{ fehler }}</p>
    </form>
  </div>
</template>

<script setup>
/*
 * Das eigene Konto löschen (docs/plan-konto-loeschen.md) -- in der Kachel
 * „Abgleich", weil es das Konto bei openany.de betrifft, nicht ein Gerät.
 */
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { Loader2 } from 'lucide-vue-next';
import BaseButton from '@oberflaeche/base/BaseButton.vue';
import { useToast } from '@oberflaeche/composables/useToast';

const { t } = useI18n();
const emit = defineEmits(['geloescht']);
const toast = useToast();

const offen = ref(false);
const name = ref('');
const fehler = ref('');
const laeuft = ref(false);

async function loeschen() {
    fehler.value = '';
    laeuft.value = true;
    try {
        await invoke('konto_loeschen', { name: name.value });
        toast.success(t('settings.konto.geloescht'));
        offen.value = false;
        emit('geloescht');
    } catch (e) {
        const text = String(e);
        const grund = text.startsWith('grund:') ? text.slice(6) : null;
        fehler.value = grund && ['name_falsch', 'projekte_uebergeben', 'letzter_verwalter', 'anyid'].includes(grund)
            ? t(`settings.konto.grund.${grund}`)
            : text;
    } finally {
        laeuft.value = false;
    }
}
</script>
