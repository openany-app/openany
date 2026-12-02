import { describe, it, expect } from 'vitest';
import { bereichFuer, bereichFuerAlle } from './einordnen';

const datei = (name, type) => ({ name, type });

describe('bereichFuer', () => {
  it('ordnet nach MIME-Typ und Endung ein', () => {
    expect(bereichFuer('image/jpeg', 'a.jpg')).toBe('galerie');
    expect(bereichFuer('audio/mp4', 'a.m4a')).toBe('galerie');
    expect(bereichFuer('application/pdf', 'a.pdf')).toBe('documents');
    expect(bereichFuer('', 'brief.odt')).toBe('documents');
    expect(bereichFuer('text/markdown', 'notiz.md')).toBe('files');
    expect(bereichFuer('application/zip', 'a.zip')).toBe('files');
  });
});

describe('bereichFuerAlle', () => {
  it('nimmt den gemeinsamen Bereich', () => {
    expect(bereichFuerAlle([datei('a.jpg', 'image/jpeg'), datei('b.mp4', 'video/mp4')])).toBe('galerie');
    expect(bereichFuerAlle([datei('a.pdf', 'application/pdf'), datei('b.docx', '')])).toBe('documents');
  });

  it('macht aus Gemischtem und aus nichts einen Ordner unter Dateien', () => {
    expect(bereichFuerAlle([datei('a.jpg', 'image/jpeg'), datei('b.pdf', 'application/pdf')])).toBe('files');
    expect(bereichFuerAlle([])).toBe('files');
  });
});
