<script setup>
/*
 * Kalender — die Arbeitsfläche aus dem gemeinsamen Paket, mit der lokalen
 * SQLite dahinter: Monat und Woche, Serientermine, Kalender anlegen,
 * einfärben, ausblenden.
 *
 * Ohne `erweiterungen`: Abo-Link und Projekt-Einblendungen brauchen einen
 * Server und fehlen hier — mit ihren Knöpfen.
 */
import KalenderArbeitsflaeche from '@oberflaeche/kalender/KalenderArbeitsflaeche.vue';
import { lokaleKalenderQuelle } from '../quellen/kalender';

const props = defineProps({ start: { type: Object, default: null } });
const emit = defineEmits(['start-verbraucht']);

const quelle = lokaleKalenderQuelle();

// Von der Startseite: gleich dieser Termin (`{ termin, tag }`).
const fokusTermin = props.start?.termin ? { id: props.start.termin, tag: props.start.tag ?? null } : null;
if (fokusTermin) emit('start-verbraucht');
</script>

<template>
  <KalenderArbeitsflaeche :data-source="quelle" :fokus-termin="fokusTermin" />
</template>
