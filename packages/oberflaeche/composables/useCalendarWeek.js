import { computed, ref } from 'vue';
import { getLocalDateString } from '@oberflaeche/shared/date';
import { expandRecurringEvents } from '@oberflaeche/shared/expandEvents';

// Rechnet aus dem fokussierten Tag und den Terminen die Wochenansicht: sieben
// Spalten Mo–So, eine Stundenachse und je Tag die Einträge mit ihrer Lage
// darin. Reine Ableitung wie useCalendarGrid – alle Eingaben sind refs, die
// Ausgaben sind computed. Ein Termin trägt einen Zeitstempel (`start_date`);
// seine Uhrzeit liest der Browser lokal aus – so, wie das Monatsraster es
// auch tut.
const TAG_MINUTEN = 24 * 60;

// Untergrenze für die Höhe eines Eintrags, in Minuten. Eine Fünf-Minuten-
// Erinnerung wäre sonst ein Strich, den man nicht treffen kann.
const MINDESTDAUER = 30;

// Wo ein Eintrag auf der Achse endet: bei seiner Endzeit, mindestens aber so
// weit unten, wie er gezeichnet wird. Sonst läge der nächste darauf.
const endeAufAchse = (e) => Math.max(e.bisMinute, e.vonMinute + MINDESTDAUER);

// Versetzte Einträge: Wer weniger als so viele Minuten nach einem anderen
// beginnt, würde dessen Titel verdecken und wird deshalb mitgezählt.
const TITELHOEHE = 20;
// Um so viele Pixel rückt jede Stufe ein, höchstens so oft -- sonst bliebe
// vom Titel nichts.
const EINZUG_PX = 7;
const STUFEN = 3;

// Die Achse trägt den GANZEN Tag, 0 bis 24 Uhr. Sichtbar ist davon ein
// Ausschnitt; die Ansicht startet bei 7 Uhr und lässt scrollen (siehe
// CalendarWeekGrid).
//
// Kein Fenster, das sich bei Bedarf aufzieht: Dann wäre die Achse in jeder
// Woche anders hoch, und dieselbe Uhrzeit läge je nach Woche woanders auf
// dem Schirm. Ein voller Tag ist ruhiger und braucht keine
// Fallunterscheidung.
const TAG = { start: 0, end: 24 };


const minutenAusDatum = (d) => d.getHours() * 60 + d.getMinutes();

const montagVon = (datum) => {
  const d = new Date(datum.getFullYear(), datum.getMonth(), datum.getDate());
  const versatz = (d.getDay() + 6) % 7; // Montag = 0
  d.setDate(d.getDate() - versatz);
  return d;
};

// Eigene Termine in die gemeinsame Eintragsform bringen.
function eintraegeAusTerminen(events, sichtbareKalender) {
  const liste = [];

  for (const e of expandRecurringEvents(events)) {
    if (!sichtbareKalender.has(e.calendar_id)) continue;

    const start = new Date(e.start_date);
    const ende = new Date(e.end_date);
    const startTag = getLocalDateString(start);
    const endTag = getLocalDateString(ende);

    // Mehrtägiges kommt ins Band oben, auch wenn es Uhrzeiten trägt. Ein
    // Balken, der über Mitternacht durch die Stundenachse läuft, müsste an
    // jedem Tag neu beschnitten werden – und beantwortet doch nur „läuft
    // noch", wofür das Band die richtige Form ist.
    const ganztaegig = Boolean(e.is_all_day) || startTag !== endTag;

    liste.push({
      id: `event-${e.id}`,
      kind: 'event',
      title: e.title,
      color: e.color,
      ganztaegig,
      startTag,
      endTag,
      vonMinute: ganztaegig ? 0 : minutenAusDatum(start),
      bisMinute: ganztaegig ? TAG_MINUTEN : minutenAusDatum(ende),
      zeitQuelle: e.start_date,
      eintrag: e,
    });
  }

  return liste;
}

// Einträge eines Tages in Blöcke teilen: Wer sich zeitlich berührt, gehört
// zusammen; wer allein steht, bildet seinen eigenen Block.
function inBloecke(eintraege) {
  const sortiert = [...eintraege].sort(
    (a, b) => a.vonMinute - b.vonMinute || b.bisMinute - a.bisMinute,
  );

  const bloecke = [];
  let blockEnde = -1;
  for (const e of sortiert) {
    if (e.vonMinute >= blockEnde) bloecke.push([]);
    bloecke.at(-1).push(e);
    blockEnde = Math.max(blockEnde, endeAufAchse(e));
  }
  return bloecke;
}

// Nebeneinander: Die Einträge eines Blocks teilen sich die Breite. Die
// Spaltenzahl gilt für den ganzen Block, nicht je Eintrag – sonst wären zwei
// Termine derselben Stunde verschieden breit.
function nebeneinander(block) {
  const spaltenEnde = []; // Endminute je Spalte
  const platziert = block.map((e) => {
    let spalte = spaltenEnde.findIndex((ende) => ende <= e.vonMinute);
    if (spalte === -1) spalte = spaltenEnde.length;
    spaltenEnde[spalte] = endeAufAchse(e);
    return { ...e, spalte };
  });
  const breite = 100 / spaltenEnde.length;
  return platziert.map((e) => ({ ...e, left: e.spalte * breite, width: breite, einzug: 0, weitere: 0 }));
}

