<script setup>
// Geteilte Notiz-Arbeitsfläche (aus Notes.vue extrahiert): Explorer,
// Editor, Suche, Tags, Backlinks, Gliederung, Graph. Statt direkt den
// api-Service aufzurufen, nutzt sie eine injizierte Datenquelle
// (dataSource) mit denselben Methodennamen – so kann dieselbe Komponente
// persönliche UND (später) projekt-scoped Notizen bedienen.
import { ref, reactive, shallowRef, computed, onMounted, onBeforeUnmount, watch, nextTick, defineAsyncComponent } from 'vue';
import { useI18n } from 'vue-i18n';
import MarkdownEditor from '@oberflaeche/editor/MarkdownEditor.vue';
import Anwesende from '@oberflaeche/editor/Anwesende.vue';
import ActionButtons from '@oberflaeche/container/ActionButtons.vue';
import AktionenMenue from '@oberflaeche/container/AktionenMenue.vue';
import ZeilenAktionen from '../container/ZeilenAktionen.vue';
import Willkommen from '@oberflaeche/base/Willkommen.vue';
import ContainerBreadcrumbs from '@oberflaeche/container/ContainerBreadcrumbs.vue';
import ExplorerTable from '@oberflaeche/container/ExplorerTable.vue';
import AuswahlKopf from '@oberflaeche/container/AuswahlKopf.vue';
import AuswahlMenue from '@oberflaeche/base/AuswahlMenue.vue';
import { useAuswahl } from '@oberflaeche/composables/useAuswahl';
import { useBreit } from '@oberflaeche/composables/useBreit';
import MoveTargetModal from '@oberflaeche/container/MoveTargetModal.vue';
import NameModal from '@oberflaeche/container/NameModal.vue';
import MappenVerlinkungen from './MappenVerlinkungen.vue';
import ModuleHeader from '@oberflaeche/base/ModuleHeader.vue';
import IconPdf from '@oberflaeche/icons/IconPdf.vue';
import IconMd from '@oberflaeche/icons/IconMd.vue';
import {
  FileText, Folder, FolderInput, Plus, Trash2, X, Quote,
  Loader2, Download, Pencil, Share2, Undo, Redo, SquareCheck,
  Link2, Waypoints, Search, ChevronRight, Tag, Users,
  AlertTriangle, Check, AlertCircle, FolderSync, FolderOpen, Unlink, Presentation,
} from 'lucide-vue-next';
// Ein Board ist eine Notiz, die das Board trägt (boardnotiz.js); geöffnet
// wird es in seiner eigenen Fläche, erst beim ersten Board geladen.
import { istBoard, leeresBoard } from './boardnotiz';
const NotizBoard = defineAsyncComponent(() => import('./NotizBoard.vue'));

// Graph + Übersicht nur bei Bedarf laden (hält den Notizen-Chunk klein).
// Ebenso das Formular der Druckfassung -- es wird selten geöffnet.
const DruckfassungDialog = defineAsyncComponent(() => import('./DruckfassungDialog.vue'));
const PdfAuswahlDialog = defineAsyncComponent(() => import('./PdfAuswahlDialog.vue'));
const QuellenDialog = defineAsyncComponent(() => import('./QuellenDialog.vue'));
import { useToast } from '@oberflaeche/composables/useToast';
import { useConfirm } from '@oberflaeche/composables/useConfirm';
import { debounce } from '@oberflaeche/shared/debounce';
import { useNoteAutosave } from '@oberflaeche/composables/useNoteAutosave';
import { useNoteAssets } from '@oberflaeche/composables/useNoteAssets';
import { useNoteExport } from '@oberflaeche/composables/useNoteExport';
import { useRestHoehe } from '@oberflaeche/composables/useRestHoehe';
import { childFolders, buildBreadcrumbs, folderTreeOptions } from '@oberflaeche/shared/folderTree';
import { formatDateKurz, formatDateTimeShort } from '@oberflaeche/shared/date';
import BaseButton from '@oberflaeche/base/BaseButton.vue';
import BaseModal from '@oberflaeche/base/BaseModal.vue';
import { useZurueckEineEbene } from '@oberflaeche/composables/useZurueckEineEbene';
import ModulePage from '@oberflaeche/base/ModulePage.vue';

const props = defineProps({
  // Datenquelle mit denselben Methodennamen wie der api-Service
  // (getNotes, createNote, getNoteFolders, …) plus assetUrl/getGraph.
  // Persönlich = der echte api-Service, Projekt = Adapter.
  dataSource: { type: Object, required: true },
  // Eingebettet (z. B. im Projekt-Tab): ohne eigenen Seitenrahmen und mit
  // nicht-klebendem Kopf, da schon ein äußerer Rahmen/Tab existiert.
  embedded: { type: Boolean, default: false },
  // Startebene. Wer die Arbeitsfläche schon für eine BESTIMMTE Mappe öffnet
  // (Freigaben-Reiter: der Nutzer hat die Mappe gerade angeklickt), landet
  // direkt darin, statt sie über die Wurzel erneut heraussuchen zu müssen.
  // Der Pfad bleibt vollständig – über die Brotkrumen geht es nach oben.
  initialFolderId: { type: [Number, String], default: null },
  // Notiz, die beim Aufbau gleich geöffnet werden soll (Klick auf einen
  // [[Verweis]] im Projekt-Chat). Wie initialFolderId nur beim Aufbau wirksam.
  initialNoteId: { type: [Number, String], default: null },
  // ZUSÄTZE, DIE DIE ANWENDUNG HEREINREICHT: { teilen, einfuegen, ki, graph } – je
  // eine Komponente oder nichts. Fehlt eine, fehlt auch ihr Knopf: kein
  // Knopf, der ins Leere führt.
  erweiterungen: { type: Object, default: () => ({}) },
});
// Lokal als `api` gebunden, damit alle bestehenden Aufrufstellen
// (api.getNotes(), api.createNote(), …) unverändert bleiben.
const api = props.dataSource;

/*
 * GEMEINSAM SCHREIBEN (docs/plan-gemeinsam-schreiben.md): Kann die
 * Datenquelle Sitzungen (`sitzungOeffnen`, nur die App), tritt jede
 * geöffnete Notiz ihrer Sitzung bei. Gespeichert wird dann nur, wenn
 * dieses Gerät der Schreiber ist -- über die Sitzung. Fremde Änderungen
 * kommen als gewöhnliche Editor-Änderungen herein und speichern beim
 * Schreiber mit.
 */
const sitzung = shallowRef(null);
const sitzungSchliessen = () => {
  nachholenStoppen();
  const s = sitzung.value;
  sitzung.value = null;
  s?.schliessen().catch(() => {});
};
onBeforeUnmount(sitzungSchliessen);

/*
 * NACHHOLEN: Ging die Notiz ohne Sitzung auf -- etwa weil das Gerät, das die
 * Mappe teilt, sie noch nicht hatte oder nicht in der Nähe war --, wird alle
 * 20 Sekunden erneut versucht. Eingestiegen wird nur, wenn hier nichts
 * Ungespeichertes liegt und der Stand drüben derselbe ist (oder die Sitzung
 * mit dem Stand von hier beginnt): Sonst ersetzte die Sitzung, was hier
 * neuer ist.
 */
const NACHHOLEN_MS = 20_000;
let nachholen = null;
function nachholenStoppen() {
  clearInterval(nachholen);
  nachholen = null;
}
function sitzungNachholen(id) {
  nachholenStoppen();
  nachholen = setInterval(async () => {
    const offen = openNote.value;
    if (!offen || offen.id !== id || sitzung.value) return nachholenStoppen();
    if (saveStatus.value === 'saving' || saveStatus.value === 'error') return;
    let s;
    try {
      s = await api.sitzungOeffnen(offen);
    } catch {
      return;
    }
    const jetzt = openNote.value;
    const gleich = s.start?.anlegen || (s.start?.inhalt ?? '').trim() === (jetzt?.content ?? '').trim();
    if (jetzt?.id !== id || sitzung.value || !gleich || saveStatus.value === 'saving') {
      s.schliessen().catch(() => {});
      return;
    }
    s.notizId = id;
    sitzung.value = s;
    nachholenStoppen();
  }, NACHHOLEN_MS);
}
const speicherApi = {
  ...api,
  updateNote: async (id, daten) => {
    const s = sitzung.value;
    if (!s || s.notizId !== id) return api.updateNote(id, daten);
    if (!s.ichSpeichere.value) {
      // Jemand anderes speichert diese Sitzung; hier gilt der Stand als sicher.
      return { data: { ...openNote.value, title: daten.title ?? openNote.value?.title, content: daten.content } };
    }
    await s.speichern(daten.title ?? null, daten.content ?? '');
    return api.getNote(id);
  },
};

