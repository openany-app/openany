<script setup>
// Das Board eines Hubs, geöffnet (docs/plan-whiteboard.md; eines je Hub) --
// die Fläche selbst ist BoardFlaeche.vue, hier steht, was am Hub hängt:
//
// Jedes Mitglied zeichnet und speichert seine Fassung; die App führt die
// Fassungen aller je Element zusammen. Gemeinsam zeichnen (W3b) über die
// Sitzung des Hubs (umgebung `whiteboardSitzung`). Einbinden (W2): geteilte
// Bilder erscheinen als Bild, Notizen und Dateien als Karte; die Bilder kommen
// beim Öffnen aus der Freigabe, eine Karte öffnet ihren Inhalt darüber
// (umgebung `whiteboardVerweis`).
import { shallowRef } from 'vue';
import { useI18n } from 'vue-i18n';
import { api, whiteboardVerweis, whiteboardSitzung } from '../umgebung';
import BoardFlaeche from './BoardFlaeche.vue';
import WhiteboardEinbinden from './WhiteboardEinbinden.vue';

const props = defineProps({
  projectId: { type: [Number, String], required: true },
  // Antwort von api.getBoard: uuid, inhalt, geaendert
  start: { type: Object, required: true },
});
const emit = defineEmits(['zurueck']);
const { t } = useI18n();

const VerweisAnsicht = shallowRef(whiteboardVerweis());
const oeffnen = whiteboardSitzung();

const schreiben = (inhalt, sitzung) => (sitzung
  ? sitzung.speichern('', JSON.stringify(inhalt))
  : api.saveBoard(props.projectId, inhalt));
const sitzungOeffnen = oeffnen
  ? (ausgangstext) => oeffnen({ projekt: String(props.projectId), uuid: props.start.uuid, ausgangstext })
  : null;
const bildHolen = async (verweis) => (await api.getWhiteboardBild(props.projectId, verweis.freigabe, verweis.uuid)).data;
</script>

<template>
  <BoardFlaeche :titel="t('planning.board.titel')" :anfang="start.inhalt?.elements ?? []"
    :schreiben="schreiben" :sitzung-oeffnen="sitzungOeffnen" :bild-holen="bildHolen"
    @zurueck="emit('zurueck')">
    <template #einbinden="{ einfuegen, schliessen }">
      <WhiteboardEinbinden :project-id="projectId" @einfuegen="einfuegen" @close="schliessen" />
    </template>
    <template v-if="VerweisAnsicht" #verweis="{ verweis, schliessen }">
      <component :is="VerweisAnsicht" :projekt="String(projectId)" :verweis="verweis" @close="schliessen" />
    </template>
  </BoardFlaeche>
</template>
