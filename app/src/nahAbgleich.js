/*
 * Geräte in der Nähe — ein Zustand für das ganze Programm.
 *
 * Die Schale fragt alle 3 s nach (`nah_lage`; verdeckt alle 30 s), zeigt Anfragen überall und
 * trägt „Abgleichen" in der Kopfzeile bzw. im Menü.
 *
 * `stand` wächst, wenn sich hier durch einen Abgleich etwas geändert hat —
 * ob dieses Gerät getippt hat oder das andere. Die Schale baut dann die
 * offene Ansicht neu auf, damit sie liest, was angekommen ist.
 */
import { ref, computed } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { regelmaessig } from '@oberflaeche/shared/takt';
import { nurVerbindung } from '@oberflaeche/shared/verbindungFehler';

const nah = ref(null);
const fehler = ref('');
const laeuft = ref('');
const berichte = ref({});
const stand = ref(0);

let takt = null;
let angenommenZuletzt = null;

async function lesen() {
    try {
        nah.value = await invoke('nah_lage');
    } catch (e) {
        return; // bleibt beim letzten Stand
    }
    const a = nah.value?.angenommen ?? 0;
    if (angenommenZuletzt !== null && a > angenommenZuletzt) stand.value++;
    angenommenZuletzt = a;
}

function starten() {
    if (takt) return;
    lesen();
    takt = regelmaessig(lesen, 3000, 30_000);
}

async function suchen() {
    await invoke('nah_suchen');
    setTimeout(lesen, 1500);
}

// Jeder Befehl mit festem Namen: verdrahtung.rs liest die Namen aus dem Text,
// ein `invoke(befehl, …)` mit Variable sähe er nicht.
async function aufruf(tun) {
    fehler.value = '';
    try {
        await tun();
    } catch (e) {
        fehler.value = String(e);
    }
    await lesen();
}
/*
 * KOPPELN (docs/plan-koppeln.md, K4): Wer hier „Koppeln" tippt, zeigt die
 * Ziffern, das andere Gerät tippt sie ein. Scheitert schon die Anfrage
 * (drüben gesperrt, ältere Fassung, nicht erreichbar), steht das in
 * `koppelnFehler` samt Gerätename -- die Kachel übersetzt die Kennung.
 */
const koppelnFehler = ref(null);
/*
 * GERÄT BESTÄTIGEN (K3): Beide Befehle fragen vorher nach Fingerabdruck,
 * Gesicht oder Gerätecode (geraetebestaetigung.rs); von hier kommen nur
 * die Worte. Hat das Gerät keine Sperre, geht es trotzdem weiter --
 * `ohneSperre` lässt den Dialog das sagen.
 */
/*
 * IM SITZUNGSSPEICHER, NICHT NUR IM ARBEITSSPEICHER: Bringt das Gerätepaket
 * den Webspeicher mit, lädt die Oberfläche neu (webspeicher.js) -- der
 * Hinweis soll das überstehen.
 */
const OHNE_SPERRE = 'openany_ohne_sperre';
const ohneSperre = ref(sitzungLesen());
function sitzungLesen() {
    try { return sessionStorage.getItem(OHNE_SPERRE) === '1'; } catch { return false; }
}
function ohneSperreSetzen(ja) {
    ohneSperre.value = ja;
    try {
        if (ja) sessionStorage.setItem(OHNE_SPERRE, '1');
        else sessionStorage.removeItem(OHNE_SPERRE);
    } catch { /* gesperrt: dann eben nur bis zum Neuladen */ }
}
async function koppeln(fingerabdruck, name, abfrage) {
    koppelnFehler.value = null;
    try {
        ohneSperreSetzen(await invoke('nah_koppeln', { fingerabdruck, abfrage }) === 'ohne_sperre');
    } catch (e) {
        koppelnFehler.value = { grund: String(e), name };
    }
    await lesen();
}
const eintippen = (fingerabdruck, ziffern, abfrage) => invoke('nah_koppeln_eintippen', { fingerabdruck, ziffern, abfrage })
    .then((ergebnis) => ohneSperreSetzen(ergebnis === 'ohne_sperre'))
    .finally(lesen);
const koppelnSchliessen = (fingerabdruck) => {
    ohneSperreSetzen(false);
    return aufruf(() => invoke('nah_koppeln_schliessen', { fingerabdruck }));
};
const vergessen = (fingerabdruck) => aufruf(() => invoke('nah_vergessen', { fingerabdruck }));