// Versetzt: Jeder Eintrag nimmt die volle Breite, ein späterer liegt
// eingerückt über dem früheren. Was (fast) gleichzeitig beginnt, wird zu einem
// Eintrag mit dem Titel des längsten; `weitere` zählt die übrigen.
function versetzt(block) {
  const gruppen = [];
  for (const e of block) {
    const letzte = gruppen.at(-1);
    if (letzte && e.vonMinute < letzte[0].vonMinute + TITELHOEHE) letzte.push(e);
    else gruppen.push([e]);
  }

  const stufenEnde = []; // Endminute je Stufe
  return gruppen.map((gruppe) => {
    const laengster = gruppe.reduce((a, b) => (b.bisMinute - b.vonMinute > a.bisMinute - a.vonMinute ? b : a));
    const eintrag = {
      ...laengster,
      vonMinute: gruppe[0].vonMinute,
      bisMinute: Math.max(...gruppe.map((e) => e.bisMinute)),
      weitere: gruppe.length - 1,
    };
    let stufe = stufenEnde.findIndex((ende) => ende <= eintrag.vonMinute);
    if (stufe === -1) stufe = stufenEnde.length;
    stufenEnde[stufe] = Math.max(...gruppe.map(endeAufAchse));
    return { ...eintrag, left: 0, width: 100, einzug: Math.min(stufe, STUFEN) * EINZUG_PX };
  });
}

// Nebeneinander, solange der Platz reicht, sonst versetzt.
const verteile = (eintraege, hoechstens) => inBloecke(eintraege).flatMap((block) => {
  const reihe = nebeneinander(block);
  return Math.max(...reihe.map((e) => e.spalte)) < hoechstens ? reihe : versetzt(block);
});

/**
 * @param focusedDate       ref<Date>   – irgendein Tag der gezeigten Woche
 * @param events            ref<Array>  – eigene Termine (roh, mit RRULE)
 * @param visibleCalendarIds ref<Set>   – sichtbare eigene Kalender
 * @param ansicht           ref<String> – 'week' oder 'day'
 * @param nebeneinanderMax  ref<Number> – so viele Einträge passen in der Woche
 *                          lesbar nebeneinander in einen Tag
 */
export function useCalendarWeek(focusedDate, events, visibleCalendarIds, ansicht = ref('week'), nebeneinanderMax = ref(Infinity)) {
  // Die sieben Tage der Woche, beginnend am Montag -- in der Tagesansicht
  // nur der eine Tag; alles Weitere rechnet gleich.
  const weekDays = computed(() => {
    if (ansicht.value === 'day') {
      const f = focusedDate.value;
      const d = new Date(f.getFullYear(), f.getMonth(), f.getDate());
      return [{ date: d, dateString: getLocalDateString(d) }];
    }
    const montag = montagVon(focusedDate.value);
    return Array.from({ length: 7 }, (_, i) => {
      const d = new Date(montag.getFullYear(), montag.getMonth(), montag.getDate() + i);
      return { date: d, dateString: getLocalDateString(d) };
    });
  });

  const tagesSchluessel = computed(() => weekDays.value.map((c) => c.dateString));

  // Alle Einträge, die diese Woche berühren.
  const eintraege = computed(() => {
    const von = tagesSchluessel.value[0];
    const bis = tagesSchluessel.value.at(-1);

    return eintraegeAusTerminen(events.value, visibleCalendarIds.value)
      .filter((e) => e.startTag <= bis && e.endTag >= von);
  });

  const zeitgebunden = computed(() => eintraege.value.filter((e) => !e.ganztaegig));

  // Fest: der ganze Tag. Nichts wird mehr verschluckt, und nichts muss
  // aufgezogen werden – die Ansicht scrollt stattdessen.
  const hourRange = computed(() => TAG);

  const hours = computed(() => {
    const { start, end } = hourRange.value;
    return Array.from({ length: end - start }, (_, i) => start + i);
  });

  // dateString -> ganztägige/mehrtägige Einträge (Band über der Achse).
  const allDayMap = computed(() => {
    const map = new Map();
    for (const tag of tagesSchluessel.value) map.set(tag, []);

    for (const e of eintraege.value) {
      if (!e.ganztaegig) continue;
      for (const tag of tagesSchluessel.value) {
        if (tag >= e.startTag && tag <= e.endTag) map.get(tag).push(e);
      }
    }

    return map;
  });

  // dateString -> Einträge mit Lage im Fenster, in Prozent der Spaltenhöhe
  // bzw. -breite. Prozent statt Pixel: Die Zeilenhöhe gehört der Ansicht,
  // die Lage darin gehört hierher.
  const timedMap = computed(() => {
    const { start, end } = hourRange.value;
    const fensterVon = start * 60;
    const fensterMinuten = (end - start) * 60;
    // Die Tagesansicht zeigt immer jeden einzeln: Dorthin führt, was in der
    // Woche nur mitgezählt wird.
    const hoechstens = ansicht.value === 'day' ? Infinity : nebeneinanderMax.value;
    const map = new Map();

    for (const tag of tagesSchluessel.value) {
      const desTages = zeitgebunden.value.filter((e) => e.startTag === tag);

      map.set(tag, verteile(desTages, hoechstens).map((e) => ({
        ...e,
        top: ((e.vonMinute - fensterVon) / fensterMinuten) * 100,
        height: ((endeAufAchse(e) - e.vonMinute) / fensterMinuten) * 100,
      })));
    }

    return map;
  });

  return { weekDays, hours, hourRange, allDayMap, timedMap };
}
