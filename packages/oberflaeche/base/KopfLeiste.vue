<script setup>
// Die feste Leiste unter dem Menü (siehe kopfleiste.js). Der Inhalt steht auf
// derselben Breite wie das Menü darüber; Fläche und Linie reichen bis an die
// Ränder.
import { inject } from 'vue';
import { KOPFLEISTE_ZIEL, KOPFLEISTE_VOR_ORT } from './kopfleiste';

const vorOrt = inject(KOPFLEISTE_VOR_ORT, false);
</script>

<template>
  <!-- `defer`: Das Ziel steht in der Schale, die beim ersten Aufbau
       noch nicht im Dokument hängt. -->
  <Teleport defer :to="KOPFLEISTE_ZIEL" :disabled="vorOrt">
    <div class="bg-flaeche border-b border-linie transition-colors duration-300"
         :class="{ 'sticky top-0 z-20': vorOrt }">
      <div class="max-w-seite mx-auto px-3 sm:px-6 lg:px-8">
        <slot />
      </div>
    </div>
  </Teleport>
</template>
