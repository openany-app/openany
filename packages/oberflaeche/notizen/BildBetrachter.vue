<script setup>
/*
 * Ein Bild groß, über der Seite -- für den Abschnitt „Verlinkt“ einer Mappe
 * (MappenVerlinkungen.vue). Schließen (Kreuz, Esc, Zurück-Taste) führt
 * dorthin zurück, wo man herkam.
 *
 * Die Bytes kommen über `laden`, wie beim PdfBetrachter; die Adresse ist ein
 * Blob, der beim Schließen wieder freigegeben wird.
 */
import { ref, onMounted, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { X, Loader2 } from 'lucide-vue-next';
import { useZurueckSchliesst } from '@oberflaeche/composables/useZurueckSchliesst';

const props = defineProps({
  name: { type: String, default: '' },
  mime: { type: String, default: 'image/*' },
  // () => Promise<Uint8Array | ArrayBuffer>
  laden: { type: Function, required: true },
});
const emit = defineEmits(['close']);
const { t } = useI18n();

const adresse = ref('');
const fehler = ref('');

const schliessen = () => emit('close');
useZurueckSchliesst(schliessen);

const onKeydown = (e) => { if (e.key === 'Escape') schliessen(); };

onMounted(async () => {
  window.addEventListener('keydown', onKeydown);
  try {
    const bytes = await props.laden();
    adresse.value = URL.createObjectURL(new Blob([bytes], { type: props.mime }));
  } catch (e) {
    fehler.value = e?.message || String(e);
  }
});
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown);
  if (adresse.value) URL.revokeObjectURL(adresse.value);
});
</script>

<template>
  <div
    class="fixed inset-0 z-[95] flex flex-col bg-black/90"
    :style="{ paddingTop: 'var(--rand-oben)', paddingBottom: 'var(--rand-unten)', paddingLeft: 'var(--rand-links)', paddingRight: 'var(--rand-rechts)' }"
    role="dialog" aria-modal="true" :aria-label="name"
    @click.self="schliessen"
  >
    <div class="flex items-center gap-2 px-3 sm:px-4 py-2 shrink-0">
      <h3 class="font-extrabold text-white truncate min-w-0 flex-1 pl-1">{{ name }}</h3>
      <slot name="aktionen" />
      <button class="p-2 rounded-xl text-white hover:bg-white/10 transition-colors cursor-pointer" :title="t('common.close')" :aria-label="t('common.close')" @click="schliessen">
        <X class="w-5 h-5" />
      </button>
    </div>
    <div class="flex-1 min-h-0 flex items-center justify-center p-2 sm:p-6" @click.self="schliessen">
      <img v-if="adresse" :src="adresse" :alt="name" class="max-w-full max-h-full object-contain" />
      <p v-else-if="fehler" class="text-sm font-bold text-rose-300">{{ fehler }}</p>
      <Loader2 v-else class="w-8 h-8 text-white/70 animate-spin" />
    </div>
  </div>
</template>
