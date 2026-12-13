import { base64AufsGeraet } from '../aufsGeraet';
import { textAlsBase64 } from '../base64';

export { fingerabdruckLesbar } from '@oberflaeche/shared/fingerabdruck';

/** Text als Datei aufs Gerät (aufsGeraet.js): wo sie liegt, `null` bei Abbruch, oder wirft. */
export function aufsGeraet(name, mime, text) {
    return base64AufsGeraet(name, mime, textAlsBase64(text));
}
