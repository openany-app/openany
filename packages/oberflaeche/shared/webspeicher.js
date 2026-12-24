/*
 * Der Webspeicher (localStorage) in der Sicherungsdatei
 * (docs/plan-sichern-und-leeren.md): Aussehen, Sprache, Brief-Absender,
 * ausgeblendete Kalender und was die Oberfläche sonst je Gerät behält.
 *
 * Nicht mit kommt, was nur zwischengespeichert ist und von selbst wieder
 * entsteht (die Rechtstexte, der letzte Stand der Hubs).
 */

const ZWISCHENGESPEICHERT = ['openany_rechtstext_', 'openany_hub_stand_'];

/** Alles, was in die Sicherung gehört, als Schlüssel → Wert. */
export function einsammeln(speicher) {
  const werte = {};
  for (let i = 0; i < speicher.length; i++) {
    const name = speicher.key(i);
    if (name === null || ZWISCHENGESPEICHERT.some((p) => name.startsWith(p))) continue;
    werte[name] = speicher.getItem(name);
  }
  return werte;
}

/** Den Webspeicher durch diese Werte ersetzen -- nach Einspielen oder Leeren. */
export function einsetzen(speicher, werte) {
  speicher.clear();
  for (const [name, wert] of Object.entries(werte ?? {})) {
    if (typeof wert === 'string') speicher.setItem(name, wert);
  }
}
