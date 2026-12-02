<script setup>
// Eine Zeile für einen Behälter -- Ordner, Akte, Album -- in Listen ohne
// Vorschaubilder: Symbol, Name, darunter ein Hinweis (etwa die Anzahl). Ein
// Klick öffnet ihn. Pin und Wolke wie in der Dateiliste.
import { ChevronRight, Cloud, Pin } from 'lucide-vue-next';

defineProps({
  icon: { type: [Object, Function], required: true },
  name: { type: String, required: true },
  hinweis: { type: String, default: '' },
  behalten: { type: Boolean, default: false },
  aufServer: { type: Boolean, default: false },
});
defineEmits(['open']);
</script>

<template>
  <button type="button"
          class="w-full px-3 sm:px-4 py-3 flex items-center gap-3 text-left hover:bg-auflage cursor-pointer transition-colors"
          @click="$emit('open')">
    <component :is="icon" class="w-5 h-5 text-marke shrink-0" />
    <span class="min-w-0 flex-1">
      <span class="flex items-center gap-1.5 font-bold text-schrift min-w-0">
        <span class="truncate">{{ name }}</span>
        <Pin v-if="behalten" class="w-3.5 h-3.5 text-marke shrink-0" />
        <Cloud v-if="aufServer" class="w-3.5 h-3.5 text-marke shrink-0" />
      </span>
      <span v-if="hinweis" class="block text-xs text-leise truncate">{{ hinweis }}</span>
    </span>
    <ChevronRight class="w-4 h-4 text-leise shrink-0" />
  </button>
</template>
