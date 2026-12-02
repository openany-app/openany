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

const props = defineProps({ kacheln: { type: Array, default: () => [] } });
const emit = defineEmits(['oeffnen']);

const quelle = lokaleStartQuelle();

// Nur, wofür start_uebersicht (lib.rs) Daten liefert. Die Nachrichten kommen
// aus mehreren Quellen (Direkt, Matrix, E-Mail) und haben noch keine
// Kachel-Daten -- als Widget stünde dort nichts. Reihenfolge der Registry.
const OHNE_WIDGET = ['messages'];
const moduleIds = computed(() => props.kacheln.map((k) => k.id).filter((id) => !OHNE_WIDGET.includes(id)));

/*
 * Ein Ziel der Webapp (`/notes?note=…`, `{ path: '/contacts', query }`) in
 * einen Ort dieses Programms übersetzen. Mehr als der Ort geht verloren —
 * eine bestimmte Notiz öffnet die Arbeitsfläche hier noch nicht von außen.
 */
const ORTE = { '/calendar': 'calendar', '/notes': 'notes', '/contacts': 'contacts', '/files': 'files', '/messages': 'messages', '/projects': 'projects' };
const REITER = { dokumente: 'documents', dateien: 'files', mediathek: 'gallery' };
function oeffnen(ziel) {
    const adresse = typeof ziel === 'string' ? ziel : ziel?.path ?? '';
    const pfad = adresse.split(/[?#]/)[0];
    const reiter = REITER[adresse.split('#')[1]];
    // Ein bestimmter Hub (`/projects/<id>`): die Hubs, mit ihm geöffnet.
    const hub = pfad.match(/^\/projects\/([^/]+)$/);
    if (hub) emit('oeffnen', 'projects', { projekt: decodeURIComponent(hub[1]) });
    else if (ORTE[pfad]) emit('oeffnen', ORTE[pfad], reiter ? { tab: reiter } : null);
}
</script>

<template>
  <HomeDashboard :module-ids="moduleIds" :data-source="quelle" @oeffnen="oeffnen" />
</template>
