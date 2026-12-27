<script setup>
/*
 * Die Startseite — dieselben Kacheln wie in der Webapp (HomeDashboard aus dem
 * Paket): Termine dieser Woche, zuletzt bearbeitete Notizen, Suche im
 * Adressbuch. Für alle stehen immer alle Kacheln da; eine Auswahl gibt es
 * nicht, damit die Einstellungen übersichtlich bleiben.
 */
import { computed } from 'vue';
import HomeDashboard from '@oberflaeche/start/HomeDashboard.vue';
import { lokaleStartQuelle } from '../quellen/start';
import { zielUebersetzen } from './startZiel';

const props = defineProps({ kacheln: { type: Array, default: () => [] } });
const emit = defineEmits(['oeffnen']);

const quelle = lokaleStartQuelle();

// Nur, wofür start_uebersicht (startuebersicht.rs) Daten liefert. Die Nachrichten kommen
// aus mehreren Quellen (Direkt, Matrix, E-Mail) und haben noch keine
// Kachel-Daten -- als Widget stünde dort nichts. Reihenfolge der Registry.
const OHNE_WIDGET = ['messages'];
const moduleIds = computed(() => props.kacheln.map((k) => k.id).filter((id) => !OHNE_WIDGET.includes(id)));

// Was ein Klick auf eine Kachel meint, übersetzt startZiel.js.
function oeffnen(ziel) {
    const wohin = zielUebersetzen(ziel);
    if (wohin) emit('oeffnen', ...wohin);
}
</script>

<template>
  <HomeDashboard :module-ids="moduleIds" :data-source="quelle" @oeffnen="oeffnen" />
</template>
