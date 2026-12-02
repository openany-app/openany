<script setup>
// Gemeinsamer Kopf der Modul-Seiten (Speicher, Notizen, Kalender, Hubs …):
// links die Icon-Kachel, rechts ein Slot für die modul-eigenen
// Bedienelemente. Zentralisiert Größe, Abstände und Icon-Stil, damit die
// Köpfe überall gleich aussehen.
//
// Einen Modul-TITEL nimmt der Kopf bewusst nicht entgegen: Welches Modul
// offen ist, zeigt die Navigation.
import KopfLeiste from './KopfLeiste.vue';

defineProps({
  icon: { type: [Object, Function], required: true }, // lucide-Icon-Komponente
  // Der oberste Kopf einer Seite steht in der festen Leiste unter dem Menü.
  // Darunter gestapelte Köpfe (Speicher: Reiter, dann die Aktionen des
  // Bereichs) und eingebettete Arbeitsflächen bleiben eine Karte im Fluss.
  fest: { type: Boolean, default: true },
  // Die Icon-Kachel erst ab 480 px Breite zeigen -- für Köpfe, deren
  // Bedienelemente auf schmalen Telefonen den ganzen Platz brauchen (Kalender).
  iconNurBreit: { type: Boolean, default: false },
  // Mit Titel wird die Icon-Kachel ein Knopf und meldet `icon` (Speicher:
  // zurück zur Übersicht).
  iconTitel: { type: String, default: '' },
});
defineEmits(['icon']);
</script>

<template>
  <component :is="fest ? KopfLeiste : 'div'"
             :class="{ 'bg-flaeche border border-linie rounded-xl shadow-sm transition-colors duration-300': !fest }">
    <div class="flex flex-row items-center justify-between gap-2 sm:gap-4"
         :class="fest ? 'py-1.5' : 'p-3 sm:p-4'">
      <component :is="iconTitel ? 'button' : 'div'"
                 class="w-8 h-8 rounded-xl bg-marke text-white items-center justify-center shadow-lg shadow-marke/30 shrink-0"
                 :class="[iconNurBreit ? 'hidden min-[480px]:flex' : 'flex', { 'cursor-pointer': iconTitel }]"
                 v-bind="iconTitel ? { type: 'button', title: iconTitel, 'aria-label': iconTitel } : {}"
                 @click="iconTitel && $emit('icon')">
        <component :is="icon" class="w-4 h-4" />
      </component>
      <!-- Modul-Bedienelemente: EIN Wurzel-Element (die Zeile ist justify-between) -->
      <slot />
    </div>
  </component>
</template>
