<script setup>
/*
 * Der Anfragen-Ordner: Nachrichten von Personen, die hier noch nicht bekannt
 * sind, und Einladungen in Hubs. Sie stehen nicht im Verlauf.
 *
 * ÜBER OPENANY (docs/plan-nachrichten-anfragen.md): annehmen, blockieren oder
 * melden. Gemerkt wird es auf dem Server, für alle eigenen Geräte.
 *
 * EINLADUNGEN IN HUBS kommen auch von Bekannten: Mitglied wird nur, wer
 * zustimmt.
 *
 * VOR ORT KEIN „ANNEHMEN", nur 6 Ziffern: Bekannt wird jemand nur, wenn man
 * sich trifft und beide Geräte dieselben Ziffern zeigen. Bis dahin höchstens
 * drei Nachrichten zu je 500 Zeichen, und antworten geht nicht. Bestätigen
 * gibt es deshalb nur, wenn ein Gerät der Person gerade in der Nähe ist.
 */
import { ref, computed, inject, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { Loader2, UserCheck, Ban, Check, Flag, X } from 'lucide-vue-next';
import { openUrl } from '@tauri-apps/plugin-opener';
import BaseModal from '@oberflaeche/base/BaseModal.vue';
import { useToast } from '@oberflaeche/composables/useToast';
import { useConfirm } from '@oberflaeche/composables/useConfirm';
import { grundText } from '@oberflaeche/nachrichten/grund';
import { meldeadresse } from '@oberflaeche/support/meldeadressen';
import { nachrichtenQuelle as quelle } from '../quellen/nachrichten';

const emit = defineEmits(['close', 'geaendert']);
const { t, locale } = useI18n();
const toast = useToast();
const { confirmDialog } = useConfirm();

const offen = ref(null);
const arbeitet = ref('');
const hubAbgleichen = inject('openany:hub-leise', null);
// Der Satz oben gilt Nachrichten von Unbekannten, nicht Einladungen.
const mitNachrichten = computed(() => !offen.value?.length || offen.value.some((a) => a.weg !== 'hub'));

/** Beide Wege in einer Liste. Ohne Server bleiben die vor Ort. */
async function laden() {
    const [openany, nah] = await Promise.all([
        quelle.openanyAnfragen().catch(() => ({ personen: [], hubs: [] })),
        quelle.anfragen().then((l) => l.offen).catch((e) => { toast.error(String(e)); return []; }),
    ]);
    offen.value = [
        ...openany.hubs.map((a) => ({ ...a, name: a.von, weg: 'hub', id: `hub:${a.projekt}` })),
        ...openany.personen.map((a) => ({ ...a, weg: 'openany', id: `openany:${a.name}` })),
        ...nah.map((a) => ({ ...a, weg: 'nah', id: a.person })),
    ];
}
onMounted(laden);
defineExpose({ laden });

const name = (a) => a.name || t('app.anfragen.ohneName');
const zeit = (iso) => new Date(iso).toLocaleString(locale.value, { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });

// Der 6-Ziffern-Dialog erscheint über jeder Seite (EinladungsDialog.vue),
// sobald das andere Gerät geantwortet hat; hier nur der Anstoß.
async function bestaetigen(a) {
    arbeitet.value = a.id;
    try {
        await quelle.kontaktBestaetigen(a.person);
        emit('close');
    } catch (e) {
        toast.error(String(e));
    } finally {
        arbeitet.value = '';
    }
}

async function annehmen(a) {
    arbeitet.value = a.id;
    try {
        await quelle.kontaktAnnehmen(a.name);
        toast.success(t('app.anfragen.angenommen', { name: a.name }));
        await laden();
        emit('geaendert');
    } catch (e) {
        toast.error(grundText(e, t, a.name) ?? String(e));
    } finally {
        arbeitet.value = '';
    }
}

async function einladungBeantworten(a, ja) {
    arbeitet.value = a.id;
    try {
        await quelle.hubEinladung(a.projekt, ja, a.hub);
        if (!ja) toast.success(t('app.anfragen.abgelehnt'));
        else toast.success(a.hub ? t('app.anfragen.beigetreten', { hub: a.hub }) : t('app.anfragen.beigetretenOhneName'));
        if (ja) hubAbgleichen?.(a.projekt);
    } catch (e) {
        toast.error(grundText(e, t, a.name) ?? String(e));
    } finally {
        arbeitet.value = '';
    }
    await laden();
    emit('geaendert');
}

async function melden() {
    try { await openUrl(meldeadresse(locale.value)); } catch (e) { toast.error(String(e)); }
}

async function blockieren(a) {
    const vorOrt = a.weg === 'nah';
    const ok = await confirmDialog(t(vorOrt ? 'settings.messages.nahBlockierenText' : 'settings.messages.kontaktBlockierenText', { name: name(a) }), {
        title: t('settings.messages.nahBlockieren'),
        confirmLabel: t('settings.messages.nahBlockieren'),
    });
    if (!ok) return;
    arbeitet.value = a.id;
    try {
        await (vorOrt ? quelle.blockieren(a.person) : quelle.kontaktBlockieren(a.name));
        toast.success(t('settings.messages.nahBlockiert', { name: name(a) }));
        await laden();
        emit('geaendert');
    } catch (e) {
        toast.error(grundText(e, t, name(a)) ?? String(e));
    } finally {
        arbeitet.value = '';
    }
}
</script>

<template>
  <BaseModal :title="t('app.anfragen.titel')" size="lg" @close="emit('close')">
    <div class="space-y-4">
      <p v-if="mitNachrichten" class="text-sm text-leise">{{ t('app.anfragen.hinweis') }}</p>
      <div v-if="!offen" class="flex justify-center py-6"><Loader2 class="w-5 h-5 animate-spin text-leise" /></div>
      <p v-else-if="!offen.length" class="text-sm text-fliess py-4 text-center">{{ t('app.anfragen.keine') }}</p>
      <ul v-else class="space-y-3">
        <li v-for="a in offen" :key="a.id" class="rounded-xl border border-linie p-3 space-y-2">
          <div class="flex flex-wrap items-baseline justify-between gap-2">
            <span class="font-bold text-schrift break-all">{{ name(a) }}</span>
            <span class="px-2 py-0.5 rounded-full font-extrabold text-[10px] bg-amber-100 text-amber-800 dark:bg-amber-900/40 dark:text-amber-300">
              {{ t({ hub: 'app.anfragen.hub', nah: 'settings.messages.channel_nah', openany: 'settings.messages.channel_openany' }[a.weg]) }}
            </span>
          </div>
          <div v-if="a.weg === 'hub'" class="text-sm text-fliess space-y-1">
            <span class="text-xs text-leise">{{ zeit(a.zeit) }}</span>
            <p class="break-words">{{ a.hub ? t('app.anfragen.einladung', { name: name(a), hub: a.hub }) : t('app.anfragen.einladungOhneName', { name: name(a) }) }}</p>
            <p class="text-xs text-leise">{{ t('app.anfragen.einladungHinweis') }}</p>
          </div>
          <div v-for="(n, i) in a.texte" :key="i" class="text-sm text-fliess">
            <span class="text-xs text-leise">{{ zeit(n.zeit) }}</span>
            <p v-if="n.unlesbar" class="italic text-leise">{{ t('settings.messages.e2eUnreadable') }}</p>
            <p v-else class="whitespace-pre-wrap break-words">{{ n.text }}</p>
          </div>
          <p v-if="a.weg === 'nah'" class="text-xs text-leise">{{ t('app.anfragen.hinweisNah') }}</p>
          <div class="flex flex-wrap items-center justify-end gap-4 pt-1 text-sm font-bold">
            <span v-if="a.weg === 'nah' && !a.da" class="text-xs font-medium text-leise mr-auto">{{ t('app.anfragen.nichtDa') }}</span>
            <button v-if="a.weg !== 'nah'" type="button" class="text-leise flex items-center gap-1 cursor-pointer" @click="melden">
              <Flag class="w-4 h-4" /> {{ t('app.anfragen.melden') }}
            </button>
            <button v-if="a.weg === 'nah'" type="button" class="text-marke flex items-center gap-1 cursor-pointer disabled:opacity-50"
                    :disabled="!a.da || arbeitet !== ''" @click="bestaetigen(a)">
              <Loader2 v-if="arbeitet === a.id" class="w-4 h-4 animate-spin" /><UserCheck v-else class="w-4 h-4" />
              {{ t('app.anfragen.bestaetigen') }}
            </button>
            <button type="button" class="text-rose-600 dark:text-rose-400 flex items-center gap-1 cursor-pointer disabled:opacity-50"
                    :disabled="arbeitet !== ''" @click="blockieren(a)">
              <Ban class="w-4 h-4" /> {{ t('settings.messages.nahBlockieren') }}
            </button>
            <button v-if="a.weg === 'hub'" type="button" class="text-fliess flex items-center gap-1 cursor-pointer disabled:opacity-50"
                    :disabled="arbeitet !== ''" @click="einladungBeantworten(a, false)">
              <X class="w-4 h-4" /> {{ t('app.anfragen.ablehnen') }}
            </button>
            <button v-if="a.weg !== 'nah'" type="button" class="text-marke flex items-center gap-1 cursor-pointer disabled:opacity-50"
                    :disabled="arbeitet !== ''" @click="a.weg === 'hub' ? einladungBeantworten(a, true) : annehmen(a)">
              <Loader2 v-if="arbeitet === a.id" class="w-4 h-4 animate-spin" /><Check v-else class="w-4 h-4" />
              {{ t('app.anfragen.annehmen') }}
            </button>
          </div>
        </li>
      </ul>
    </div>
  </BaseModal>
</template>
