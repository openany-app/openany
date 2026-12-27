/*
 * NACHRICHTEN-SIGNAL: ein kurzer Ton und, unter Android, ein Vibrieren,
 * wenn der Ungelesen-Zähler steigt, solange die App offen ist (App.vue).
 * Bei geschlossener App meldet sich statt dessen die Mitteilung des Systems
 * (wachdienst.rs, `fenster_sichtbar`).
 *
 * Die Schalter gelten je Gerät und liegen deshalb im Browser-Speicher.
 */
import { ref, watch } from 'vue';

const SCHLUESSEL = 'openany.signal';

function lesen() {
    try {
        return JSON.parse(localStorage.getItem(SCHLUESSEL)) ?? {};
    } catch {
        return {};
    }
}

const gespeichert = lesen();
export const tonAn = ref(gespeichert.ton ?? true);
export const vibrierenAn = ref(gespeichert.vibrieren ?? false);
export const kannVibrieren = Boolean(window.openanyWachdienst?.vibrieren);

watch([tonAn, vibrierenAn], () => {
    try {
        localStorage.setItem(SCHLUESSEL, JSON.stringify({ ton: tonAn.value, vibrieren: vibrierenAn.value }));
    } catch {
        // dann eben nur bis zum nächsten Start
    }
});

let klang = null;
let ruhe = null;
/*
 * Ein wacher Klang hält den Tondienst des Systems beschäftigt, auch wenn
 * nichts zu hören ist. Deshalb schläft er außer in den Sekunden um ein Signal.
 */
async function klangWecken() {
    klang ??= new AudioContext();
    clearTimeout(ruhe);
    ruhe = setTimeout(() => klang.suspend().catch(() => {}), 2000);
    await klang.resume();
}
// Webansichten lassen Ton erst nach einer Berührung zu: Beim ersten Tippen
// wird der Klang schon bereitgestellt.
document.addEventListener('pointerdown', () => { klangWecken().catch(() => {}); }, { once: true });
async function tonSpielen() {
    try {
        await klangWecken();
        // Zwei kurze, leise Töne aufwärts.
        [[880, 0], [1320, 0.12]].forEach(([hz, ab]) => {
            const osz = klang.createOscillator();
            const laut = klang.createGain();
            const t0 = klang.currentTime + ab;
            osz.type = 'sine';
            osz.frequency.value = hz;
            laut.gain.setValueAtTime(0, t0);
            laut.gain.linearRampToValueAtTime(0.15, t0 + 0.01);
            laut.gain.exponentialRampToValueAtTime(0.001, t0 + 0.25);
            osz.connect(laut).connect(klang.destination);
            osz.start(t0);
            osz.stop(t0 + 0.26);
        });
    } catch {
        // ohne Ton
    }
}

// Mehrere Nachrichten kurz hintereinander geben ein Signal.
let zuletzt = 0;
export function signalGeben() {
    const jetzt = Date.now();
    if (jetzt - zuletzt < 2000) return;
    zuletzt = jetzt;
    if (tonAn.value) tonSpielen();
    if (vibrierenAn.value && kannVibrieren) {
        try {
            window.openanyWachdienst.vibrieren();
        } catch {
            // ohne Vibrieren
        }
    }
}
