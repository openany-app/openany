/*
 * Mehrere PDFs zu einem: die Seiten in der gegebenen Reihenfolge, unverändert
 * übernommen (copyPages) -- eine Textebene aus der Texterkennung bleibt so
 * durchsuchbar, Markierungen und Kommentare bleiben erhalten. Alles auf dem
 * Gerät; der Server sieht nichts.
 *
 * Ein PDF mit Passwort lässt sich nicht lesen: Dann wirft es
 * `{ geschuetzt: index }`, damit der Dialog sagen kann, welches.
 */
export async function pdfsZusammenfuehren(liste) {
  const { PDFDocument, EncryptedPDFError } = await import('pdf-lib');
  const ziel = await PDFDocument.create();
  for (const [index, bytes] of liste.entries()) {
    let quelle;
    try {
      quelle = await PDFDocument.load(bytes, { updateMetadata: false });
    } catch (e) {
      if (e instanceof EncryptedPDFError) throw { geschuetzt: index };
      throw e;
    }
    const seiten = await ziel.copyPages(quelle, quelle.getPageIndices());
    seiten.forEach((s) => ziel.addPage(s));
  }
  return ziel.save();
}
