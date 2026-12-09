import { istVideo } from './videoStandbild';
import { istTon } from './ton';

/** Die Filter im Menü „Auswählen ▾“ der Medien: Fotos, Videos, Aufnahmen. */
export const medienFilter = (t) => [
  { key: 'fotos', label: t('common.auswahl.nur.fotos'), passt: (b) => !istVideo(b) && !istTon(b) },
  { key: 'videos', label: t('common.auswahl.nur.videos'), passt: (b) => istVideo(b) },
  { key: 'aufnahmen', label: t('common.auswahl.nur.aufnahmen'), passt: (b) => istTon(b) },
];
