/*
 * Ein Album als Zeile (BehaelterZeile.vue): überall gleich -- auf der obersten
 * Ebene der Medien, bei den Unteralben und in der Übersicht des Speichers.
 * Gezählt wird, was darin liegt: Bilder, Videos, Aufnahmen oder, gemischt,
 * Elemente
 * (`inhalt` aus galeriebefehle.rs).
 */
import { Film, Images, Music } from 'lucide-vue-next';

export function albumZeile(album, t) {
  const anzahl = album.media_count ?? album.media?.length ?? 0;
  const ART = { bilder: 'app.teilen.bilder', videos: 'app.speicherAnsicht.videos', aufnahmen: 'app.speicherAnsicht.aufnahmen' };
  const SYMBOL = { videos: Film, aufnahmen: Music };
  return {
    icon: SYMBOL[album.inhalt] ?? Images,
    name: album.name,
    hinweis: t(ART[album.inhalt] ?? 'app.speicherAnsicht.elemente', anzahl),
    behalten: Boolean(album.behalten),
    aufServer: Boolean(album.auf_server || album.auf_server_geerbt),
  };
}
