<script setup>
/*
 * Die Galerie — Alben-Kacheln und Bilder ohne Album, darin eingebettet die
 * Albumansicht.
 *
 * dataSource:
 *   getAlbums(seite)                  → { data: { items, next_page } }
 *   getAlbum(id)                      → { data: { id, name, media, children, breadcrumb, depth } }
 *   createAlbum({ name, parent_id })
 *   updateAlbum(id, { parent_id })
 *   getAlbumTree()                    → { data: { albums } }
 *   deleteAlbum(id)
 *   uploadMedia(albumId, datei, { fortschritt })
 *   deleteMedia(albumId, bildId)
 *   getGalleryMedia(seite)            → { data: { items, next_page } }
 *   uploadGalleryMedia(datei, { fortschritt })
 *   deleteGalleryMedia(bildId)
 *   bildUrl(bild, albumId|null)       Adresse des Originals
 *   vorschauUrl(bild, albumId|null)   Adresse der Vorschau
 *   bildHerunterladen(bild, albumId)  optional
 *   albumHerunterladen(album)         optional — ZIP
 *   bildVorbereiten(bild)             optional — vor dem Zeigen des Originals
 *   uebernahme                        optional — viele Dateien übernehmen (useUebernahme.js)
 *   fotosVomGeraet                    optional — Fotos des Geräts übernehmen (FotosVomGeraet.vue);
 *                                     dann wird „Hinzufügen“ ein Menü
 *
 * `teilen`: Kachel-Aktion „In Projekt freigeben" zeigen; die Arbeitsfläche
 * meldet dann `teilen` mit dem Album, den Dialog stellt die Anwendung.
 */
import { ref, computed, nextTick, onMounted, watch } from 'vue';
import { istVideo } from './videoStandbild';
import { istTon } from './ton';
import { useI18n } from 'vue-i18n';
import BaseModal from '../base/BaseModal.vue';
import KameraKnopf from '../base/KameraKnopf.vue';
import TonAufnahme from './TonAufnahme.vue';
import BaseButton from '../base/BaseButton.vue';
import Willkommen from '@oberflaeche/base/Willkommen.vue';
import ModuleHeader from '../base/ModuleHeader.vue';
import UebernahmeZeile from '../base/UebernahmeZeile.vue';
import AblageRahmen from '../base/AblageRahmen.vue';
import AktionenMenue from '../container/AktionenMenue.vue';
import FotosVomGeraet from './FotosVomGeraet.vue';
import NeueFotosAutomatisch from './NeueFotosAutomatisch.vue';
import { useUebernahme } from '../composables/useUebernahme';
import BehaelterZeile from '../container/BehaelterZeile.vue';
import { albumZeile } from './albumZeile';
import MediaGrid from './MediaGrid.vue';
import AlbumAnsicht from './AlbumAnsicht.vue';
import BilderVerschieben from './BilderVerschieben.vue';
import { Image as ImageIcon, Camera, Loader2, Plus, Upload, Smartphone, RefreshCw } from 'lucide-vue-next';
import AuswahlMenue from '../base/AuswahlMenue.vue';
import { useToast } from '../composables/useToast';
import { useConfirm } from '../composables/useConfirm';

const props = defineProps({
  dataSource: { type: Object, required: true },
  // Gleich hierhin: { album, bild? } -- das Album aufschlagen, ohne Album
  // die oberste Ebene; mit `bild` dort gleich dieses Bild. Etwa ein Treffer
  // der Suche oder ein Eintrag auf der Startseite.
  oeffnen: { type: Object, default: null },
  teilen: { type: Boolean, default: false },
  // (album, neuLaden) => weitere Kachel-Aktionen (Programm: „behalten").
  albumAktionen: { type: Function, default: null },
  // (bild, neuLaden) => eine Aktion für die große Ansicht (Programm: „auf den Server").
  bildAktion: { type: Function, default: null },
});
const emit = defineEmits(['album', 'teilen', 'geoeffnet']);

