<script setup>
/*
 * Ein Board in einer VOR ORT geteilten Mappe (boardnotiz.js) -- dieselbe
 * Fläche wie überall (BoardFlaeche.vue).
 *
 * BEARBEITEN wie eine Notiz dort (LokaleInhalte.vue): Zuerst der Sitzung
 * beim Gerät dessen beitreten, der die Mappe teilt -- dann zeichnen alle
 * zugleich, und gespeichert wird über die Sitzung. Kommt keine zustande
 * (ältere App drüben), speichert dieses Gerät selbst, mit Sperre; vor jedem
 * Schreiben wird mit dem Stand drüben je Element zusammengeführt.
 *
 * Ohne „bearbeiten“ nur zum Ansehen.
 */
import { onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import BoardFlaeche from '@oberflaeche/projekte/whiteboard/BoardFlaeche.vue';
import { boardLesen, boardText, istBoard, zusammenfuehren } from '@oberflaeche/notizen/boardnotiz';
import { useToast } from '@oberflaeche/composables/useToast';
import { sitzungOeffnen as oeffnen } from '../../sitzung';
import { projekteQuelle as quelle } from '../../quellen/projekte';

const props = defineProps({
  projekt: { type: String, required: true },
  // { id, titel, inhalt, bearbeitbar } aus projekt_geteilte_notiz
  notiz: { type: Object, required: true },
});
const emit = defineEmits(['close']);
const { t } = useI18n();
const toast = useToast();

const titel = props.notiz.titel || t('app.projekte.ohneTitel');

const sitzungOeffnen = props.notiz.bearbeitbar
  ? (ausgangstext) => oeffnen({ projekt: props.projekt, id: props.notiz.id, ausgangstext })
  : null;

// Ohne Sitzung: die Sperre drüben, einmal geholt -- { geraet, inhalt }.
let sperre = null;
let sperreFehlte = false;

async function schreiben(inhalt, sitzung) {
  if (sitzung) {
    await sitzung.speichern(props.notiz.titel ?? '', boardText(inhalt.elements));
    return;
  }
  if (!sperre) {
    try {
      sperre = await quelle.notizSperren(props.projekt, props.notiz.id);
    } catch (e) {
      // Einmal sagen, warum nicht gespeichert wird -- nicht bei jedem Strich.
      if (!sperreFehlte) toast.error(String(e));
      sperreFehlte = true;
      throw e;
    }
  }
  let elemente = inhalt.elements;
  try {
    const dort = (await quelle.geteilteNotiz(props.projekt, props.notiz.id))?.inhalt;
    if (istBoard(dort)) elemente = zusammenfuehren(elemente, boardLesen(dort));
  } catch {
    // Nicht zu lesen: Dann schreibt die eigene Fassung.
  }
  await quelle.notizSpeichern(props.projekt, props.notiz.id, sperre.geraet, props.notiz.titel ?? '', boardText(elemente));
}

async function entsperren() {
  if (!sperre) return;
  const { geraet } = sperre;
  sperre = null;
  // Läuft sonst spätestens nach 10 Minuten von selbst ab.
  await quelle.notizEntsperren(props.projekt, props.notiz.id, geraet).catch(() => {});
}

// BoardFlaeche speichert beim Schließen noch, dann kommt `zurueck`.
async function zurueck() {
  await entsperren();
  emit('close');
}
onBeforeUnmount(entsperren);
</script>

<template>
  <BoardFlaeche :titel="titel" :anfang="boardLesen(notiz.inhalt)" :nur-ansehen="!notiz.bearbeitbar"
    :schreiben="schreiben" :sitzung-oeffnen="sitzungOeffnen" :sitzungs-text="boardLesen"
    @zurueck="zurueck" />
</template>
