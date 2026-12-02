/*
 * Die Kopfleiste einer Ansicht wohnt in der Schale: fest unter dem Menü, über
 * die volle Breite (`#kopfleiste` in App.vue). Die Ansicht füllt sie mit
 * KopfLeiste.vue, behält ihre Bedienelemente also selbst.
 *
 * Wer eine Arbeitsfläche in einem eigenen Rahmen über der Seite zeigt (der
 * Kalender eines Hubs), stellt `KOPFLEISTE_VOR_ORT` bereit: Dann bleibt die
 * Leiste in diesem Rahmen, statt hinter ihm unter dem Menü zu landen.
 */
export const KOPFLEISTE_ZIEL = '#kopfleiste';
export const KOPFLEISTE_VOR_ORT = Symbol('kopfleiste:vor-ort');
