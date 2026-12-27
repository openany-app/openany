/*
 * Welche Ansicht offen ist, wie man hin- und zurückkommt, und wann sie neu
 * gelesen wird. Statt eines Routers.
 */
import { onMounted, provide, ref } from 'vue';
import { lebt, rahmenOffen } from '@oberflaeche/composables/verlaufsrahmen';

/** @param abgleichen was der Menüpunkt „Abgleichen" tut -- er ist kein Ort. */
export function useWege({ abgleichen }) {
    const offen = ref('start');
    /*
     * `gepaeck` IST DAS FRAGEZEICHEN DER WEBAPP.
     *
     * Drüben öffnet `/messages?an=hannah` das Schreibfeld mit vorgemerktem
     * Empfänger; hier gibt es keine Route, an die sich so etwas hängen liesse.
     * Statt dessen reist die Absicht als zweites Argument von `gehZu` mit.
     *
     * SIE WIRD VERBRAUCHT UND DANN WEGGERÄUMT (`start-verbraucht`) — sonst
     * klappte dasselbe Schreibfeld bei jeder Rückkehr zu den Nachrichten erneut
     * auf, für eine Nachricht, die längst geschrieben ist. Drüben löst
     * `router.replace` dasselbe Problem.
     */
    const gepaeck = ref(null);
    const menueOffen = ref(false);

    /*
     * NACH EINEM ABGLEICH NEU LESEN. Die Ansichten laden beim Einhängen; also
     * wird die offene Ansicht neu eingehängt, wenn sich hier etwas geändert hat.
     *
     * Nicht, während jemand tippt: Der Neuaufbau nähme den Cursor, und die
     * Notiz speicherte beim Aushängen noch einmal über das eben Geholte. Dann
     * wartet es, bis das Feld den Fokus verliert. Ebenso nicht, solange ein
     * Dialog oder Rahmen offen ist (ein geteilter Kalender im Hub): Er ginge mit
     * dem Neuaufbau verloren. Dann wartet es, bis er geschlossen ist.
     */
    const neuAufbau = ref(0);
    function schreibtGerade() {
        const el = document.activeElement;
        return Boolean(el && (el.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName)));
    }
    function neuAufbauen() {
        if (schreibtGerade()) {
            document.addEventListener('focusout', () => setTimeout(neuAufbauen, 50), { once: true });
            return;
        }
        if (rahmenOffen()) {
            window.addEventListener('popstate', () => setTimeout(neuAufbauen, 50), { once: true });
            return;
        }
        neuAufbau.value++;
    }
    // Von selbst Angekommenes baut nur die Startseite neu auf. Anderswo würde es den
    // offenen Ordner oder die Notiz unter den Fingern wegziehen; dort erscheint es
    // beim nächsten Wechsel der Ansicht.
    function vonSelbstNeuAufbauen() {
        if (offen.value === 'start') neuAufbauen();
    }

    /*
     * ZURÜCK MUSS ZURÜCK GEHEN, NICHT DAS PROGRAMM SCHLIESSEN.
     *
     * Android gibt die Zurück-Taste an die Webansicht; die geht im Verlauf zurück,
     * und ist dort nichts, schließt sie die App. Ohne Router entsteht kein
     * Verlauf (Menü auf, Zurück, App zu). Deshalb legt jeder
     * Ortswechsel einen Eintrag an, und ein offenes Menü einen eigenen, damit
     * Zurück zuerst das Menü schließt.
     */
    function gehZu(id, mitgabe = null) {
        gepaeck.value = mitgabe;
        const nochmal = id === offen.value && !mitgabe;

        if (id === 'sync') {
            if (menueOffen.value) history.back();
            abgleichen();
            return;
        }
        if (menueOffen.value) {
            menueOffen.value = false;
            history.replaceState({ offen: id }, '');
        } else if (id !== offen.value) {
            history.pushState({ offen: id }, '');
        }
        offen.value = id;
        // Der Menüpunkt der offenen Ansicht führt zu ihrem Startpunkt. Das Feld
        // verliert den Fokus, damit nicht erst dessen Ende abgewartet wird.
        if (nochmal) {
            document.activeElement?.blur?.();
            neuAufbau.value++;
        }
    }

    /*
     * Das ? an einer Kachel der Einstellungen: zur Stelle in der Hilfe. Zurück führt
     * wieder dorthin, von wo man kam, auch wenn die Kacheln erst nachladen.
     */
    let stelleInEinstellungen = null;
    provide('oberflaeche:hilfe-oeffnen', (ziel) => {
        stelleInEinstellungen = window.scrollY;
        gehZu('help', { anker: ziel });
    });
    function zurStelle(y) {
        const beginn = performance.now();
        const schritt = () => {
            window.scrollTo(0, y);
            if (Math.abs(window.scrollY - y) > 2 && performance.now() - beginn < 1500) requestAnimationFrame(schritt);
        };
        requestAnimationFrame(schritt);
    }

    function menueUmschalten() {
        if (menueOffen.value) {
            history.back();
        } else {
            menueOffen.value = true;
            history.pushState({ offen: offen.value, menue: true }, '');
        }
    }

    function zurueck(e) {
        menueOffen.value = Boolean(e.state?.menue);
        // Auf einem Dialog-Eintrag gelandet, dessen Dialog oder Rahmen schon zu
        // ist: ein Überbleibsel (Seite gewechselt, während er offen war). Einfach
        // darüber hinweg – sonst bräuchte Zurück hier einen zweiten Druck.
        if (e.state?.dialog) {
            if (!lebt(e.state.dialog)) history.back();
            return;
        }
        const kamAusHilfe = offen.value === 'help';
        offen.value = e.state?.offen ?? 'start';
        if (kamAusHilfe && offen.value === 'settings' && stelleInEinstellungen !== null) zurStelle(stelleInEinstellungen);
        stelleInEinstellungen = null;
    }

    onMounted(() => {
        history.replaceState({ offen: offen.value }, '');
        window.addEventListener('popstate', zurueck);
        // Ein Sprung aus einer Arbeitsfläche heraus -- etwa „Öffnen" nach dem
        // Ablegen eines PDFs (quellen/notizen.js): dorthin, mit Gepäck.
        window.addEventListener('openany-gehzu', (e) => gehZu(e.detail.id, e.detail.mitgabe ?? null));
    });

    return { offen, gepaeck, menueOffen, menueUmschalten, neuAufbau, neuAufbauen, vonSelbstNeuAufbauen, gehZu };
}