const { t } = useI18n();
const toast = useToast();
const { confirmDelete } = useConfirm();
const quelle = props.dataSource;
// Hinzufügen legt auf diesem Gerät ab.
const hinzufuegenText = computed(() => t('albums.detail.lokal.upload'));

const albums = ref([]);
const isLoading = ref(true);
const errorMessage = ref('');

const zuVerschieben = ref(null);
const currentAlbumId = ref(null);
const openAlbum = (id) => { currentAlbumId.value = id; };
const closeAlbum = () => { currentAlbumId.value = null; fetchRoot(); };
watch(currentAlbumId, (id) => emit('album', id));

const albumsNextPage = ref(null);
const galleryNextPage = ref(null);
const loadingMore = ref(false);

const isCreateModalOpen = ref(false);
const isSubmitting = ref(false);
const newAlbumForm = ref({ name: '' });

const fehlertext = (err, sonst) => err?.response?.data?.message || (typeof err === 'string' ? err : '') || sonst;

// `still`: ohne Ladekreis -- die Übernahme meldet sich alle paar Sekunden.
const fetchAlbums = async ({ reset = true, still = false } = {}) => {
  const page = reset ? 1 : albumsNextPage.value;
  if (page == null) return;
  if (reset && !still) isLoading.value = true;
  errorMessage.value = '';
  try {
    const response = await quelle.getAlbums(page);
    albums.value = reset ? response.data.items : [...albums.value, ...response.data.items];
    albumsNextPage.value = response.data.next_page;
  } catch (err) {
    console.error('Failed to load albums:', err);
    errorMessage.value = t('albums.albums.loadFailed');
  } finally {
    isLoading.value = false;
  }
};
const loadMoreAlbums = async () => {
  loadingMore.value = true;
  try { await fetchAlbums({ reset: false }); } finally { loadingMore.value = false; }
};

const rootImages = ref([]);
const fetchRootImages = async ({ reset = true } = {}) => {
  const page = reset ? 1 : galleryNextPage.value;
  if (page == null) return;
  try {
    const res = await quelle.getGalleryMedia(page);
    rootImages.value = reset ? res.data.items : [...rootImages.value, ...res.data.items];
    galleryNextPage.value = res.data.next_page;
  } catch (err) {
    console.error('Failed to load gallery media:', err);
  }
};
const loadMoreRootImages = async () => {
  loadingMore.value = true;
  try { await fetchRootImages({ reset: false }); } finally { loadingMore.value = false; }
};

const fetchRoot = () => Promise.all([fetchAlbums(), fetchRootImages()]);

// Mit einem Ziel lädt das Ziel (unten), sonst hier.
onMounted(() => { if (!props.oeffnen) fetchRoot(); });

// Das Bild, das nach dem Aufschlagen gleich groß erscheinen soll.
const startBild = ref(null);
const wurzelRaster = ref(null);
// Die Auswahl des Rasters (MediaGrid, defineExpose) für „Auswählen ▾“ am Desktop.
const rasterAuswahl = computed(() => (wurzelRaster.value?.auswahl?.waehlbare?.length ? wurzelRaster.value.auswahl : null));
watch(() => props.oeffnen, async (ziel) => {
  if (!ziel) return;
  startBild.value = ziel.bild ?? null;
  if (ziel.album) openAlbum(ziel.album);
  else {
    currentAlbumId.value = null;
    await fetchRoot();
    if (startBild.value) {
      await nextTick();
      wurzelRaster.value?.openImage(startBild.value);
      startBild.value = null;
    }
  }
  emit('geoeffnet');
}, { immediate: true });

