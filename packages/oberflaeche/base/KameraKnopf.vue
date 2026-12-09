<script setup>
/*
 * Foto oder Video aufnehmen -- über die Kamera-App des Systems.
 *
 * `<input capture>` öffnet auf Telefon und Tablet direkt die Kamera (Tauri
 * reicht es an `ACTION_IMAGE_CAPTURE` bzw.
 * `ACTION_VIDEO_CAPTURE` weiter). Das Ergebnis kommt als gewöhnliche Datei
 * zurück und geht denselben Weg wie jede hochgeladene: in einer Akte durch
 * die Texterkennung, in der Galerie mit Standbild.
 *
 * ZWEI FELDER, NICHT EINES. Ein Feld mit `accept="image/*,video/*"` öffnet im
 * Programm nur die Videoaufnahme (Tauri entscheidet sich bei beidem für
 * Video). Deshalb je Art ein Feld und ein Knopf.
 *
 * AM SCHREIBTISCH ignoriert der Browser `capture` und öffnet die
 * Dateiauswahl. Dort öffnet der Knopf statt dessen das KameraFenster
 * (Webcam über getUserMedia) -- in den Medien (Foto und Video) und zum
 * Scannen in den Akten (ein Foto, danach derselbe Weg wie am Telefon: Ecken,
 * Texterkennung, PDF), nicht für Anhänge, und nur unter Windows und macOS, wie die Tonaufnahme: Die Webansicht unter
 * Linux gibt Kamera und Mikrofon nicht zuverlässig frei. `pointer: coarse`
 * trennt wie sonst Telefon und Rechner.
 */
import { ref } from 'vue';
import KameraFenster from './KameraFenster.vue';
import { useI18n } from 'vue-i18n';
import { Camera, ScanText, Video } from 'lucide-vue-next';

const props = defineProps({
  // 'foto', 'scan' (ein Foto, das durch die Texterkennung zum PDF wird:
  // Akten) oder 'foto-video' (Galerie)
  arten: { type: String, default: 'foto' },
  disabled: { type: Boolean, default: false },
});
const emit = defineEmits(['aufgenommen']);
const { t } = useI18n();

const beruehrbar = typeof window !== 'undefined'
  && typeof window.matchMedia === 'function'
  && window.matchMedia('(pointer: coarse)').matches;

const webcam = !beruehrbar
  && ['foto-video', 'scan'].includes(props.arten)
  && typeof navigator !== 'undefined'
  && /Windows|Macintosh/.test(navigator.userAgent)
  && Boolean(navigator.mediaDevices?.getUserMedia)
  && typeof MediaRecorder !== 'undefined';
const fenster = ref(null); // 'foto' | 'video'
const scan = props.arten === 'scan';
const fotoTitel = () => t(scan ? 'common.kameraScan' : 'common.kameraFoto');

const fotoFeld = ref(null);
const videoFeld = ref(null);

function genommen(event) {
  const dateien = Array.from(event.target.files || []);
  // Sofort zurücksetzen: sonst löst dieselbe Aufnahme kein zweites Mal aus.
  event.target.value = null;
  if (dateien.length) emit('aufgenommen', dateien);
}

const knopf = 'flex items-center justify-center h-8 w-8 bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-fliess rounded-xl transition-all cursor-pointer disabled:opacity-50';
</script>

<template>
  <template v-if="beruehrbar">
    <button type="button" :class="knopf" :disabled="disabled" :title="fotoTitel()" :aria-label="fotoTitel()" @click="fotoFeld.click()">
      <component :is="scan ? ScanText : Camera" class="w-4 h-4" />
    </button>
    <input ref="fotoFeld" type="file" accept="image/*" capture="environment" class="hidden" @change="genommen" />

    <template v-if="props.arten === 'foto-video'">
      <button type="button" :class="knopf" :disabled="disabled" :title="t('common.kameraVideo')" :aria-label="t('common.kameraVideo')" @click="videoFeld.click()">
        <Video class="w-4 h-4" />
      </button>
      <input ref="videoFeld" type="file" accept="video/*" capture="environment" class="hidden" @change="genommen" />
    </template>
  </template>
  <template v-else-if="webcam">
    <button type="button" :class="knopf" :disabled="disabled" :title="fotoTitel()" :aria-label="fotoTitel()" @click="fenster = 'foto'">
      <component :is="scan ? ScanText : Camera" class="w-4 h-4" />
    </button>
    <button v-if="!scan" type="button" :class="knopf" :disabled="disabled" :title="t('common.kameraVideo')" :aria-label="t('common.kameraVideo')" @click="fenster = 'video'">
      <Video class="w-4 h-4" />
    </button>
    <KameraFenster v-if="fenster" :art="fenster" :titel="fenster === 'foto' ? fotoTitel() : ''" :spiegeln="!scan" @close="fenster = null" @aufgenommen="(d) => emit('aufgenommen', d)" />
  </template>
</template>
