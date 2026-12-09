<script setup>
/*
 * Die Arbeitsfläche für Dateien (zone="files") und Dokumente
 * (zone="documents").
 *
 * Sie bekommt eine `dataSource` (siehe unten), so wie die
 * Notizen-Arbeitsfläche -- im Programm eine Quelle, die `invoke()` ruft.
 *
 * WAS NUR DIE WEBAPP KANN, KOMMT ALS `erweiterungen`: Fotos beim Hochladen in
 * ein durchsuchbares PDF wandeln, nachträgliche Texterkennung, Freigabe in
 * ein Projekt. Die Arbeitsfläche kennt davon nur die Haken:
 *
 *   hochladenVorbereiten(dateien, kontext) → Dateien, die unverändert
 *                                            hochgeladen werden sollen
 *   nachHochladen(kontext)                 → danach (etwa: Fotos umwandeln)
 *   aktionen(eintrag, kontext)             → zusätzliche Knöpfe je Zeile
 *
 * `kontext` = { zone, ordnerId, neuLaden, zeigeFehler }.
 *
 * dataSource:
 *   getFiles(ordnerId, seite, zone)       → { data: { files, next_page, breadcrumbs } }
 *   createFolder(ordnerId, name, zone)   → { data: id des neuen Ordners }
 *   renameFileNode(id, name)
 *   uploadFile(ordnerId, datei, zone, { fortschritt })
 *   deleteFileOrFolder(id)
 *   getFileTree(zone)                     → { data: { folders } }
 *   moveFileNode(id, ordnerId)
 *   herunterladen(datei)          optional — das Original aufs Gerät
 *   ordnerHerunterladen(ordner)   optional — ZIP eines Ordners
 *   oeffnen(datei)                zeigt eine Datei
 *   downloadFileContent(id)       → { data: ArrayBuffer } — für den PDF-Betrachter
 *   replaceFileContent(id, datei, { zone, vorfassung })
 *                                 optional — ausgefüllte PDF-Formulare speichern
 *   externOeffnen(datei)          optional — „Mit anderem Programm öffnen"
 *   ordnerabgleich                optional — mit einem Ordner auf diesem
 *                                 Computer abgleichen: liste(), verbinden(zone,
 *                                 wurzel), trennen(id), zeigen(id); nur in Akten
 *   uebernahme                    optional — viele Dateien übernehmen
 *                                 (useUebernahme.js), nur in `files`
 *
 * Gesucht wird über den ganzen Speicher (SpeicherSuche.vue), nicht hier.
 * PDFs zeigt die Arbeitsfläche selbst (PdfBetrachter), vor `oeffnen`.
 */
