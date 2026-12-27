// Startseite openany.de (frontend/start.html).
// Achtung vue-i18n: kein rohes @, | oder { in den Texten (außer Platzhaltern).
export default {
  seitentitel: 'openany – privat, verschlüsselt, zuerst auf deinem Gerät',
  kopf: 'Deine Notizen, Termine und Dateien. Nur bei dir.',
  unterzeile: 'Alles gehört dir, nur du kannst es lesen – und es läuft auch ohne Server und ohne Passwort. Ohne Tracking, ohne Profile.',
  ladenFuer: 'Für {system} laden',
  alleDownloads: 'Alle Downloads',
  merkmale: {
    alles: {
      titel: 'Alles an einem Ort',
      text: 'Verknüpfte Notizen, Kalender, Kontakte, Dateien, Fotos und Dokumente – dazu deine Nachrichten über openany, Matrix und dein eigenes E-Mail-Postfach, auf Wunsch mit PGP. In einer App statt in zehn.',
    },
    hubs: {
      titel: 'Gemeinsam in Hubs',
      text: 'Ein geschützter Raum für Familie, Verein, Team oder Kundenprojekt: Teilt Mappen, Kalender, Alben, Ordner und Akten, zeichnet zusammen auf dem Board und schreibt euch im Chat – über openany.de oder direkt vor Ort.',
    },
    sparsam: {
      titel: 'Kein Passwort, keine E-Mail-Adresse',
      text: 'Dein Konto legst du in der App an, und es hängt an deinen Geräten: Ein neues Gerät koppelst du mit 6 Ziffern an ein vorhandenes. Es werden weder E-Mail- noch IP-Adressen gespeichert. Mail- und Matrix-Zugänge richtest du auf dem Gerät ein; es spricht selbst mit deren Servern.',
    },
    beweglich: {
      titel: 'Deine Daten bleiben beweglich',
      text: 'Kalender als ICS, Kontakte als vCard, Notizen am Computer als Markdown-Ordner für Obsidian oder Zettlr. Dazu sichert eine verschlüsselte Datei alles auf einmal. Du kannst jederzeit gehen und nimmst alles mit.',
    },
    quellcode: {
      titel: 'Quellcode einsehbar',
      text: 'Der Code der App liegt offen bei GitHub, unter der Elastic License 2.0. Jede Version kommt mit Prüfsumme, damit du siehst, dass die Datei echt ist.',
      link: 'Zum Quellcode',
    },
    frei: {
      titel: 'Deine Daten sind kein Geschäftsmodell',
      text: 'Kein Tracking, keine Profile, kein Verkauf von Daten. openany funktioniert auch ohne Internet und ohne Konto; der Abgleich über openany.de ist ein Angebot, keine Pflicht. Mit Konto sind zum Start 100 MB Speicher dabei.',
    },
  },
  downloadsTitel: 'openany für dein Gerät',
  version: 'Version {version}',
  empfohlen: 'Für dein Gerät',
  keineListe: 'Die aktuelle Liste lässt sich gerade nicht laden.',
  dateien: {
    apk: 'APK laden',
    installer: 'Installer (.exe)',
    msi: 'MSI-Paket',
    dmg: 'Für Mac laden (.dmg)',
    appimage: 'AppImage',
    deb: 'Debian und Ubuntu (.deb)',
  },
  hinweise: {
    android: 'Direkt als Datei, nicht im Play Store. Beim ersten Mal fragt Android, ob du Apps aus dieser Quelle erlauben möchtest.',
    windows: 'Für Windows 10 und 11. Die App ist noch nicht signiert: Warnt Windows, wähle „Weitere Informationen“ und dann „Trotzdem ausführen“.',
    macos: 'Ab macOS 13.3, für Apple-Chip und Intel. Die App ist noch nicht von Apple beglaubigt: Erlaube sie beim ersten Start unter Systemeinstellungen, Datenschutz und Sicherheit, „Trotzdem öffnen“.',
    linux: 'AppImage für fast jede Verteilung, .deb für Debian und Ubuntu. 64 Bit.',
  },
  fuss: {
    melden: 'Melden und Kontakt',
    agb: 'Nutzungsbedingungen',
    datenschutz: 'Datenschutz',
    impressum: 'Impressum',
    github: 'Alle Versionen auf GitHub',
  },
  recht: {
    zurueck: 'Zur Startseite',
    deutscheFassung: 'Deutsche Fassung (maßgeblich)',
    nurDeutsch: 'Dieser Text gilt nur in der deutschen Fassung.',
    fehler: 'Der Text lässt sich gerade nicht laden. Versuch es später noch einmal.',
  },
  weg: {
    titel: 'So funktionieren Verschlüsselung und Zero Knowledge',
    text: 'Zero Knowledge heißt: Der Server bewahrt deine Inhalte auf, kann sie aber nicht lesen.',
    label: 'Der Weg einer Notiz',
    schreiben: 'Du schreibst auf dem Telefon.',
    verschluesseln: 'Verschlüsselt wird, bevor etwas das Gerät verlässt.',
    server: 'So liegt es auf dem Server.',
    schluessel: 'Den Schlüssel haben nur deine Geräte.',
    lesbar: 'Auf deinem Tablet ist alles wieder lesbar.',
    direkt: 'Ohne Internet geht es direkt übers WLAN, ebenso verschlüsselt.',
    ohneServer: 'Der Server erfährt davon nichts.',
    serverDa: 'Server',
    serverWeg: 'nicht erreichbar',
    wlan: 'im selben WLAN',
    internet: 'Internet',
    feld: 'Schreib selbst etwas',
    losschicken: 'Losschicken',
    anhalten: 'Anhalten',
    abspielen: 'Abspielen',
    hinweis: 'Verschlüsselt wird hier wirklich, in deinem Browser. Gesendet wird nichts.',
  },
  tausch: {
    titel: 'Vom Mac aufs Android-Telefon – und zurück',
    text: 'openany läuft auf Android, Windows, macOS und Linux. Im selben WLAN oder Hotspot gehen Fotos, Dateien, Notizen und Termine direkt von Gerät zu Gerät, ohne Kabel, ohne Cloud und ohne Konto. Unterwegs hält openany.de auf Wunsch Notizen, Termine und Kontakte auf dem gleichen Stand.',
    losschicken: 'Von diesem Gerät losschicken: {geraet}',
    foto: 'Das Foto ist gleich auf allen Geräten.',
    pdf: 'Das PDF auch.',
    notiz: 'Die Notiz schreibst du auf jedem Gerät weiter.',
    termin: 'Der Termin steht überall im Kalender.',
    fertig: 'Ein Stand, vier Systeme.',
    hinweis: 'Tippe auf ein Gerät und schick selbst etwas los. In der App muss openany dafür auf beiden Geräten laufen.',
  },
  // Beispielinhalte in den gezeichneten Geräten; kurz halten, die Felder sind schmal.
  // Das Wort in Backticks markiert die Suche im PDF.
  beispiel: {
    notiz: [
      'Karte einpacken',
      'Kocher prüfen',
      'Fähre um 9:40',
      'Ben hat das Zelt',
      'Kaffee kaufen',
      'Schlüssel bei Ben',
    ],
    koepfe: [
      'Zelten im Juli',
      'Verknüpfungen',
      'Juli 2027',
      'Board',
      'Sommergruppe',
      'Nachrichten',
      'Zelten',
      'Buchung.pdf',
    ],
    liste: [
      'Fähre buchen',
      'Zelt lüften',
      'Kocher prüfen',
      'Karte einpacken',
      'Ben anrufen',
      'Wetter ansehen',
    ],
    netz: [
      'Fähre',
      'Zelt',
      'Kocher',
      'Karte',
      'Ben',
      'Wetter',
    ],
    termine: [
      'Fähre',
      'Zelt',
      'Zelten',
      'Garten',
      'Arzt',
      'Post',
    ],
    board: [
      'Fähre 9:40',
      'Zelt',
      'Zelten',
      'Essen',
      'Wandern',
      'Rückweg',
    ],
    chat: [
      'Wer nimmt die Karte mit?',
      'Ich! Und den Kocher.',
      'Die Fähre geht um 9:40.',
      'Dann treffen wir uns um 9.',
      'Fotos sind im Album',
      'Das wird gut.',
    ],
    post: [
      { von: 'Anna', text: 'Bis Donnerstag!', weg: 'openany' },
      { von: 'Ben', text: 'Das Zelt ist trocken', weg: 'vor Ort' },
      { von: 'Campingplatz', text: 'Ihre Buchung', weg: 'E-Mail' },
      { von: 'Chor', text: 'Probe fällt aus', weg: 'Matrix' },
      { von: 'Carla', text: 'Foto von gestern', weg: 'openany' },
      { von: 'Verein', text: 'Einladung zum Fest', weg: 'E-Mail' },
    ],
    brief: [
      'Guten Tag,',
      'vielen Dank für Ihre Buchung.',
      'Ihr `Stellplatz` hat die Nummer 14',
      'und liegt direkt am See. Anreise',
      'ist ab 14 Uhr möglich.',
      'Mit freundlichen Grüßen',
    ],
  },
  rundgangKnopf: 'Rundgang ansehen',
  rundgangLabel: 'Rundgang',
  sprung: {
    notizen: 'Notizen',
    kalender: 'Kalender',
    hubs: 'Hubs',
    nachrichten: 'Nachrichten',
    mediathek: 'Speicher',
    dokumente: 'Dokumente',
    downloads: 'Downloads',
  },
  rundgang: {
    notizen: {
      titel: 'Schreiben und Gedanken verknüpfen',
      abschnitte: [
        {
          titel: 'Schreiben, ordnen, verknüpfen',
          absaetze: [
            'Notizen liegen in Mappen und werden in Markdown geschrieben – mit Überschriften, Listen und Aufgaben zum Abhaken.',
          ],
          punkte: [
            '`[[Wikilinks]]` verbinden Notizen miteinander',
            '`#Tags` sammeln, was zusammengehört',
            'Die Volltextsuche findet jedes Wort',
          ],
        },
        {
          titel: 'Sehen, wie alles zusammenhängt',
          absaetze: [
            'Die Ansicht „Verknüpfungen“ zeigt deine Notizen als Netz. Wähle eine Mappe oder einen Tag, und die passenden Notizen erscheinen.',
          ],
        },
      ],
    },
    kalender: {
      titel: 'Termine für dich und für alle, mit denen du planst',
      abschnitte: [
        {
          titel: 'Deine Woche im Blick',
          absaetze: [
            'Monat, Woche oder Tag: Termine mit Ort, Notizen und Wiederholung. Ein Tipp auf den Tag genügt.',
          ],
          punkte: [
            'Mehrere Kalender nebeneinander',
            '„Heute“ gleich auf der Startübersicht',
            'Verschlüsselt wie alles andere',
            'Wiederholungen wie „alle 2 Wochen dienstags, 5 Mal“',
            'Am Telefon: Monat zur Seite wischen, hochwischen zeigt die Termine des Tages',
          ],
        },
        {
          titel: 'Kalender in Hubs teilen',
          absaetze: [
            'Mit „ansehen“ sehen die Mitglieder deine Termine, mit „bearbeiten“ legen sie selbst welche an. Den Kalender selbst änderst nur du.',
          ],
        },
        {
          titel: 'Im Kalender und Adressbuch deines Geräts',
          absaetze: [
            'Auf Android erscheinen deine openany-Kalender und Kontakte in den Apps des Telefons – und was du dort änderst, kommt zurück. Am Computer bietet openany sie Kalender- und Adressbuch-Programmen an, nur auf diesem Rechner.',
          ],
          punkte: [
            'Erinnerungen an Termine auf dem Telefon',
            'Am Computer per CalDAV und CardDAV, zum Beispiel für Thunderbird',
          ],
        },
      ],
    },
    hubs: {
      titel: 'Gemeinsam statt nebeneinander',
      abschnitte: [
        {
          titel: 'Ein Ort für eure Gruppe',
          absaetze: [
            'Ein Hub gehört einem Verein, einer WG, einer Familie oder einem Projekt. Mitglieder lädst du über ihren openany-Namen ein, vor Ort auch ohne Konto: Beide Geräte zeigen 6 Ziffern, und ihr bestätigt sie. Name und Chat sind Ende-zu-Ende verschlüsselt.',
          ],
          punkte: [
            'Mappen, Kalender, Alben, Ordner und Akten teilen',
            'Je Freigabe: ansehen oder bearbeiten',
          ],
        },
        {
          titel: 'Ein Board für alle',
          absaetze: [
            'Jeder Hub hat ein gemeinsames Board. Alle Mitglieder zeichnen und schreiben darauf – über openany.de oder direkt vor Ort im selben Netz.',
          ],
          punkte: [
            'Formen, Pfeile, Text und Stift',
            'Geteilte Bilder, Notizen und Dateien als Karte einbinden',
            'Gleichzeitige Änderungen werden zusammengeführt',
          ],
        },
        {
          titel: 'Absprechen im Hub-Chat',
          absaetze: [
            'Jeder Hub hat seinen eigenen Chat. Mit `[[` verlinkst du Inhalte des Hubs direkt in einer Nachricht.',
          ],
          punkte: [
            'Ende-zu-Ende verschlüsselt',
            'Wichtige Nachrichten anheften',
            'Mitglieder auf Wunsch per Hinweis benachrichtigen',
          ],
        },
      ],
    },
    nachrichten: {
      titel: 'Alle Wege in einem Verlauf',
      abschnitte: [
        {
          titel: 'Direktnachrichten, verschlüsselt',
          absaetze: [
            'Nachrichten zwischen openany-Konten sind Ende-zu-Ende verschlüsselt, Anhänge eingeschlossen. Dazu kommen Matrix und E-Mail – alles in einer Liste.',
          ],
          punkte: [
            'Filter: ungelesen, mit Anhang, openany, vor Ort',
            'Vor Ort auch ganz ohne Server',
            'Nach Verlauf oder nach Kontakt',
          ],
        },
        {
          titel: 'Matrix: auch Menschen ohne openany erreichen',
          absaetze: [
            'Verbinde ein Konto bei matrix.org oder einem anderen Homeserver. Dein Gerät meldet sich selbst an, mit eigenen Schlüsseln.',
          ],
          punkte: [
            'openany.de liest nicht mit',
            'Der Verlauf bleibt auf dem Gerät',
            'Das Passwort wird nicht gespeichert',
          ],
        },
        {
          titel: 'E-Mail, auf Wunsch mit PGP',
          absaetze: [
            'Dein vorhandenes Postfach wird zum dritten Weg im Verlauf. Das Gerät spricht selbst mit dem Mailserver.',
            'Öffentliche OpenPGP-Schlüssel hängen am Kontakt: Sie kommen von selbst aus Mails und reisen mit vCard und CardDAV mit. Schreibst du verschlüsselt an eine neue Adresse, legt openany den Kontakt gleich an.',
          ],
        },
      ],
    },
    mediathek: {
      titel: 'Dateien, Bilder und Aufnahmen an einem Ort',
      abschnitte: [
        {
          titel: 'Ein Speicher, drei Bereiche',
          absaetze: [
            'Dateien, Medien und Dokumente stehen in einer Übersicht untereinander. Eine Suche findet alles auf einmal, auch Wörter in PDFs.',
          ],
          punkte: [
            'Neue Ordner, Alben und Akten legst du direkt in der Übersicht an, neben „Hinzufügen“',
            'Liegen in einem Ordner nur Fotos, schlägt die App vor, ihn als Album zu den Medien zu verschieben – nur wenn du zustimmst',
            'Was nur auf einem Gerät liegen soll, entscheidest du je Ordner',
          ],
        },
        {
          titel: 'Fotos, Videos und Ton in Alben',
          absaetze: [
            'Alben mit Unteralben, direkt aus der App gefüllt – mit Kamera, Video oder Mikrofon. Alben teilst du in Hubs.',
          ],
          punkte: [
            'Vorschaubilder entstehen auf dem Gerät',
            'Standortdaten bleiben auf Wunsch erhalten',
            'Verschlüsselt gespeichert',
          ],
        },
        {
          titel: 'Viele Dateien auf einmal',
          absaetze: [
            'Übernimm alle Fotos und Videos deines Telefons auf einmal – als Kopie oder ohne: Dann bleiben sie auf dem Telefon und gehen verschlüsselt zu openany.de.',
          ],
          punkte: [
            'Neue Fotos auf Wunsch automatisch',
            'Aus anderen Apps an openany teilen',
            'Am Computer Dateien und Ordner ins Fenster ziehen oder einen Ordner abgleichen',
          ],
        },
      ],
    },
    dokumente: {
      titel: 'Papierkram, der sich durchsuchen lässt',
      abschnitte: [
        {
          titel: 'Papierkram in Akten',
          absaetze: [
            'Briefe, Verträge und Unterlagen liegen in Akten. PDFs öffnen direkt in openany: blättern, suchen, Formulare ausfüllen, markieren und kommentieren.',
          ],
          punkte: [
            'Suche auch im Text von PDFs und Office-Dateien',
            'Akten in Hubs teilen',
          ],
        },
        {
          pille: 'Texterkennung',
          titel: 'Vom Foto zum durchsuchbaren PDF',
          absaetze: [
            'Fotografiere einen Brief ab und lege ihn in eine Akte. Daraus wird ein PDF mit unsichtbarer Textebene: durchsuchen, markieren, kopieren.',
            'Die Erkennung läuft auf deinem Gerät. Das Bild geht nirgendwohin.',
          ],
        },
        {
          pille: 'PDF',
          titel: 'Jede Notiz als PDF',
          absaetze: [
            'Ein Tipp macht aus einer Notiz ein PDF und legt es in deine Dokumente. Vier Fassungen stehen zur Wahl:',
          ],
          punkte: [
            'Standard, mit Titel, Stand und Quellen',
            'Clean, nur der Text',
            'Brief nach DIN 5008',
            'Druckfassung mit Titelblatt',
          ],
        },
      ],
    },
  },
  versprechen: {
    titel: 'Nur du kannst es lesen.',
    text: 'Alles wird auf deinem Gerät verschlüsselt, bevor es den Server erreicht. Gehostet in Deutschland, ohne Tracking und ohne Datenhandel.',
    schritte: [
      { titel: 'Was du siehst', text: 'Deine Notiz, wie du sie geschrieben hast.' },
      { titel: 'Was dein Gerät daraus macht', text: 'Es verschlüsselt die ganze Notiz, auch die Überschrift. Den Schlüssel haben nur deine Geräte.' },
      { titel: 'Was auf openany.de ankommt', text: 'Zeichen ohne Sinn. Lesen kann sie dort niemand.' },
    ],
  },
  fragen: {
    titel: 'Gut zu wissen',
    liste: [
      {
        frage: 'Was passiert, wenn ich mein Gerät verliere?',
        antwort: 'Hast du ein zweites Gerät, ziehst du das verlorene dort zurück, und der Schlüssel wechselt. Hast du nur eins, ist die Sicherungsdatei der einzige Weg zurück: Weil es kein Passwort gibt, kann auch openany dein Konto nicht wiederherstellen. Die App bietet dir die Sicherung gleich beim Anlegen an.',
      },
      {
        frage: 'Brauche ich openany.de?',
        antwort: 'Nein. Ohne Konto bleibt alles auf deinem Gerät, und deine Geräte gleichen sich im selben WLAN direkt ab. Mit Konto kommen der Abgleich von unterwegs und Hubs mit Menschen an anderen Orten dazu.',
      },
      {
        frage: 'Was sieht openany.de von mir?',
        antwort: 'Verschlüsselte Inhalte, die nur deine Geräte lesen können, und wie viel Speicher sie belegen. Keine E-Mail-Adresse, keine IP-Adresse, keine Zugangsdaten zu deinem Postfach oder Matrix-Konto.',
      },
      {
        frage: 'Ist openany Open Source?',
        antwort: 'Der Quellcode ist einsehbar, aber unter der Elastic License 2.0. Die Lizenz erlaubt Lesen, Prüfen und Verändern, aber nicht, openany als eigenen Dienst anzubieten. Nach der strengen Definition ist das darum nicht Open Source.',
      },
    ],
  },
  ios: {
    titel: 'iPhone und iPad',
    pille: 'In Arbeit',
    text: 'Die iOS-App ist in Arbeit. Sobald sie fertig ist, findest du sie hier.',
  },
  alleVersionen: {
    titel: 'Alle Versionen',
    text: 'Ältere Versionen und alle Dateien liegen bei GitHub.',
    knopf: 'Zu GitHub',
  },
};
