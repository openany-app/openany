/*
 * Der Webspeicher im Geräte-Paket (docs/plan-geraetepaket.md, K5-5).
 *
 * Die Schale sieht den localStorage nicht. Deshalb meldet die Oberfläche die
 * Werte der Erlaubnisliste, wenn sie sich geändert haben, und holt ab, was
 * ein gekoppeltes Gerät mitgebracht hat (webspeicher.rs): Fehlendes setzen,
 * dort später Geändertes ersetzen, dort Gelöschtes entfernen (K6). Weil
 * Aussehen, Farbe und Sprache beim Laden gelesen werden, lädt die Seite
 * danach einmal neu.
 */
import { invoke } from '@tauri-apps/api/core';

// Dieselbe Liste wie `ERLAUBT` in webspeicher.rs.
export const ERLAUBT = [
    'openany_theme',
    'openany_design',
    'openany_farbe',
    'openany_locale',
    'openany_brief_absender',
    'openany_calendar_view',
    'openany_hidden_calendars',
    'openany_visible_calendars',
];

const TAKT = 30_000;

function lesen(speicher) {
    const werte = {};
    for (const name of ERLAUBT) {
        try {
            const wert = speicher.getItem(name);
            if (wert !== null) werte[name] = wert;
        } catch { /* ohne Webspeicher eben nichts */ }
    }
    return werte;
}

/**
 * Setzt, was hier fehlt, ersetzt Geändertes und entfernt Gelöschtes; sagt,
 * ob sich etwas änderte.
 */
export function einsetzen(speicher, mitgebracht) {
    let geaendert = false;
    const korb = mitgebracht ?? {};
    const eintragen = (werte, auchVorhandene) => {
        for (const [name, wert] of Object.entries(werte ?? {})) {
            if (!ERLAUBT.includes(name) || typeof wert !== 'string') continue;
            try {
                const da = speicher.getItem(name);
                if (da === wert || (da !== null && !auchVorhandene)) continue;
                speicher.setItem(name, wert);
                geaendert = true;
            } catch { /* wie oben */ }
        }
    };
    eintragen(korb.setzen, false);
    eintragen(korb.ersetzen, true);
    for (const name of korb.entfernen ?? []) {
        if (!ERLAUBT.includes(name)) continue;
        try {
            if (speicher.getItem(name) === null) continue;
            speicher.removeItem(name);
            geaendert = true;
        } catch { /* wie oben */ }
    }
    return geaendert;
}

let gemeldet = null;

async function melden() {
    const werte = lesen(localStorage);
    const text = JSON.stringify(werte);
    if (text === gemeldet) return;
    try {
        await invoke('webspeicher_stand_melden', { werte });
        gemeldet = text;
    } catch { /* beim nächsten Takt wieder */ }
}

async function runde() {
    let mitgebracht = {};
    try { mitgebracht = await invoke('webspeicher_mitgebracht'); } catch { /* nichts */ }
    if (einsetzen(localStorage, mitgebracht)) {
        window.location.reload();
        return;
    }
    await melden();
}

/** Beim Start: einmal gleich, dann im Takt und wenn das Fenster in den Hintergrund geht. */
export function webspeicherBegleiten() {
    runde();
    setInterval(runde, TAKT);
    document.addEventListener('visibilitychange', () => {
        if (document.visibilityState === 'hidden') melden();
    });
}
