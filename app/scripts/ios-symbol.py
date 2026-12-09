#!/usr/bin/env python3
"""Das App-Symbol für iOS: quadratisch und ohne Transparenz.

iOS rundet die Ecken selbst und füllt durchsichtige Stellen schwarz; der App
Store lehnt Symbole mit Alphakanal ab. Deshalb nicht icons/quelle.png (rund
auf durchsichtigem Grund), sondern dasselbe Bild wie das adaptive Android-Symbol
(drawable/openany_icon_*.xml): Grund von links unten nach rechts oben geteilt,
oben links Klar #2a8d97, unten rechts Flieder #885c8f, weißer Kreis in der
Mitte -- 37,8 von 72 sichtbaren dp, also 52,5 % der Kante.

Aufruf: python3 scripts/ios-symbol.py <ziel.png>   (1024 × 1024)
"""
import struct
import sys
import zlib

N = 1024
KLAR = (0x2A, 0x8D, 0x97)
FLIEDER = (0x88, 0x5C, 0x8F)
WEISS = (0xFF, 0xFF, 0xFF)
R = N * 0.525 / 2
M = N / 2


def klemmen(x):
    return 0.0 if x < 0 else 1.0 if x > 1 else x


def mischen(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


zeilen = []
for y in range(N):
    zeile = bytearray([0])
    cy = y + 0.5
    for x in range(N):
        cx = x + 0.5
        # Abstand zur Diagonale x + y = N, geglättet über einen Pixel.
        flieder = klemmen((cx + cy - N) / (2 ** 0.5) + 0.5)
        farbe = mischen(KLAR, FLIEDER, flieder)
        d = ((cx - M) ** 2 + (cy - M) ** 2) ** 0.5
        farbe = mischen(farbe, WEISS, klemmen(R - d + 0.5))
        zeile += bytes(round(c) for c in farbe)
    zeilen.append(bytes(zeile))


def block(art, daten):
    return struct.pack(">I", len(daten)) + art + daten + struct.pack(">I", zlib.crc32(art + daten) & 0xFFFFFFFF)


png = b"\x89PNG\r\n\x1a\n" + block(b"IHDR", struct.pack(">IIBBBBB", N, N, 8, 2, 0, 0, 0))
png += block(b"IDAT", zlib.compress(b"".join(zeilen), 9)) + block(b"IEND", b"")
with open(sys.argv[1], "wb") as f:
    f.write(png)
