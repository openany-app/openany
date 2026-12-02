<script setup>
/*
 * Speicher — Dateien und Dokumente, dieselbe Arbeitsfläche wie in der Webapp,
 * mit der lokalen SQLite und der Inhaltsablage dahinter (Phase 3, Stufe A).
 *
 * Die Reiter: Dateien · Medien · Dokumente. Ohne gewählten Reiter steht die
 * Übersicht da (SpeicherUebersicht.vue); ein Tipp auf den gewählten Reiter
 * oder auf das Symbol links führt zu ihr zurück. Rechts die Lupe: Sie sucht
 * über alle drei (SpeicherSuche.vue), ein Treffer führt in seinen Bereich.
 *
 * ÖFFNEN: Bilder, Text, Ton und Video zeigt die Webansicht selbst. Was sie
 * nicht kann (PDF, Office …), geht an ein anderes Programm — auf Android über
 * die Auswahl des Systems, am Schreibtisch an das Standardprogramm. Im
 * Betrachter steht „Mit anderem Programm öffnen" auch für alles andere.
 */
import { ref, computed, nextTick, watch, onMounted, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { Cloud, CloudOff, FileText, Folder as FolderIcon, Image as ImageIcon, Pin, PinOff, Search, Upload } from 'lucide-vue-next';
import { useToast } from '@oberflaeche/composables/useToast';
import { nachDemSchliessen } from '@oberflaeche/composables/verlaufsrahmen';
import ModuleHeader from '@oberflaeche/base/ModuleHeader.vue';
import ModulePage from '@oberflaeche/base/ModulePage.vue';
import BaseModal from '@oberflaeche/base/BaseModal.vue';
import BaseButton from '@oberflaeche/base/BaseButton.vue';
import KameraKnopf from '@oberflaeche/base/KameraKnopf.vue';
import AktionenMenue from '@oberflaeche/container/AktionenMenue.vue';
import TonAufnahme from '@oberflaeche/galerie/TonAufnahme.vue';
import DateiArbeitsflaeche from '@oberflaeche/speicher/DateiArbeitsflaeche.vue';
import SpeicherSuche from '@oberflaeche/speicher/SpeicherSuche.vue';
import SpeicherUebersicht from '@oberflaeche/speicher/SpeicherUebersicht.vue';
import WechselFrage from '@oberflaeche/speicher/WechselFrage.vue';
import NeuAnlegen from '@oberflaeche/speicher/NeuAnlegen.vue';
import { inhaltsleser } from '@oberflaeche/speicher/inhaltsleser';
import GalerieArbeitsflaeche from '@oberflaeche/galerie/GalerieArbeitsflaeche.vue';
import TexterkennungDialoge from '@oberflaeche/texterkennung/TexterkennungDialoge.vue';
import { useTexterkennungImSpeicher } from '@oberflaeche/texterkennung/useTexterkennungImSpeicher';
import { lokaleGalerieQuelle } from '../quellen/galerie';
import { lokaleDateienQuelle, dateiAlsBlob, dateiExternOeffnen, dateiHolen, behaltenSetzen, aufServerSetzen } from '../quellen/dateien';

const emit = defineEmits(['oeffnen', 'start-verbraucht']);
// Wer von einer Projekt-Freigabe kommt, bringt den Reiter mit (`{ tab }`).
const props = defineProps({ start: { type: Object, default: null } });
const { t } = useI18n();

const TABS = [
    { id: 'files', icon: FolderIcon, label: () => t('files.title') },
    { id: 'gallery', icon: ImageIcon, label: () => t('albums.albums.title') },
    { id: 'documents', icon: FileText, label: () => t('documents.title') },
];
// Der gewählte Reiter; `null` = die Übersicht.
const aktiv = ref(null);
const sucheOffen = ref(false);

function bereichWaehlen(id) {
    aktiv.value = id;
    sucheOffen.value = false;
}
const zurUebersicht = () => bereichWaehlen(null);
const reiterTippen = (id) => (aktiv.value === id && !sucheOffen.value ? zurUebersicht() : bereichWaehlen(id));

/*
 * DIE KNÖPFE DER ÜBERSICHT tun dasselbe wie die in den Bereichen, auf
 * deren oberster Ebene -- die Arbeitsfläche bietet sie dafür an
 * (`hinzufuegen`, `ablegen`, Medien auch `hinzufuegenMenue`). Danach steht
 * man im Bereich und sieht, was ankommt.
 */
const flaechen = { files: ref(null), gallery: ref(null), documents: ref(null) };
const uebersicht = ref(null);
function imBereich(tab, aktion) {
    bereichWaehlen(tab);
    aktion(flaechen[tab].value);
}
// Unter Android ist „Hinzufügen“ in den Medien ein Menü; erst die Wahl
// wechselt in den Bereich.
const medienMenue = computed(() => flaechen.gallery.value?.hinzufuegenMenue
    ?.map((a) => ({ ...a, onClick: () => imBereich('gallery', () => a.onClick()) })) ?? null);
/*
 * „+ NEU“: Album, Akte oder Ordner anlegen (was, sagt NeuAnlegen.vue) und
 * die gewählten Dateien hineinlegen -- in der Arbeitsfläche, damit man sieht,
 * was ankommt.
 */
const neuOffen = ref(false);
const neuLaeuft = ref(false);
async function neuAnlegen({ name, dateien, bereich }) {
    neuLaeuft.value = true;
    let ziel;
    try {
        ziel = bereich === 'gallery'
            ? { album: (await galerie.createAlbum({ name })).data.id }
            : { ordner: (await quelle.createFolder(null, name, bereich)).data };
    } catch (e) {
        toast.error(t('app.speicherAnsicht.neu.fehler', { grund: String(e) }));
        return;
    } finally {
        neuLaeuft.value = false;
    }
    // Erst den Dialog ganz schließen, dann hinein (siehe verlaufsrahmen.js).
    neuOffen.value = false;
    await nextTick();
    await nachDemSchliessen();
    imBereich(bereich, (f) => f.ablegen(dateien, ziel));
}

// Tonaufnahmen landen in ihrem Album, ohne dass man den Bereich wechselt.
function tonGespeichert() {
    flaechen.gallery.value?.neuLaden();
    uebersicht.value?.neuLaden();
}

/*
 * SPRUNG an eine Stelle: `{ tab, ordner?, datei? }` in Dateien und
 * Dokumenten, `{ tab, album? }` in den Medien. Die Arbeitsfläche des Reiters
 * nimmt ihn als `oeffnen` und meldet `geoeffnet`. Er kommt von außen
 * (`start`, etwa aus einer Hub-Freigabe) oder aus der Suche.
 */
const sprung = ref(null);
function springen(ziel) {
    bereichWaehlen(ziel.tab);
    sprung.value = ziel;
}

// Aus der gesammelten Frage: Übersicht und alle drei Bereiche neu, denn ein
// Ordner liegt jetzt woanders.
function nachSammelwechsel() {
    uebersicht.value?.neuLaden();
    for (const f of Object.values(flaechen)) f.value?.neuLaden();
}

// Ein Ordner ist eben zu den Medien bzw. Dokumenten gewechselt (S5): dorthin,
// wo er jetzt liegt.
function gewechselt({ id, nach }) {
    springen(nach === 'galerie' ? { tab: 'gallery', album: id } : { tab: 'documents', ordner: id });
}
const sprungFuer = (tab) => (sprung.value?.tab === tab ? sprung.value : null);

function vonAussen(s) {
    if (!s?.tab) return;
    if (s.datei) springen({ tab: s.tab, ordner: s.ordner ?? null, datei: s.datei });
    else bereichWaehlen(s.tab);
    emit('start-verbraucht');
}
vonAussen(props.start);
// Kommt der Sprung, während der Speicher schon offen ist, ändert sich nur
// `start` -- die Ansicht baut sich nicht neu.
watch(() => props.start, vonAussen);

/*
 * Ein Treffer der Suche: Ordner, Akten und Alben öffnen sich, eine Datei im
 * Betrachter, ein Bild in seinem Album. `zumWeg` führt stattdessen dorthin,
 * wo der Treffer liegt.
 */
function zuTreffer(f, { zumWeg = false } = {}) {
    const behaelter = f.type === 'folder';
    const hinein = behaelter && !zumWeg;
    const ziel = hinein ? f.id : (f.parent_id ?? null);
    if (f.bereich === 'gallery') springen({ tab: 'gallery', album: ziel });
    else springen({ tab: f.bereich, ordner: ziel, datei: behaelter || zumWeg ? undefined : f.id });
}

const betrachter = ref(null); // { datei, url, art } | { datei, fehler }

function zeigbar(datei) {
    const mime = (datei.mime || '').toLowerCase();
    if (mime.startsWith('image/')) return 'bild';
    if (mime.startsWith('video/')) return 'video';
    if (mime.startsWith('audio/')) return 'ton';
    if (mime.startsWith('text/') || mime === 'application/json') return 'text';
    return null;
}

function schliessen() {
    if (betrachter.value?.url) URL.revokeObjectURL(betrachter.value.url);
    betrachter.value = null;
}

async function extern(datei) {
    try {
        if (!(await dateiExternOeffnen(datei))) {
            betrachter.value = { datei, fehler: t('app.speicherAnsicht.externFehler') };
        }
    } catch (e) {
        betrachter.value = { datei, fehler: String(e) };
    }
}

async function oeffnen(datei) {
    schliessen();
    // Liegt der Inhalt auf einem anderen Gerät („bei Bedarf"), erst holen.
    if (datei.vorhanden === false) {
        betrachter.value = { datei, laedt: true };
        try {
            await dateiHolen(datei);
            datei.vorhanden = true;
        } catch (e) {
            betrachter.value = { datei, fehler: String(e) };
            return;
        }
        betrachter.value = null;
    }
    const art = zeigbar(datei);
    if (!art) {
        await extern(datei);
        return;
    }
    try {
        const blob = await dateiAlsBlob(datei);
        betrachter.value = art === 'text'
            ? { datei, art, text: await blob.text() }
            : { datei, art, url: URL.createObjectURL(blob) };
    } catch (e) {
        betrachter.value = { datei, fehler: String(e) };
    }
}

const quelle = lokaleDateienQuelle(oeffnen);
const galerie = lokaleGalerieQuelle();
const suchen = (q) => invoke('speicher_suchen', { q });

// Den Inhalt der Dateien und Dokumente im Hintergrund lesen, solange der
// Speicher offen ist -- damit die Suche auch im Text findet.
const leser = ['files', 'documents'].map((zone) => inhaltsleser(quelle, zone));
let leserUhr = null;
// Erst nach den Listen -- der Leser soll sie nicht aufhalten.
onMounted(() => { leserUhr = setTimeout(() => leser.forEach((l) => l.starten()), 1500); });
onBeforeUnmount(() => {
    clearTimeout(leserUhr);
    leser.forEach((l) => l.anhalten());
});

/*
 * „Auf diesem Gerät behalten" (Speicherregel „ausgewählt"): an Ordnern und
 * Alben. Wer markiert, bekommt die fehlenden Inhalte gleich im Hintergrund.
 */
function behaltenAktion(eintrag, neuLaden) {
    const an = !eintrag.behalten;
    return {
        key: 'behalten',
        icon: an ? Pin : PinOff,
        title: an ? t('app.speicherAnsicht.behalten') : t('app.speicherAnsicht.nichtBehalten'),
        onClick: async () => { await behaltenSetzen(eintrag.id, an); neuLaden(); },
    };
}

/*
 * „Auf den Server": an Fotos, Dateien und ganzen Alben, Akten und Ordnern. Was
 * in einem Behälter auf dem Server liegt, folgt dem Behälter und hat keinen
 * eigenen Schalter.
 */
const toast = useToast();
const verbunden = ref(false);
invoke('speicher_lage').then((l) => { verbunden.value = l.verbunden; }).catch(() => {});
function serverAktion(eintrag, neuLaden) {
    if (!verbunden.value || eintrag.auf_server_geerbt) return [];
    // Was in keinem Behälter liegt, bleibt auf diesem Gerät.
    if (eintrag.type && eintrag.type !== 'folder' && !eintrag.parent_id) return [];
    const an = !eintrag.auf_server;
    return [{
        key: 'server',
        icon: an ? Cloud : CloudOff,
        title: an ? t('app.speicherAnsicht.aufServer') : t('app.speicherAnsicht.vomServer'),
        onClick: async () => {
            try {
                const r = await aufServerSetzen(eintrag.id, an);
                if (r.einzig_dort) toast.info(t('app.speicherAnsicht.einzigDort', { anzahl: r.einzig_dort }));
            } catch (e) {
                toast.error(String(e));
            }
            neuLaden();
        },
    }];
}
const dateiErweiterungen = {
    aktionen: (item, kontext) => [
        ...(item.type === 'folder' ? [behaltenAktion(item, kontext.neuLaden)] : []),
        ...serverAktion(item, kontext.neuLaden),
    ],
};

/*
 * TEXTERKENNUNG IN AKTEN -- dieselbe wie in der Webapp, aus dem Paket. Fotos kommen als
 * durchsuchbares PDF an, eingescannte PDFs bekommen „Text erkennen". Die
 * Sprachdaten liegen im Programm (public/tesseract), also auch ohne Netz.
 */
const texterkennung = useTexterkennungImSpeicher(quelle, 'documents');
const aktenErweiterungen = {
    ...texterkennung.erweiterung,
    aktionen: (item, kontext) => [
        ...dateiErweiterungen.aktionen(item, kontext),
        ...texterkennung.erweiterung.aktionen(item, kontext),
    ],
};
const albumAktionen = (album, neuLaden) => [behaltenAktion(album, neuLaden), ...serverAktion(album, neuLaden)];
const bildAktion = (bild, neuLaden) => {
    const aktion = serverAktion(bild, neuLaden)[0];
    // In der Leiste der großen Ansicht steht sie in einem schmalen Feld.
    return aktion ? { ...aktion, title: t(bild.auf_server ? 'app.speicherAnsicht.vomServerKurz' : 'app.speicherAnsicht.aufServerKurz') } : null;
};

onBeforeUnmount(schliessen);
</script>

<template>
  <ModulePage>
    <ModuleHeader :icon="FolderIcon" :icon-titel="t('app.speicherAnsicht.uebersicht')" @icon="zurUebersicht">
      <div class="flex items-center gap-1 sm:gap-1.5 min-w-0">
        <button
          v-for="tab in TABS"
          :key="tab.id"
          @click="reiterTippen(tab.id)"
          :title="tab.label()"
          class="flex items-center justify-center h-8 gap-1.5 sm:gap-2 px-2.5 sm:px-4 py-2 rounded-xl text-sm font-bold transition-all cursor-pointer min-w-0"
          :class="aktiv === tab.id && !sucheOffen ? 'bg-marke text-white shadow-md shadow-marke/30' : 'text-fliess hover:bg-auflage'"
        >
          <component :is="tab.icon" class="w-4 h-4 shrink-0" />
          <span class="truncate">{{ tab.label() }}</span>
        </button>
        <BaseButton
          groesse="kopf"
          class="shrink-0"
          :variant="sucheOffen ? 'primary' : 'secondary'"
          :title="t('files.search')"
          :aria-label="t('files.search')"
          :aria-pressed="sucheOffen"
          @click="sucheOffen = !sucheOffen"
        >
          <Search class="w-4 h-4" />
        </BaseButton>
      </div>
    </ModuleHeader>

    <!-- Ordner, die woanders besser passen (S5): einmal gesammelt fragen. -->
    <WechselFrage v-if="!sucheOffen && !aktiv" :quelle="quelle" @gewechselt="nachSammelwechsel" />

    <SpeicherSuche v-if="sucheOffen" :suchen="suchen" :leser="leser"
                   @oeffnen="zuTreffer" @ordner="(f) => zuTreffer(f, { zumWeg: true })" @schliessen="sucheOffen = false" />

    <SpeicherUebersicht v-else-if="!aktiv" ref="uebersicht" :dateien="quelle" :galerie="galerie"
                        @oeffnen="springen" @neu="neuOffen = true">
      <!-- Wie das Menü bei den Medien: auf schmalen Bildschirmen nur das Symbol. -->
      <template #files>
        <BaseButton groesse="kopf" variant="secondary" @click="imBereich('files', (f) => f.hinzufuegen())">
          <Upload class="w-4 h-4" /><span class="hidden sm:inline">{{ t('files.lokal.upload') }}</span>
        </BaseButton>
      </template>
      <template #gallery>
        <AktionenMenue v-if="medienMenue" :actions="medienMenue" :label="t('albums.detail.lokal.upload')" :icon="Upload" />
        <BaseButton v-else groesse="kopf" variant="secondary" @click="imBereich('gallery', (f) => f.hinzufuegen())">
          <Upload class="w-4 h-4" /><span class="hidden sm:inline">{{ t('albums.detail.lokal.upload') }}</span>
        </BaseButton>
        <KameraKnopf arten="foto-video" @aufgenommen="(d) => imBereich('gallery', (f) => f.ablegen(d, { kamera: true }))" />
        <TonAufnahme :aufnehmer="galerie.tonAufnehmer ?? null" :aufnahme-album="galerie.kameraAlbum" @gespeichert="tonGespeichert" />
      </template>
      <template #documents>
        <BaseButton groesse="kopf" variant="secondary" @click="imBereich('documents', (f) => f.hinzufuegen())">
          <Upload class="w-4 h-4" /><span class="hidden sm:inline">{{ t('documents.lokal.upload') }}</span>
        </BaseButton>
        <KameraKnopf arten="scan" @aufgenommen="(d) => imBereich('documents', (f) => f.ablegen(d))" />
      </template>
    </SpeicherUebersicht>

    <!-- v-show statt v-if: Ordner-Position bleibt beim Reiterwechsel. -->
    <section v-show="!sucheOffen && aktiv === 'files'">
      <DateiArbeitsflaeche :ref="flaechen.files" zone="files" :data-source="quelle" :erweiterungen="dateiErweiterungen"
                           :oeffnen="sprungFuer('files')" @geoeffnet="sprung = null"
                           @gewechselt="gewechselt" />
    </section>
    <section v-show="!sucheOffen && aktiv === 'gallery'">
      <GalerieArbeitsflaeche :ref="flaechen.gallery" :data-source="galerie" :album-aktionen="albumAktionen" :bild-aktion="bildAktion"
                             :oeffnen="sprungFuer('gallery')" @geoeffnet="sprung = null" />
    </section>
    <section v-show="!sucheOffen && aktiv === 'documents'">
      <DateiArbeitsflaeche :ref="flaechen.documents" zone="documents" :data-source="quelle" :erweiterungen="aktenErweiterungen"
                           :oeffnen="sprungFuer('documents')" @geoeffnet="sprung = null" />
    </section>

    <NeuAnlegen v-if="neuOffen" :laeuft="neuLaeuft" @anlegen="neuAnlegen" @close="neuOffen = false" />
    <TexterkennungDialoge :texterkennung="texterkennung" />

    <BaseModal v-if="betrachter" :title="betrachter.datei.name" size="lg" @close="schliessen">
      <p v-if="betrachter.laedt" class="text-sm text-fliess">{{ t('app.speicherAnsicht.wirdGeholt') }}</p>
      <p v-else-if="betrachter.fehler" class="text-sm text-fliess">{{ betrachter.fehler }}</p>
      <img v-else-if="betrachter.art === 'bild'" :src="betrachter.url" :alt="betrachter.datei.name" class="max-w-full max-h-[70vh] mx-auto rounded-lg" />
      <video v-else-if="betrachter.art === 'video'" :src="betrachter.url" controls class="max-w-full max-h-[70vh] mx-auto"></video>
      <audio v-else-if="betrachter.art === 'ton'" :src="betrachter.url" controls class="w-full"></audio>
      <pre v-else-if="betrachter.art === 'text'" class="text-sm text-fliess whitespace-pre-wrap break-words max-h-[70vh] overflow-auto">{{ betrachter.text }}</pre>
      <template v-if="!betrachter.laedt" #footer>
        <button class="knopf" @click="extern(betrachter.datei)">{{ t('app.speicherAnsicht.extern') }}</button>
      </template>
    </BaseModal>
  </ModulePage>
</template>
