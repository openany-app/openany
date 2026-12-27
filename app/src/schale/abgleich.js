/*
 * Der Abgleich, wie die Schale ihn anstößt: über den Knopf, beim Öffnen der
 * App und leise für einen offenen Hub.
 */
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { useToast } from '@oberflaeche/composables/useToast';
import { einmalMelden, nurVerbindung } from '@oberflaeche/shared/verbindungFehler';
import { hubsAbgleichen } from '../hubAbgleich';
import { nahFehlerText } from '../nahAbgleich';

/**
 * @param lage        die Lage und `lageLesen` (lage.js)
 * @param nahAbgleich Geräte in der Nähe (nahAbgleich.js)
 * @param neuAufbauen die offene Ansicht neu lesen lassen (wege.js)
 */
export function useAbgleich({ lage, lageLesen, nahAbgleich, neuAufbauen }) {
    const { t } = useI18n();
    const toast = useToast();

    /*
     * „ABGLEICHEN" HEISST ABGLEICHEN -- mit allem, was dieses Gerät kennt:
     * erst der Server, dann die Geräte in der Nähe -- und was nicht geht, sagt
     * warum.
     */
    const serverLaeuft = ref(false);
    const kannAbgleichen = computed(() =>
        Boolean(lage.value?.verbunden && lage.value?.gekoppelt) || Boolean(nahAbgleich.nah.value?.gepaarte?.length));
    // Der ganze Abgleich (Konto, Hubs, Geräte) -- damit kein zweiter startet,
    // während der erste schon bei den Hubs ist.
    const allesLaeuft = ref(false);
    const laeuftAbgleich = computed(() => allesLaeuft.value || serverLaeuft.value || Boolean(nahAbgleich.laeuft.value));

    /** Ein Abgleich-Bericht als ein Satz, für die Meldung unten. */
    function berichtSatz(wer, b) {
        const teile = [t('app.schale.lauf', { wer, geholt: b.gezogen, geschickt: b.geschoben })];
        if (b.konflikte) teile.push(t('app.schale.konflikte', b.konflikte));
        if (b.ohne_platz) teile.push(t('app.schale.ohnePlatz', b.ohne_platz));
        const i = b.inhalte;
        if (i && (i.geholt || i.zu_wenig_platz)) {
            teile.push(t('app.schale.dateienGeladen', i.geholt));
            if (i.zu_wenig_platz) teile.push(t('app.schale.passenNicht', { count: i.zu_wenig_platz }));
        }
        return teile.join(', ');
    }

    /** Ein gescheiterter Lauf mit openany.de als Satz. */
    const serverFehlerText = (fehler) => (nurVerbindung(fehler)
        ? t('app.schale.ohneVerbindung')
        : t('app.schale.laufFehler', { wer: 'openany.de', fehler }));

    /** Gibt `false` zurück, wenn keine Verbindung zustande kam. */
    async function mitServerAbgleichen(melden) {
        if (!lage.value?.verbunden || !lage.value?.gekoppelt) return true;
        serverLaeuft.value = true;
        try {
            const b = await invoke('abgleichen');
            if (b.fehler?.length) melden(serverFehlerText(b.fehler[0]));
            else toast.success(berichtSatz('openany.de', b));
            if (b.gezogen || b.konflikte || b.inhalte?.geholt) neuAufbauen();
            lageLesen();
            return !nurVerbindung(b.fehler?.[0]);
        } catch (e) {
            // Läuft schon einer (Auffrischer im Hintergrund), ist das kein Fehler.
            if (String(e).includes('already running')) toast.info(t('app.schale.laeuftSchon'));
            else melden(serverFehlerText(String(e)));
            return !nurVerbindung(e);
        } finally {
            serverLaeuft.value = false;
        }
    }

    /*
     * Beim Öffnen und beim Zurückholen der App mit openany.de abgleichen, wenn
     * der letzte Lauf scheiterte oder länger als eine Viertelstunde her ist. Sonst sähe man
     * Änderungen anderer (etwa neue Termine in einem geteilten Kalender) erst
     * mit dem stündlichen Auffrischer oder per Hand. Leise: Was sich zeigt,
     * steht in der Ansicht, ein Fehler im Streifen oben.
     */
    const OEFFNEN_NACH_MS = 15 * 60 * 1000;
    async function beimOeffnenAbgleichen() {
        await lageLesen().catch(() => {});
        const l = lage.value;
        if (!l?.verbunden || !l?.gekoppelt || l.abgleich_laeuft || serverLaeuft.value) return;
        const zuletzt = l.letzter_lauf ? Date.parse(l.letzter_lauf) : 0;
        // Nach einem gescheiterten Lauf nicht warten: Sonst stünde „offline“ da,
        // obwohl das Netz zurück oder die App inzwischen aktualisiert ist.
        if (!l.letzter_fehler && Date.now() - zuletzt < OEFFNEN_NACH_MS) return;
        serverLaeuft.value = true;
        try {
            const b = await invoke('abgleichen');
            if (b.gezogen || b.konflikte || b.inhalte?.geholt) neuAufbauen();
        } catch {
            // Läuft schon einer oder kein Netz: Der Streifen oben zeigt es.
        } finally {
            serverLaeuft.value = false;
            lageLesen();
        }
    }

    /*
     * EIN HUB, LEISE (ProjekteAnsicht.vue): beim Öffnen, im Minutentakt, solange
     * er offen ist, und kurz nach einer eigenen Handlung darin. Erst der eigene
     * Strom -- dort kommen Notizen an, die Mitglieder in einer geteilten Mappe
     * geändert haben --, dann dieser Hub. Keine Meldungen. Zurück: ob gelaufen.
     */
    let hubLaeuft = false;
    async function hubLeiseAbgleichen(projekt) {
        if (hubLaeuft || allesLaeuft.value) return false;
        hubLaeuft = true;
        try {
            await lageLesen().catch(() => {});
            const l = lage.value;
            if (!l?.verbunden || !l?.gekoppelt) return false;
            if (!l.abgleich_laeuft && !serverLaeuft.value) {
                serverLaeuft.value = true;
                try {
                    await invoke('abgleichen');
                } catch {
                    // Kein Netz oder läuft schon: der nächste Takt.
                } finally {
                    serverLaeuft.value = false;
                }
            }
            return Boolean(await invoke('projekt_abgleichen', { projekt }).catch(() => null));
        } finally {
            hubLaeuft = false;
            lageLesen();
        }
    }

    async function abgleichenAlle() {
        if (laeuftAbgleich.value) return;
        allesLaeuft.value = true;
        try {
            await allesAbgleichen();
        } finally {
            allesLaeuft.value = false;
        }
    }

    async function allesAbgleichen() {
        const gepaart = nahAbgleich.erreichbar.value.length;

        if (!kannAbgleichen.value) {
            // Ohne Konto und ohne gepaarte Geräte bleiben lokale Hubs, deren
            // Mitglieder in der Nähe sind.
            if (!(await hubsAbgleichen({ t, toast, gekoppelt: false }))) {
                toast.info(t('app.schale.nichtsZumAbgleichen'));
            }
            return;
        }

        // Ein Satz je Ursache, auch wenn mehrere Läufe an ihr scheitern.
        const melden = einmalMelden(toast);
        const serverDa = await mitServerAbgleichen(melden);
        // Dann der Inhalt der Hubs -- derselbe Abgleich wie der Knopf dort. Ohne
        // Verbindung nur vor Ort: Jeder Hub liefe sonst einzeln ins Leere.
        let geaendert = await hubsAbgleichen({
            t,
            toast,
            melden,
            gekoppelt: serverDa && Boolean(lage.value?.verbunden && lage.value?.gekoppelt),
        });

        // Ein gepaartes Gerät, das gerade nicht da ist, ist kein Fehler -- aber
        // auch kein Grund zu schweigen: Der Versuch sagt es zuverlässiger als die
        // Liste (siehe nahAbgleich.erreichbar).
        if (!gepaart) {
            if (geaendert) neuAufbauen();
            return;
        }

        for (const e of await nahAbgleich.abgleichenAlle()) {
            geaendert ||= Boolean(e.bericht?.gezogen || e.bericht?.konflikte);
            const fehler = e.fehler ?? e.bericht.fehler[0];
            if (fehler) {
                melden(nurVerbindung(fehler)
                    ? nahFehlerText(fehler, t, e.name)
                    : t('app.schale.laufFehler', { wer: e.name, fehler: nahFehlerText(fehler, t) }));
            } else {
                toast.success(berichtSatz(e.name, e.bericht));
            }
        }
        // Von Hand angestoßen: Das Ergebnis soll sofort zu sehen sein.
        if (geaendert) neuAufbauen();
    }

    return { serverLaeuft, kannAbgleichen, laeuftAbgleich, beimOeffnenAbgleichen, hubLeiseAbgleichen, abgleichenAlle };
}
