// Fassungen aus Notizen (PDF, Markdown) in eine Akte unter Dokumente.
//
// Notiz-Fassung -> Akte „Notizen", Druckfassung -> Akte „Druckfassungen".
// Heruntergeladen wird nicht -- die Akte ist der Ort.
//
// MIT `verlinkenIn` STEHT DIE FASSUNG AUCH IN DER MAPPE (docs/plan-
// verlinkungen-in-mappen.md, V3): im Abschnitt „Verlinkt“, und eine neue
// Fassung gleichen Namens ersetzt dort die vorige. Ohne bleibt jede Fassung:
// „Titel.pdf", „Titel (2).pdf" …
//
// Die Quelle bringt mit:
//   dokumentAblegen(akte, name, blob, verlinkenIn) -> {id, name, parent_id}
//   dokumentOeffnen(datei)            springt zur Akte und öffnet die Datei
//   ablageMitDownload                 true: zusätzlich herunterladen
// Fehlt `dokumentAblegen`, wird heruntergeladen.
import { downloadBlob } from './download';
import { useToast } from '../composables/useToast';
import { i18n } from '../i18n';

/** Das Ereignis, auf das der Abschnitt „Verlinkt“ neu lädt. */
export const VERLINKUNGEN_GEAENDERT = 'oberflaeche:verlinkungen-geaendert';

/**
 * @param {object} quelle  Notiz-Quelle (siehe oben)
 * @param {{akte: string, name: string, blob: Blob, verlinkenIn?: {mappe: number|null}}} fassung
 */
export async function inAkteAblegen(quelle, { akte, name, blob, verlinkenIn }) {
  if (!quelle.dokumentAblegen) {
    await downloadBlob(blob, name);
    return null;
  }
  const datei = await quelle.dokumentAblegen(akte, name, blob, verlinkenIn);
  if (verlinkenIn) window.dispatchEvent(new CustomEvent(VERLINKUNGEN_GEAENDERT));
  const { t } = i18n.global;
  useToast().success(
    t('notes.ablage.gespeichert', { akte }),
    quelle.dokumentOeffnen ? { label: t('notes.ablage.oeffnen'), onClick: () => quelle.dokumentOeffnen(datei) } : null,
  );
  if (quelle.ablageMitDownload) await downloadBlob(blob, datei?.name ?? name);
  return datei;
}
