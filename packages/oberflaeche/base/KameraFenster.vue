<script setup>
/*
 * Foto oder Video mit der Webcam -- am Desktop, wo es keine Kamera-App des
 * Systems gibt, die `<input capture>` öffnen könnte (KameraKnopf.vue).
 *
 * Der Standardweg des Browsers: `getUserMedia` liefert das Live-Bild, ein
 * Foto ist ein Bild davon (Canvas → JPEG), ein Video nimmt `MediaRecorder`
 * auf -- unter macOS als MP4, unter Windows als WebM. Danach eine Vorschau mit
 * „Nochmal“ und „Übernehmen“; erst „Übernehmen“ gibt die Datei heraus.
 *
 * Das Live-Bild ist gespiegelt wie ein Spiegel (so erwartet man eine Webcam),
 * die Aufnahme selbst nicht; beim Scannen gar nicht (`spiegeln`).
 */
import { ref, computed, watch, onMounted, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { X, RefreshCw, Loader2 } from 'lucide-vue-next';
import BaseButton from './BaseButton.vue';
import ZurueckSchliesst from './ZurueckSchliesst.vue';

const props = defineProps({
  // 'foto' oder 'video'
  art: { type: String, required: true },
  // Statt „Foto aufnehmen“ (Scannen: „Scannen – mit Texterkennung“).
  titel: { type: String, default: '' },
  // Wie ein Spiegel -- nur nicht beim Scannen, sonst stünde der Text auf dem
  // Blatt spiegelverkehrt.
  spiegeln: { type: Boolean, default: true },
});
const emit = defineEmits(['close', 'aufgenommen']);
const { t } = useI18n();

const video = ref(null);
const strom = ref(null);
const fehler = ref('');
const kameras = ref([]);
const kameraIndex = ref(0);
const ergebnis = ref(null); // { datei, url }
const nimmtAuf = ref(false);
const sekunden = ref(0);
let rekorder = null;
let stuecke = [];
let uhr = null;

const titel = computed(() => props.titel || t(props.art === 'video' ? 'common.kameraVideo' : 'common.kameraFoto'));
const dauer = computed(() => `${Math.floor(sekunden.value / 60)}:${String(sekunden.value % 60).padStart(2, '0')}`);

function anhalten() {
  strom.value?.getTracks().forEach((spur) => spur.stop());
  strom.value = null;
}

async function starten() {
  anhalten();
  fehler.value = '';
  try {
    const geraet = kameras.value[kameraIndex.value]?.deviceId;
    strom.value = await navigator.mediaDevices.getUserMedia({
      video: { ...(geraet ? { deviceId: { exact: geraet } } : {}), width: { ideal: 1920 }, height: { ideal: 1080 } },
      audio: props.art === 'video',
    });
    // Erst nach der Freigabe nennt der Browser die Kameras beim Namen.
    if (!kameras.value.length) {
      kameras.value = (await navigator.mediaDevices.enumerateDevices()).filter((g) => g.kind === 'videoinput');
    }
  } catch (e) {
    fehler.value = e?.name === 'NotAllowedError' || e?.name === 'SecurityError'
      ? t('common.kamera.verboten')
      : t('common.kamera.keine');
  }
}

// Live-Bild ans <video>, gleich welches zuerst da ist (nach „Nochmal“
// entsteht das Element neu).
watch([video, strom], ([v, s]) => { if (v && s && v.srcObject !== s) v.srcObject = s; });

const taste = (e) => { if (e.key === 'Escape') schliessen(); };

const wechseln = () => {
  kameraIndex.value = (kameraIndex.value + 1) % kameras.value.length;
  starten();
};

const stempel = () => {
  const d = new Date();
  const z = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}${z(d.getMonth() + 1)}${z(d.getDate())}_${z(d.getHours())}${z(d.getMinutes())}${z(d.getSeconds())}`;
};

const zeigen = (datei) => {
  ergebnis.value = { datei, url: URL.createObjectURL(datei) };
  anhalten();
};

function ausloesen() {
  const v = video.value;
  if (!v?.videoWidth) return;
  const leinwand = document.createElement('canvas');
  leinwand.width = v.videoWidth;
  leinwand.height = v.videoHeight;
  leinwand.getContext('2d').drawImage(v, 0, 0);
  leinwand.toBlob((blob) => {
    if (blob) zeigen(new File([blob], `Foto_${stempel()}.jpg`, { type: 'image/jpeg' }));
  }, 'image/jpeg', 0.92);
}

// MP4, wo die Webansicht es kann (macOS), sonst WebM (Windows).
const videoTyp = () => ['video/mp4', 'video/webm;codecs=vp9,opus', 'video/webm']
  .find((typ) => MediaRecorder.isTypeSupported?.(typ)) ?? '';

function aufnahmeStarten() {
  if (!strom.value) return;
  const typ = videoTyp();
  stuecke = [];
  rekorder = new MediaRecorder(strom.value, typ ? { mimeType: typ } : undefined);
  rekorder.ondataavailable = (e) => { if (e.data?.size) stuecke.push(e.data); };
  rekorder.onstop = () => {
    const mime = (rekorder.mimeType || typ || 'video/webm').split(';')[0];
    const endung = mime === 'video/mp4' ? 'mp4' : 'webm';
    zeigen(new File(stuecke, `Video_${stempel()}.${endung}`, { type: mime }));
  };
  rekorder.start(1000);
  nimmtAuf.value = true;
  sekunden.value = 0;
  uhr = setInterval(() => { sekunden.value += 1; }, 1000);
}

function aufnahmeBeenden() {
  clearInterval(uhr);
  nimmtAuf.value = false;
  rekorder?.stop();
}

function nochmal() {
  if (ergebnis.value) URL.revokeObjectURL(ergebnis.value.url);
  ergebnis.value = null;
  starten();
}

function uebernehmen() {
  const datei = ergebnis.value?.datei;
  if (!datei) return;
  URL.revokeObjectURL(ergebnis.value.url);
  ergebnis.value = null;
  emit('aufgenommen', [datei]);
  emit('close');
}

function schliessen() {
  if (nimmtAuf.value) {
    clearInterval(uhr);
    rekorder.onstop = null;
    rekorder.stop();
  }
  emit('close');
}

onMounted(() => {
  document.addEventListener('keydown', taste);
  starten();
});
onBeforeUnmount(() => {
  document.removeEventListener('keydown', taste);
  clearInterval(uhr);
  anhalten();
  if (ergebnis.value) URL.revokeObjectURL(ergebnis.value.url);
});
</script>

<template>
  <ZurueckSchliesst @schliessen="schliessen" />
  <div class="fixed inset-0 z-[80] bg-black/80 flex items-center justify-center p-4">
    <div class="karte shadow-2xl w-full max-w-3xl overflow-hidden flex flex-col max-h-full">
      <div class="flex items-center justify-between px-5 py-3 border-b border-linie">
        <h3 class="font-extrabold text-schrift">{{ titel }}</h3>
        <button type="button" class="p-1.5 text-leise hover:bg-auflage rounded-xl cursor-pointer" :title="t('common.close')" :aria-label="t('common.close')" @click="schliessen">
          <X class="w-5 h-5" />
        </button>
      </div>

      <div class="relative bg-black flex items-center justify-center min-h-[16rem] flex-1 min-h-0">
        <p v-if="fehler" class="max-w-md text-center text-sm text-slate-200 p-6">{{ fehler }}</p>
        <template v-else-if="ergebnis">
          <img v-if="art === 'foto'" :src="ergebnis.url" alt="" class="max-w-full max-h-[70vh] object-contain" />
          <video v-else :src="ergebnis.url" controls playsinline class="max-w-full max-h-[70vh]" />
        </template>
        <template v-else>
          <video ref="video" autoplay muted playsinline class="max-w-full max-h-[70vh]" :class="{ '-scale-x-100': spiegeln }" />
          <Loader2 v-if="!strom" class="absolute w-8 h-8 text-white animate-spin" />
          <span v-if="nimmtAuf" class="absolute top-3 left-3 flex items-center gap-2 px-2.5 py-1 rounded-lg bg-black/60 text-white text-sm font-bold">
            <span class="w-2.5 h-2.5 rounded-full bg-rose-500 animate-pulse"></span> {{ dauer }}
          </span>
        </template>
      </div>

      <div class="flex items-center gap-3 px-5 py-4 border-t border-linie">
        <template v-if="ergebnis">
          <span class="flex-1"></span>
          <BaseButton variant="secondary" @click="nochmal">{{ t('common.kamera.nochmal') }}</BaseButton>
          <BaseButton @click="uebernehmen">{{ t('common.kamera.uebernehmen') }}</BaseButton>
        </template>
        <template v-else-if="!fehler">
          <div class="flex-1">
            <BaseButton v-if="kameras.length > 1 && !nimmtAuf" variant="secondary" @click="wechseln">
              <RefreshCw class="w-4 h-4" /> {{ t('common.kamera.wechseln') }}
            </BaseButton>
          </div>
          <button v-if="art === 'foto'" type="button" :disabled="!strom"
                  class="w-14 h-14 rounded-full border-4 border-marke bg-white hover:bg-slate-100 disabled:opacity-40 cursor-pointer shrink-0"
                  :title="t('common.kamera.ausloesen')" :aria-label="t('common.kamera.ausloesen')" @click="ausloesen"></button>
          <BaseButton v-else-if="!nimmtAuf" variant="danger" :disabled="!strom" @click="aufnahmeStarten">
            <span class="w-2.5 h-2.5 rounded-full bg-white"></span> {{ t('common.kamera.start') }}
          </BaseButton>
          <BaseButton v-else variant="danger" @click="aufnahmeBeenden">
            <span class="w-2.5 h-2.5 rounded-sm bg-white"></span> {{ t('common.kamera.stopp') }}
          </BaseButton>
          <div class="flex-1"></div>
        </template>
      </div>
    </div>
  </div>
</template>
