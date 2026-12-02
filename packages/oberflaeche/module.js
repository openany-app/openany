import { FileText, Calendar as CalendarIcon, Image as ImageIcon, Folder as FolderIcon, Orbit, Contact as ContactIcon, Mail as MailIcon } from 'lucide-vue-next';

// Zentrale Modul-Registry. Neue Module brauchen nur einen Eintrag hier
// plus ihre Routen (mit meta: { module: '<id>' }) im Router.
//
// Alle Module stehen immer im Menü und stehen jedem Konto offen. Die
// Auswahl in den Einstellungen steuert nur, welche Module auf der
// Startseite als Kachel erscheinen – Reihenfolge hier = Menü- und
// Startseiten-Reihenfolge.
//
// Nachrichten und Adressbuch haben keinen Punkt in der Leiste (sie hängen am
// Briefumschlag der Kopfzeile), stehen aber als Kachel auf der Startseite.
// label ist ein i18n-Key (kein Text) – modules.js ist reines JS ohne
// Component-Context und kann vue-i18n nicht selbst aufrufen. Verbraucher
// lösen ihn über t(mod.label) auf (siehe shell.modules.* in
// i18n/locales/*/shell.js).
export const MODULES = [
  {
    id: 'notes',
    label: 'shell.modules.notes.label',
    icon: FileText,
    route: '/notes',
  },
  {
    id: 'calendar',
    label: 'shell.modules.calendar.label',
    icon: CalendarIcon,
    route: '/calendar',
  },
  {
    // Technisch eigenständiges Modul (eigene Rollen-Deckelung und Routen),
    // aber ohne Menüpunkt und nicht separat für die Startseite wählbar –
    // die Galerie wird auf der Dateien-Seite unterhalb der Dateien
    // ausgegeben (Files.vue bettet Albums.vue ein).
    id: 'albums',
    label: 'shell.modules.albums.label',
    icon: ImageIcon,
    route: null,
    homeSelectable: false,
  },
  {
    // Heißt in der Oberfläche "Speicher"; Id und Pfad bleiben aus
    // Kompatibilitätsgründen 'files' bzw. /files.
    id: 'files',
    label: 'shell.modules.files.label',
    icon: FolderIcon,
    route: '/files',
  },
  {
    // Kein Ort in der Leiste, sondern der Briefumschlag in der Kopfzeile –
    // hier steht der Eintrag nur, damit die Startseite eine Kachel dafür
    // anbieten kann. `navPunkt: false` hält ihn aus NAV_MODULES heraus.
    id: 'messages',
    label: 'shell.modules.messages.label',
    icon: MailIcon,
    route: '/messages',
    navPunkt: false,
  },
  {
    // Das Adressbuch: wer, und wie erreichbar (Matrix, Meshtastic). Es ist
    // die Bedingung dafür, dass ein Programm überhaupt einen Weg wählen
    // kann – ohne Kennungen gibt es nichts zu funken.
    //
    // NICHT IN DER LEISTE UND NICHT IM MENÜ, sondern in den NACHRICHTEN. Ein
    // Kontakt ist kein Ort, an den man zum Arbeiten geht, sondern das
    // Adressbuch der Kommunikation -- und dort gehört es hin, neben die
    // Nachrichten selbst. Das Menü sammelt, was zum Konto gehört
    // (Einstellungen, Hilfe, Papierkorb).
    //
    // Ohne `route`: `NAV_MODULES` nimmt automatisch alles auf, was eine hat --
    // es entstünde ein Reiter in der Leiste.
    id: 'contacts',
    label: 'shell.modules.contacts.label',
    icon: ContactIcon,
    route: '/contacts',
    navPunkt: false,
    // Eine Adressbuch-Kachel für die Startseite.
  },
  {
    id: 'projects',
    label: 'shell.modules.projects.label',
    icon: Orbit,
    route: '/projects',
  },
];

export const ALL_MODULE_IDS = MODULES.map((m) => m.id);

// Module mit eigenem Punkt in der Leiste.
//
// Ausgenommen sind die Galerie (sie wird auf der Dateien-Seite mit
// ausgegeben, hat also keine Route) und ausdrücklich das Adressbuch: Die
// Leiste trägt ORTE, an die man zum Arbeiten geht. Kontakte und Nachrichten
// sind Werkzeuge und stehen im Menü – anders wäre die Leiste voll, bevor der
// Chat überhaupt gebaut ist.
export const NAV_MODULES = MODULES.filter((m) => m.route && m.navPunkt !== false);

