<script setup>
/*
 * Das Empfängerfeld beim Schreiben: Es sucht beim Tippen im Adressbuch.
 *
 * Vorgeschlagen werden nur Kontakte, die für den gewählten Weg etwas
 * hinterlegt haben (openany-Name, Matrix-ID, E-Mail-Adresse); wer dort nichts
 * hat, fehlt, damit die Liste kurz bleibt. Hat ein Kontakt zwei Einträge für
 * denselben Weg, steht jeder als eigene Zeile da.
 *
 * Nach der Wahl steht der Kontakt als Kärtchen im Feld. Freie Eingabe bleibt:
 * Was man tippt, ist schon der Empfänger, die letzte Zeile der Liste sagt es
 * nur ausdrücklich.
 *
 * `laden` liefert die Kontakte (wie getContacts: `{ data: [...] }`). Fehlt es,
 * ist das Feld ein gewöhnliches Textfeld.
 */
import { ref, computed, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { X } from 'lucide-vue-next';
import { passt } from '@oberflaeche/shared/textsuche';

const props = defineProps({
  modelValue: { type: String, default: '' },
  // openany | matrix | email
  weg: { type: String, required: true },
  laden: { type: Function, default: null },
});
const emit = defineEmits(['update:modelValue']);

const { t } = useI18n();
const TREFFER = 6;
const kennung = `empfaenger-${Math.random().toString(36).slice(2, 8)}`;

const kontakte = ref(null);
let laeuft = null;
const kontakteLaden = () => {
  if (kontakte.value || laeuft || !props.laden) return laeuft;
  laeuft = Promise.resolve(props.laden())
    .then((res) => { kontakte.value = res?.data ?? res ?? []; })
    .catch(() => { kontakte.value = []; });
  return laeuft;
};

// Je Kontakt und Eintrag des Weges eine Zeile.
const eintraege = computed(() => (kontakte.value ?? []).flatMap((k) => (k.channels ?? [])
  .filter((w) => w.kind === props.weg && w.value?.trim())
  .map((w) => ({ name: k.display_name || w.value.trim(), wert: w.value.trim(), id: `${k.id}:${w.value.trim()}` }))));

// Welcher Kontakt zum Wert gehört -- auch, wenn er von außen kam (aus dem
// Adressbuch, als Antwort).
const gewaehlt = computed(() => {
  const v = props.modelValue.trim();
  if (!v) return null;
  return eintraege.value.find((e) => e.wert.toLowerCase() === v.toLowerCase()) ?? null;
});
// Das Kärtchen steht, bis man es entfernt oder weitertippt.
const kaertchen = ref(true);
watch(() => props.modelValue, (v) => { if (v) kontakteLaden(); }, { immediate: true });

const offen = ref(false);
const aktiv = ref(0);
const eingabe = computed(() => props.modelValue.trim());
const treffer = computed(() => {
  const q = eingabe.value;
  if (!q) return [];
  return eintraege.value.filter((e) => passt(`${e.name} ${e.wert}`, q)).slice(0, TREFFER);
});
// Die Zeile „… verwenden“: nur, wenn die Eingabe nicht schon ein Treffer ist.
const frei = computed(() => eingabe.value && !treffer.value.some((e) => e.wert.toLowerCase() === eingabe.value.toLowerCase()));
const zeilen = computed(() => treffer.value.length + (frei.value ? 1 : 0));
watch(treffer, () => { aktiv.value = 0; });

function tippen(event) {
  kaertchen.value = false;
  emit('update:modelValue', event.target.value);
  kontakteLaden();
  offen.value = true;
}
function waehlen(e) {
  emit('update:modelValue', e.wert);
  kaertchen.value = true;
  offen.value = false;
}
function freiUebernehmen() {
  kaertchen.value = false;
  offen.value = false;
}
function entfernen() {
  emit('update:modelValue', '');
  kaertchen.value = false;
}
function taste(event) {
  if (!offen.value || !zeilen.value) return;
  if (event.key === 'ArrowDown') { aktiv.value = (aktiv.value + 1) % zeilen.value; event.preventDefault(); }
  else if (event.key === 'ArrowUp') { aktiv.value = (aktiv.value - 1 + zeilen.value) % zeilen.value; event.preventDefault(); }
  else if (event.key === 'Enter') {
    event.preventDefault();
    if (aktiv.value < treffer.value.length) waehlen(treffer.value[aktiv.value]);
    else freiUebernehmen();
  } else if (event.key === 'Escape') { offen.value = false; }
}
// Verzögert, damit ein Tipp in die Liste vor dem Schließen ankommt.
const verlassen = () => setTimeout(() => { offen.value = false; }, 150);
</script>

<template>
  <!-- Kein <label>: Es leitete Klicks aufs Kärtchen an dessen ✕-Knopf weiter. -->
  <div class="block space-y-1.5">
    <span :id="kennung" class="block text-sm font-bold text-fliess">{{ t('settings.messages.recipient') }}</span>

    <div v-if="gewaehlt && kaertchen"
         class="w-full flex items-center gap-2 px-3 py-2 bg-vertieft border border-linie rounded-xl">
      <span class="min-w-0 flex-1 flex items-center gap-2 px-2.5 py-1 rounded-lg bg-marke-leise text-sm">
        <span class="font-bold text-schrift truncate">{{ gewaehlt.name }}</span>
        <span class="text-leise truncate">· {{ gewaehlt.wert }}</span>
      </span>
      <button type="button" :title="t('settings.messages.recipientEntfernen')" :aria-label="t('settings.messages.recipientEntfernen')"
              class="p-1 text-leise hover:text-schrift hover:bg-auflage rounded-lg cursor-pointer shrink-0" @click.prevent="entfernen">
        <X class="w-4 h-4" />
      </button>
    </div>

    <div v-else class="relative">
      <input :value="modelValue" required autocorrect="off" autocapitalize="off" autocomplete="off"
             :type="weg === 'email' && !laden ? 'email' : 'text'"
             :placeholder="t(`settings.messages.recipientHint.${weg}`)"
             :aria-labelledby="kennung" role="combobox" :aria-expanded="offen && zeilen > 0" aria-autocomplete="list"
             class="w-full px-4 py-3 bg-vertieft border border-linie rounded-xl focus:ring-2 focus:ring-marke text-schrift font-medium text-sm"
             @input="tippen" @focus="kontakteLaden(); offen = true" @blur="verlassen" @keydown="taste" />

      <ul v-if="offen && zeilen > 0" role="listbox"
          class="absolute z-30 left-0 right-0 mt-1 karte shadow-xl py-1 max-h-72 overflow-y-auto">
        <li v-for="(e, i) in treffer" :key="e.id" role="option" :aria-selected="i === aktiv">
          <button type="button" class="w-full flex items-center justify-between gap-3 px-4 py-2 text-left text-sm cursor-pointer"
                  :class="i === aktiv ? 'bg-marke-leise' : 'hover:bg-auflage'"
                  @mousedown.prevent="waehlen(e)">
            <span class="font-bold text-schrift truncate">{{ e.name }}</span>
            <span class="text-leise truncate shrink-0 max-w-[50%]">{{ e.wert }}</span>
          </button>
        </li>
        <li v-if="frei" role="option" :aria-selected="aktiv === treffer.length"
            :class="treffer.length ? 'border-t border-linie mt-1 pt-1' : ''">
          <button type="button" class="w-full px-4 py-2 text-left text-sm text-fliess cursor-pointer"
                  :class="aktiv === treffer.length ? 'bg-marke-leise' : 'hover:bg-auflage'"
                  @mousedown.prevent="freiUebernehmen">
            {{ t(`settings.messages.recipientFrei.${weg}`, { eingabe }) }}
          </button>
        </li>
      </ul>
    </div>
  </div>
</template>
