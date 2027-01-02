/*
 * Nennt der Server einen Grund (`grund:<code>`), steht hier der Satz dazu in
 * der Sprache der Oberfläche. `null`: Es ist ein anderer Fehler.
 */
const KENNUNG = /grund:([a-z_]+)/;

export function grundText(fehler, t, name) {
  const code = KENNUNG.exec(String(fehler?.message ?? fehler ?? ''))?.[1];
  if (!code) return null;
  const schluessel = `settings.messages.grund.${code}`;
  const text = t(schluessel, { name });
  return text === schluessel ? null : text;
}
