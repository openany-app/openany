<script setup>
/*
 * Die beiden Fortschritts- und Frage-Dialoge der Texterkennung, für jede
 * Hülle der Dateifläche gleich. Der Zustand kommt aus
 * `useTexterkennungImSpeicher` -- siehe dort.
 */
import DocumentIntakeModal from './DocumentIntakeModal.vue';
import ZuschnittDialog from './ZuschnittDialog.vue';

defineProps({
  texterkennung: { type: Object, required: true },
});
</script>

<template>
  <ZuschnittDialog
    v-if="texterkennung.bearbeiten.value"
    :key="texterkennung.bearbeiten.value.index"
    :datei="texterkennung.bearbeiten.value.bilder[texterkennung.bearbeiten.value.index]"
    :nummer="texterkennung.bearbeiten.value.index + 1"
    :gesamt="texterkennung.bearbeiten.value.bilder.length"
    @weiter="(e) => texterkennung.bearbeitetWeiter(e)"
    @rest="(e) => texterkennung.bearbeitetRest(e)"
    @abbrechen="texterkennung.bearbeitenAbbrechen()"
  />

  <DocumentIntakeModal
    v-if="texterkennung.frage.value || texterkennung.intakeStand.value"
    :frage="texterkennung.frage.value"
    :vorschlag="texterkennung.vorschlag.value"
    :stand="texterkennung.intakeStand.value"
    @einzeln="(name) => texterkennung.einzeln(name)"
    @zusammen="(name) => texterkennung.zusammen(name)"
    @abbrechen="texterkennung.umwandlungAbbrechen()"
  />

  <DocumentIntakeModal
    v-if="texterkennung.ocrStand.value"
    modus="pdf"
    :stand="texterkennung.ocrStand.value"
    @abbrechen="texterkennung.ocrAbbrechen()"
  />
</template>
