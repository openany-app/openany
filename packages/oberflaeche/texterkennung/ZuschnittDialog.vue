<script setup>
/*
 * Der Bearbeiten-Schritt vor der Texterkennung (docs/plan-dokument-
 * zuschnitt.md): vier Ecken auf das Blatt ziehen, in Vierteln nach links und
 * fein (±5°, 0,1°) drehen. Daraus wird beim Umwandeln entzerrt
 * (ocr/entzerren.js).
 *
 * DIE ECKEN LEBEN IM ORIGINAL. Gedreht wird nur die Ansicht; die Ecken
 * bleiben so am Blatt, statt beim Drehen an der Bildschirmstelle stehen zu
 * bleiben. Erst beim Übernehmen kommen sie ins gedrehte Bild
 * (`eckenFuerAbbildung`) -- dorthin, wo `abbildung` sie erwartet.
 *
 * Die Vorschau ist eine verkleinerte Kopie (lange Kante 1400 px); die
 * Koordinaten der Ecken zählen aber in Pixeln des Originals.
 */
import { ref, computed, watch, onMounted, onBeforeUnmount, nextTick } from 'vue';
import { useI18n } from 'vue-i18n';
import { X, RotateCcw, Minus, Plus, Loader2 } from 'lucide-vue-next';
import BaseButton from '@oberflaeche/base/BaseButton.vue';
import { useZurueckSchliesst } from '@oberflaeche/composables/useZurueckSchliesst';
import { loadOriginal, detectCorners, renderRotated, freigeben } from './ocr/prepareImage';
import { gedrehteGroesse, drehwinkel, insGedrehte, insOriginal, volleEcken, eckenFuerAbbildung } from './ocr/entzerren';

const props = defineProps({
  datei: { type: Object, required: true },
  nummer: { type: Number, default: 1 },
  gesamt: { type: Number, default: 1 },
});
const emit = defineEmits(['weiter', 'rest', 'abbrechen']);
const { t, locale } = useI18n();
const L = (key, params) => t(`documents.zuschnitt.${key}`, params ?? {});

const VORSCHAU_KANTE = 1400;
const FEIN_GRENZE = 5;

let bitmap = null;
const breite = ref(0);
const hoehe = ref(0);
const fehler = ref('');
const viertel = ref(0);
const fein = ref(0);
const ecken = ref([]);      // im Original
let vorschlag = [];
const vorschau = ref(null); // <canvas>
const buehne = ref(null);   // <svg>
const lupe = ref(null);     // <canvas>
const gezogen = ref(-1);    // Index der Ecke unter dem Finger

const einstellung = computed(() => ({ viertel: viertel.value, fein: fein.value }));
const groesse = computed(() => (breite.value ? gedrehteGroesse(breite.value, hoehe.value, einstellung.value) : { width: 1, height: 1 }));
const sichtbar = computed(() => (ecken.value.length ? insGedrehte(breite.value, hoehe.value, einstellung.value, ecken.value) : []));
const griff = computed(() => Math.max(groesse.value.width, groesse.value.height) * 0.022);
const linie = computed(() => Math.max(groesse.value.width, groesse.value.height) * 0.003);
const raster = computed(() => {
  const { width, height } = groesse.value;
  return [1, 2, 3, 4, 5, 6, 7].map((i) => ({ x: (width * i) / 8, y: (height * i) / 8 }));
});
const feinText = computed(() => `${fein.value.toLocaleString(locale.value, { minimumFractionDigits: 1, maximumFractionDigits: 1, signDisplay: 'exceptZero' })}°`);
// Die Lupe weicht aus, wenn die Ecke selbst oben links liegt.
const lupeRechts = computed(() => {
  const p = sichtbar.value[gezogen.value];
  return Boolean(p) && p.x < groesse.value.width / 3 && p.y < groesse.value.height / 3;
});
const letztes = computed(() => props.nummer >= props.gesamt);
const titel = computed(() => (props.gesamt > 1 ? L('titelVon', { nummer: props.nummer, gesamt: props.gesamt }) : L('titel')));

useZurueckSchliesst(() => emit('abbrechen'));

let vorschauSkala = 1;
function zeichnen() {
  if (!bitmap || !vorschau.value) return;
  vorschauSkala = Math.min(1, VORSCHAU_KANTE / Math.max(breite.value, hoehe.value));
  const bild = renderRotated(bitmap, drehwinkel(einstellung.value), vorschauSkala);
  const ziel = vorschau.value;
  ziel.width = bild.width;
  ziel.height = bild.height;
  ziel.getContext('2d').drawImage(bild, 0, 0);
  freigeben(bild);
}
watch([viertel, fein], zeichnen);

