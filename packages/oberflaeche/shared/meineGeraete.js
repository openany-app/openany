/*
 * „Meine Geräte" als eine Liste (docs/plan-koppeln.md, K1): die Geräte des
 * Kontos (vom Server) und die gepaarten Geräte in der Nähe (von diesem
 * Gerät). Ein Gerät, das beides ist, steht einmal da -- erkannt am
 * Fingerabdruck, den es gültig an seinen Eintrag im Konto gebunden hat.
 */

/** Das frühere von zwei ISO-Daten; fehlt eins, das andere. */
function frueher(a, b) {
  if (!a) return b ?? null;
  if (!b) return a;
  return new Date(a) <= new Date(b) ? a : b;
}

/**
 * @param konto    Geräte aus `nachrichtenschluessel_lage` (geraet, name,
 *                 dieses, seit, fingerabdruck, …)
 * @param gepaarte gepaarte Geräte aus `nah_lage` (fingerabdruck, name, seit, …)
 * @returns Zeilen: { schluessel, name, dieses, seit, konto, nah }, dieses Gerät zuerst
 */
export function geraeteZusammenfuehren(konto, gepaarte) {
  const nachFingerabdruck = new Map(gepaarte.map((p) => [p.fingerabdruck, p]));
  const zugeordnet = new Set();

  const zeilen = konto.map((g) => {
    const nah = g.fingerabdruck ? nachFingerabdruck.get(g.fingerabdruck) ?? null : null;
    if (nah) zugeordnet.add(nah.fingerabdruck);
    return {
      schluessel: `konto-${g.geraet}`,
      name: g.name || nah?.name || '',
      dieses: Boolean(g.dieses),
      seit: frueher(g.seit, nah?.seit),
      konto: g,
      nah,
    };
  });
  for (const p of gepaarte) {
    if (zugeordnet.has(p.fingerabdruck)) continue;
    zeilen.push({ schluessel: `nah-${p.fingerabdruck}`, name: p.name, dieses: false, seit: p.seit ?? null, konto: null, nah: p });
  }
  return [...zeilen.filter((z) => z.dieses), ...zeilen.filter((z) => !z.dieses)];
}

/*
 * ZURÜCKGEZOGENE NACH UNTEN, ZUGEKLAPPT: Ein Konto-Eintrag bleibt nach dem
 * Zurückziehen beim Server stehen -- mit seinem Schlüssel prüfen die übrigen
 * Geräte ältere Unterschriften. Zu tun gibt es an ihm nichts mehr; wer ein
 * Gerät öfter neu koppelt, sammelt sonst Zeilen an. Ist das Gerät noch in
 * der Nähe gekoppelt, bleibt es oben: Abgleichen und Zurückziehen gehen dort
 * weiter.
 *
 * @returns { oben, zurueckgezogen } -- beide in der Reihenfolge von `zeilen`
 */
export function zurueckgezogeneTrennen(zeilen) {
  const weg = (z) => Boolean(z.konto) && !z.konto.aktiv && !z.nah && !z.dieses;
  return { oben: zeilen.filter((z) => !weg(z)), zurueckgezogen: zeilen.filter(weg) };
}
