<script setup>
/*
 * DIE ÜBERSICHT DES SPEICHERS -- solange kein Reiter gewählt ist: Dateien,
 * Medien und Dokumente untereinander, wie die Liste „Geteilt“ in einem Hub.
 * Je Bereich eine Kopfzeile (Symbol, Titel, rechts die Knöpfe aus dem Slot
 * mit dem Namen des Bereichs) und darunter die Ordner, Alben und Akten der
 * obersten Ebene, zuletzt, was in keinem davon liegt.
 *
 * Ein Klick meldet `oeffnen` mit dem Ziel: `{ tab, ordner }` bzw.
 * `{ tab, album }`, `null` für die oberste Ebene. „+ Neu“ oben rechts --
 * wo im Hub „+ Teilen“ steht -- meldet `neu`.
 */
import { ref, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { Archive, FileText, Folder, Image as ImageIcon, Images, Loader2, Plus } from 'lucide-vue-next';
import BaseButton from '../base/BaseButton.vue';
import Willkommen from '../base/Willkommen.vue';
import BehaelterZeile from '../container/BehaelterZeile.vue';
import { albumZeile } from '../galerie/albumZeile';

const props = defineProps({
  // Die Quellen der Arbeitsflächen (DateiArbeitsflaeche, GalerieArbeitsflaeche).
  dateien: { type: Object, required: true },
  galerie: { type: Object, required: true },
});
const emit = defineEmits(['oeffnen', 'neu']);
const { t } = useI18n();

const inhalt = ref(null); // { files, gallery, documents }: je { behaelter, lose }

async function dateiBereich(zone) {
  const res = await props.dateien.getFiles(null, 1, zone);
  const alle = res.data.files ?? [];
  return {
    behaelter: alle.filter((d) => d.type === 'folder'),
    lose: alle.filter((d) => d.type !== 'folder').length,
  };
}

async function medienBereich() {
  const [alben, bilder] = await Promise.all([props.galerie.getAlbums(1), props.galerie.getGalleryMedia(1)]);
  return { behaelter: alben.data.items ?? [], lose: (bilder.data.items ?? []).length };
}

async function neuLaden() {
  const [files, gallery, documents] = await Promise.all([dateiBereich('files'), medienBereich(), dateiBereich('documents')]);
  inhalt.value = { files, gallery, documents };
}
onMounted(neuLaden);
defineExpose({ neuLaden });

const ordnerZeile = (o, icon) => ({
  icon,
  name: o.name,
  behalten: Boolean(o.behalten),
  aufServer: Boolean(o.auf_server || o.auf_server_geerbt),
});

// Willkommen je leerem Bereich: Text unter common.willkommen, Ziel in der Hilfe.
const WILLKOMMEN = {
  files: { text: 'dateien', ziel: 'files-dateien' },
  gallery: { text: 'medien', ziel: 'files-galerie' },
  documents: { text: 'dokumente', ziel: 'files-dokumente' },
};
const BEREICHE = [
  {
    id: 'files', icon: Folder, titel: () => t('files.title'),
    zeile: (o) => ordnerZeile(o, Folder),
    lose: (n) => ({ icon: FileText, name: t('app.speicherAnsicht.ohneOrdner'), hinweis: t('app.teilen.dateien', n) }),
    ziel: (id) => ({ tab: 'files', ordner: id }),
  },
  {
    id: 'gallery', icon: ImageIcon, titel: () => t('albums.albums.title'),
    zeile: (a) => albumZeile(a, t),
    lose: (n) => ({ icon: Images, name: t('albums.albums.rootImages'), hinweis: t('app.teilen.bilder', n) }),
    ziel: (id) => ({ tab: 'gallery', album: id }),
  },
  {
    id: 'documents', icon: FileText, titel: () => t('documents.title'),
    zeile: (o) => ordnerZeile(o, Archive),
    lose: (n) => ({ icon: FileText, name: t('app.speicherAnsicht.ohneAkte'), hinweis: t('app.teilen.dateien', n) }),
    ziel: (id) => ({ tab: 'documents', ordner: id }),
  },
];
</script>

<template>
  <div class="space-y-4 sm:space-y-6">
    <div class="flex justify-end px-3 sm:px-1 md:px-6 lg:px-8 pt-2">
      <BaseButton groesse="kopf" @click="emit('neu')">
        <Plus class="w-4 h-4" /> {{ t('app.speicherAnsicht.neu.knopf') }}
      </BaseButton>
    </div>

    <section v-for="b in BEREICHE" :key="b.id" class="space-y-2">
      <div class="flex items-center gap-2 px-3 sm:px-1 md:px-6 lg:px-8 pt-2">
        <component :is="b.icon" class="w-4 h-4 text-marke shrink-0" />
        <h2 class="text-xs font-bold uppercase tracking-wider text-leise truncate">{{ b.titel() }}</h2>
        <div class="ml-auto flex items-center gap-2 shrink-0">
          <slot :name="b.id" />
        </div>
      </div>

      <div class="karte kasten-randlos divide-y divide-linie overflow-hidden">
        <div v-if="!inhalt" class="flex justify-center py-4"><Loader2 class="w-5 h-5 animate-spin text-leise" /></div>
        <template v-else>
          <BehaelterZeile v-for="o in inhalt[b.id].behaelter" :key="o.id" v-bind="b.zeile(o)" @open="emit('oeffnen', b.ziel(o.id))" />
          <BehaelterZeile v-if="inhalt[b.id].lose" v-bind="b.lose(inhalt[b.id].lose)" @open="emit('oeffnen', b.ziel(null))" />
          <Willkommen v-if="!inhalt[b.id].behaelter.length && !inhalt[b.id].lose" klein v-bind="WILLKOMMEN[b.id]" />
        </template>
      </div>
    </section>
  </div>
</template>
