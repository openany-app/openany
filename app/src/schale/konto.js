/*
 * Was am Konto ansteht: Fristen, eine Sperre, der Abschied nach einer
 * Löschung und die Erinnerung an die Sicherung. Gezeigt in SchaleStreifen.vue.
 */
import { onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { useToast } from '@oberflaeche/composables/useToast';

/**
 * @param lage           die Lage und `lageLesen` (lage.js)
 * @param zurueckgezogen hat openany.de den Schlüssel dieses Geräts abgewiesen?
 * @param gehZu          eine Ansicht öffnen (wege.js)
 */
export function useKonto({ lage, lageLesen, zurueckgezogen, gehZu }) {
    const { t, locale } = useI18n();
    const toast = useToast();

    /*
     * FRISTEN AM KONTO (docs/plan-registrierung-app.md, A3/A4): offene
     * Bestätigungen und die Warnung vor der Löschung, vom Server. Dazu „App
     * geöffnet“ -- nur im Vordergrund, der Abgleich im Hintergrund zählt nicht.
     */
    const fristen = ref(null);
    const agbOffen = ref(false);
    const sicherungFaellig = ref(false);
    const sicherungSpaeter = ref(false);
    async function fristenLesen() {
        if (!lage.value?.gekoppelt) { fristen.value = null; return; }
        fristen.value = await invoke('konto_fristen').catch(() => null);
        sicherungFaellig.value = await invoke('sicherung_anbieten').catch(() => false);
    }
    function aktivMelden() {
        if (lage.value?.gekoppelt) invoke('konto_aktiv', { sprache: locale.value }).catch(() => {});
    }
    function datum(iso) {
        return iso ? new Date(iso).toLocaleDateString(locale.value, { dateStyle: 'long' }) : '';
    }
    async function kontoBehalten(was) {
        try {
            fristen.value = await invoke('konto_bestaetigen', { was });
            toast.success(t('app.konto.behaltenOk'));
        } catch (e) {
            toast.error(String(e));
        }
    }
    function zugestimmt(neu) {
        fristen.value = neu;
        agbOffen.value = false;
    }

    /*
     * ENTSCHEIDUNGEN DER VERWALTUNG (einstellungen/KontoEntscheidung.vue).
     * Gesperrt: steht in den Fristen, ein roter Streifen öffnet den Grund.
     * Gelöscht: Der Schlüssel wird abgewiesen; der Abgleich hebt dann auf, was
     * der Server dazu sagt (kontoanlage.rs, ABSCHIED). Verstanden heißt:
     * Verbindung trennen. Ohne Abschied bleibt der Streifen „zurückgezogen“.
     */
    const sperreOffen = ref(false);
    const abschied = ref(null);
    watch(zurueckgezogen, async (jetzt) => {
        abschied.value = jetzt ? await invoke('konto_abschied').catch(() => null) : null;
    });
    async function abschiedVerstanden() {
        await invoke('abmelden').catch(() => {});
        abschied.value = null;
        fristen.value = null;
        lageLesen();
    }
    /* Zur Sicherungs-Kachel: Die Einstellungen laden nach, also kurz warten. */
    function zurSicherung() {
        gehZu('settings');
        let versuche = 0;
        const suchen = () => {
            const kachel = document.getElementById('sicherung-kachel');
            if (kachel) kachel.scrollIntoView({ behavior: 'smooth', block: 'start' });
            else if (++versuche < 20) setTimeout(suchen, 100);
        };
        setTimeout(suchen, 50);
    }
    watch(() => lage.value?.gekoppelt, (jetzt, vorher) => {
        if (jetzt && !vorher) { fristenLesen(); aktivMelden(); }
    });

    onMounted(() => {
        document.addEventListener('visibilitychange', () => {
            if (document.visibilityState === 'visible') { aktivMelden(); fristenLesen(); }
        });
        setInterval(fristenLesen, 10 * 60 * 1000);
        window.addEventListener('openany-fristen', fristenLesen);
    });

    return {
        fristen, agbOffen, zugestimmt, datum, kontoBehalten,
        sicherungFaellig, sicherungSpaeter, zurSicherung,
        sperreOffen, abschied, abschiedVerstanden,
    };
}