onMounted(async () => {
  try {
    bitmap = await loadOriginal(props.datei);
    breite.value = bitmap.width;
    hoehe.value = bitmap.height;
    vorschlag = detectCorners(bitmap) ?? volleEcken(bitmap.width, bitmap.height, { viertel: 0, fein: 0 });
    ecken.value = vorschlag.map((p) => ({ ...p }));
    await nextTick();
    zeichnen();
  } catch (e) {
    fehler.value = e?.message || String(e);
  }
});
onBeforeUnmount(() => bitmap?.close?.());

/* ---- Ziehen ------------------------------------------------------------ */

// Gegriffen wird nicht nur auf dem Punkt: Ein Druck irgendwo bis GREIF_PX
// daneben nimmt die nächste Ecke, auch im Rand rund ums Bild -- dort liegen
// die Punkte, wenn das Blatt bis an den Bildrand reicht. Die Ecke behält
// ihren Abstand zum Finger, statt unter ihn zu springen.
const GREIF_PX = 56;
let versatz = { x: 0, y: 0 };

function imBild(e) {
  const p = buehne.value.createSVGPoint();
  p.x = e.clientX;
  p.y = e.clientY;
  return p.matrixTransform(buehne.value.getScreenCTM().inverse());
}

function greifen(e) {
  const ctm = buehne.value?.getScreenCTM();
  if (!ctm || !sichtbar.value.length) return;
  let naechste = -1;
  let abstand = GREIF_PX;
  sichtbar.value.forEach((p, i) => {
    const d = Math.hypot(ctm.a * p.x + ctm.e - e.clientX, ctm.d * p.y + ctm.f - e.clientY);
    if (d <= abstand) { naechste = i; abstand = d; }
  });
  if (naechste < 0) return;
  e.preventDefault();
  const q = imBild(e);
  versatz = { x: sichtbar.value[naechste].x - q.x, y: sichtbar.value[naechste].y - q.y };
  gezogen.value = naechste;
  e.currentTarget.setPointerCapture?.(e.pointerId);
  ziehen(e);
}

function ziehen(e) {
  if (gezogen.value < 0) return;
  const q = imBild(e);
  const imGedrehten = {
    x: Math.max(0, Math.min(groesse.value.width, q.x + versatz.x)),
    y: Math.max(0, Math.min(groesse.value.height, q.y + versatz.y)),
  };
  const [imOriginal] = insOriginal(breite.value, hoehe.value, einstellung.value, [imGedrehten]);
  ecken.value = ecken.value.map((p, i) => (i === gezogen.value ? imOriginal : p));
  lupeZeichnen(imGedrehten);
}

function loslassen() {
  gezogen.value = -1;
}

// Die Lupe: der Ausschnitt um die Ecke, dreifach, mit Fadenkreuz. Der Finger
// verdeckt genau die Stelle, auf die es ankommt.
function lupeZeichnen(p) {
  const l = lupe.value;
  const quelle = vorschau.value;
  if (!l || !quelle) return;
  const ctx = l.getContext('2d');
  const n = l.width;
  const ausschnitt = n / 3;
  const x = p.x * vorschauSkala - ausschnitt / 2;
  const y = p.y * vorschauSkala - ausschnitt / 2;
  ctx.fillStyle = '#000';
  ctx.fillRect(0, 0, n, n);
  ctx.drawImage(quelle, x, y, ausschnitt, ausschnitt, 0, 0, n, n);
  ctx.strokeStyle = '#a855f7';
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(n / 2, 0); ctx.lineTo(n / 2, n);
  ctx.moveTo(0, n / 2); ctx.lineTo(n, n / 2);
  ctx.stroke();
}

/* ---- Drehen und Abschluss --------------------------------------------- */

const links = () => { viertel.value = (viertel.value + 1) % 4; };
const feinSetzen = (wert) => {
  fein.value = Math.round(Math.max(-FEIN_GRENZE, Math.min(FEIN_GRENZE, wert)) * 10) / 10;
};
function zuruecksetzen() {
  viertel.value = 0;
  fein.value = 0;
  ecken.value = vorschlag.map((p) => ({ ...p }));
}

const ergebnis = () => ({
  viertel: viertel.value,
  fein: fein.value,
  ecken: eckenFuerAbbildung(breite.value, hoehe.value, einstellung.value, ecken.value),
});
</script>