const { t } = useI18n();
const toast = useToast();
const { confirmDialog } = useConfirm();

// --- State (Explorer wie im Dokumente-Modul, nur ohne Größen-Spalte) ---
// Notizen werden pro Mappen-Ebene geladen und paginiert (Server:
// note_folder_id + page), damit auch tausende Notizen schlank bleiben.
const notes = ref([]);          // Notizen der AKTUELLEN Ebene (paginiert)
const notesNextPage = ref(null);
const loadingMore = ref(false);
const folders = ref([]);        // alle eigenen Mappen (flach: {id, name, parent_id})
// Mappen, die auf diesem Computer mit einem Ordner verbunden sind (nur die
// Desktop-App bietet das an): {mappenId: {ordner, fehlt}}.
const ordnerLage = ref({});
// null = oberste Ebene (Home). Als Zahl halten: Vergleiche gegen Mappen-Ids
// und note_folder_id laufen strikt (===), eine Id als Zeichenkette träfe nie.
const currentFolderId = ref(props.initialFolderId != null ? Number(props.initialFolderId) : null);
const isLoading = ref(false);
const errorMsg = ref('');

// Papierkorb

// Geöffnete Notiz (Editor-Ansicht ersetzt den Explorer)
const openNote = ref(null);
const noteUpdatedAt = ref(null); // „Zuletzt geändert" separat (siehe openNoteEditor)
// Read-only, wenn die geöffnete Notiz nur mit Leserecht sichtbar ist (projekt-
// geteilte Mappe ohne Bearbeiten). Persönlich = 'owner' -> immer editierbar.
const noteReadOnly = computed(() => openNote.value?.access === 'read' || Boolean(sitzung.value?.aus.value));


// Obsidian-Stil: Titel-Liste fürs [[-Autocomplete, Backlinks der offenen
// Notiz und #Tags (Filter-Chips, Mappen-übergreifend).
const noteTitles = ref([]);   // [{ id, title }]
const boardOffen = ref(null);  // die volle Board-Notiz, solange sie offen ist
const boardModal = ref(null);  // { mode: 'create' } | { mode: 'rename', note }
const backlinks = ref([]);    // [{ id, title }] – wer verlinkt hierher?
const backlinksOpen = ref(false); // Chip-Liste eingeklappt (spart Editor-Höhe)
const tagsOpen = ref(false);  // #Tag-Chips der offenen Notiz eingeklappt
// #Tags der offenen Notiz, direkt aus dem Inhalt gelesen (gleiche Regel wie
// Note::TAG_PATTERN im Backend: beginnt mit Buchstabe, nur nach Zeilenanfang/
// Whitespace → Überschriften „# …" sind KEIN Tag), kleingeschrieben + dedupliziert.
const noteTags = computed(() => {
  const content = openNote.value?.content || '';
  const re = /(?<=^|\s)#([\p{L}][\p{L}\p{N}_/-]{0,49})/gu;
  const seen = new Set();
  let m;
  while ((m = re.exec(content)) !== null) seen.add(m[1].toLowerCase());
  return [...seen];
});
const allTags = ref([]);      // [{ tag, count }]
const activeTag = ref(null);  // gesetzter Tag-Filter (oder null)
const searchQuery = ref('');  // Volltextsuche (Titel + Inhalt, Mappen-übergreifend)
const showGraph = ref(false); // Graph-Ansicht (ersetzt den Explorer)
// Die Suche steht, solange sie offen ist, dort, wo sonst der Pfad steht --
// wie in Speicher und Dokumente. Der Pfad trägt dafür die Mappen-Aktionen.
const sucheOffen = ref(false);
const suchFeld = ref(null);

const toggleGraph = () => {
  showGraph.value = !showGraph.value;
  if (showGraph.value) { sucheSchliessen(); closeNoteEditor(); }
};

// Knoten im Graph angeklickt: Notiz öffnen (verlässt die Graph-Ansicht).
const openFromGraph = async (node) => {
  showGraph.value = false;
  try {
    openNoteEditor((await api.getNote(node.id)).data);
  } catch (e) {
    toast.error(t('notes.loadFailed'));
  }
};

// Tag-Raute im Graph angeklickt: Graph verlassen, nach dem Tag filtern
// (wie ein Klick auf den Filter-Chip in der Liste).
const filterByTagFromGraph = (tag) => {
  showGraph.value = false;
  activeTag.value = tag;
  searchQuery.value = '';
  loadNotes({ reset: true });
};

// #Tag-Chip innerhalb der offenen Notiz angeklickt: Editor schließen und nach
// dem Tag filtern (wie ein Klick auf den Filter-Chip in der Liste/im Graph).
const filterByTagFromNote = (tag) => {
  closeNoteEditor();
  activeTag.value = tag;
  searchQuery.value = '';
  loadNotes({ reset: true });
};

// Modals
const folderModal = ref(null);      // { mode: 'create'|'rename', id, name }
const deleteFolderModal = ref(null); // { folder }
const moveNoteModal = ref(null);     // { notes } -- eine aus dem Zeilenmenü, mehrere aus der Auswahl
const shareModal = ref(null);        // { folder } → In Projekt freigeben
const druckfassungMappe = ref(null); // die Mappe, deren Druckfassung gerade entsteht
// PDF einer Notiz: Gibt die Quelle mehr als den Standard her, wird erst
// gewählt (PdfAuswahlDialog.vue), sonst gleich gesetzt.
const pdfWahl = ref(null); // die Notiz
const pdfKnopf = (note) => {
  if (api.cleanAlsPdf || api.briefAlsPdf || api.druckfassungAlsPdf) pdfWahl.value = note;
  else exportNotePdf(note);
};
const pdfStandard = () => {
  const note = pdfWahl.value;
  pdfWahl.value = null;
  exportNotePdf(note);
};
const druckfassungNotiz = ref(null); // die Notiz, deren Druckfassung gerade entsteht
const pdfDruckfassung = () => {
  druckfassungNotiz.value = pdfWahl.value;
  pdfWahl.value = null;
};
const quellenMappe = ref(null);      // die Mappe, deren Quellenliste offen ist
// In der Mappenliste selbst merken, nicht nur in der angezeigten Kopie:
// Die Liste wird neu berechnet, und beim nächsten Öffnen sollen die
// Angaben schon dastehen.
const druckfassungGespeichert = (angaben) => {
  const id = druckfassungMappe.value?.id;
  folders.value = folders.value.map((f) => (f.id === id ? { ...f, druckfassung: angaben } : f));
};
const folderError = ref('');

// --- Herausgelöste Zuständigkeiten ---
// Autosave, Anhänge/Zitate und Export haben mit dem Explorer drumherum wenig
// zu tun und stecken je in einem eigenen Composable. Was hier bleibt, ist das
// Zusammenspiel: welche Notiz offen ist, welche Ebene angezeigt wird.
const editorRef = ref(null);
// Der Editor-Kasten endet über der Leiste unten bzw. über der Tastatur
// (Telefon und Tablet) -- sonst schrieb man blind (useRestHoehe).
const editorKasten = ref(null);
const { hoehe: editorHoehe, tastaturOffen } = useRestHoehe(editorKasten);

const {
  noteCitations, noteContextFolderId, insertDialogOpen,
  loadNoteContext, assetResolver, applyInsert, onPasteImage, onAssetOpen,
} = useNoteAssets({ api, editorRef });

const {
  exportingPdfId, downloadingFolderId,
  exportNotePdf, exportNoteMd, downloadFolderZip,
} = useNoteExport({ api });

const {
  saveStatus, saveError, externalChange,
  retrySave, reloadAfterExternalChange,
} = useNoteAutosave({
  api: speicherApi,
  openNote,
  noteReadOnly,
  // Serverantwort in die Listen zurückspiegeln: Änderungsdatum, Zeile im
  // Explorer und der Titel im Wikilink-Autocomplete.
  applySaved: (data) => {
    noteUpdatedAt.value = data.updated_at;
    const idx = notes.value.findIndex((n) => n.id === data.id);
    if (idx !== -1) notes.value[idx] = { ...notes.value[idx], ...data };
    const tIdx = noteTitles.value.findIndex((n) => n.id === data.id);
    if (tIdx !== -1) noteTitles.value[tIdx] = { id: data.id, title: data.title };
  },
  reopenNote: (data) => openNoteEditor(data),
});

