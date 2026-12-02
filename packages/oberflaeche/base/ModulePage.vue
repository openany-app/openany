<script setup>
// Einheitlicher Seiten-Rahmen der Modul-Seiten: zentrierte Breite, seitliche
// und vertikale Ränder sowie der vertikale Rhythmus zwischen den Blöcken.
// Zentralisiert, damit alle Modul-Seiten denselben Rahmen haben (siehe auch
// ModuleHeader für die Kopf-Kachel).
//
// OHNE RAND: Die Inhalte reichen bis an den Fensterrand, und die Kästen
// darin verlieren ihre Seitenlinien und runden Ecken (`.modul-seite` in
// stil.css) -- auf dem Telefon wie am Rechner, erst über der Seitenbreite
// nicht mehr. Ab `md` auch oben und unten ohne Abstand, damit ein ganzer
// Monat auf einen Laptop passt; nur das Tablet hochkant (sm bis md) behält
// seinen Abstand unter der Kopfleiste.
</script>

<template>
  <div class="modul-seite max-w-seite mx-auto sm:pt-4 sm:pb-8 md:pt-0 md:pb-0 space-y-1 sm:space-y-6 md:space-y-2">
    <slot />
  </div>
</template>
