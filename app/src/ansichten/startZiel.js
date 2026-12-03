/*
 * Ein Ziel der Kachel (`/notes?note=…`, `{ path: '/contacts', query }`) in
 * einen Ort dieses Programms übersetzen. Was hinter dem Pfad steht, reist
 * als Gepäck mit (App.vue, `gepaeck`): die Notiz, der Termin samt Tag, die
 * Datei samt Ordner, die Suche im Adressbuch, der Hub.
 */
const ORTE = { '/calendar': 'calendar', '/notes': 'notes', '/contacts': 'contacts', '/files': 'files', '/messages': 'messages', '/projects': 'projects' };
const REITER = { dokumente: 'documents', dateien: 'files', mediathek: 'gallery' };

export function zielUebersetzen(ziel) {
    const adresse = typeof ziel === 'string' ? ziel : ziel?.path ?? '';
    const url = new URL(adresse, 'http://start.invalid');
    const pfad = url.pathname;
    const frage = { ...Object.fromEntries(url.searchParams), ...(ziel?.query ?? {}) };
    const reiter = REITER[(ziel?.hash ?? url.hash.slice(1)) || ''];

    // Ein bestimmter Hub (`/projects/<id>`): die Hubs, mit ihm geöffnet.
    const hub = pfad.match(/^\/projects\/([^/]+)$/);
    if (hub) return ['projects', { projekt: decodeURIComponent(hub[1]) }];

    const ort = ORTE[pfad];
    if (!ort) return null;
    if (ort === 'notes' && frage.note) return [ort, { notiz: frage.note }];
    if (ort === 'calendar' && frage.termin) return [ort, { termin: frage.termin, tag: frage.tag ?? null }];
    if (ort === 'files' && reiter) {
        return [ort, frage.datei ? { tab: reiter, ordner: frage.ordner ?? null, datei: frage.datei } : { tab: reiter }];
    }
    if (ort === 'contacts') {
        if (frage.neu) return [ort, { neu: true }];
        if (frage.suche != null || frage.kontakt) return [ort, { suche: frage.suche ?? '', kontakt: frage.kontakt ?? null }];
    }
    return [ort, null];
}
