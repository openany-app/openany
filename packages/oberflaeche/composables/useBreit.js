import { ref, onBeforeUnmount, getCurrentInstance } from 'vue';

/*
 * Ist das Fenster breit genug für die Desktop-Bedienung? Dieselbe Grenze wie
 * die Leiste (md, 768 px): darüber Seitenleiste, darunter die untere Leiste.
 * Für Entscheidungen im Skript; im Markup reichen die md:-Klassen.
 */
export function useBreit() {
  if (typeof window === 'undefined' || !window.matchMedia) return ref(true);
  const abfrage = window.matchMedia('(min-width: 768px)');
  const breit = ref(abfrage.matches);
  const wechsel = (e) => { breit.value = e.matches; };
  abfrage.addEventListener('change', wechsel);
  if (getCurrentInstance()) onBeforeUnmount(() => abfrage.removeEventListener('change', wechsel));
  return breit;
}
