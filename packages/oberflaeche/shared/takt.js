/*
 * Etwas regelmäßig tun, solange die App läuft -- verdeckt seltener.
 *
 * Ist die App nicht zu sehen, liest niemand mit; jede Runde kostet dann nur
 * Akku. Ganz still steht der Takt auch dann nicht, wenn `verdeckt` gesetzt
 * ist: Manche Runde erledigt nebenbei etwas, etwa wartende Nachrichten an ein
 * Gerät in der Nähe.
 */

/**
 * @param tun      die Runde; beim Zurückkommen läuft sie sofort
 * @param sichtbar Abstand in Millisekunden, solange die App zu sehen ist
 * @param verdeckt Abstand, solange nicht; ohne Angabe ruht der Takt
 * @returns Funktion, die den Takt beendet
 */
export function regelmaessig(tun, sichtbar, verdeckt = null) {
    let uhr = null;
    const stellen = () => {
        clearInterval(uhr);
        const abstand = document.visibilityState === 'visible' ? sichtbar : verdeckt;
        uhr = abstand ? setInterval(tun, abstand) : null;
    };
    const wechsel = () => {
        stellen();
        if (document.visibilityState === 'visible') tun();
    };
    stellen();
    document.addEventListener('visibilitychange', wechsel);
    return () => {
        clearInterval(uhr);
        document.removeEventListener('visibilitychange', wechsel);
    };
}
