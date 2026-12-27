<script setup>
// Gemeinsamer Kopf der Modul-Seiten (Speicher, Notizen, Kalender, Hubs …):
// rechts ein Slot für die modul-eigenen Bedienelemente. Zentralisiert Größe
// und Abstände, damit die Köpfe überall gleich aussehen.
//
// Die Module selbst tragen vorn KEINE Icon-Kachel (Tiffy, 09.12.2026): Welches
// Modul offen ist, zeigt die Navigation. Adressbuch und Nachrichten fehlen
// dort; sie bekommen eine eigene Zeile darüber mit Kachel und `titel`.
// Bereiche darunter (Speicher: Dateien, Medien, Dokumente) und die
// Einstellungen behalten ihre Kachel.
import KopfLeiste from './KopfLeiste.vue';

defineProps({
  icon: { type: [Object, Function], default: null }, // lucide-Icon-Komponente; ohne: keine Kachel
  // Ausgeschrieben neben der Kachel (Adressbuch, Nachrichten).
  titel: { type: String, default: '' },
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
    <div class="flex flex-row items-center gap-2 sm:gap-4"
         :class="[fest ? 'py-1.5' : 'p-3 sm:p-4', icon ? 'justify-between' : 'justify-end']">
      <component :is="iconTitel ? 'button' : 'div'" v-if="icon"
                 class="kopf-symbol w-8 h-8 rounded-xl bg-marke text-white items-center justify-center shadow-lg shadow-marke/30 shrink-0"
                 :class="[iconNurBreit ? 'hidden min-[480px]:flex' : 'flex', { 'cursor-pointer': iconTitel }]"
                 v-bind="iconTitel ? { type: 'button', title: iconTitel, 'aria-label': iconTitel } : {}"
                 @click="iconTitel && $emit('icon')">
        <component :is="icon" class="w-4 h-4" />
      </component>
      <span v-if="titel" class="flex-1 min-w-0 text-sm sm:text-base font-extrabold text-schrift tracking-tight truncate">{{ titel }}</span>
      <!-- Modul-Bedienelemente: EIN Wurzel-Element (die Zeile ist justify-between) -->
      <slot />
    </div>
  </component>
</template>
