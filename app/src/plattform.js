/*
 * Auf welchem System läuft die App?
 *
 * Android erkennt man an der Brücke der Schale (`openanyAblage`,
 * MainActivity.kt), iOS am Browser-Kennzeichen -- ein iPad meldet sich dabei
 * wie ein Mac, hat aber einen Touchscreen. Der Schreibtisch ist, was übrig
 * bleibt: Nur dort gibt es die Dialoge des Systems, Ordner zum Verbinden und
 * Dateien zum Hineinziehen.
 */
const imBrowser = typeof window !== 'undefined';

export const ANDROID = imBrowser && Boolean(window.openanyAblage);

export const IOS = imBrowser && typeof navigator !== 'undefined'
    && (/iPhone|iPad|iPod/.test(navigator.userAgent)
        || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1));

export const SCHREIBTISCH = imBrowser && !ANDROID && !IOS;