const rootMediaUrl = (image) => quelle.bildUrl(image, null);
const rootThumbUrl = (image) => quelle.vorschauUrl(image, null);
const downloadRootImage = (image) => quelle.bildHerunterladen?.(image, null);
const vorbereiten = quelle.bildVorbereiten ? (image) => quelle.bildVorbereiten(image) : null;
const standbildNachreichen = quelle.vorschauNachreichen ? (image, e) => quelle.vorschauNachreichen(image, e) : null;
const loescheBilder = async (bilder) => {
  if (!(await confirmDelete(t('albums.detail.confirmDeleteImages', { count: bilder.length })))) return false;
  try {
    for (const b of bilder) await quelle.deleteGalleryMedia(b.id);
  } catch {
    toast.error(t('albums.detail.deleteImageFailed'));
  }
  await fetchRoot();
  return true;
};
const deleteRootImage = async (image) => {
  if (!(await confirmDelete(t('albums.detail.confirmDeleteImage')))) return false;
  try {
    await quelle.deleteGalleryMedia(image.id);
    rootImages.value = rootImages.value.filter((m) => m.id !== image.id);
    return true;
  } catch (err) {
    toast.error(t('albums.detail.deleteImageFailed'));
    return false;
  }
};

const fileInput = ref(null);
const isUploading = ref(false);
const fortschritt = ref(null);
const { uebernehmen } = useUebernahme(quelle.uebernahme);
// Unter Android: „Hinzufügen ▾“ mit „Fotos vom Gerät übernehmen“ (Skizze B).
const vomGeraetOffen = ref(false);
const automatischOffen = ref(false);
const hinzufuegenMenue = computed(() => [
  { key: 'dateien', icon: Upload, title: t('albums.vomGeraet.dateien'), onClick: () => triggerUpload() },
  { key: 'geraet', icon: Smartphone, title: t('albums.vomGeraet.titel'), onClick: () => { vomGeraetOffen.value = true; } },
  { key: 'automatisch', icon: RefreshCw, title: t('albums.automatisch.titel'), onClick: () => { automatischOffen.value = true; } },
]);
const triggerUpload = async () => {
  if (!(await uebernehmen('galerie'))) fileInput.value.click();
};

/*
 * Für die Übersicht des Speichers: dasselbe Hinzufügen wie hier, immer auf
 * der obersten Ebene. Ist ein Album offen, erst zurück -- Auswahlfeld und
 * Dialoge stehen nur dort.
 */
async function obenAus(aktion) {
  if (currentAlbumId.value) {
    closeAlbum();
    await nextTick();
  }
  aktion();
}
defineExpose({
  neuLaden: fetchRoot,
  hinzufuegen: () => obenAus(triggerUpload),
  neuesAlbum: () => obenAus(() => { isCreateModalOpen.value = true; }),
  // Unter Android ein Menü (Fotos vom Gerät …), sonst `null`.
  hinzufuegenMenue: computed(() => (quelle.fotosVomGeraet
    ? hinzufuegenMenue.value.map((a) => ({ ...a, onClick: () => obenAus(a.onClick) }))
    : null)),
  // `album`: hinein und es danach aufschlagen (nach „+ Neu“).
  ablegen: (dateien, { kamera = false, album = null } = {}) => obenAus(async () => {
    if (dateien.length) await handleFileChange({ target: { files: dateien }, kamera, album });
    if (album) openAlbum(album);
  }),
});
const handleFileChange = async (event) => {
  const files = event.target.files;
  if (!files.length) return;
  isUploading.value = true;
  try {
    // Ein genanntes Album (nach „+ Neu“), sonst landen Kamerafotos im Album
    // „Kamera": Was in keinem Album liegt, kommt in keinen Abgleich.
    const zielAlbum = event.album
      ?? (event.kamera && quelle.kameraAlbum ? await quelle.kameraAlbum(t('albums.kameraAlbum')) : null);
    for (let i = 0; i < files.length; i++) {
      if (!files[i].type.startsWith('image/') && !istVideo(files[i]) && !istTon(files[i])) {
        toast.error(t('albums.detail.skippedNonImage', { name: files[i].name }));
        continue;
      }
      fortschritt.value = null;
      const optionen = { fortschritt: (anteil) => { fortschritt.value = anteil; } };
      if (zielAlbum) {
        await quelle.uploadMedia(zielAlbum, files[i], optionen);
      } else {
        const res = await quelle.uploadGalleryMedia(files[i], optionen);
        rootImages.value.unshift(res.data);
      }
    }
    if (zielAlbum) await fetchAlbums();
  } catch (err) {
    toast.error(fehlertext(err, t('albums.detail.uploadFailed')));
  } finally {
    isUploading.value = false;
    fortschritt.value = null;
    event.target.value = null;
  }
};

