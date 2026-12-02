<script setup>
// EIN Menü-Eintrag, zwei Orte: das Profil-Menü am Schreibtisch und das
// Menü-Blatt auf dem Telefon. Die Liste dahinter ist dieselbe (App.vue,
// `menuEintraege`) -- sonst ergänzte, wer einen Punkt ergänzt, ihn nur an
// einer Stelle.
//
// Die beiden Orte sehen NICHT gleich aus, und das sollen sie auch nicht: Das
// Blatt hat Daumengröße (py-3), das Dropdown ist kompakt (py-2.5). Der
// Unterschied steckt in `variante` und sonst nirgends.
//
// Jeder Eintrag ist ein Knopf; die Anwendung reagiert auf `click`.
defineProps({
  eintrag: { type: Object, required: true }, // { id, label, icon, ton?, zaehler?, dreht? }
  variante: { type: String, default: 'blatt' }, // 'blatt' (mobil) | 'menue' (Desktop)
});

const GROESSE = {
  blatt: 'gap-3 px-4 py-3 rounded-xl',
  menue: 'gap-2.5 px-4 py-2.5',
};
const ICON = { blatt: 'w-4.5 h-4.5', menue: 'w-4 h-4' };
// `ton: 'warnung'` färbt Abmelden rot – der einzige Eintrag, der sich
// abhebt. Alles andere trägt den Fließtext-Ton.
const TON = {
  normal: 'text-fliess hover:bg-marke-leise',
  warnung: 'text-rose-600 dark:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-950/30',
};
</script>

<template>
  <button
    type="button"
    class="w-full flex items-center text-sm font-bold transition-colors cursor-pointer"
    :class="[GROESSE[variante], TON[eintrag.ton || 'normal']]"
  >
    <component :is="eintrag.icon" :class="[ICON[variante], eintrag.ton === 'warnung' ? '' : 'text-slate-400', eintrag.dreht ? 'animate-spin' : '']" />
    <span>{{ eintrag.label }}</span>
    <!-- Ungelesen-Zähler; heute nur an den Nachrichten. -->
    <span
      v-if="eintrag.zaehler"
      class="ml-auto min-w-[1.25rem] h-5 px-1.5 flex items-center justify-center text-[11px] font-extrabold bg-rose-500 text-white rounded-full"
    >{{ eintrag.zaehler }}</span>
  </button>
</template>