import { ref, reactive, computed, watch, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import ActionButtons from '../container/ActionButtons.vue';
import ModuleHeader from '../base/ModuleHeader.vue';
import Willkommen from '@oberflaeche/base/Willkommen.vue';
import HilfeLink from '@oberflaeche/base/HilfeLink.vue';
import ContainerBreadcrumbs from '../container/ContainerBreadcrumbs.vue';
import AktionenMenue from '../container/AktionenMenue.vue';
import ZeilenAktionen from '../container/ZeilenAktionen.vue';
import ExplorerTable from '../container/ExplorerTable.vue';
import AuswahlKopf from '../container/AuswahlKopf.vue';
import AuswahlMenue from '../base/AuswahlMenue.vue';
import { useAuswahl } from '../composables/useAuswahl';
import { useBreit } from '../composables/useBreit';
import MoveTargetModal from '../container/MoveTargetModal.vue';
import NameModal from '../container/NameModal.vue';
import KameraKnopf from '../base/KameraKnopf.vue';
import PdfBetrachter from './PdfBetrachter.vue';
import PdfZusammenfuehren from './PdfZusammenfuehren.vue';
import BaseButton from '../base/BaseButton.vue';
import UebernahmeZeile from '../base/UebernahmeZeile.vue';
import AblageRahmen from '../base/AblageRahmen.vue';
import { useUebernahme } from '../composables/useUebernahme';
import { useZurueckEineEbene } from '../composables/useZurueckEineEbene';
import {
  Folder, Upload, Plus, Trash2, Loader2, Download, Archive,
  CheckCircle, AlertCircle, FolderInput, Pencil, Cloud, CloudOff, Pin, ExternalLink,
  FolderSync, FolderOpen, Unlink, Images, SquareCheck, Merge,
} from 'lucide-vue-next';
import { useToast } from '../composables/useToast';
import { hierGelassen, hierLassen } from './hierLassen';
import { useConfirm } from '../composables/useConfirm';
import { folderTreeOptions } from '../shared/folderTree';
import { fileIcon, fileIconColor } from '../shared/fileIcons';
import { formatDateShort, formatDateTime } from '../shared/date';

const props = defineProps({
  zone: { type: String, default: 'files' }, // 'files' | 'documents'
  dataSource: { type: Object, required: true },
  erweiterungen: { type: Object, default: () => ({}) },
  // Gleich hierhin: { ordner, datei? } -- in den Ordner und, wenn genannt,
  // die Datei öffnen. Etwa ein Treffer der Suche oder ein PDF, das eben aus
  // den Notizen abgelegt wurde („Öffnen" in der Meldung, shared/ablage.js).
  oeffnen: { type: Object, default: null },
});
const emit = defineEmits(['geoeffnet', 'gewechselt']);

const { t } = useI18n();
const toast = useToast();
const { confirmDialog } = useConfirm();
const quelle = props.dataSource;

const isDocuments = props.zone === 'documents';
// Texte je Zone: documents.* spiegelt die files.*-Schlüssel mit Akten-Wortlaut.
const L = (key, params) => t(`${isDocuments ? 'documents' : 'files'}.${key}`, params ?? {});
// Hinzufügen legt auf diesem Gerät ab; diese Texte stehen unter `lokal.*`.
const LOKAL = ['upload', 'uploadSuccess', 'uploadFailed', 'emptyHint'];
const LA = (key) => L(LOKAL.includes(key) ? `lokal.${key}` : key);

const currentFolderId = ref(null);
const filesList = ref([]);
// Im Programm: Dieser Ordner ist auf diesem Gerät nicht gewählt.
const nurName = ref(false);
const breadcrumbs = ref([]);
const isLoading = ref(false);
const isUploading = ref(false);
const uploadFortschritt = ref(null); // 0..1, wenn die Quelle ihn meldet
const uploadStatus = ref('');
const uploadErrorMsg = ref('');
const filesNextPage = ref(null);
const loadingMore = ref(false);
const nameModal = ref(null);
const folderError = ref('');
const pdfDatei = ref(null);
const fileInput = ref(null);

// `still`: ohne Ladekreis -- die Übernahme meldet sich alle paar Sekunden.
// Nur die jüngste Antwort zählt: Wechselt man den Ordner, während eine
// ältere Liste noch unterwegs ist (etwa die erste nach dem Start), darf sie
// die neue nicht überschreiben.
let ladeNr = 0;
const loadFiles = async ({ reset = true, still = false } = {}) => {
  const page = reset ? 1 : filesNextPage.value;
  if (page == null) return;
  const nr = ++ladeNr;
  if (reset && !still) isLoading.value = true;
  try {
    const res = await quelle.getFiles(currentFolderId.value, page, props.zone);
    if (nr !== ladeNr) return;
    filesList.value = reset ? res.data.files : [...filesList.value, ...res.data.files];
    filesNextPage.value = res.data.next_page;
    if (reset) breadcrumbs.value = res.data.breadcrumbs;
    nurName.value = Boolean(res.data.nur_name);
    if (reset) wechselPruefen();
  } catch (e) {
    console.error(L('loadFilesFailed'), e);
  } finally {
    if (nr === ladeNr) isLoading.value = false;
  }
};

/*
 * EIN ORDNER, DER WOANDERS BESSER PASST (S5): Liegt oben in „Dateien“ ein
 * Ordner mit nur Medien bzw. nur Dokumenten, fragt ein Hinweis einmal, ob er
 * dorthin wechseln soll. Still verschoben wird nie; „Hier lassen“ merkt sich
 * dieses Gerät (hierLassen.js). Welche Ordner in Frage kommen, sagt die
 * Quelle (geteilte nicht, nur oberste).
 */
const wechsel = ref(null); // { id, name, nach }
async function wechselPruefen() {
  const id = currentFolderId.value;
  wechsel.value = null;
  if (props.zone !== 'files' || id == null || typeof quelle.wechselVorschlaege !== 'function' || hierGelassen(id)) return;
  try {
    const v = (await quelle.wechselVorschlaege()).find((x) => x.id === id);
    if (v && currentFolderId.value === id) wechsel.value = v;
  } catch { /* dann ohne Hinweis */ }
}
async function wechseln() {
  const v = wechsel.value;
  try {
    const nach = await quelle.bereichWechseln(v.id);
    wechsel.value = null;
    // Der Ordner ist hier fort; die Fläche steht wieder oben.
    navigateTo(null);
    emit('gewechselt', { id: v.id, nach });
  } catch (e) {
    toast.error(t('files.wechsel.fehler', { grund: String(e) }));
  }
}
function lassen() {
  hierLassen(wechsel.value.id);
  wechsel.value = null;
}
const loadMoreFiles = async () => {
  loadingMore.value = true;
  try { await loadFiles({ reset: false }); } finally { loadingMore.value = false; }
};

const ordnerName = computed(() => breadcrumbs.value.at(-1)?.name ?? '');

const displayBreadcrumbs = computed(() => [
  { id: null, name: L('home') },
  ...breadcrumbs.value.map((bc) => ({ id: bc.id, name: bc.name })),
]);

const navigateTo = (id) => {
  currentFolderId.value = id;
  loadFiles();
};

const goUp = () => {
  if (!breadcrumbs.value.length) return;
  currentFolderId.value = breadcrumbs.value.length > 1
    ? breadcrumbs.value[breadcrumbs.value.length - 2].id
    : null;
  loadFiles();
};

useZurueckEineEbene(() => breadcrumbs.value.length, goUp);

const openFolderModal = () => {
  folderError.value = '';
  nameModal.value = { mode: 'create', item: null };
};

const openRenameModal = (item) => {
  folderError.value = '';
  nameModal.value = { mode: 'rename', item };
};

/**
 * Die Endung einer Datei („.pdf"), oder '' bei Ordnern und Namen ohne Punkt.
 * Sie steht beim Umbenennen nicht im Feld und wird beim Speichern wieder
 * angehängt — ein „Rechnung" ohne .pdf öffnet auf der Platte kein Programm.
 */
const endungVon = (item) => (item.type === 'folder' ? '' : (item.name.match(/\.[^.]+$/)?.[0] ?? ''));

const nameModalInitial = computed(() => {
  const m = nameModal.value;
  if (!m || m.mode === 'create') return '';
  const endung = endungVon(m.item);
  return endung ? m.item.name.slice(0, -endung.length) : m.item.name;
});

const fehlertext = (err, sonst) => err?.response?.data?.message
  || (typeof err === 'string' ? err : '')
  || sonst;

const submitName = async (rawName) => {
  const name = rawName.trim().replace(/[/\\?%*:|"<>]/g, '');
  if (!name) {
    folderError.value = L('invalidFolderName');
    return;
  }
  const { mode, item } = nameModal.value;
  try {
    if (mode === 'create') {
      await quelle.createFolder(currentFolderId.value, name, props.zone);
    } else {
      await quelle.renameFileNode(item.id, name + endungVon(item));
    }
    nameModal.value = null;
    loadFiles();
  } catch (err) {
    folderError.value = fehlertext(err, mode === 'create' ? L('folderCreateFailed') : L('renameFailed'));
  }
};

const MAX_UPLOAD_BYTES = 1024 * 1024 * 1024; // 1 GB, auch in uebernahme.rs
const MAX_UPLOAD_LABEL = '1 GB';

const zeigeFehler = (text) => {
  uploadErrorMsg.value = text;
  uploadStatus.value = 'error';
  setTimeout(() => { uploadStatus.value = ''; uploadErrorMsg.value = ''; }, 6000);
};

const kontext = () => ({
  zone: props.zone,
  ordnerId: currentFolderId.value,
  neuLaden: loadFiles,
  zeigeFehler,
});

const uploadRoh = async (files) => {
  isUploading.value = true;
  uploadStatus.value = '';
  try {
    let uploaded = 0;
    let tooLargeName = '';
    for (const file of files) {
      if (file.size > MAX_UPLOAD_BYTES) { tooLargeName = tooLargeName || file.name; continue; }
      uploadFortschritt.value = null;
      await quelle.uploadFile(currentFolderId.value, file, props.zone, {
        fortschritt: (anteil) => { uploadFortschritt.value = anteil; },
      });
      uploaded++;
    }
    if (uploaded) loadFiles();
    if (tooLargeName) {
      zeigeFehler(L('uploadTooLarge', { name: tooLargeName, max: MAX_UPLOAD_LABEL }));
    } else {
      uploadStatus.value = 'success';
      setTimeout(() => { uploadStatus.value = ''; }, 3000);
    }
  } catch (err) {
    console.error('Dateiupload-Fehler:', err);
    zeigeFehler(fehlertext(err, ''));
  } finally {
    isUploading.value = false;
    uploadFortschritt.value = null;
  }
};

/*
 * In Dateien übernimmt die Schlange (wählt im Dialog des Systems). Akten
 * bleiben beim Auswahlfenster: Dort wird ein Foto erst zum PDF
 * (`nachHochladen`).
 */
const uebernahme = computed(() => (props.zone === 'files' ? quelle.uebernahme ?? null : null));
const { uebernehmen } = useUebernahme(quelle.uebernahme);
const hochladenWaehlen = async () => {
  if (!uebernahme.value || !(await uebernehmen('files', currentFolderId.value))) fileInput.value.click();
};

const handleFileUpload = async (event) => {
  const files = Array.from(event.target.files || event.dataTransfer?.files || []);
  // Sofort zurücksetzen: sonst löst dieselbe Datei beim zweiten Mal kein
  // change-Ereignis aus.
  if (fileInput.value) fileInput.value.value = null;
  if (!files.length) return;

  const roh = props.erweiterungen.hochladenVorbereiten
    ? await props.erweiterungen.hochladenVorbereiten(files, kontext())
    : files;
  if (roh?.length) await uploadRoh(roh);
  if (props.erweiterungen.nachHochladen) await props.erweiterungen.nachHochladen(kontext());
};

const handleDelete = async (item) => {
  const confirmed = await confirmDialog(L('confirmMoveToTrash', { name: item.name }), { title: L('moveToTrashTitle'), confirmLabel: L('moveAction') });
  if (!confirmed) return;
  try {
    await quelle.deleteFileOrFolder(item.id);
    // Der geöffnete Ordner selbst (Menü „Aktionen"): eine Ebene hoch.
    if (item.id === currentFolderId.value) goUp();
    else loadFiles();
  } catch (err) {
    console.error(L('deleteFailed'), err);
    toast.error(L('deleteFileFailed'));
  }
};

// --- Verschieben ---
const moveModal = ref(null);
const folderTree = ref([]);
// `items`: einer aus dem Zeilenmenü, mehrere aus der Auswahl.
const openMoveModal = async (...items) => {
  try {
    folderTree.value = (await quelle.getFileTree(props.zone)).data.folders;
    moveModal.value = { items };
  } catch (e) {
    toast.error(L('moveFailed'));
  }
};
// Ohne die verschobenen Ordner selbst und ihre Nachfahren.
const moveOptions = computed(() => {
  const items = moveModal.value?.items;
  if (!items) return [];
  const excluded = new Set(items.filter((i) => i.type === 'folder').map((i) => i.id));
  if (!excluded.size) return folderTreeOptions(folderTree.value);
  let grew = true;
  while (grew) {
    grew = false;
    for (const f of folderTree.value) {
      if (excluded.has(f.parent_id) && !excluded.has(f.id)) {
        excluded.add(f.id);
        grew = true;
      }
    }
  }
  return folderTreeOptions(folderTree.value.filter((f) => !excluded.has(f.id)));
});
const moveItem = async (parentId) => {
  const items = moveModal.value.items;
  let fehler = null;
  for (const item of items) {
    try {
      await quelle.moveFileNode(item.id, parentId);
    } catch (e) {
      fehler = fehler ?? e;
    }
  }
  moveModal.value = null;
  if (items.length > 1) auswahl.ende();
  loadFiles();
  if (fehler) toast.error(fehlertext(fehler, L('moveFailed')));
};
const moveTitel = computed(() => {
  const items = moveModal.value?.items ?? [];
  return items.length === 1 ? L('moveTitle', { name: items[0].name }) : t('common.auswahl.verschiebenTitel', { count: items.length });
});
// Wo sie gerade liegen: bei einem sein Elternordner, sonst der geöffnete.
const moveAktuell = computed(() => {
  const items = moveModal.value?.items ?? [];
  return items.length === 1 && items[0].parent_id !== undefined ? items[0].parent_id : currentFolderId.value;
});

/*
 * MEHRFACHAUSWAHL (useAuswahl): am Desktop Kästchen in jeder Zeile, schmal
 * nach Halten. Während gewählt wird, steht der AuswahlKopf statt des Pfads.
 */
const auswahl = reactive(useAuswahl({ eintraege: filesList, oeffnen: (item) => openFileViewer(item) }));
watch(currentFolderId, () => auswahl.ende());
const auswahlFilter = computed(() => (isDocuments
  ? [
    { key: 'akten', label: t('common.auswahl.nur.akten'), passt: (e) => e.type === 'folder' },
    { key: 'pdfs', label: t('common.auswahl.nur.pdfs'), passt: (e) => e.type === 'pdf' },
  ]
  : [
    { key: 'ordner', label: t('common.auswahl.nur.ordner'), passt: (e) => e.type === 'folder' },
    { key: 'dateien', label: t('common.auswahl.nur.dateien'), passt: (e) => e.type !== 'folder' },
  ]));
const auswahlLoeschen = async () => {
  const items = [...auswahl.gewaehlte];
  if (!(await confirmDialog(t('common.auswahl.loeschenFrage', { count: items.length }), { title: L('moveToTrashTitle'), confirmLabel: L('moveAction') }))) return;
  let fehler = false;
  for (const item of items) {
    try {
      await quelle.deleteFileOrFolder(item.id);
    } catch (err) {
      console.error(L('deleteFailed'), err);
      fehler = true;
    }
  }
  auswahl.ende();
  loadFiles();
  if (fehler) toast.error(L('deleteFileFailed'));
};
// Zusammenführen: nur in den Dokumenten, ab zwei PDFs und nur, wenn nichts
// anderes gewählt ist (PdfZusammenfuehren.vue).
const zusammenfuehren = ref(null); // die PDFs, in der Reihenfolge der Liste
const kannZusammenfuehren = computed(() => isDocuments && Boolean(quelle.downloadFileContent && quelle.uploadFile)
  && auswahl.gewaehlte.length >= 2 && auswahl.gewaehlte.every((e) => e.type === 'pdf'));
const zusammengefuehrt = () => {
  zusammenfuehren.value = null;
  auswahl.ende();
  loadFiles();
};
const auswahlAktionen = computed(() => [
  ...(kannZusammenfuehren.value
    ? [{ key: 'merge', icon: Merge, label: t('documents.zusammenfuehren.aktion'), onClick: () => { zusammenfuehren.value = [...auswahl.gewaehlte]; } }]
    : []),
  { key: 'move', icon: FolderInput, label: t('common.auswahl.verschieben'), onClick: () => openMoveModal(...auswahl.gewaehlte) },
  { key: 'trash', icon: Trash2, label: t('common.auswahl.loeschen'), onClick: auswahlLoeschen, danger: true },
]);
// Schmal steht „Auswählen“ im Menü neben „+ Neu“, am Desktop der eigene Knopf.
const breit = useBreit();
const kopfMenue = computed(() => [
  ...ordnerAktionen.value,
  ...(filesList.value.length && !breit.value
    ? [{ key: 'auswaehlen', icon: SquareCheck, title: t('common.auswahl.auswaehlen'), onClick: () => auswahl.start() }]
    : []),
]);

const herunterladen = async (datei) => {
  try {
    await quelle.herunterladen(datei);
  } catch (e) {
    toast.error(fehlertext(e, L('fileDownloadFailed')));
  }
};

const itemActions = (item) => {
  const actions = [];
  if (item.type === 'folder' && quelle.ordnerHerunterladen) {
    actions.push({ key: 'zip', icon: Download, title: L('download'), onClick: () => quelle.ordnerHerunterladen(item) });
  }
  // Ein PDF hat den Knopf im Betrachter; in der Zeile stünden sonst fünf Symbole.
  if (item.type !== 'folder' && item.type !== 'pdf' && quelle.herunterladen) {
    actions.push({ key: 'laden', icon: Download, title: L('download'), onClick: () => herunterladen(item) });
  }
  if (props.erweiterungen.aktionen) actions.push(...props.erweiterungen.aktionen(item, kontext()));
  actions.push({ key: 'rename', icon: Pencil, title: L('rename'), onClick: () => openRenameModal(item) });
  actions.push({ key: 'move', icon: FolderInput, title: L('move'), onClick: () => openMoveModal(item) });
  actions.push({ key: 'trash', icon: Trash2, title: L('delete'), onClick: () => handleDelete(item), danger: true });
  return actions;
};

// Der geöffnete Ordner als Eintrag -- für das Menü „Aktionen" in der
// Pfadleiste. Auf der obersten Ebene gibt es keinen.
/*
 * Mit einem Ordner auf diesem Computer abgleichen (docs/plan-viele-dateien.md,
 * D4): in Akten, für die oberste Ebene und jede Akte -- wie „Mit Ordner
 * verbinden“ bei den Notiz-Mappen.
 */
const abgleich = isDocuments ? quelle.ordnerabgleich ?? null : null;
const paare = ref([]);
const paareLaden = async () => {
  if (!abgleich) return;
  try { paare.value = await abgleich.liste(); } catch { paare.value = []; }
};
onMounted(paareLaden);
const abgleichen = async () => {
  try {
    const ordner = await abgleich.verbinden(props.zone, currentFolderId.value);
    if (!ordner) return;
    await paareLaden();
    toast.success(t('documents.abgleich.verbunden', { ordner }));
  } catch (e) {
    zeigeFehler(fehlertext(e, t('documents.abgleich.fehler')));
  }
};
const abgleichTrennen = async (paar) => {
  try {
    await abgleich.trennen(paar.id);
    await paareLaden();
    toast.info(t('documents.abgleich.getrennt'));
  } catch (e) {
    zeigeFehler(fehlertext(e, t('documents.abgleich.fehler')));
  }
};
const abgleichAktionen = computed(() => {
  if (!abgleich) return [];
  const paar = paare.value.find((p) => p.zone === props.zone && (p.wurzel ?? null) === (currentFolderId.value ?? null));
  if (!paar) return [{ key: 'abgleich', icon: FolderSync, title: t('documents.abgleich.verbinden'), onClick: abgleichen }];
  return [
    { key: 'abgleich-zeigen', icon: FolderOpen, title: t(paar.fehlt ? 'documents.abgleich.fehlt' : 'documents.abgleich.zeigen', { ordner: paar.ordner }), onClick: () => abgleich.zeigen(paar.id) },
    { key: 'abgleich-trennen', icon: Unlink, title: t('documents.abgleich.trennen'), onClick: () => abgleichTrennen(paar) },
  ];
});

const ordnerAktionen = computed(() => {
  const bc = breadcrumbs.value;
  if (currentFolderId.value === null || !bc.length) return abgleichAktionen.value;
  const eltern = bc.length > 1 ? bc[bc.length - 2].id : null;
  return [...itemActions({ ...bc[bc.length - 1], type: 'folder', parent_id: eltern }), ...abgleichAktionen.value];
});

const getFileIcon = (type) => fileIcon(type, isDocuments);
const getIconColorClass = fileIconColor;

// Die Bytes für den PDF-Betrachter. Im Programm holt die Quelle sie bei
// Bedarf erst von einem anderen Gerät.
const pdfLaden = async () => (await quelle.downloadFileContent(pdfDatei.value.id)).data;

// Ausgefüllte Formulare zurückschreiben: dieselbe Datei, gleiche ID. Beim
// ersten Speichern je Öffnen kommt die Fassung davor in den Papierkorb
// (docs/plan-pdf-bearbeiten.md). Ohne `replaceFileContent` bleibt es Ansicht.
const pdfSpeichern = quelle.replaceFileContent
  ? async (bytes, { erstes }) => {
    const datei = pdfDatei.value;
    const neu = new File([bytes], datei.name, { type: 'application/pdf' });
    await quelle.replaceFileContent(datei.id, neu, {
      zone: props.zone,
      vorfassung: erstes ? t('common.pdf.vorfassung') : null,
    });
    loadFiles();
  }
  : null;

const extern = async (datei) => {
  try {
    if (!(await quelle.externOeffnen(datei))) toast.error(t('common.pdf.fehler'));
  } catch (e) {
    toast.error(fehlertext(e, t('common.pdf.fehler')));
  }
};

const openFileViewer = (file) => {
  if (file.type === 'folder') {
    navigateTo(file.id);
  } else if (file.type === 'pdf' && quelle.downloadFileContent) {
    pdfDatei.value = file;
  } else {
    quelle.oeffnen(file).catch?.((e) => toast.error(fehlertext(e, L('downloadFailed'))));
  }
};

// Für die Übersicht des Speichers: hinzufügen auf der obersten Ebene oder,
// nach „+ Neu“, in den eben angelegten Ordner.
const dortAus = (ordner, aktion) => {
  if (currentFolderId.value !== ordner) navigateTo(ordner);
  aktion();
};
defineExpose({
  neuLaden: loadFiles,
  ordnerId: currentFolderId,
  hinzufuegen: () => dortAus(null, hochladenWaehlen),
  neuerOrdner: () => dortAus(null, openFolderModal),
  ablegen: (dateien, { ordner = null } = {}) => dortAus(ordner, () => dateien.length && handleFileUpload({ target: { files: dateien } })),
});

// In den Ordner, dann die Datei im Betrachter. Liegt sie nicht auf der
// ersten Seite, bleibt es beim Ordner.
watch(() => props.oeffnen, async (ziel) => {
  if (!ziel) return;
  currentFolderId.value = ziel.ordner ?? null;
  await loadFiles();
  const datei = ziel.datei && filesList.value.find((f) => String(f.id) === String(ziel.datei));
  if (datei) openFileViewer(datei);
  emit('geoeffnet');
}, { immediate: true });

onMounted(loadFiles);
</script>

<template>
  <AblageRahmen :uebernahme="uebernahme" zone="files" :ziel="currentFolderId ?? null" :ziel-name="ordnerName" class="randlos-stapel space-y-1 sm:space-y-6 md:space-y-2">
    <ModuleHeader :icon="isDocuments ? Archive : Folder" :fest="false">
      <div class="flex items-center gap-2 sm:gap-3">
        <BaseButton groesse="kopf" variant="secondary" @click="openFolderModal">
          <Plus class="w-4 h-4" />
          <span>{{ L('newFolder') }}</span>
        </BaseButton>

        <!-- In Akten: ein Foto, das durch die Texterkennung zum PDF wird. -->
        <KameraKnopf v-if="isDocuments" arten="scan" @aufgenommen="(dateien) => handleFileUpload({ target: { files: dateien } })" />
        <BaseButton variant="secondary" @click="hochladenWaehlen" groesse="kopf">
          <Upload class="w-4 h-4" />
          <span>{{ LA('upload') }}</span>
        </BaseButton>
        <input type="file" ref="fileInput" class="hidden" @change="handleFileUpload" multiple />
      </div>
    </ModuleHeader>

    <UebernahmeZeile :uebernahme="uebernahme" @neu="loadFiles({ still: true })" />

    <div v-if="wechsel" class="karte p-3 sm:p-4 flex flex-wrap items-center gap-3">
      <component :is="wechsel.nach === 'galerie' ? Images : Archive" class="w-5 h-5 text-marke shrink-0" />
      <p class="flex-1 min-w-[12rem] text-sm text-fliess">
        {{ t(wechsel.nach === 'galerie' ? 'files.wechsel.hinweisMedien' : 'files.wechsel.hinweisDokumente', { name: wechsel.name }) }}
      </p>
      <div class="flex flex-wrap gap-2 shrink-0">
        <BaseButton groesse="kopf" @click="wechseln">{{ t(wechsel.nach === 'galerie' ? 'files.wechsel.zuMedien' : 'files.wechsel.zuDokumenten') }}</BaseButton>
        <BaseButton groesse="kopf" variant="secondary" @click="lassen">{{ t('files.wechsel.hierLassen') }}</BaseButton>
      </div>
    </div>

    <!-- EIN Block aus Pfad und Inhalt: So hängen beide ohne den Abstand des
         Rahmens aneinander, statt ihn mit einem negativen Rand zurückzunehmen. -->
    <div class="randlos-stapel">
      <AuswahlKopf v-if="auswahl.waehlt" :auswahl="auswahl" :filter="auswahlFilter" :aktionen="auswahlAktionen" />
      <ContainerBreadcrumbs
        v-else
        :crumbs="displayBreadcrumbs"
        :attached="true"
        @navigate="navigateTo"
      >
        <!-- Was man mit dem geöffneten Ordner tun kann (statt Knöpfen in
             jeder Ordnerzeile, wie bei den Notizen). Davor am Desktop
             „Auswählen ▾“, schmal steht es im Menü. -->
        <template #right>
          <AuswahlMenue v-if="filesList.length" :auswahl="auswahl" :filter="auswahlFilter" class="hidden md:flex ml-3 shrink-0" />
          <AktionenMenue v-if="kopfMenue.length" :actions="kopfMenue" :label="L('newFolder')" class="ml-2 shrink-0" />
        </template>
      </ContainerBreadcrumbs>

      <div class="relative randlos-stapel">
        <div v-if="uploadStatus === 'success'" class="flex items-center gap-3 bg-emerald-50 border border-emerald-200 text-emerald-700 p-4 rounded-xl font-bold">
          <CheckCircle class="w-5 h-5 text-emerald-600" />
          <span>{{ LA('uploadSuccess') }}</span>
        </div>
        <div v-if="uploadStatus === 'error'" class="flex items-center gap-3 bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl font-bold">
          <AlertCircle class="w-5 h-5 text-rose-600" />
          <span>{{ uploadErrorMsg || LA('uploadFailed') }}</span>
        </div>
        <div v-if="isUploading" class="flex items-center justify-center py-10">
          <div class="flex items-center gap-3 bg-marke-leise text-marke p-4 rounded-xl font-bold border border-marke">
            <Loader2 class="animate-spin h-5 w-5 text-marke" />
            <span>{{ L('uploading') }}<template v-if="uploadFortschritt !== null"> {{ Math.round(uploadFortschritt * 100) }} %</template></span>
          </div>
        </div>

        <div v-if="isLoading && !isUploading" class="flex justify-center py-20">
          <div class="animate-spin rounded-full h-8 w-8 border-b-2 border-marke"></div>
        </div>
        <ExplorerTable
          v-else
          :columns="{ name: L('columnName'), size: L('columnSize'), meta: L('columnChanged'), metaMobil: L('columnChanged'), actions: L('columnActions') }"
          :items="filesList"
          :mobile-actions="true"
          :attached-top="true"
          :auswahl="auswahl"
          @open="openFileViewer"
        >
          <template #icon="{ item }">
            <div class="relative shrink-0">
              <component :is="getFileIcon(item.type)" class="w-6 h-6" :class="getIconColorClass(item.type)" />
              <!-- Nur im Programm: Der Inhalt liegt (noch) nicht auf diesem Gerät. -->
              <CloudOff v-if="item.vorhanden === false" class="absolute -bottom-1 -right-1 w-3.5 h-3.5 text-leise bg-flaeche rounded-full" />
              <!-- Nur im Programm: Dieser Ordner bleibt auf diesem Gerät. -->
              <Pin v-if="item.behalten" class="absolute -bottom-1 -right-1 w-3.5 h-3.5 text-marke bg-flaeche rounded-full" />
              <!-- Nur im Programm: Liegt auf Wunsch auf dem Server. -->
              <Cloud v-if="item.auf_server || item.auf_server_geerbt" class="absolute -top-1 -right-1 w-3.5 h-3.5 text-marke bg-flaeche rounded-full" />
            </div>
          </template>

          <template #size="{ item }">
            {{ item.size || '--' }}
          </template>

          <template #meta="{ item }">
            {{ formatDateShort(item.updatedAt) }}
          </template>

          <template #actions="{ item }">
            <!-- Ordner ohne Knöpfe -- deren Aktionen stehen im Ordner selbst. -->
            <span v-if="item.type !== 'folder'" class="hidden sm:contents"><ActionButtons :actions="itemActions(item)" /></span>
            <!-- Schmal steht hier das Datum, die Aktionen einer Datei hinter einem Knopf. -->
            <span v-if="item.type === 'folder'" class="sm:hidden text-xs font-medium text-leise whitespace-nowrap">{{ formatDateTime(item.updatedAt) }}</span>
            <span v-else class="sm:hidden flex items-center gap-1 text-xs font-medium text-leise whitespace-nowrap">
              {{ formatDateShort(item.updatedAt) }}
              <ZeilenAktionen :actions="itemActions(item)" :titel="item.name" />
            </span>
          </template>

          <template #footer>
            <div v-if="filesNextPage" class="p-4 text-center">
              <button @click="loadMoreFiles" :disabled="loadingMore" class="px-5 py-2 text-sm font-bold text-marke hover:bg-marke-leise rounded-xl disabled:opacity-50">{{ L('loadMore') }}</button>
            </div>
          </template>

          <template #empty>
            <!-- Ganz oben ohne jeden Inhalt: das Willkommen des Bereichs. -->
            <Willkommen v-if="currentFolderId == null && !nurName" :icon="isDocuments ? Archive : Folder"
              :text="isDocuments ? 'dokumente' : 'dateien'" :ziel="isDocuments ? 'files-dokumente' : 'files-dateien'" />
            <template v-else>
            <div class="w-16 h-16 rounded-full bg-slate-50 dark:bg-slate-800 text-slate-400 flex items-center justify-center mx-auto">
              <component :is="isDocuments ? Archive : Folder" class="w-8 h-8" />
            </div>
            <h4 class="text-lg font-extrabold text-schrift">{{ nurName ? t('albums.detail.nurNameTitle') : L('emptyTitle') }}</h4>
            <p class="text-sm text-leise">{{ nurName ? t('albums.detail.nurNameOrdner') : LA('emptyHint') }}</p>
            <HilfeLink :ziel="isDocuments ? 'files-dokumente' : 'files-dateien'">{{ t('common.howItWorks') }}</HilfeLink>
            </template>
          </template>
        </ExplorerTable>
      </div>
    </div>

    <NameModal
      v-if="nameModal"
      :key="nameModal.mode + '-' + (nameModal.item?.id ?? 'new')"
      :title="nameModal.mode === 'create' ? L('createFolderTitle') : L('renameTitle', { name: nameModal.item.name })"
      :label="nameModal.mode === 'create' ? L('folderName') : L('newName')"
      :placeholder="nameModal.mode === 'create' ? L('folderNamePlaceholder') : ''"
      :submit-label="nameModal.mode === 'create' ? L('createFolder') : L('save')"
      :cancel-label="L('cancel')"
      :initial="nameModalInitial"
      :error="folderError"
      @submit="submitName"
      @close="nameModal = null"
    />

    <MoveTargetModal
      v-if="moveModal"
      :title="moveTitel"
      :options="moveOptions"
      :current-id="moveAktuell"
      :top-label="L('home')"
      @select="moveItem"
      @close="moveModal = null"
    />

    <PdfZusammenfuehren v-if="zusammenfuehren" :dateien="zusammenfuehren" :quelle="quelle" :zone="zone" :ordner-id="currentFolderId"
                        @close="zusammenfuehren = null" @fertig="zusammengefuehrt" />

    <PdfBetrachter v-if="pdfDatei" :key="pdfDatei.id" :name="pdfDatei.name" :laden="pdfLaden" :speichern="pdfSpeichern" @close="pdfDatei = null">
      <template #aktionen>
        <button
          v-if="quelle.herunterladen"
          class="p-2 rounded-xl text-fliess hover:bg-auflage transition-colors cursor-pointer"
          :title="L('download')"
          :aria-label="L('download')"
          @click="herunterladen(pdfDatei)"
        >
          <Download class="w-5 h-5" />
        </button>
        <button
          v-if="quelle.externOeffnen"
          class="p-2 rounded-xl text-fliess hover:bg-auflage transition-colors cursor-pointer"
          :title="t('common.pdf.extern')"
          :aria-label="t('common.pdf.extern')"
          @click="extern(pdfDatei)"
        >
          <ExternalLink class="w-5 h-5" />
        </button>
      </template>
    </PdfBetrachter>
  </AblageRahmen>
</template>