<template>
  <div
    class="fixed inset-0 z-[95] flex flex-col bg-neutral-950 text-white select-none"
    :style="{ paddingTop: 'var(--rand-oben)', paddingBottom: 'var(--rand-unten)', paddingLeft: 'var(--rand-links)', paddingRight: 'var(--rand-rechts)' }"
    role="dialog" aria-modal="true" :aria-label="titel"
  >
    <div class="flex items-center gap-2 px-3 sm:px-4 py-2 shrink-0">
      <h3 class="font-extrabold truncate min-w-0 flex-1 pl-1">{{ titel }}</h3>
      <button class="p-2 rounded-xl hover:bg-white/10 transition-colors cursor-pointer" :title="L('abbrechen')" :aria-label="L('abbrechen')" @click="emit('abbrechen')">
        <X class="w-5 h-5" />
      </button>
    </div>

    <div class="flex-1 min-h-0 flex items-center justify-center p-3 relative">
      <p v-if="fehler" class="text-sm font-bold text-rose-300">{{ fehler }}</p>
      <Loader2 v-else-if="!breite" class="w-8 h-8 text-white/70 animate-spin" />
      <!-- Der Rand (p-6) gehört zur Greiffläche: Punkte am Bildrand ragen
           hinein und lassen sich dort fassen. -->
      <div
        v-show="breite && !fehler"
        class="relative inline-block max-w-full max-h-full p-6 touch-none"
        @pointerdown="greifen"
        @pointermove="ziehen"
        @pointerup="loslassen"
        @pointercancel="loslassen"
      >
        <canvas ref="vorschau" class="block max-w-full max-h-[calc(100dvh-18rem)] w-auto h-auto" />
        <svg
          ref="buehne"
          class="absolute inset-6 w-[calc(100%-3rem)] h-[calc(100%-3rem)] overflow-visible pointer-events-none"
          :viewBox="`0 0 ${groesse.width} ${groesse.height}`"
          preserveAspectRatio="none"
        >
          <g :stroke-width="linie / 2" stroke="rgba(255,255,255,0.25)">
            <line v-for="(r, i) in raster" :key="'v' + i" :x1="r.x" :y1="0" :x2="r.x" :y2="groesse.height" />
            <line v-for="(r, i) in raster" :key="'h' + i" :x1="0" :y1="r.y" :x2="groesse.width" :y2="r.y" />
          </g>
          <polygon
            v-if="sichtbar.length"
            :points="sichtbar.map((p) => `${p.x},${p.y}`).join(' ')"
            fill="rgba(168,85,247,0.15)"
            stroke="#a855f7"
            :stroke-width="linie"
          />
          <circle
            v-for="(p, i) in sichtbar"
            :key="i"
            :cx="p.x" :cy="p.y" :r="griff"
            :fill="gezogen === i ? '#a855f7' : 'rgba(168,85,247,0.55)'"
            stroke="#fff"
            :stroke-width="linie"
          />
        </svg>
        <canvas
          v-show="gezogen >= 0"
          ref="lupe"
          width="240" height="240"
          class="absolute top-8 w-28 h-28 rounded-full border-2 border-white shadow-lg pointer-events-none"
          :class="lupeRechts ? 'right-8' : 'left-8'"
        />
      </div>
    </div>

    <div class="shrink-0 px-3 sm:px-4 pb-3 space-y-3">
      <p class="text-xs text-white/60 text-center">{{ L('hinweis') }}</p>
      <div class="flex items-center gap-2">
        <button class="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-sm font-bold cursor-pointer" @click="links">
          <RotateCcw class="w-4 h-4" />
          {{ L('links') }}
        </button>
        <div class="flex-1 flex items-center gap-1 min-w-0">
          <button class="p-2 rounded-xl hover:bg-white/10 cursor-pointer" :aria-label="L('weniger')" :title="L('weniger')" @click="feinSetzen(fein - 0.1)"><Minus class="w-4 h-4" /></button>
          <input
            type="range" :min="-5" :max="5" step="0.1"
            :value="fein"
            :aria-label="L('fein')"
            class="flex-1 min-w-0 accent-purple-500"
            @input="feinSetzen(Number($event.target.value))"
          />
          <button class="p-2 rounded-xl hover:bg-white/10 cursor-pointer" :aria-label="L('mehr')" :title="L('mehr')" @click="feinSetzen(fein + 0.1)"><Plus class="w-4 h-4" /></button>
          <span class="w-14 text-right text-sm font-bold tabular-nums">{{ feinText }}</span>
        </div>
      </div>
      <div class="flex flex-wrap items-center justify-end gap-2">
        <button class="mr-auto px-3 py-2 rounded-xl text-sm font-bold text-white/80 hover:bg-white/10 cursor-pointer" @click="zuruecksetzen">{{ L('zuruecksetzen') }}</button>
        <BaseButton v-if="!letztes" variant="secondary" :disabled="!breite" @click="emit('rest', ergebnis())">{{ L('restAutomatisch') }}</BaseButton>
        <BaseButton :disabled="!breite" @click="emit('weiter', ergebnis())">{{ letztes ? L('uebernehmen') : L('weiter') }}</BaseButton>
      </div>
    </div>
  </div>
</template>
