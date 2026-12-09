import { ref, computed, watch, toValue } from 'vue';

/*
 * MEHRFACHAUSWAHL in einer Liste, für alle Listen dieselbe.
 *
 * Gedrückt halten wählt einen Eintrag aus und startet die Auswahl, danach
 * ergänzt jeder Tipp sie. Scrollen bricht das Halten ab (`pointercancel`).
 * Was nicht mehr in der Liste steht (verschoben, gelöscht), fällt heraus;
 * ist nichts mehr gewählt, endet die Auswahl.
 *
 *   eintraege   () => [{ id, ... }]   was die Liste gerade zeigt
 *   kannWaehlen () => Boolean         ob hier überhaupt gewählt werden darf
 *   oeffnen     (eintrag) => void      was ein Tipp außerhalb der Auswahl tut
 *   waehlbar    (eintrag) => Boolean   welche Einträge überhaupt wählbar sind
 *   schluessel  (eintrag) => Schlüssel  eindeutig in der Liste (Vorgabe: id;
 *                                     Notizen und Mappen teilen sich Nummern)
 *
 * Am Desktop stehen die Kästchen immer da: `kaestchen` wählt ohne Halten,
 * `start` beginnt eine leere Auswahl (Menü „Auswählen“).
 */
export function useAuswahl({
  eintraege, kannWaehlen = () => true, oeffnen = () => {}, waehlbar = () => true, schluessel = (e) => e.id,
}) {
  const auswahl = ref(new Set());
  const waehlt = ref(false);

  const liste = () => toValue(eintraege) ?? [];
  const waehlbare = computed(() => (toValue(kannWaehlen) ? liste().filter(waehlbar) : []));
  const gewaehlte = computed(() => liste().filter((e) => auswahl.value.has(schluessel(e))));
  const hat = (eintrag) => auswahl.value.has(schluessel(eintrag));

  const setzen = (ids) => {
    auswahl.value = new Set(ids);
    if (!auswahl.value.size) waehlt.value = false;
  };
  const umschalten = (eintrag) => {
    const neu = new Set(auswahl.value);
    const k = schluessel(eintrag);
    if (neu.has(k)) neu.delete(k); else neu.add(k);
    setzen(neu);
  };
  const ende = () => {
    waehlt.value = false;
    auswahl.value = new Set();
  };
  const alle = () => {
    auswahl.value = new Set(waehlbare.value.map(schluessel));
    waehlt.value = auswahl.value.size > 0;
  };
  const start = () => { if (toValue(kannWaehlen)) waehlt.value = true; };
  const umkehren = () => {
    setzen(waehlbare.value.filter((e) => !hat(e)).map(schluessel));
    waehlt.value = auswahl.value.size > 0;
  };
  // „Nur PDFs“ & Co.: genau die passenden, der Rest fällt heraus.
  const nur = (passt) => {
    setzen(waehlbare.value.filter(passt).map(schluessel));
    waehlt.value = auswahl.value.size > 0;
  };
  const kaestchen = (eintrag) => {
    if (!toValue(kannWaehlen) || !waehlbar(eintrag)) return;
    waehlt.value = true;
    umschalten(eintrag);
  };
  // Für das Kästchen im Menüknopf: keins, einige, alle.
  const stand = computed(() => {
    const n = auswahl.value.size;
    if (!n) return 'keine';
    return n >= waehlbare.value.length ? 'alle' : 'einige';
  });

  // Halten: erst nach 500 ms, damit ein Tipp ein Tipp bleibt.
  let halten = null;
  let klickSchlucken = false;
  const haltenEnde = () => {
    clearTimeout(halten);
    halten = null;
  };
  const haltenBeginn = (eintrag) => {
    // Android meldet nach dem Halten nicht immer einen Tipp: Der nächste
    // Druck ist eine neue Geste, und ihr Tipp zählt.
    klickSchlucken = false;
    if (!toValue(kannWaehlen) || waehlt.value || !waehlbar(eintrag)) return;
    halten = setTimeout(() => {
      klickSchlucken = true;
      waehlt.value = true;
      umschalten(eintrag);
    }, 500);
  };
  const tipp = (eintrag) => {
    if (klickSchlucken) {
      klickSchlucken = false;
      return;
    }
    if (!waehlt.value) oeffnen(eintrag);
    else if (waehlbar(eintrag)) umschalten(eintrag);
  };

  watch(liste, (jetzt) => {
    const da = new Set(jetzt.map(schluessel));
    if ([...auswahl.value].some((id) => !da.has(id))) setzen([...auswahl.value].filter((id) => da.has(id)));
  });

  return {
    auswahl, waehlt, gewaehlte, waehlbare, stand, hat, umschalten, ende, alle, start, umkehren, nur, kaestchen,
    haltenBeginn, haltenEnde, tipp, waehlbar,
  };
}
