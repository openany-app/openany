// Fotos, die in eine Akte gelegt werden, kommen dort als durchsuchbares PDF an
// – nie als Bild. Diese Datei haelt den Ablauf dafuer zusammen.
//
// Warum ueberhaupt im Browser und nicht auf dem Server: Das Foto ist hier schon
// im Speicher, die Rechenzeit kostet niemanden ausser dem eigenen Geraet, und
// das Bild muss fuer die Erkennung nirgends hingeschickt werden.
//
// Der Ablauf je Foto:
//
//   1. laden (EXIF-Drehung), Schiefwinkel messen
//   2. zweimal neu zeichnen – grau fuers Erkennen, farbig fuers PDF
//   3. Tesseract liefert Woerter samt Kaesten (darf ausfallen)
//   4. jsPDF baut Bild + unsichtbare Textebene
//   5. das PDF geht durch den ganz normalen Upload
//
// Punkt 3 ist ausdruecklich der einzige Schritt, der scheitern DARF. Faellt er
// aus – altes Geraet, kein WASM, Abbruch –, entsteht dasselbe PDF ohne
// Textebene. Der Nutzer bekommt sein Dokument, es ist nur nicht durchsuchbar,
// und der Hinweis darauf sagt das ausdruecklich. Was nie passiert: dass ein
// Foto stillschweigend gar nicht abgelegt wird.

import { ref } from 'vue';
import { prepareForOcr, freigeben } from './ocr/prepareImage';
import { recognizeWords, ocrMoeglich, releaseOcr } from './ocr/recognize';
import { buildPdf } from './ocr/buildPdf';

/** Endung weg – aus „rechnung.jpg" wird „rechnung.pdf". */
function ohneEndung(name) {
  return name.replace(/\.[^.]+$/, '') || name;
}

/**
 * Hat die Kamera den Namen vergeben (IMG_20261210_143200, PXL_…, DSC01234,
 * 1000012345, image)? Dann schlägt die Nachfrage „Scan <Zeit>“ vor statt
 * ihn; ein selbst vergebener Name wie „Mietvertrag“ bleibt Vorschlag.
 */
export function kameraName(name) {
  return /^(img|pxl|dsc|dscn|dcim|mvimg|foto|photo|image|bild|picture|scan)?[\d_\-. ()]*$/i.test(ohneEndung(String(name ?? '')));
}