// --- Laden ---
// Mappen bilden den Baum (klein, komplett geladen); Notizen kommen pro
// Ebene und Seite. loadAll lädt die Mappen + erste Seite der Ebene.
//
// ERST DIE LISTE, DANN TITEL UND TAGS. Beide lesen alle Notizen; im
// Programm stehen die Aufrufe hinter derselben Speicher-Sperre an, und die
// Liste soll nicht hinter ihnen warten.
const loadAll = async () => {
  isLoading.value = true;
  errorMsg.value = '';
  try {
    folders.value = (await api.getNoteFolders()).data.folders;
    await ordnerLageLaden();
    await loadNotes({ reset: true });
    isLoading.value = false;
    const [titlesRes, tagsRes] = await Promise.all([api.getNoteTitles(), api.getNoteTags()]);
    noteTitles.value = titlesRes.data.items;
    allTags.value = tagsRes.data.items;
  } catch (e) {
    errorMsg.value = t('notes.loadFailed');
    console.error(e);
  } finally {
    isLoading.value = false;
  }
};

// --- Mappe mit einem Ordner verbinden (Desktop-App, docs/plan-notizen-e2e.md 6d) ---
const ordnerLageLaden = async () => {
  if (!api.ordnerLage) return;
  try {
    ordnerLage.value = Object.fromEntries((await api.ordnerLage()).data.map((o) => [o.mappe, o]));
  } catch { ordnerLage.value = {}; }
};
// Eine Notiz gehört höchstens zu einem Ordner: nicht verbinden, wenn die Mappe
// selbst, eine darüber oder eine darunter schon verbunden ist.
const ordnerVerbindbar = (folder) => {
  const elternVon = new Map(folders.value.map((f) => [f.id, f.parent_id]));
  const verbunden = new Set(Object.keys(ordnerLage.value).map(Number));
  const unter = (id, wurzel) => { for (let x = id; x != null; x = elternVon.get(x)) { if (x === wurzel) return true; } return false; };
  return ![...verbunden].some((v) => unter(folder.id, v) || unter(v, folder.id));
};
const ordnerVerbinden = async (folder) => {
  try {
    const ordner = (await api.ordnerVerbinden(folder.id)).data;
    if (!ordner) return;
    await ordnerLageLaden();
    toast.success(t('notes.ordner.verbunden', { ordner }));
  } catch (e) {
    toast.error(e.response?.data?.message || t('notes.ordner.fehler'));
  }
};
const ordnerTrennen = async (folder) => {
  try {
    await api.ordnerTrennen(folder.id);
    await ordnerLageLaden();
    toast.info(t('notes.ordner.getrennt'));
  } catch (e) {
    toast.error(e.response?.data?.message || t('notes.ordner.fehler'));
  }
};

// Beim Suchen gilt standardmäßig „überall": Man sucht meist etwas, dessen
// Mappe man gerade NICHT weiß. Wer eingrenzen will, schaltet um – der Server
// kann Suche, Tag- und Mappen-Filter seit Kurzem kombinieren.
const searchInFolder = ref(false);

const loadNotes = async ({ reset = false } = {}) => {
  const page = reset ? 1 : notesNextPage.value;
  if (page == null) return;
  if (reset) { notes.value = []; notesNextPage.value = null; }
  const suchend = searchQuery.value.trim() !== '';
  const folderId = (suchend && !searchInFolder.value) ? null : currentFolderId.value;
  const res = await api.getNotes(folderId, page, activeTag.value, searchQuery.value.trim());
  notes.value = reset ? res.data.items : [...notes.value, ...res.data.items];
  notesNextPage.value = res.data.next_page;
};

// Suche-während-des-Tippens: verzögert nachladen. Der Tag-Filter bleibt
// bestehen – Suche und Tag greifen gemeinsam.
const runSearch = debounce(() => loadNotes({ reset: true }), 300);
watch(searchQuery, runSearch);
watch(searchInFolder, () => loadNotes({ reset: true }));
const clearSearch = () => { searchQuery.value = ''; searchInFolder.value = false; };
const sucheOeffnen = async () => {
  showGraph.value = false;
  closeNoteEditor();
  sucheOffen.value = true;
  await nextTick();
  suchFeld.value?.focus();
};
const sucheSchliessen = () => {
  sucheOffen.value = false;
  clearSearch();
};

const loadMoreNotes = async () => {
  loadingMore.value = true;
  try { await loadNotes(); } finally { loadingMore.value = false; }
};

// Ebene wechseln: aktuelle Mappe setzen und deren Notizen frisch laden
// (hebt einen aktiven Tag-Filter auf).
const goToFolder = (id) => {
  currentFolderId.value = id;
  activeTag.value = null;
  searchQuery.value = '';
  loadNotes({ reset: true });
};

// --- Aktuelle Ebene: Mappen zuerst, dann Notizen, jeweils das zuletzt Geänderte oben ---
// Mit aktivem Tag-Filter: flache Notiz-Liste über alle Mappen, keine Ordner.
const stand = (eintrag) => new Date(eintrag.updated_at ?? 0).getTime() || 0;
const neuesteZuerst = (a, b) => stand(b) - stand(a);
const currentItems = computed(() => {
  if (activeTag.value || searchQuery.value.trim() !== '') {
    return notes.value
      .slice()
      .sort(neuesteZuerst)
      .map((n) => ({ ...n, type: 'note', name: n.title || t('notes.untitled') }));
  }
  const folderItems = childFolders(folders.value, currentFolderId.value)
    .sort(neuesteZuerst)
    .map((f) => ({ ...f, type: 'folder' }));
  const noteItems = notes.value
    .filter((n) => (n.note_folder_id ?? null) === currentFolderId.value)
    .sort(neuesteZuerst)
    .map((n) => ({ ...n, type: 'note', name: n.title || t('notes.untitled') }));
  return [...folderItems, ...noteItems];
});

// --- Breadcrumbs (aus der flachen Mappen-Liste aufgebaut) ---
const displayBreadcrumbs = computed(() => buildBreadcrumbs(folders.value, currentFolderId.value));

// --- Navigation ---
// Pfad-Klick schließt eine offene Notiz (der Pfad bleibt beim Bearbeiten
// sichtbar) und wechselt dann in die Mappe.
const navigateTo = (id) => { closeNoteEditor(); goToFolder(id); };
const enterFolder = (id) => goToFolder(id);
const goUp = () => {
  const bc = displayBreadcrumbs.value;
  goToFolder(bc.length > 1 ? bc[bc.length - 2].id : null);
};

// --- Notiz öffnen / schließen ---
// Die Explorer-Liste kommt ohne content (Performance); beim Öffnen wird
// die volle Notiz nachgeladen.
const openNoteEditor = async (note) => {
  let full = note;
  if (note.content === undefined) {
    try {
      full = (await api.getNote(note.id)).data;
    } catch (e) {
      toast.error(t('notes.loadFailed'));
      return;
    }
  }
  // Ein Board öffnet seine eigene Fläche statt des Editors.
  if (istBoard(full.content)) {
    boardOffen.value = full;
    return;
  }
  // Anhänge + Zitier-Kandidaten der Mappe VOR dem Editor laden, damit
  // ![](pfad)-Bilder beim ersten Rendern aufgelöst werden können.
  await loadNoteContext(full.note_folder_id ?? null);
  sitzungSchliessen();
  if (api.sitzungOeffnen && full.access !== 'read') {
    try {
      const s = await api.sitzungOeffnen(full);
      s.notizId = full.id;
      sitzung.value = s;
    } catch (e) {
      // Ohne Sitzung wie bisher (etwa: ein Mitglied mit älterer App hält die
      // Sperre -- dann sagt es das Speichern ohnehin).
      if (String(e).includes('older app')) toast.error(String(e));
      else sitzungNachholen(full.id);
    }
  }
  openNote.value = { ...full };
  // Änderungsdatum separat halten (nicht in openNote), damit der Deep-Watch
  // beim Aktualisieren keine Save-Schleife auslöst.
  noteUpdatedAt.value = full.updated_at;
  saveStatus.value = null;
  saveError.value = '';
  loadBacklinks(full.id);
};

const closeNoteEditor = () => {
  const wasOpen = openNote.value != null;
  openNote.value = null;
  sitzungSchliessen();
  backlinks.value = [];
  // Tags können sich beim Bearbeiten geändert haben – Chips leise auffrischen.
  if (wasOpen) {
    api.getNoteTags().then((r) => { allTags.value = r.data.items; }).catch(() => {});
  }
};

useZurueckEineEbene(
  () => displayBreadcrumbs.value.length - 1 + (openNote.value ? 1 : 0),
  () => (openNote.value ? closeNoteEditor() : goUp()),
);

const openItem = (item) => {
  if (item.type === 'folder') enterFolder(item.id);
  else openNoteEditor(item);
};

// --- Backlinks („Verlinkt von …") der offenen Notiz ---
const loadBacklinks = async (noteId) => {
  backlinks.value = [];
  backlinksOpen.value = false; // bei jeder neu geöffneten Notiz wieder zuklappen
  tagsOpen.value = false;      // Tag-Chips ebenfalls eingeklappt starten
  try {
    backlinks.value = (await api.getNoteBacklinks(noteId)).data.items;
  } catch (e) { /* Panel ist optional – Fehler nicht störend melden */ }
};

