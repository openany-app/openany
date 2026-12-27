<script setup>
/*
 * Mitglieder eines Hubs, deren Konto neue Schlüssel hat, die hier noch nicht
 * angenommen sind: Was sie seitdem schreiben, fehlt in Chat und Board
 * (src-tauri/src/projekte/serverkette.rs, `neue_schluessel`). Nach dem
 * Annehmen meldet `angenommen`, dass der Hub abzugleichen ist -- dabei kommt
 * das Fehlende nach.
 */
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { ShieldAlert } from 'lucide-vue-next';
import SicherheitsnummerDialog from '@oberflaeche/sicherheit/SicherheitsnummerDialog.vue';
import { sicherheitQuelle } from '../../quellen/sicherheit';

const props = defineProps({ projekt: { type: String, required: true } });
const emit = defineEmits(['angenommen']);

const { t } = useI18n();
const namen = ref([]);
const offen = ref(null);

async function laden() {
    namen.value = await invoke('projekt_neue_schluessel', { projekt: props.projekt }).catch(() => []);
}

async function geaendert() {
    const vorher = namen.value.length;
    await laden();
    if (namen.value.length < vorher) emit('angenommen');
}

onMounted(() => {
    laden();
    window.addEventListener('openany:hub-aufgefrischt', laden);
});
onBeforeUnmount(() => window.removeEventListener('openany:hub-aufgefrischt', laden));
</script>

<template>
  <div class="mt-3">
    <div v-for="name in namen" :key="name"
         class="mb-3 md:max-w-[720px] p-3 rounded-xl border border-amber-300 dark:border-amber-800 text-sm text-amber-800 dark:text-amber-300 flex items-start gap-2">
      <ShieldAlert class="w-4 h-4 shrink-0 mt-0.5" />
      <div class="space-y-2">
        <p><strong>{{ t('app.projektchat.neueSchluesselTitel', { name }) }}</strong>{{ t('app.projektchat.neueSchluesselText', { name }) }}</p>
        <button type="button" class="px-3 py-1 rounded-full border border-amber-400 dark:border-amber-700 text-xs font-bold hover:bg-amber-50 dark:hover:bg-amber-900/30 cursor-pointer" @click="offen = name">{{ t('app.projektchat.neueSchluesselKnopf') }}</button>
      </div>
    </div>
    <SicherheitsnummerDialog v-if="offen" :name="offen" :quelle="sicherheitQuelle"
      @close="offen = null" @geaendert="geaendert" />
  </div>
</template>