/*
 * EINLADUNG VOR ORT in ein lokales Projekt. Code auf beiden Geräten, beide
 * bestätigen — und sieht nie so aus wie das Koppeln
 * (EinladungsDialog.vue). Den Abschluss übernimmt `nah_lage`, sobald das
 * andere Gerät bestätigt hat.
 */
async function einladen(projekt, fingerabdruck) {
    fehler.value = '';
    try {
        await invoke('nah_einladen', { projekt, fingerabdruck });
    } finally {
        await lesen();
    }
}
const einladungPasst = (fingerabdruck) => aufruf(() => invoke('nah_einladung_bestaetigen', { fingerabdruck }));
const einladungAbbrechen = (fingerabdruck) => aufruf(() => invoke('nah_einladung_abbrechen', { fingerabdruck }));

/** Mit einem gepaarten Gerät abgleichen. Gibt den Bericht zurück (oder wirft). */
async function abgleichen(fingerabdruck) {
    laeuft.value = fingerabdruck;
    try {
        const bericht = await invoke('nah_abgleichen', { fingerabdruck });
        berichte.value = { ...berichte.value, [fingerabdruck]: bericht };
        if (bericht.gezogen || bericht.konflikte) stand.value++;
        return bericht;
    } finally {
        laeuft.value = '';
        await lesen();
    }
}

/**
 * Gepaarte Geräte, mit denen ein Abgleich versucht wird — ALLE, nicht nur die
 * gerade als „in der Nähe" gelisteten. Die Liste hinkt hinterher; ob ein
 * Gerät erreichbar ist, sagt der Versuch zuverlässiger.
 */
const erreichbar = computed(() => nah.value?.gepaarte ?? []);

/**
 * Mit allen gepaarten Geräten nacheinander abgleichen.
 * Gibt je Gerät { name, bericht | fehler } zurück.
 */
async function abgleichenAlle() {
    const ergebnisse = [];
    for (const g of erreichbar.value) {
        try {
            ergebnisse.push({ name: g.name, bericht: await abgleichen(g.fingerabdruck) });
        } catch (e) {
            ergebnisse.push({ name: g.name, fehler: String(e) });
        }
    }
    return ergebnisse;
}

/** Die Worte für die Abfrage vor dem Koppeln -- in der Nähe und über openany.de. */
export function koppelnAbfrage(name, t) {
    return { titel: t('app.bestaetigen.koppelnTitel'), text: t('app.bestaetigen.koppelnText', { name }) };
}

/** Abgebrochen oder gescheitert: Dann wurde nicht gekoppelt (`NICHT_BESTAETIGT`). */
export const nichtBestaetigt = (fehler) => String(fehler ?? '').includes('grund:nicht_bestaetigt');

/**
 * Ein Fehler aus der Nähe als Satz: Kennungen aus dem Rust-Teil
 * (nahbefehle.rs) übersetzt, ein nicht erreichbares Gerät (`name`) als
 * solches, alles andere, wie es kam.
 */
export function nahFehlerText(fehler, t, name = '') {
    const s = String(fehler ?? '');
    if (s.includes('grund:nah_aus')) return t('app.nah.ausHier');
    if (s.includes('grund:port_belegt')) return t('app.nah.portBelegt');
    if (name && nurVerbindung(s)) return t('app.schale.nichtErreichbar', { name });
    return s;
}

export function useNahAbgleich() {
    return {
        nah, fehler, laeuft, berichte, stand, erreichbar,
        starten, lesen, suchen, vergessen, abgleichen, abgleichenAlle,
        koppeln, eintippen, koppelnSchliessen, koppelnFehler, ohneSperre,
        // Immer nur EINE Kopplung auf einmal im Dialog.
        offeneKopplung: computed(() => nah.value?.kopplungen?.[0] ?? null),
        koppelnGesperrt: computed(() => Boolean(nah.value?.koppeln_gesperrt)),
        offenMit: (fp) => nah.value?.kopplungen?.find((o) => o.fingerabdruck === fp),
        // Was nach der Kopplung vom anderen Gerät dazukam (docs/plan-geraetepaket.md).
        uebernommenVon: (fp) => nah.value?.uebernommen?.[fp] ?? null,
        // Das Konto über die Nähe (K5-6): laeuft | angemeldet | fehler.
        kontoVon: (fp) => nah.value?.konto?.[fp] ?? null,
        einladen, einladungPasst, einladungAbbrechen,
        offeneEinladung: computed(() => nah.value?.einladungen?.[0] ?? null),
    };
}
