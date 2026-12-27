import { describe, it, expect } from 'vitest';
import { bereichFuer } from './einordnen';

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
