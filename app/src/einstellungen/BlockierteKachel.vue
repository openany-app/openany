<script setup>
/*
 * Wen dieses Konto über openany blockiert hat, und wieder freigeben
 * (docs/plan-nachrichten-anfragen.md). Die Liste liegt auf dem Server; ohne
 * Verbindung bleibt die Kachel weg.
 */
import { ref, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { Ban } from 'lucide-vue-next';
import BaseButton from '@oberflaeche/base/BaseButton.vue';
import { useToast } from '@oberflaeche/composables/useToast';
import { nachrichtenQuelle as quelle } from '../quellen/nachrichten';

const { t } = useI18n();
const toast = useToast();
const blockierte = ref(null);
const arbeitet = ref('');

async function laden() {
    blockierte.value = await quelle.blockierte().catch(() => null);
}
onMounted(laden);

async function freigeben(name) {
    arbeitet.value = name;
    try {
        await quelle.kontaktFreigeben(name);
        toast.success(t('app.blockierte.freigegeben', { name }));
        await laden();
    } catch (e) {
        toast.error(String(e));
    } finally {
        arbeitet.value = '';
    }
}
</script>

<template>
  <section v-if="blockierte" class="karte p-5 space-y-3">
    <h3 class="text-base font-bold text-schrift flex items-center gap-2">
      <Ban class="w-5 h-5 text-marke" /> {{ t('app.blockierte.titel') }}
    </h3>
    <p v-if="!blockierte.length" class="text-sm text-fliess">{{ t('app.blockierte.leer') }}</p>
    <ul v-else class="divide-y divide-linie border border-linie rounded-xl overflow-hidden">
      <li v-for="b in blockierte" :key="b.name" class="px-3 py-2.5 flex items-center gap-2">
        <span class="text-sm font-semibold text-schrift flex-1 min-w-0 break-words">{{ b.name }}</span>
        <BaseButton variant="secondary" :disabled="arbeitet !== ''" @click="freigeben(b.name)">{{ t('app.blockierte.freigeben') }}</BaseButton>
      </li>
    </ul>
  </section>
</template>
