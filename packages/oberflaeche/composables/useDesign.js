import { ref, watchEffect } from 'vue';

// Gemeinsamer Design-Zustand (Singleton auf Modul-Ebene) nach dem Vorbild von
// src-admin/composables/useTheme.js.
//
// NICHT ZU VERWECHSELN MIT useTheme/'openany_theme': Das ist hell/dunkel. Hier
// geht es um das Aussehen – 'klar' (Vorgabe: Petrol, kantiger, ohne Tapete)
// oder 'flieder' (das verspielte). Beide Achsen
// haengen unabhaengig voneinander als Klasse am <html>-Element.
//
// DIE WAHL BLEIBT AUF DEM GERAET: Wie dieses Geraet aussieht, geht keine
// andere Gegenstelle etwas an. localStorage haelt den Wert, damit beim Laden
// nichts aufblitzt.

const DESIGN_KEY = 'openany_design';
export const DESIGNS = ['klar', 'flieder'];
const VORGABE = 'klar';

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

// Klasse am <html>-Element immer synchron halten. 'klar' traegt keine Klasse –
// was in style.css unter @theme steht, IST das klare Design.
//
// Die Wache auf `document`: Unit-Tests laufen in der Node-Umgebung ohne DOM,
// und schon der blosse Import risse sonst die Testdatei mit.
watchEffect(() => {
  if (typeof document === 'undefined') return;
  document.documentElement.classList.toggle('design-flieder', design.value === 'flieder');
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

export function useDesign() {
  return { design, DESIGNS, setDesign };
}
