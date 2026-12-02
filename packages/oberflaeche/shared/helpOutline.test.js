import { describe, it, expect } from 'vitest';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { HELP_OUTLINE, hilfeGliederung } from '@oberflaeche/shared/helpOutline';
import de from '@oberflaeche/i18n/locales/de/help';
import en from '@oberflaeche/i18n/locales/en/help';
import es from '@oberflaeche/i18n/locales/es/help';
import fr from '@oberflaeche/i18n/locales/fr/help';
import pl from '@oberflaeche/i18n/locales/pl/help';
import pt from '@oberflaeche/i18n/locales/pt/help';
import uk from '@oberflaeche/i18n/locales/uk/help';

/**
 * Die Hilfeseite baut ihre Schlüssel aus der Gliederung zusammen. Fehlt einer,
 * gibt es keinen Fehler – vue-i18n zeigt dann die rohe Schlüsselzeile
 * („help.sections.projects.subs.chat.p3") mitten im Handbuch. Genau das kann
 * passieren, weil ein neuer Absatz drei Dateien braucht: die Gliederung und
 * beide Sprachen.
 */
const sprachen = { de, en, es, fr, pl, pt, uk };

/** Alle Schlüssel, die die Seite anfragen wird. */
const erwarteteSchluessel = () => {
  const keys = [];
  for (const s of HELP_OUTLINE) {
    keys.push(`sections.${s.id}.title`);
    for (const sub of s.subs) {
      keys.push(`sections.${s.id}.subs.${sub.id}.title`);
      for (let i = 1; i <= sub.p; i++) keys.push(`sections.${s.id}.subs.${sub.id}.p${i}`);
    }
  }

  return keys;
};

const hole = (obj, pfad) => pfad.split('.').reduce((o, teil) => (o == null ? undefined : o[teil]), obj);

/** Alle Blatt-Schlüssel, die in einer Sprachdatei tatsächlich stehen. */
const vorhandeneSchluessel = (obj, praefix = '') => {
  const keys = [];
  for (const [k, v] of Object.entries(obj)) {
    const pfad = praefix ? `${praefix}.${k}` : k;
    if (v && typeof v === 'object') keys.push(...vorhandeneSchluessel(v, pfad));
    else keys.push(pfad);
  }

  return keys;
};

describe('Handbuch-Gliederung', () => {
  for (const [name, texte] of Object.entries(sprachen)) {
    it(`hat für jeden angekündigten Absatz einen Text (${name})`, () => {
      const fehlend = erwarteteSchluessel().filter((k) => typeof hole(texte, k) !== 'string' || ! hole(texte, k).trim());

      expect(fehlend).toEqual([]);
    });

    it(`hat keine Texte, die die Seite nie zeigt (${name})`, () => {
      // Übrig gebliebene Absätze sind tote Übersetzung: Sie stehen in der
      // Datei, erscheinen aber nirgends – und verdecken beim nächsten Lesen,
      // dass ein Abschnitt gekürzt wurde.
      const erwartet = new Set([...erwarteteSchluessel(), 'title', 'intro', 'toc', 'version', 'aktualisieren', 'aktualisierenTitel']);
      const uebrig = vorhandeneSchluessel(texte).filter((k) => ! erwartet.has(k));

      expect(uebrig).toEqual([]);
    });
  }

  it('beschreibt in allen Sprachen dasselbe Handbuch', () => {
    for (const texte of Object.values(sprachen)) {
      expect(vorhandeneSchluessel(texte).sort()).toEqual(vorhandeneSchluessel(de).sort());
    }
  });
});

describe('die ?-Links der Einstellungen', () => {
  const ziele = (ordner) => readdirSync(ordner)
    .filter((datei) => datei.endsWith('.vue'))
    .flatMap((datei) => [...readFileSync(join(ordner, datei), 'utf8').matchAll(/<HilfeLink ziel="([^"]+)"/g)].map((m) => m[1]));
  const abschnitte = () => hilfeGliederung().flatMap((s) => s.subs.map((sub) => `${s.id}-${sub.id}`));
  const paket = join(import.meta.dirname, '../einstellungen');
  const app = join(import.meta.dirname, '../../../app/src/einstellungen');

  it('gibt es überhaupt', () => {
    expect(ziele(paket).length).toBeGreaterThan(0);
    expect(ziele(app).length).toBeGreaterThan(0);
  });

  it('zeigen auf genau einen Abschnitt', () => {
    const da = abschnitte();
    for (const ziel of [...ziele(paket), ...ziele(app)]) {
      expect(da.filter((id) => id === ziel), ziel).toHaveLength(1);
    }
  });
});

describe('die Sprungziele überall (Willkommen und HilfeLink)', () => {
  const vueDateien = (ordner) => readdirSync(ordner, { withFileTypes: true }).flatMap((e) => {
    if (e.name === 'node_modules' || e.name.startsWith('.')) return [];
    const pfad = join(ordner, e.name);
    if (e.isDirectory()) return vueDateien(pfad);
    return e.name.endsWith('.vue') ? [pfad] : [];
  });
  const ziele = (ordner) => vueDateien(ordner).flatMap((datei) => [
    ...readFileSync(datei, 'utf8').matchAll(/<(?:HilfeLink|Willkommen)\b[^>]*?\sziel="([^"]+)"/gs),
  ].map((m) => m[1]));
  const abschnitte = hilfeGliederung().flatMap((s) => s.subs.map((sub) => `${s.id}-${sub.id}`));

  it('zeigen auf genau einen Abschnitt', () => {
    const alle = [
      ...ziele(join(import.meta.dirname, '..')),
      ...ziele(join(import.meta.dirname, '../../../app/src')),
    ];
    expect(alle.length).toBeGreaterThan(0);
    for (const ziel of alle) {
      expect(abschnitte.filter((id) => id === ziel), ziel).toHaveLength(1);
    }
  });
});