// --- [[Wikilink]] angeklickt: Notiz per Titel öffnen (oder anlegen) ---
// noteTitles ist nur ein schneller Weg: Die Liste ist serverseitig auf 2000
// Einträge gedeckelt. Ein Fehltreffer darin heißt also NICHT, dass die Notiz
// fehlt – deshalb vor dem Anlege-Angebot immer den Server fragen. Sonst legt
// der Editor oberhalb der Grenze Duplikate an, und doppelte Titel machen die
// Wikilink-Auflösung dauerhaft mehrdeutig.
const onWikilink = async (title) => {
  const openById = async (id) => {
    try {
      openNoteEditor((await api.getNote(id)).data);
    } catch (e) {
      toast.error(t('notes.loadFailed'));
    }
  };

  // Kanonische Ziele („20260731153042 Titel") sind über die Titel-Liste nicht
  // auflösbar. Die Id abzuschneiden und über den Rest zu suchen wäre FALSCH:
  // Bei zwei gleichnamigen Notizen unterscheidet genau sie die beiden. Also
  // fragt hier immer der Server, der zk_id kennt.
  const hatIdPraefix = /^\d{14}(\s|$)/.test(title.trim());

  const cached = hatIdPraefix
    ? null
    : noteTitles.value.find((n) => (n.title || '').toLowerCase() === title.toLowerCase());
  if (cached) { await openById(cached.id); return; }

  try {
    const found = (await api.resolveTitle(title)).data?.note;
    if (found) {
      // Vorhanden, nur außerhalb der gedeckelten Liste – für den nächsten Klick merken.
      noteTitles.value.push({ id: found.id, title: found.title });
      await openById(found.id);
      return;
    }
  } catch (e) {
    // Im Zweifel NICHT das Anlegen anbieten – ein Netzfehler darf kein Duplikat erzeugen.
    toast.error(t('notes.loadFailed'));
    return;
  }

  // Trägt das Ziel eine Kennung, hat die Notiz einmal existiert. Anlegen
  // repariert das NICHT: Die neue Notiz bekäme eine neue Kennung, der Verweis
  // zeigte weiter auf die alte. Also sagen, was ist, statt etwas anzubieten,
  // das den Klick beim nächsten Mal genauso enden lässt.
  if (hatIdPraefix) { toast.error(t('notes.wikiTargetGone')); return; }

  // Wie in Obsidian: unaufgelöster Link bietet das Anlegen an.
  if (!(await confirmDialog(t('notes.wikiCreateConfirm', { title }), { title: t('notes.wikiCreateTitle'), confirmLabel: t('notes.wikiCreateAction') }))) return;
  try {
    const res = await api.createNote({ title, content: '', note_folder_id: currentFolderId.value });
    noteTitles.value.push({ id: res.data.id, title: res.data.title });
    if ((res.data.note_folder_id ?? null) === currentFolderId.value) notes.value.unshift(res.data);
    openNoteEditor(res.data);
  } catch (e) {
    toast.error(t('notes.createNoteFailed'));
  }
};

// Backlink-Chip angeklickt: Quelle öffnen.
const openBacklink = async (link) => {
  try {
    openNoteEditor((await api.getNote(link.id)).data);
  } catch (e) {
    toast.error(t('notes.loadFailed'));
  }
};

// --- Notiz CRUD ---
const handleCreateNote = async () => {
  try {
    // Ohne Titel anlegen: Den bestimmt die erste Zeile, sobald etwas darin
    // steht (NoteTitle::fromContent). Vorher hieß jede neue Notiz „Neue
    // Notiz" – ein Dutzend gleichnamiger Einträge im Vault, und
    // `[[Neue Notiz]]` war mehrdeutig.
    //
    // Bewusst kein deutschsprachiger Vorgabewert, den das Backend erkennen
    // müsste: Auf Englisch hieße er „New note", und ein Vergleich gegen eine
    // übersetzte Zeichenkette wäre brüchig. Leer ist eindeutig.
    const res = await api.createNote({ title: '', content: '', note_folder_id: currentFolderId.value });
    notes.value.unshift(res.data);
    noteTitles.value.push({ id: res.data.id, title: res.data.title });
    openNoteEditor(res.data);
  } catch (e) {
    toast.error(t('notes.createNoteFailed'));
  }
};

// --- Boards ---
const titelVon = (id) => noteTitles.value.find((n) => n.id === id)?.title ?? null;

const submitBoard = async (rawName) => {
  const name = rawName.trim();
  if (!name) return;
  const modal = boardModal.value;
  boardModal.value = null;
  try {
    if (modal?.mode === 'rename') {
      const res = await api.updateNote(modal.note.id, { title: name });
      const i = notes.value.findIndex((n) => n.id === modal.note.id);
      if (i !== -1) notes.value[i] = { ...notes.value[i], title: res.data?.title ?? name };
      const tIdx = noteTitles.value.findIndex((n) => n.id === modal.note.id);
      if (tIdx !== -1) noteTitles.value[tIdx] = { id: modal.note.id, title: name };
      return;
    }
    const res = await api.createNote({ title: name, content: leeresBoard(), note_folder_id: currentFolderId.value });
    notes.value.unshift({ ...res.data, board: true });
    noteTitles.value.push({ id: res.data.id, title: res.data.title });
    boardOffen.value = res.data;
  } catch (e) {
    toast.error(t('notes.board.anlegenFehler'));
  }
};

// Zurück aus dem Board: Datum und Reihenfolge der Liste nachziehen.
const boardSchliessen = () => {
  boardOffen.value = null;
  loadNotes({ reset: true });
};

// In einer fremden geteilten Mappe kommt Gelöschtes in den Papierkorb der
// Besitzerin (`api.papierkorbVon`), nicht in den eigenen.
const loeschFrage = (name) => (api.papierkorbVon
  ? t('notes.confirmMoveToTrashVon', { name, von: api.papierkorbVon })
  : t('notes.confirmMoveToTrash', { name }));

const handleDeleteNote = async (note) => {
  if (!(await confirmDialog(loeschFrage(note.title || t('notes.untitled')), { title: t('notes.moveToTrashTitle'), confirmLabel: t('notes.moveAction') }))) return;
  try {
    await api.deleteNote(note.id);
    notes.value = notes.value.filter((n) => n.id !== note.id);
    if (openNote.value?.id === note.id) closeNoteEditor();
  } catch (e) {
    toast.error(t('notes.deleteNoteFailed'));
  }
};

// --- Notiz verschieben ---
// Alle Mappen als eingerückte Liste (DFS) für den Verschieben-Dialog.
const folderOptions = computed(() => folderTreeOptions(folders.value));
// Synthetische Eigentümer-Gruppe („Mappen von X", nur im Projekt): reine
// Navigationsebene ohne echte Mappe -> hier nichts anlegen/keine Aktionen.
const currentFolderIsOwnerGroup = computed(() => folders.value.find((f) => f.id === currentFolderId.value)?.owner_group === true);

const moveNote = async (note, folderId) => {
  try {
    const res = await api.updateNote(note.id, { note_folder_id: folderId });
    // Verschobene Notiz verlässt die aktuelle Ebene → aus der Liste nehmen.
    if ((folderId ?? null) !== (currentFolderId.value ?? null)) {
      notes.value = notes.value.filter((n) => n.id !== note.id);
    } else {
      const idx = notes.value.findIndex((n) => n.id === note.id);
      if (idx !== -1) notes.value[idx] = { ...notes.value[idx], ...res.data };
    }
    if (openNote.value?.id === note.id) openNote.value = { ...openNote.value, note_folder_id: folderId };
    return true;
  } catch (err) {
    toast.error(err.response?.data?.message || t('notes.moveFailed'));
    return false;
  }
};
const notizenVerschieben = async (folderId) => {
  const liste = moveNoteModal.value.notes;
  moveNoteModal.value = null;
  for (const note of liste) {
    if (!(await moveNote(note, folderId))) break;
  }
  auswahl.ende();
};
const moveNoteTitel = computed(() => {
  const liste = moveNoteModal.value?.notes ?? [];
  return liste.length === 1
    ? t('notes.moveNoteTitle', { name: liste[0].title || t('notes.untitled') })
    : t('common.auswahl.verschiebenTitel', { count: liste.length });
});
const moveNoteAktuell = computed(() => {
  const liste = moveNoteModal.value?.notes ?? [];
  return liste.length === 1 ? (liste[0].note_folder_id ?? null) : currentFolderId.value;
});

