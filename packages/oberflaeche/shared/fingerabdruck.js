/**
 * Ein PGP-Fingerabdruck zum Vergleichen: in Vierergruppen, mit einem größeren
 * Abstand in der Mitte -- so, wie Thunderbird und GnuPG ihn zeigen.
 */
export function fingerabdruckLesbar(f) {
    const gruppen = String(f ?? '').toUpperCase().match(/.{1,4}/g) ?? [];
    const haelfte = Math.ceil(gruppen.length / 2);
    return `${gruppen.slice(0, haelfte).join(' ')}  ${gruppen.slice(haelfte).join(' ')}`.trim();
}
