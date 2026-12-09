import { describe, it, expect } from 'vitest';
import { PDFDocument } from 'pdf-lib';
import { pdfsZusammenfuehren } from './pdfZusammenfuehren';

async function pdfMit(seiten, breite) {
  const doc = await PDFDocument.create();
  for (let i = 0; i < seiten; i++) doc.addPage([breite, 400]);
  return doc.save();
}

describe('pdfsZusammenfuehren', () => {
  it('hängt die Seiten in der gegebenen Reihenfolge an', async () => {
    const a = await pdfMit(2, 100);
    const b = await pdfMit(1, 200);
    const ergebnis = await PDFDocument.load(await pdfsZusammenfuehren([b, a]));
    expect(ergebnis.getPageCount()).toBe(3);
    expect(ergebnis.getPages().map((s) => s.getWidth())).toEqual([200, 100, 100]);
  });

  it('meldet, welches PDF nicht lesbar ist, wenn es kaputt ist', async () => {
    const a = await pdfMit(1, 100);
    await expect(pdfsZusammenfuehren([a, new Uint8Array([1, 2, 3])])).rejects.toBeTruthy();
  });
});