// --- Mappen CRUD ---
const openCreateFolder = () => {
  folderError.value = '';
  folderModal.value = { mode: 'create', id: null, name: '' };
};
const openRenameFolder = (folder) => {
  folderError.value = '';
  folderModal.value = { mode: 'rename', id: folder.id, name: folder.name };
};
const submitFolder = async (rawName) => {
  const name = rawName.trim().replace(/[/\\?%*:|"<>]/g, '');
  if (!name) {
    folderError.value = t('notes.invalidFolderName');
    return;
  }
  try {
    if (folderModal.value.mode === 'create') {
      await api.createNoteFolder(name, currentFolderId.value);
    } else {
      await api.updateNoteFolder(folderModal.value.id, { name });
    }
    folderModal.value = null;
    await loadAll();
  } catch (err) {
    folderError.value = err.response?.data?.message || t('notes.folderSaveFailed');
  }
};

const confirmDeleteFolder = async (mode) => {
  const folder = deleteFolderModal.value.folder;
  try {
    await api.deleteNoteFolder(folder.id, mode);
    deleteFolderModal.value = null;
    // Gelöscht aus der geöffneten Mappe heraus (Menü „Aktionen“): eine Ebene hoch.
    if (folder.id === currentFolderId.value) goToFolder(folder.parent_id ?? null);
    await loadAll();
  } catch (err) {
    toast.error(err.response?.data?.message || t('common.deleteFailed'));
  }
};

// Papierkorb: läuft zentral über /papierkorb (Trash.vue).

// --- Aktions-Definitionen für die ActionButtons-Komponente ---
// (Darstellung zentral in components/container, Definition bleibt hier.)
const folderActions = (item) => {
  if (item.owner_group) return [];
  // Umbenennen/Freigeben/Löschen nur für EIGENE Mappen (access 'owner'). Fremde
  // bzw. KI-Mappen (im Projekt mit Stufe read/edit sichtbar) darf man nicht
  // strukturell ändern – sonst liefe man in einen 403. Das Herauslösen aus dem
  // Projekt geschieht über den Freigaben-Reiter. Persönliche Ansicht: kein
  // access-Feld -> alles erlaubt.
  const owns = !item.access || item.access === 'owner';
  const actions = api.exportNoteFolder
    ? [{ key: 'zip', icon: Download, title: t('notes.downloadZip'), onClick: () => downloadFolderZip(item), loading: downloadingFolderId.value === item.id }]
    : [];
  if (owns) {
    // Die Druckfassung hebt ihre Angaben an der Mappe auf -- deshalb nur
    // an eigenen Mappen, und nur wo die Quelle setzen kann.
    if (api.druckfassungAlsPdf) {
      actions.push({ key: 'druckfassung', icon: FileText, title: t('notes.druckfassung.aktion'), onClick: () => { druckfassungMappe.value = item; } });
    }
    // Die Quellen, aus denen Notizen und Druckfassung zitieren.
    if (api.quellenLesen) {
      actions.push({ key: 'quellen', icon: Quote, title: t('notes.quellen.aktion'), onClick: () => { quellenMappe.value = item; } });
    }
    // Nur die Desktop-App bietet das an (die Quelle hat dann ordnerVerbinden).
    if (api.ordnerVerbinden) {
      const lage = ordnerLage.value[item.id];
      if (lage) {
        actions.push({ key: 'ordner-zeigen', icon: FolderOpen, title: t(lage.fehlt ? 'notes.ordner.fehlt' : 'notes.ordner.zeigen', { ordner: lage.ordner }), onClick: () => api.ordnerZeigen(item.id) });
        actions.push({ key: 'ordner-trennen', icon: Unlink, title: t('notes.ordner.trennen'), onClick: () => ordnerTrennen(item) });
      } else if (ordnerVerbindbar(item)) {
        actions.push({ key: 'ordner-verbinden', icon: FolderSync, title: t('notes.ordner.verbinden'), onClick: () => ordnerVerbinden(item) });
      }
    }
    actions.push({ key: 'rename', icon: Pencil, title: t('notes.rename'), onClick: () => openRenameFolder(item) });
    if (props.erweiterungen.teilen) {
      actions.push({ key: 'share', icon: Share2, title: t('notes.shareToProject'), onClick: () => { shareModal.value = { folder: item }; } });
    }
    // Bibliothek („Aus openany") ist eigentümer-lokal -> nur in der persönlichen Ansicht.
    actions.push({ key: 'trash', icon: Trash2, title: t('notes.delete'), onClick: () => { deleteFolderModal.value = { folder: item }; }, danger: true });
  }
  return actions;
};
// Der Knopf „Aktionen“ im Kopf: in einer Mappe deren Aktionen, ganz oben
// das Einlesen aus den Dateien (es gilt für alle Notizen, nicht für eine
// Mappe). Die Mappen-Zeilen der Liste tragen keine Knöpfe mehr.
const currentFolder = computed(() => folders.value.find((f) => f.id === currentFolderId.value) ?? null);
// In einer nur lesbaren Mappe (geteilt mit „ansehen") nichts anlegen.
const nurLesen = computed(() => currentFolder.value?.access === 'read');
// Den Abschnitt „Verlinkt“ nur in eigenen Mappen (docs/plan-verlinkungen-in-
// mappen.md, Entscheidung 7): Bei einer geteilten lägen die PDFs in fremden
// Dokumenten und ließen sich hier nicht öffnen.
const verlinkungenZeigen = computed(() => Boolean(api.getFolderLinks)
  && !searchQuery.value.trim()
  && !currentFolderIsOwnerGroup.value
  && (currentFolder.value?.access ?? 'owner') === 'owner');
const kopfAktionen = computed(() => {
  if (openNote.value) return [];
  // Ganz oben gibt es keine Mappen-Aktionen; dort steht statt des Menüs
  // der Knopf „Einlesen“ (Vorlage unten).
  if (currentFolderId.value === null) return [];
  return currentFolder.value ? folderActions(currentFolder.value) : [];
});
/*
 * MEHRFACHAUSWAHL (useAuswahl): Notizen und Boards, keine Mappen -- die
 * lassen sich hier nicht verschieben, und ihr Löschen fragt eigens, was mit
 * dem Inhalt geschieht. Ohne deleteNote (geteilte Mappe) gar nicht.
 */
const auswahl = reactive(useAuswahl({
  eintraege: () => currentItems.value,
  kannWaehlen: () => Boolean(api.deleteNote) && !openNote.value,
  waehlbar: (e) => e.type !== 'folder',
  schluessel: (e) => `${e.type}-${e.id}`,
  oeffnen: (item) => openItem(item),
}));
watch([currentFolderId, searchQuery, activeTag, openNote], () => auswahl.ende());
const auswahlFilter = computed(() => [
  { key: 'notizen', label: t('common.auswahl.nur.notizen'), passt: (e) => !e.board },
  { key: 'boards', label: t('common.auswahl.nur.boards'), passt: (e) => Boolean(e.board) },
]);
const auswahlLoeschen = async () => {
  const liste = [...auswahl.gewaehlte];
  const frage = api.papierkorbVon
    ? t('notes.auswahlLoeschenVon', { count: liste.length, von: api.papierkorbVon })
    : t('common.auswahl.loeschenFrage', { count: liste.length });
  if (!(await confirmDialog(frage, { title: t('notes.moveToTrashTitle'), confirmLabel: t('notes.moveAction') }))) return;
  let fehler = false;
  for (const note of liste) {
    try {
      await api.deleteNote(note.id);
      notes.value = notes.value.filter((n) => n.id !== note.id);
    } catch (e) {
      fehler = true;
    }
  }
  auswahl.ende();
  if (fehler) toast.error(t('notes.deleteNoteFailed'));
};
const auswahlAktionen = computed(() => [
  { key: 'move', icon: FolderInput, label: t('common.auswahl.verschieben'), onClick: () => { moveNoteModal.value = { notes: [...auswahl.gewaehlte] }; } },
  { key: 'trash', icon: Trash2, label: t('common.auswahl.loeschen'), onClick: auswahlLoeschen, danger: true },
]);
const auswahlMoeglich = computed(() => auswahl.waehlbare.length > 0);
// Schmal steht „Auswählen“ im Menü neben „+ Neu“, am Desktop der eigene Knopf.
const breit = useBreit();
const kopfMenue = computed(() => [
  ...kopfAktionen.value,
  ...(auswahlMoeglich.value && !breit.value
    ? [{ key: 'auswaehlen', icon: SquareCheck, title: t('common.auswahl.auswaehlen'), onClick: () => auswahl.start() }]
    : []),
]);

const noteActions = (item) => ([
  // Ein Board hat keinen Editor mit Titelzeile: Umbenennen steht hier.
  ...(item.board && api.updateNote && item.access !== 'read'
    ? [{ key: 'rename', icon: Pencil, title: t('notes.rename'), onClick: () => { boardModal.value = { mode: 'rename', note: item }; } }]
    : []),
  // Ohne deleteNote (geteilte Mappe im Projekt) weder verschieben noch löschen.
  ...(api.deleteNote
    ? [
        { key: 'move', icon: FolderInput, title: t('notes.moveToFolder'), onClick: () => { moveNoteModal.value = { notes: [item] }; } },
        { key: 'trash', icon: Trash2, title: t('notes.delete'), onClick: () => handleDeleteNote(item), danger: true },
      ]
    : []),
]);


onMounted(async () => {
  await loadAll();
  // Notiz gleich öffnen: entweder als Prop (Verweis aus dem Projekt-Chat)
  // oder als Deep-Link von der Widget-Startseite (/notes?note=ID).
  // Als Text übergeben ist es eine zk_id (geteilte Mappe, Karte im
  // Whiteboard) -- Ziffern zwar, aber kein Zahlenschlüssel.
  const roh = props.initialNoteId;
  const noteId = (typeof roh === 'string' && roh ? roh : Number(roh))
    || Number(new URLSearchParams(window.location.search).get('note'));
  if (noteId) openNoteEditor({ id: noteId });
});
</script>

<template>
  <!-- Rahmen: eigenständige Seite (ModulePage-Maße) oder eingebettet ohne
       Rahmen (z. B. Projekt-Tab, der schon einen äußeren Rahmen mitbringt). -->
  <!-- Eingebettet (im Speicher-Rahmen) nur der vertikale Rhythmus, sonst der
       gemeinsame Seiten-Rahmen aller Modul-Seiten. -->
  <component :is="embedded ? 'div' : ModulePage" :class="embedded ? 'space-y-1 sm:space-y-6' : ''">

    <!-- Titel + Aktionen: Mobil ohne Icon-Kachel/Titel, die Buttons
         rücken in die Titelzeile. Der Papierkorb wohnt zentral unter
         /papierkorb (Profil-/Burgermenü). -->
    <ModuleHeader :fest="!embedded">
      <div class="flex items-center gap-2 sm:gap-3">
        <!-- Alle Kopf-Knöpfe aus BaseButton: gleiche Schrift, gleiche Höhe.
             Nur Ausgewähltes (Suche/Graph offen) in der Themenfarbe; dann
             ist Anlegen gesperrt. -->
        <BaseButton
          groesse="kopf"
          :variant="sucheOffen ? 'primary' : 'secondary'"
          :title="t('notes.suche')"
          :aria-pressed="sucheOffen"
          @click="sucheOffen ? sucheSchliessen() : sucheOeffnen()"
        >
          <Search class="w-4 h-4" />
          <span class="hidden sm:inline">{{ t('notes.suche') }}</span>
        </BaseButton>

        <BaseButton
          v-if="erweiterungen.graph"
          groesse="kopf"
          :variant="showGraph ? 'primary' : 'secondary'"
          :title="t('notes.graphTitle')"
          :aria-pressed="showGraph"
          @click="toggleGraph"
        >
          <Waypoints class="w-4 h-4" />
          <span class="hidden sm:inline">{{ t('notes.graphButton') }}</span>
        </BaseButton>

        <BaseButton
          v-if="!currentFolderIsOwnerGroup && !nurLesen"
          groesse="kopf"
          variant="secondary"
          :disabled="sucheOffen || showGraph"
          @click="openCreateFolder"
        >
          <Plus class="w-4 h-4" />
          <span>{{ t('notes.newFolder') }}</span>
        </BaseButton>

          <BaseButton
            v-if="!currentFolderIsOwnerGroup && !nurLesen"
            @click="handleCreateNote"
            groesse="kopf"
            variant="secondary"
            :disabled="sucheOffen || showGraph"
          >
            <Plus class="w-4 h-4" />
            <span>{{ t('notes.newNote') }}</span>
          </BaseButton>

          <BaseButton
            v-if="!currentFolderIsOwnerGroup && !nurLesen"
            @click="boardModal = { mode: 'create' }"
            groesse="kopf"
            variant="secondary"
            :disabled="sucheOffen || showGraph"
          >
            <Plus class="w-4 h-4" />
            <span>{{ t('notes.board.neu') }}</span>
          </BaseButton>
      </div>
    </ModuleHeader>

    <!-- Graph-Ansicht der Wikilinks (ersetzt Pfad und Explorer) -->
    <component :is="erweiterungen.graph" v-if="showGraph && erweiterungen.graph" :load-graph="api.getGraph" @open="openFromGraph" @tag="filterByTagFromGraph" />

    <!-- EIN Block aus Kopf (Suche oder Pfad) und Inhalt (Editor oder
         Liste): So hängen beide ohne den Abstand des Seitenrahmens
         aneinander, statt ihn mit einem negativen Rand zurückzunehmen. -->
    <div v-else class="randlos-stapel">
      <!-- Breadcrumbs: bleiben auch bei geöffneter Notiz stehen – der
           Notiztitel hängt dann als letztes Glied am Pfad, ein Klick auf
           eine Mappe schließt den Editor und wechselt dorthin. -->
      <!-- Suche: Titel und Inhalt aller Notizen; die Treffer zeigt die Liste darunter. -->
      <div v-if="sucheOffen && !showGraph && !openNote" class="karte rounded-b-none p-3 sm:p-4 space-y-2">
        <div class="relative">
          <Search class="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-leise pointer-events-none" />
          <input
            ref="suchFeld"
            v-model="searchQuery"
            type="text"
            inputmode="search"
            enterkeyhint="search"
            autocomplete="off"
            :placeholder="t('notes.searchPlaceholder')"
            :aria-label="t('notes.suche')"
            class="w-full pl-9 pr-10 py-2.5 bg-vertieft border border-linie rounded-xl text-sm font-medium focus:outline-none focus:ring-2 focus:ring-marke text-schrift"
            @keydown.esc="sucheSchliessen"
          />
          <button type="button" :title="t('common.close')" :aria-label="t('common.close')" class="absolute right-2 top-1/2 -translate-y-1/2 p-1.5 text-leise hover:bg-auflage rounded-lg cursor-pointer" @click="sucheSchliessen">
            <X class="w-4 h-4" />
          </button>
        </div>
        <!-- Nur, wenn die Suche in einer Mappe geöffnet wurde. -->
        <label v-if="currentFolderId" class="flex items-center gap-1.5 px-1 text-xs font-bold text-leise cursor-pointer select-none">
          <input v-model="searchInFolder" type="checkbox" class="w-3.5 h-3.5 rounded border-linie text-marke focus:ring-marke" />
          {{ t('notes.searchInFolder') }}
        </label>
      </div>

      <AuswahlKopf v-else-if="!showGraph && !openNote && auswahl.waehlt" :auswahl="auswahl" :filter="auswahlFilter" :aktionen="auswahlAktionen" />
      <ContainerBreadcrumbs
        v-else-if="!showGraph"
        :crumbs="displayBreadcrumbs"
        :tail="openNote ? (openNote.title || t('notes.untitled')) : null"
        :schliessbar="!!openNote"
        :attached="true"
        @schliessen="closeNoteEditor"
        @navigate="navigateTo"
      >
        <template #right>
          <AuswahlMenue v-if="auswahlMoeglich" :auswahl="auswahl" :filter="auswahlFilter" class="hidden md:flex ml-3 shrink-0" />
          <AktionenMenue v-if="kopfMenue.length" :actions="kopfMenue" :label="t('notes.newFolder')" class="ml-2 shrink-0" />
        </template>
      </ContainerBreadcrumbs>

      <!-- Editor-Ansicht (ersetzt den Explorer, solange eine Notiz offen ist) -->
      <div v-if="openNote" ref="editorKasten" class="karte rounded-t-none shadow-sm flex flex-col overflow-hidden h-[calc(100vh-10rem)] min-h-[24rem]"
        :style="editorHoehe ? { height: editorHoehe + 'px', minHeight: 0 } : null">
        <div class="notiz-kopf h-14 border-b border-linie px-4 sm:px-6 flex items-center justify-between bg-slate-50/50 dark:bg-slate-950/50 gap-3 shrink-0">
          <input v-model="openNote.title" type="text" :readonly="noteReadOnly" :placeholder="t('notes.noteInput')"
            class="notiz-titel bg-transparent border-none text-lg font-bold text-schrift placeholder:text-slate-400 focus:outline-none focus:ring-0 w-full" />
          <!-- Gespeichert? AUF DEM TELEFON HIER, am Schreibtisch in der Leiste des
               Editors. Die Leiste steht unterhalb von `md` nur bei offener
               Tastatur da; ist sie zu, sähe man sonst nirgends, ob der Text
               angekommen ist. Nur das Zeichen – der
               Platz neben dem Titel ist knapp, der Text steht im Tooltip. -->
          <span class="md:hidden shrink-0 flex items-center" aria-live="polite">
            <Loader2 v-if="saveStatus === 'saving'" class="w-4 h-4 animate-spin text-marke" :title="t('editor.saving')" />
            <Check v-else-if="saveStatus === 'saved'" class="w-4 h-4 text-emerald-500" :title="t('editor.saved')" />
            <button v-else-if="saveStatus === 'error'" type="button" @click="retrySave" :title="saveError || t('editor.saveError')"
              class="p-1 text-rose-500"><AlertCircle class="w-4 h-4" /></button>
          </span>
          <div class="notiz-werkzeuge flex items-center gap-2 shrink-0">
              <button @click="editorRef?.undo()" :title="t('notes.undo')"
                class="p-1.5 text-slate-400 hover:text-marke hover:bg-marke-leise rounded-xl transition-colors"><Undo class="w-4 h-4" /></button>
              <button @click="editorRef?.redo()" :title="t('notes.redo')"
                class="p-1.5 text-slate-400 hover:text-marke hover:bg-marke-leise rounded-xl transition-colors"><Redo class="w-4 h-4" /></button>
              <!-- Quelltext, nur lesen: der Text, wie er in der .md-Datei steht. -->
              <button @click="editorRef?.quelltextUmschalten()"
                :title="editorRef?.showSource ? t('editor.switchToEditor') : t('editor.showSource')"
                :aria-label="editorRef?.showSource ? t('editor.switchToEditor') : t('editor.showSource')"
                :aria-pressed="Boolean(editorRef?.showSource)"
                class="p-1.5 hover:text-marke hover:bg-marke-leise rounded-xl transition-colors"
                :class="editorRef?.showSource ? 'text-marke bg-marke-leise' : 'text-slate-400'">
                <component :is="editorRef?.showSource ? Pencil : FileText" class="w-4 h-4" /></button>
              <button @click="exportNoteMd(openNote)" :title="t('notes.downloadMd')"
                class="p-1.5 text-slate-400 hover:text-marke hover:bg-marke-leise rounded-xl transition-colors"><IconMd class="w-4 h-4" /></button>
              <button v-if="api.exportNotePdf" @click="pdfKnopf(openNote)" :disabled="exportingPdfId === openNote.id" :title="t('notes.downloadPdf')"
                class="p-1.5 text-slate-400 hover:text-marke hover:bg-marke-leise rounded-xl transition-colors disabled:opacity-50">
                <Loader2 v-if="exportingPdfId === openNote.id" class="w-4 h-4 animate-spin" />
                <IconPdf v-else class="w-4 h-4" />
              </button>
          </div>
        </div>

        <!-- Von außen geändert (Zettlr, Sync-Client): Der Server hat das
             Überschreiben verweigert. Erst neu laden, dann weiterschreiben. -->
        <div v-if="externalChange" class="mx-4 mb-3 p-3 rounded-xl border border-amber-300 dark:border-amber-700/60 bg-amber-50 dark:bg-amber-900/20 flex items-start gap-3">
          <AlertTriangle class="w-5 h-5 shrink-0 text-amber-600 dark:text-amber-400 mt-0.5" />
          <div class="min-w-0 flex-1">
            <p class="text-sm font-bold text-amber-800 dark:text-amber-300">{{ t('notes.externalChangeTitle') }}</p>
            <p class="text-xs text-amber-700 dark:text-amber-400 mt-0.5">{{ saveError || t('notes.externalChangeHint') }}</p>
          </div>
          <button @click="reloadAfterExternalChange"
            class="shrink-0 px-3 py-1.5 text-xs font-bold text-white bg-amber-600 hover:bg-amber-700 rounded-lg transition-colors">
            {{ t('notes.reloadNote') }}
          </button>
        </div>

        <!-- Wer mitschreibt (nur in einer Sitzung, nur wenn andere da sind). -->
        <Anwesende v-if="sitzung" class="mx-4 mb-2"
          :teilnehmer="sitzung.anwesende.value" :ich="sitzung.kennung" :aus="sitzung.aus.value" />

        <!-- WYSIWYG-Markdown-Editor (Quelle = Markdown) -->
        <MarkdownEditor
          ref="editorRef"
          :key="openNote.id + (sitzung ? ':gemeinsam' : '')"
          :sitzung="sitzung?.editor ?? null"
          v-model="openNote.content"
          :read-only="noteReadOnly"
          :save-status="saveStatus"
          :save-error="saveError"
          :wikilinks="true"
          :wikilink-suggestions="noteTitles"
          :tag-suggestions="allTags"
          :asset-resolver="assetResolver"
          :citations="noteCitations"
          @wikilink="onWikilink"
          :einfuegbar="Boolean(erweiterungen.einfuegen)"
          @insert="insertDialogOpen = true"
          @paste-image="onPasteImage"
          @asset-open="onAssetOpen"
          @retry="retrySave"
          class="flex-1 min-h-0"
        />

        <!-- KI des Projekts: nur, wenn die Datenquelle eine anbietet. -->

        <!-- Beziehungen UNTER der Notiz: „Verlinkt von" (wer verlinkt per
             [[Wikilink]] hierher?) und die #Tags der Notiz. Beide eingeklappt,
             damit die Chip-Listen wenig Platz brauchen. -->
        <div v-if="(backlinks.length || noteTags.length) && !tastaturOffen" class="px-4 sm:px-6 py-2 border-t border-linie flex items-start gap-x-5 gap-y-2 flex-wrap shrink-0">
          <div v-if="backlinks.length" class="flex items-center gap-2 flex-wrap">
            <button @click="backlinksOpen = !backlinksOpen"
              class="flex items-center gap-1 text-xs font-bold text-slate-400 dark:text-slate-500 uppercase tracking-wider hover:text-slate-600 dark:hover:text-slate-300 transition-colors cursor-pointer">
              <ChevronRight class="w-3.5 h-3.5 transition-transform" :class="backlinksOpen ? 'rotate-90' : ''" />
              <Link2 class="w-3.5 h-3.5" /> {{ t('notes.backlinksLabel') }}
              <span class="text-slate-400 dark:text-slate-500 normal-case">({{ backlinks.length }})</span>
            </button>
            <template v-if="backlinksOpen">
              <button v-for="link in backlinks" :key="link.id" @click="openBacklink(link)"
                class="px-2.5 py-1 text-xs font-bold text-fliess bg-auflage hover:bg-slate-200 dark:hover:bg-slate-700 rounded-xl transition-colors">
                {{ link.title || t('notes.untitled') }}
              </button>
            </template>
          </div>
          <div v-if="noteTags.length" class="flex items-center gap-2 flex-wrap">
            <button @click="tagsOpen = !tagsOpen"
              class="flex items-center gap-1 text-xs font-bold text-slate-400 dark:text-slate-500 uppercase tracking-wider hover:text-slate-600 dark:hover:text-slate-300 transition-colors cursor-pointer">
              <ChevronRight class="w-3.5 h-3.5 transition-transform" :class="tagsOpen ? 'rotate-90' : ''" />
              <Tag class="w-3.5 h-3.5" /> {{ t('notes.noteTagsLabel') }}
              <span class="text-slate-400 dark:text-slate-500 normal-case">({{ noteTags.length }})</span>
            </button>
            <template v-if="tagsOpen">
              <button v-for="tg in noteTags" :key="tg" @click="filterByTagFromNote(tg)"
                class="px-2.5 py-1 text-xs font-bold text-fliess bg-auflage hover:bg-slate-200 dark:hover:bg-slate-700 rounded-xl transition-colors">
                #{{ tg }}
              </button>
            </template>
          </div>
        </div>

        <!-- Stand: Erstell- und Änderungsdatum unter der Notiz. Beim Schreiben
             mit offener Tastatur weg, wie die Beziehungen darüber: Dann zählt
             jede Zeile für den Text. -->
        <div v-if="!tastaturOffen" class="px-4 sm:px-6 py-2 border-t border-linie flex flex-wrap items-center gap-x-4 gap-y-0.5 text-xs text-slate-400 dark:text-slate-500 shrink-0">
          <span>{{ t('notes.createdAt') }}: {{ formatDateTimeShort(openNote.created_at) }}</span>
          <span>{{ t('notes.updatedAt') }}: {{ formatDateTimeShort(noteUpdatedAt) }}</span>
        </div>
      </div>

      <!-- Explorer (Tabelle wie im Dokumente-Modul, ohne Größen-Spalte) -->
      <template v-else>
        <div v-if="isLoading" class="flex justify-center py-20">
          <div class="animate-spin rounded-full h-8 w-8 border-b-2 border-marke"></div>
        </div>
        <div v-else-if="errorMsg" class="karte shadow-sm py-16 text-center text-sm font-bold text-rose-500">{{ errorMsg }}</div>
        <ExplorerTable
          v-else
          :columns="{ name: t('notes.columnName'), meta: t('notes.columnChanged'), metaMobil: t('notes.columnChanged'), actions: t('notes.columnActions') }"
          :items="currentItems"
          :mobile-actions="true"
          :attached-top="true"
          :auswahl="api.deleteNote ? auswahl : null"
          @open="openItem"
        >
          <template #icon="{ item }">
            <component
              :is="item.owner_group ? Users : (item.type === 'folder' ? Folder : (item.board ? Presentation : FileText))"
              class="w-6 h-6 shrink-0"
              :class="item.owner_group ? 'text-slate-400 dark:text-slate-500' : (item.type === 'folder' ? 'text-marke' : (item.board ? 'text-sky-600 dark:text-sky-400' : 'text-amber-600 dark:text-amber-400'))"
            />
          </template>

          <template #meta="{ item }">
            {{ formatDateKurz(item.updated_at) }}
          </template>

          <template #actions="{ item }">
            <span v-if="item.type !== 'folder'" class="hidden sm:contents"><ActionButtons :actions="noteActions(item)" /></span>
            <!-- Schmal steht hier das Datum, die Aktionen einer Notiz hinter einem Knopf. -->
            <span v-if="item.type === 'folder'" class="sm:hidden text-xs font-medium text-leise whitespace-nowrap">{{ formatDateKurz(item.updated_at) }}</span>
            <span v-else class="sm:hidden flex items-center gap-1 text-xs font-medium text-leise whitespace-nowrap">
              {{ formatDateKurz(item.updated_at) }}
              <ZeilenAktionen v-if="noteActions(item).length" :actions="noteActions(item)" :titel="item.name" />
            </span>
          </template>

          <template #footer>
            <div v-if="notesNextPage" class="p-4 text-center">
              <button @click="loadMoreNotes" :disabled="loadingMore" class="px-5 py-2 text-sm font-bold text-marke hover:bg-marke-leise rounded-xl disabled:opacity-50">{{ t('notes.loadMoreNotes') }}</button>
            </div>
            <MappenVerlinkungen v-if="verlinkungenZeigen" :api="api" :folder-id="currentFolderId" />
          </template>

          <!-- Leerzustand: Suche ohne Treffer, leere Mappe – und ganz oben
               ohne jede Notiz das Willkommen. -->
          <template #empty>
            <Willkommen v-if="!searchQuery.trim() && currentFolderId === null" :icon="FileText" text="notizen" ziel="notes-editor" />
            <template v-else>
              <div class="w-16 h-16 rounded-full bg-slate-50 dark:bg-slate-800 text-slate-400 flex items-center justify-center mx-auto">
                <component :is="searchQuery.trim() ? Search : FileText" class="w-8 h-8" />
              </div>
              <template v-if="searchQuery.trim()">
                <h4 class="text-lg font-extrabold text-schrift">{{ t('notes.searchEmptyTitle') }}</h4>
                <p class="text-sm text-leise">{{ t('notes.searchEmptyHint') }}</p>
              </template>
              <template v-else>
                <h4 class="text-lg font-extrabold text-schrift">{{ t('notes.emptyTitleFolder') }}</h4>
                <p class="text-sm text-leise">{{ t('notes.emptyHint') }}</p>
              </template>
            </template>
          </template>
        </ExplorerTable>
      </template>
    </div>

    <!-- Ein Board, geöffnet: die ganze Fläche (NotizBoard.vue). -->
    <NotizBoard v-if="boardOffen" :key="boardOffen.id" :data-source="api" :notiz="boardOffen" :titel-von="titelVon" @zurueck="boardSchliessen" />

    <!-- MODAL: Board anlegen / umbenennen -->
    <NameModal
      v-if="boardModal"
      :title="boardModal.mode === 'create' ? t('notes.board.neuTitel') : t('notes.board.umbenennenTitel')"
      :label="t('notes.board.name')"
      :placeholder="t('notes.board.namePlatzhalter')"
      :submit-label="boardModal.mode === 'create' ? t('notes.board.anlegen') : t('notes.save')"
      :cancel-label="t('notes.cancel')"
      :initial="boardModal.mode === 'rename' ? (boardModal.note.title ?? '') : ''"
      @submit="submitBoard"
      @close="boardModal = null"
    />

    <!-- MODAL: Mappe anlegen / umbenennen -->
    <NameModal
      v-if="folderModal"
      :key="folderModal.mode + '-' + (folderModal.id ?? 'new')"
      :title="folderModal.mode === 'create' ? t('notes.createFolderTitle') : t('notes.renameFolderTitle')"
      :label="t('notes.folderName')"
      :placeholder="t('notes.folderNamePlaceholder')"
      :submit-label="folderModal.mode === 'create' ? t('notes.createFolder') : t('notes.save')"
      :cancel-label="t('notes.cancel')"
      :initial="folderModal.name"
      :error="folderError"
      @submit="submitFolder"
      @close="folderModal = null"
    />

    <!-- MODAL: Mappe löschen (Modus wählen) -->
    <BaseModal v-if="deleteFolderModal" :title="t('notes.deleteFolderTitle', { name: deleteFolderModal.folder.name })" @close="deleteFolderModal = null">
      <div class="space-y-4">
        <p class="text-sm text-leise">{{ t('notes.deleteFolderQuestion') }}</p>
        <div class="space-y-2">
          <button @click="confirmDeleteFolder('move_to_parent')" class="w-full text-left p-4 rounded-xl border border-linie hover:bg-auflage transition-colors">
            <div class="font-bold text-slate-800 dark:text-slate-100">{{ t('notes.keepNotesTitle') }}</div>
            <div class="text-xs text-leise">{{ t('notes.keepNotesHint') }}</div>
          </button>
          <button @click="confirmDeleteFolder('delete_notes')" class="w-full text-left p-4 rounded-xl border border-rose-200 dark:border-rose-900 hover:bg-rose-50 dark:hover:bg-rose-900/20 transition-colors">
            <div class="font-bold text-rose-600 dark:text-rose-400">{{ t('notes.deleteNotesTitle') }}</div>
            <div class="text-xs text-rose-500/80">{{ t('notes.deleteNotesHint') }}</div>
          </button>
        </div>
      </div>
      <template #footer>
        <BaseButton variant="secondary" @click="deleteFolderModal = null">{{ t('notes.cancel') }}</BaseButton>
      </template>
    </BaseModal>

    <!-- MODAL: Mappe in Projekt freigeben -->
    <component
      :is="erweiterungen.teilen"
      v-if="shareModal && erweiterungen.teilen"
      type="note_folder"
      :item-id="shareModal.folder.id"
      :item-name="shareModal.folder.name"
      @close="shareModal = null"
    />

    <!-- PDF einer Notiz: Standard, Clean, Brief oder Druckfassung (PdfAuswahlDialog.vue) -->
    <PdfAuswahlDialog v-if="pdfWahl" :note="pdfWahl" :api="api"
      @close="pdfWahl = null" @standard="pdfStandard" @druckfassung="pdfDruckfassung" />

    <!-- Druckfassung: Titelblatt-Angaben, dann das PDF (DruckfassungDialog.vue) -->
    <DruckfassungDialog
      v-if="druckfassungNotiz"
      :notiz="druckfassungNotiz"
      :mappe="folders.find((f) => f.id === druckfassungNotiz.note_folder_id) ?? null"
      :api="api"
      @close="druckfassungNotiz = null"
    />
    <DruckfassungDialog
      v-if="druckfassungMappe"
      :mappe="druckfassungMappe"
      :api="api"
      @gespeichert="druckfassungGespeichert"
      @close="druckfassungMappe = null"
    />

    <!-- Quellenliste der Mappe (QuellenDialog.vue) -->
    <QuellenDialog
      v-if="quellenMappe"
      :mappe="quellenMappe"
      :api="api"
      @close="quellenMappe = null"
    />

    <!-- MODAL: Notiz in Mappe verschieben -->
    <MoveTargetModal
      v-if="moveNoteModal"
      :title="moveNoteTitel"
      :options="folderOptions"
      :current-id="moveNoteAktuell"
      :top-label="t('notes.topLevel')"
      :empty-label="t('notes.noFoldersYet')"
      @select="notizenVerschieben"
      @close="moveNoteModal = null"
    />

    <!-- Einfüge-Dialog: openany-Inhalt verknüpfen oder hochladen -->
    <component
      :is="erweiterungen.einfuegen"
      v-if="insertDialogOpen && erweiterungen.einfuegen"
      :folder-id="noteContextFolderId"
      @insert="applyInsert"
      @close="insertDialogOpen = false"
    />
  </component>
</template>