const submitNewAlbum = async () => {
  if (!newAlbumForm.value.name.trim()) return;
  isSubmitting.value = true;
  try {
    const res = await quelle.createAlbum(newAlbumForm.value);
    albums.value.unshift(res.data);
    isCreateModalOpen.value = false;
    newAlbumForm.value = { name: '' };
  } catch (err) {
    console.error('Failed to create:', err);
    toast.error(t('albums.albums.createFailed'));
  } finally {
    isSubmitting.value = false;
  }
};

// Herunterladen, Verschieben und Löschen eines Albums stehen im geöffneten
// Album unter „Aktionen" (AlbumAnsicht).
</script>

<template>
  <AlbumAnsicht
    v-if="currentAlbumId"
    :album-id="currentAlbumId"
    :data-source="quelle"
    :teilen="teilen"
    :hinzufuegen-text="hinzufuegenText"
    :album-aktionen="albumAktionen"
    :bild-aktion="bildAktion"
    :bild="startBild"
    @bild-gezeigt="startBild = null"
    @open="openAlbum"
    @root="closeAlbum"
    @teilen="(a) => emit('teilen', a)"
  />

  <AblageRahmen v-else :uebernahme="quelle.uebernahme ?? null" zone="galerie" class="randlos-stapel space-y-1 sm:space-y-6 md:space-y-2">
    <ModuleHeader :icon="ImageIcon" :fest="false">
      <div class="flex items-center gap-2 sm:gap-3">
        <AuswahlMenue v-if="rasterAuswahl" :auswahl="rasterAuswahl" :filter="wurzelRaster.filter" class="hidden md:flex" />
        <BaseButton groesse="kopf" variant="secondary" @click="isCreateModalOpen = true">
          <Plus class="w-4 h-4" />
          <span>{{ t('albums.albums.album') }}</span>
        </BaseButton>
        <input type="file" ref="fileInput" class="hidden" multiple @change="handleFileChange" />
          <KameraKnopf arten="foto-video" :disabled="isUploading" @aufgenommen="(dateien) => handleFileChange({ target: { files: dateien }, kamera: true })" />
          <TonAufnahme :aufnehmer="quelle.tonAufnehmer ?? null" :aufnahme-album="quelle.kameraAlbum" :disabled="isUploading" @gespeichert="fetchAlbums()" />
        <AktionenMenue v-if="quelle.fotosVomGeraet && !isUploading" :actions="hinzufuegenMenue" :label="hinzufuegenText" :icon="Upload" />
        <BaseButton v-else variant="secondary" @click="triggerUpload" :disabled="isUploading" groesse="kopf">
          <Loader2 v-if="isUploading" class="w-4 h-4 animate-spin" />
          <Upload v-else class="w-4 h-4" />
          <span>{{ hinzufuegenText }}<template v-if="isUploading && fortschritt !== null"> {{ Math.round(fortschritt * 100) }} %</template></span>
        </BaseButton>
      </div>
    </ModuleHeader>

    <UebernahmeZeile :uebernahme="quelle.uebernahme ?? null" @neu="fetchAlbums({ still: true }); fetchRootImages()" />
    <FotosVomGeraet v-if="vomGeraetOffen" :quelle="quelle" @close="vomGeraetOffen = false" />
    <NeueFotosAutomatisch v-if="automatischOffen" :quelle="quelle" @close="automatischOffen = false" />

    <div v-if="errorMessage" class="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm font-medium">
      {{ errorMessage }}
    </div>

    <div v-if="isLoading" class="flex justify-center items-center py-20">
      <Loader2 class="w-10 h-10 text-marke animate-spin" />
    </div>

    <Willkommen v-else-if="albums.length === 0 && rootImages.length === 0 && !errorMessage" kasten :icon="Camera" text="medien" ziel="files-galerie">
      <BaseButton @click="isCreateModalOpen = true">
        <Plus class="w-4 h-4" /> {{ t('albums.albums.createAlbum') }}
      </BaseButton>
    </Willkommen>

    <template v-else>
      <!-- Alben als Zeilen, ohne Vorschaubilder. -->
      <div v-if="albums.length > 0" class="karte divide-y divide-linie overflow-hidden">
        <BehaelterZeile v-for="album in albums" :key="album.id" v-bind="albumZeile(album, t)" @open="openAlbum(album.id)" />
        <div v-if="albumsNextPage" class="text-center py-2">
          <button @click="loadMoreAlbums" :disabled="loadingMore" class="px-5 py-2 text-sm font-bold text-marke hover:bg-marke-leise rounded-xl disabled:opacity-50">{{ t('albums.albums.loadMoreAlbums') }}</button>
        </div>
      </div>

      <div v-if="rootImages.length > 0" class="space-y-3">
        <h3 v-if="albums.length > 0" class="text-sm font-bold uppercase tracking-wider text-slate-400 dark:text-slate-500 px-1">{{ t('albums.albums.rootImages') }}</h3>
        <MediaGrid
          ref="wurzelRaster"
          :images="rootImages"
          :media-url="rootMediaUrl"
          :thumb-url="rootThumbUrl"
          :download-image="downloadRootImage"
          :delete-image="deleteRootImage"
          :verschieben="quelle.moveMedia ? (bilder) => { zuVerschieben = bilder; } : null"
          :loesche-bilder="loescheBilder"
          :vorbereiten="vorbereiten"
          :standbild-nachreichen="standbildNachreichen"
          :video-oeffnen="quelle.videoOeffnen ?? null"
          :ton-laden="quelle.tonLaden ? (bild) => quelle.tonLaden(bild) : null"
        />
        <div v-if="galleryNextPage" class="text-center">
          <button @click="loadMoreRootImages" :disabled="loadingMore" class="px-5 py-2 text-sm font-bold text-marke hover:bg-marke-leise rounded-xl disabled:opacity-50">{{ t('common.more') }}</button>
        </div>
      </div>
    </template>

    <BaseModal v-if="isCreateModalOpen" :title="t('albums.albums.newAlbumTitle')" @close="isCreateModalOpen = false">
      <form @submit.prevent="submitNewAlbum" class="space-y-4">
        <div>
          <label class="block text-sm font-bold text-fliess mb-1.5">{{ t('albums.albums.name') }}</label>
          <input v-model="newAlbumForm.name" type="text" required autofocus :placeholder="t('albums.albums.namePlaceholder')"
                 class="w-full bg-vertieft border border-linie rounded-xl px-4 py-2.5 text-sm focus:ring-2 focus:ring-marke focus:border-marke outline-none transition-all dark:text-white">
        </div>
        <div class="pt-2 flex justify-end gap-3">
          <BaseButton variant="ghost" @click="isCreateModalOpen = false">{{ t('albums.albums.cancel') }}</BaseButton>
          <BaseButton type="submit" :loading="isSubmitting">{{ t('albums.albums.create') }}</BaseButton>
        </div>
      </form>
    </BaseModal>

    <BilderVerschieben
      v-if="zuVerschieben"
      :bilder="zuVerschieben"
      :quelle="quelle"
      @close="zuVerschieben = null"
      @verschoben="zuVerschieben = null; fetchRoot()"
    />
  </AblageRahmen>
</template>
