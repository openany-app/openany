/*
 * Wohin gehört eine Datei im Speicher? Bilder, Videos und Ton in die Medien
 * (`galerie`), PDFs, Office- und OpenDocument-Dateien und RTF in die
 * Dokumente, alles andere -- auch Text und Markdown -- in die Dateien.
 * Gebraucht beim Ablegen von außen (app/src/quellen/ablage.js) und bei
 * „+ Neu“ in der Übersicht.
 */
const DOKUMENT_ENDUNGEN = ['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'odt', 'ods', 'odp', 'rtf'];

/** `galerie`, `documents` oder `files` -- wie die Zonen. */
export function bereichFuer(mime, name) {
  const m = String(mime || '').toLowerCase();
  if (m.startsWith('image/') || m.startsWith('video/') || m.startsWith('audio/')) return 'galerie';
  const endung = String(name || '').toLowerCase().split('.').pop();
  if (m === 'application/pdf' || m.includes('msword') || m.includes('officedocument')
      || m.includes('opendocument') || m.includes('ms-excel') || m.includes('ms-powerpoint')
      || m === 'application/rtf' || DOKUMENT_ENDUNGEN.includes(endung)) return 'documents';
  return 'files';
}

/** Für mehrere Dateien: ihr gemeinsamer Bereich, gemischt oder keine `files`. */
export function bereichFuerAlle(dateien) {
  const bereiche = new Set(Array.from(dateien, (d) => bereichFuer(d.type, d.name)));
  return bereiche.size === 1 ? [...bereiche][0] : 'files';
}
