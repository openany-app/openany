import { nurVerbindung } from './verbindungFehler.js';

/*
 * Was ein anderes Gerät beim Abgleich eines lokalen Hubs zurückmeldet, ist
 * englischer Text aus openany-nahbereich. Die bekannten Fälle bekommen einen
 * eigenen Satz; erkannt am Text, damit es auch mit älteren Apps drüben geht.
 * Unbekanntes bleibt, wie es kam.
 */
const BEKANNT = [
  ['This project does not exist here.', 'app.projekte.nahFehlt'],
  ['Not a member of this project.', 'app.projekte.nahNichtMitglied'],
  ['This list does not continue the one here.', 'app.projekte.nahListePasstNicht'],
  ['Not a local project.', 'app.projekte.nahOhneListe'],
];

/** Der Satz für einen fehlgeschlagenen Lauf `{ name, mit, fehler }`. */
export function hubNahFehlerText(lauf, t) {
  const fehler = String(lauf.fehler ?? '');
  const bekannt = BEKANNT.find(([text]) => fehler.includes(text));
  if (bekannt) return t(bekannt[1], { name: lauf.name, mit: lauf.mit });
  return nurVerbindung(fehler)
    ? t('app.schale.nichtErreichbar', { name: lauf.mit })
    : t('app.projekte.laufNahFehler', { name: lauf.name, mit: lauf.mit, fehler });
}
