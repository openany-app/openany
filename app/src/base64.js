/*
 * Base64 für die Brücke zur Schale.
 *
 * Auf Android geht jeder Aufruf als JSON über die Webansicht, ein `Uint8Array`
 * käme dort nicht als Bytes an. Deshalb reisen Inhalte als Base64, auf allen
 * Geräten gleich.
 */

/**
 * Bytes -> Base64. In Stücken von 32 KB: `String.fromCharCode` mit allen
 * Bytes auf einmal sprengt bei großen Dateien den Stapel.
 */
export function bytesAlsBase64(bytes) {
    let binaer = '';
    for (let i = 0; i < bytes.length; i += 0x8000) {
        binaer += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
    }
    return btoa(binaer);
}

/** Blob oder Datei -> Base64, ohne „data:…;base64,“-Vorspann. */
export async function alsBase64(blob) {
    return bytesAlsBase64(new Uint8Array(await blob.arrayBuffer()));
}

/** Text (UTF-8) -> Base64. */
export function textAlsBase64(text) {
    return bytesAlsBase64(new TextEncoder().encode(text));
}
