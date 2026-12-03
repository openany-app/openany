<script setup>
/*
 * „NEUE VERSION“ -- ganz oben in den Einstellungen, nur wenn es eine gibt
 * (neue_version.rs). Auf dem Schreibtisch aktualisiert der Knopf gleich
 * (aktualisierung.rs, mit Signaturprüfung und Neustart); unter Android
 * öffnet er den Download im Browser. Ohne Konto, ohne Anmeldung.
 */
import { ref, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { openUrl } from '@tauri-apps/plugin-opener';
import { Download, Loader2, AlertTriangle, Sparkles } from 'lucide-vue-next';
import BaseButton from '@oberflaeche/base/BaseButton.vue';

const { t } = useI18n();

const neu = ref(null); // { version, aktion, url? }
const aktuell = ref('');
const arbeitet = ref(false);
const fehler = ref('');

onMounted(async () => {
    getVersion().then((v) => { aktuell.value = v; }).catch(() => {});
    try {
        neu.value = await invoke('neue_version');
    } catch {
        // Kein Netz oder keine Antwort: dann eben keine Kachel.
    }
});

async function los() {
    fehler.value = '';
    if (neu.value.aktion === 'herunterladen') {
        try {
            await openUrl(neu.value.url);
        } catch (e) {
            fehler.value = String(e?.message ?? e);
        }
        return;
    }
    arbeitet.value = true;
    try {
        // Startet das Programm neu; zurück kommt nur ein Fehler.
        await invoke('aktualisierung_installieren');
    } catch (e) {
        fehler.value = String(e?.message ?? e);
        arbeitet.value = false;
    }
}
</script>

<template>
  <div v-if="neu" class="karte p-6 shadow-sm space-y-4 border-marke">
    <h3 class="text-lg font-extrabold text-schrift flex items-center gap-2">
      <Sparkles class="w-5 h-5 text-marke" /> {{ t('app.neueVersion.titel') }}
    </h3>
    <p class="text-sm text-fliess">{{ t('app.neueVersion.text', { version: neu.version, aktuell: aktuell || '?' }) }}</p>
    <BaseButton :disabled="arbeitet" @click="los">
      <Loader2 v-if="arbeitet" class="w-4 h-4 animate-spin" /><Download v-else class="w-4 h-4" />
      {{ neu.aktion === 'herunterladen' ? t('app.neueVersion.herunterladen') : t('app.neueVersion.installieren') }}
    </BaseButton>
    <p class="text-xs text-leise">{{ neu.aktion === 'herunterladen' ? t('app.neueVersion.herunterladenHinweis') : t('app.neueVersion.installierenHinweis') }}</p>
    <p v-if="fehler" class="text-sm text-warnung flex items-start gap-2">
      <AlertTriangle class="w-4 h-4 shrink-0 mt-0.5" /><span class="min-w-0 break-words">{{ fehler }}</span>
    </p>
  </div>
</template>