/** „2026-12-10 14.32“ -- sortiert sich, und ohne Doppelpunkt (Dateiname). */
export function scanZeit(d = new Date()) {
  const z = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${z(d.getMonth() + 1)}-${z(d.getDate())} ${z(d.getHours())}.${z(d.getMinutes())}`;
}

/**
 * @param {{ uploadFile: (ordner, datei, zone) => Promise }} quelle
 *        Die Datenquelle der Dateifläche, die lokale Ablage
 *        (app/src/quellen/dateien.js).
 * @param {{ sprachen?: () => string[] }} optionen
 *        Die Sprachen für die Erkennung, als Funktion: Sie folgen der Sprache
 *        der Oberfläche, und die kann sich zwischen zwei Fotos ändern.
 */
export function useDocumentIntake(quelle, { sprachen } = {}) {
  // null = kein Vorgang. Sonst der Stand, den das Modal anzeigt.
  const stand = ref(null);
  let abgebrochen = false;

  const istBild = (file) => (file?.type || '').startsWith('image/');

  function setze(teil) {
    if (stand.value) stand.value = { ...stand.value, ...teil };
  }

  /**
   * Ein Foto zu einer PDF-Seite verarbeiten.
   * Wirft nur, wenn schon das Bild nicht zu lesen war – Erkennungsfehler
   * kommen als `words: null` zurueck.
   */
  async function seiteAus(file, nummer, gesamt, einstellung = null) {
    setze({ schritt: 'prepare', nummer, gesamt, prozent: 0 });
    const { grau, farbe, wordsWidth, wordsHeight } = await prepareForOcr(file, einstellung);

    let words = null;
    if (ocrMoeglich()) {
      words = (await recognizeWords(grau, (m) => {
        // tesseract.js meldet mehrere Phasen; fuer den Nutzer sind nur zwei
        // unterscheidbar – „laedt noch" und „liest gerade".
        const schritt = m.status === 'recognizing text' ? 'recognize' : 'load';
        setze({ schritt, prozent: Math.round((m.progress ?? 0) * 100) });
      }, sprachen?.()))?.words ?? null;
    }

    // Das graue Arbeitsbild hat seinen Zweck erfuellt. Das farbige wird noch
    // gebraucht und erst nach dem PDF freigegeben.
    freigeben(grau);
    // wordsWidth/-Height muessen mit: Die Kaesten zaehlen in Pixeln des grauen
    // Arbeitsbildes, `farbe` ist kleiner (siehe prepareImage).
    return { canvas: farbe, words, wordsWidth, wordsHeight };
  }

  /**
   * Seiten zu einem PDF binden und ablegen. Gibt zurueck, was mit dem Text
   * ist: `text` (gefunden), `leer` (die Erkennung lief, fand aber nichts --
   * ein Foto ohne Schrift) oder `aus` (die Erkennung fiel aus, und keine
   * Seite hat Text). Die beiden letzten klingen fuer den Nutzer verschieden.
   */
  async function ablegen(seiten, name, parentId) {
    setze({ schritt: 'build', prozent: 100 });
    const blob = await buildPdf(seiten);

    setze({ schritt: 'save' });
    const datei = new File([blob], `${name}.pdf`, { type: 'application/pdf' });
    await quelle.uploadFile(parentId, datei, 'documents');

    if (seiten.some((s) => s.words?.length)) return 'text';
    return seiten.some((s) => s.words === null) ? 'aus' : 'leer';
  }

  /**
   * @param {File[]} bilder      Die Fotos aus der Auswahl, in Anzeigereihenfolge
   * @param {number|null} parentId  Zielakte
   * @param {boolean} zusammen   true = ein mehrseitiges Dokument
   * @param {string} name        Name des Dokuments; einzeln mit Nummer
   *        dahinter („Name 1“, „Name 2“), ohne Namen wie das Foto
   * @param {object[]} einstellungen  je Foto die Einstellung aus dem
   *        Bearbeiten-Schritt ({ viertel, fein, ecken }) oder null für den
   *        automatischen Weg (docs/plan-dokument-zuschnitt.md)
   * @returns {Promise<{abgelegt: number, ohneText: number, leer: number}>}
   *          `ohneText`: Dokumente, bei denen die Erkennung ausfiel;
   *          `leer`: Dokumente, auf denen sie keinen Text fand.
   */
  async function verarbeite(bilder, parentId, { zusammen = false, name = '', einstellungen = [] } = {}) {
    abgebrochen = false;
    stand.value = { schritt: 'prepare', nummer: 1, gesamt: bilder.length, prozent: 0 };

    let abgelegt = 0;
    let ohneText = 0;
    let leer = 0;
    const offen = [];

    try {
      const seiten = [];

      for (let i = 0; i < bilder.length; i += 1) {
        if (abgebrochen) break;
        const seite = await seiteAus(bilder[i], i + 1, bilder.length, einstellungen[i] ?? null);
        offen.push(seite.canvas);

        // Zweite Prüfung, und die ist die wichtigere: Ein Abbruch beendet den
        // Worker, und recognizeWords meldet das – seiner Aufgabe entsprechend –
        // als „Erkennung ausgefallen" statt als Fehler. Ohne diese Zeile würde
        // aus dem Abbruch ein stillschweigend abgelegtes PDF ohne Textebene.
        if (abgebrochen) break;

        if (zusammen) {
          seiten.push(seite);
          continue;
        }

        // Einzeln: jedes Foto sofort ablegen. Bricht der Nutzer danach ab,
        // bleibt das Fertige liegen, statt mit verworfen zu werden.
        const einzelname = name ? (bilder.length > 1 ? `${name} ${i + 1}` : name) : ohneEndung(bilder[i].name);
        const text = await ablegen([seite], einzelname, parentId);
        abgelegt += 1;
        if (text === 'aus') ohneText += 1;
        if (text === 'leer') leer += 1;
        freigeben(seite.canvas);
      }

      if (zusammen && seiten.length && !abgebrochen) {
        const text = await ablegen(seiten, name || ohneEndung(bilder[0].name), parentId);
        abgelegt = 1;
        if (text === 'aus') ohneText = 1;
        if (text === 'leer') leer = 1;
      }
    } finally {
      offen.forEach(freigeben);
      stand.value = null;
    }

    return { abgelegt, ohneText, leer };
  }

  /**
   * Abbrechen. Der Worker wird abgeraeumt statt nur ignoriert – ein
   * WASM-Worker mit geladenen Sprachdaten haelt sonst dauerhaft Speicher.
   */
  async function abbrechen() {
    abgebrochen = true;
    await releaseOcr();
    stand.value = null;
  }

  return { stand, istBild, verarbeite, abbrechen, ohneEndung };
}
