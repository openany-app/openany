import { ref, watchEffect } from 'vue';

// Gemeinsamer Design-Zustand (Singleton auf Modul-Ebene) nach dem Vorbild von
// src-admin/composables/useTheme.js.
//
// NICHT ZU VERWECHSELN MIT useTheme/'openany_theme': Das ist hell/dunkel. Hier
// geht es um das Aussehen – 'klar' (Vorgabe: Petrol, kantiger, ohne Tapete),
// 'flieder' (das verspielte) oder 'tinte' (Buchschrift, Linien statt Kästen,
// tinte.css). Beide Achsen
// haengen unabhaengig voneinander als Klasse am <html>-Element.
//
// DIE WAHL BLEIBT AUF DEM GERAET: Wie dieses Geraet aussieht, geht keine
// andere Gegenstelle etwas an. localStorage haelt den Wert, damit beim Laden
// nichts aufblitzt.

const DESIGN_KEY = 'openany_design';
export const DESIGNS = ['klar', 'flieder', 'tinte'];
const VORGABE = 'klar';

/*
 * DIE FARBE VON „KLAR“ (Tiffy, 09.12.2026): sechs Töne zur Wahl. Grün ist das
 * bisherige Petrol und trägt kein Attribut -- was in stil.css unter @theme
 * steht, gilt. Die anderen setzen `data-farbe` am <html>; stil.css hellt sie
 * im Dunkelmodus auf, soweit es die Lesbarkeit braucht. Flieder hat seine
 * eigene Farbe und nimmt keine Wahl an. Der Ton steht zusätzlich hier, für
 * die Farbpunkte in den Einstellungen.
 */
const FARBE_KEY = 'openany_farbe';
export const FARBEN = [
  { id: 'gruen', ton: '#2a8d97' },
  { id: 'rot', ton: '#742128' },
  { id: 'orange', ton: '#b8390f' },
  { id: 'blau', ton: '#3a6cc4' },
  { id: 'lila', ton: '#7a5bb8' },
  { id: 'grau', ton: '#5b6b80' },
];
const FARB_VORGABE = 'gruen';
const farbeBereinigen = (wert) => (FARBEN.some((f) => f.id === wert) ? wert : FARB_VORGABE);

const bereinigen = (wert) => (DESIGNS.includes(wert) ? wert : VORGABE);

// Gleiche Vorsicht wie in public/theme-init.js: Ist localStorage gesperrt,
// gilt eben die Vorgabe – kein Grund, die App nicht starten zu lassen.
const gemerkt = (() => {
  try {
    return localStorage.getItem(DESIGN_KEY);
  } catch (e) {
    return null;
  }
})();

const design = ref(bereinigen(gemerkt));

const farbeGemerkt = (() => {
  try {
    return localStorage.getItem(FARBE_KEY);
  } catch (e) {
    return null;
  }
})();
const farbe = ref(farbeBereinigen(farbeGemerkt));

// Klasse am <html>-Element immer synchron halten. 'klar' traegt keine Klasse –
// was in style.css unter @theme steht, IST das klare Design.
//
// Die Wache auf `document`: Unit-Tests laufen in der Node-Umgebung ohne DOM,
// und schon der blosse Import risse sonst die Testdatei mit.
watchEffect(() => {
  if (typeof document === 'undefined') return;
  document.documentElement.classList.toggle('design-flieder', design.value === 'flieder');
  document.documentElement.classList.toggle('design-tinte', design.value === 'tinte');
  const wahl = design.value === 'klar' && farbe.value !== FARB_VORGABE ? farbe.value : null;
  if (wahl) document.documentElement.dataset.farbe = wahl;
  else delete document.documentElement.dataset.farbe;
});

const merken = (wert) => {
  design.value = wert;
  try {
    localStorage.setItem(DESIGN_KEY, wert);
  } catch (e) { /* Privater Modus o. ae. – dann eben mit kurzem Aufblitzen. */ }
};

/** Umschalten durch den Nutzer: sofort anwenden und auf dem Geraet merken. */
const setDesign = async (wert) => {
  const neu = bereinigen(wert);
  if (neu !== design.value) merken(neu);
};

/** Die Farbe von „Klar“ wählen: sofort anwenden und auf dem Gerät merken. */
const setFarbe = (wert) => {
  farbe.value = farbeBereinigen(wert);
  try {
    localStorage.setItem(FARBE_KEY, farbe.value);
  } catch (e) { /* wie beim Design */ }
};

export function useDesign() {
  return { design, DESIGNS, setDesign, farbe, FARBEN, setFarbe };
}
