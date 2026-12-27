// Startseite openany.de (frontend/start.html).
// Achtung vue-i18n: kein rohes @, | oder { in den Texten (außer Platzhaltern).
export default {
  seitentitel: 'openany – private, encrypted, on your device first',
  kopf: 'Your notes, appointments and files. Yours alone.',
  unterzeile: 'It all belongs to you, only you can read it – and it works even without a server and without a password. No tracking, no profiles.',
  ladenFuer: 'Download for {system}',
  alleDownloads: 'All downloads',
  merkmale: {
    alles: {
      titel: 'Everything in one place',
      text: 'Linked notes, calendar, contacts, files, photos and documents – plus your messages via openany, Matrix and your own email account, with PGP if you want. In one app instead of ten.',
    },
    hubs: {
      titel: 'Together in hubs',
      text: 'A protected space for a family, club, team or client project: share note folders, calendars, albums, folders and records, draw together on the board and chat – via openany.de or right where you are.',
    },
    sparsam: {
      titel: 'No password, no email address',
      text: 'You create your account in the app, and it is tied to your devices: you link a new device to one you already have with 6 digits. Neither email nor IP addresses are stored. You set up mail and Matrix accounts on the device; it talks to their servers itself.',
    },
    beweglich: {
      titel: 'Your data stays portable',
      text: 'Calendars as ICS, contacts as vCard, notes on the computer as a Markdown folder for Obsidian or Zettlr. On top, one encrypted file backs up everything at once. You can leave at any time and take everything with you.',
    },
    quellcode: {
      titel: 'Source code you can read',
      text: 'The app’s code is published on GitHub under the Elastic License 2.0. Every version comes with a checksum, so you can see the file is genuine.',
      link: 'View the source code',
    },
    frei: {
      titel: 'Your data is not a business model',
      text: 'No tracking, no profiles, no selling of data. openany also works without internet and without an account; syncing via openany.de is an offer, not a requirement. An account comes with 100 MB of storage to start.',
    },
  },
  downloadsTitel: 'openany for your device',
  version: 'Version {version}',
  empfohlen: 'For your device',
  keineListe: 'The current list cannot be loaded right now.',
  dateien: {
    apk: 'Download APK',
    installer: 'Installer (.exe)',
    msi: 'MSI package',
    dmg: 'Download for Mac (.dmg)',
    appimage: 'AppImage',
    deb: 'Debian and Ubuntu (.deb)',
  },
  hinweise: {
    android: 'Directly as a file, not from the Play Store. The first time, Android asks whether you want to allow apps from this source.',
    windows: 'For Windows 10 and 11. The app is not signed yet: if Windows warns you, choose “More info” and then “Run anyway”.',
    macos: 'macOS 13.3 or later, for Apple silicon and Intel. The app is not notarised by Apple yet: on first launch, allow it under System Settings, Privacy and Security, “Open Anyway”.',
    linux: 'AppImage for almost any distribution, .deb for Debian and Ubuntu. 64-bit.',
  },
  fuss: {
    melden: 'Report and contact',
    agb: 'Terms of use',
    datenschutz: 'Privacy',
    impressum: 'Legal notice',
    github: 'All versions on GitHub',
  },
  recht: {
    zurueck: 'Back to the start page',
    deutscheFassung: 'German version (binding)',
    nurDeutsch: 'This text is only valid in its German version.',
    fehler: 'The text cannot be loaded right now. Please try again later.',
  },
  weg: {
    titel: 'How encryption and zero knowledge work',
    text: 'Zero knowledge means: the server stores your content but cannot read it.',
    label: 'The path of a note',
    schreiben: 'You write on your phone.',
    verschluesseln: 'It is encrypted before anything leaves the device.',
    server: 'This is how it sits on the server.',
    schluessel: 'Only your devices have the key.',
    lesbar: 'On your tablet, everything is readable again.',
    direkt: 'Without internet it goes straight over Wi-Fi, encrypted just the same.',
    ohneServer: 'The server learns nothing about it.',
    serverDa: 'Server',
    serverWeg: 'not reachable',
    wlan: 'on the same Wi-Fi',
    internet: 'Internet',
    feld: 'Write something yourself',
    losschicken: 'Send',
    anhalten: 'Pause',
    abspielen: 'Play',
    hinweis: 'The encryption here is real, in your browser. Nothing is sent.',
  },
  tausch: {
    titel: 'From your Mac to your Android phone – and back',
    text: 'openany runs on Android, Windows, macOS and Linux. On the same Wi-Fi or hotspot, photos, files, notes and events go straight from device to device, with no cable, no cloud and no account. When you are out and about, openany.de can keep notes, events and contacts up to date if you want.',
    losschicken: 'Send from this device: {geraet}',
    foto: 'The photo is on every device in no time.',
    pdf: 'So is the PDF.',
    notiz: 'Pick up the note on any device.',
    termin: 'The event is in every calendar.',
    fertig: 'Four systems, all up to date.',
    hinweis: 'Tap a device to send something yourself. In the app, openany has to be running on both devices.',
  },
  // Beispielinhalte in den gezeichneten Geräten; kurz halten, die Felder sind schmal.
  // Das Wort in Backticks markiert die Suche im PDF.
  beispiel: {
    notiz: [
      'Pack the map',
      'Check the stove',
      'Ferry at 9:40',
      'Ben has the tent',
      'Buy coffee',
      'Ben has the key',
    ],
    koepfe: [
      'Camping in July',
      'Links',
      'July 2027',
      'Board',
      'Summer group',
      'Messages',
      'Camping',
      'Booking.pdf',
    ],
    liste: [
      'Book the ferry',
      'Air the tent',
      'Check the stove',
      'Pack the map',
      'Call Ben',
      'Check the weather',
    ],
    netz: [
      'Ferry',
      'Tent',
      'Stove',
      'Map',
      'Ben',
      'Weather',
    ],
    termine: [
      'Ferry',
      'Tent',
      'Camping',
      'Garden',
      'Vet',
      'Post',
    ],
    board: [
      'Ferry 9:40',
      'Tent',
      'Camping',
      'Food',
      'Hiking',
      'Way back',
    ],
    chat: [
      'Who is bringing the map?',
      'Me! And the stove.',
      'The ferry leaves at 9:40.',
      'Then let’s meet at 9.',
      'Photos are in the album',
      'This will be good.',
    ],
    post: [
      { von: 'Anna', text: 'See you Thursday!', weg: 'openany' },
      { von: 'Ben', text: 'The tent is dry', weg: 'nearby' },
      { von: 'Campsite', text: 'Your booking', weg: 'Email' },
      { von: 'Choir', text: 'Rehearsal is off', weg: 'Matrix' },
      { von: 'Carla', text: 'Photo from yesterday', weg: 'openany' },
      { von: 'Club', text: 'Party invitation', weg: 'Email' },
    ],
    brief: [
      'Hello,',
      'thank you for your booking.',
      'Your `pitch` is number 14',
      'and right by the lake. You can',
      'arrive from 2 pm.',
      'Kind regards',
    ],
  },
  rundgangKnopf: 'Take the tour',
  rundgangLabel: 'Tour',
  sprung: {
    notizen: 'Notes',
    kalender: 'Calendar',
    hubs: 'Hubs',
    nachrichten: 'Messages',
    mediathek: 'Storage',
    dokumente: 'Documents',
    downloads: 'Downloads',
  },
  rundgang: {
    notizen: {
      titel: 'Write and connect your thoughts',
      abschnitte: [
        {
          titel: 'Write, organise, connect',
          absaetze: [
            'Notes live in folders and are written in Markdown – with headings, lists and tasks to tick off.',
          ],
          punkte: [
            '`[[Wikilinks]]` connect notes to each other',
            '`#Tags` gather what belongs together',
            'Full-text search finds every word',
          ],
        },
        {
          titel: 'See how everything connects',
          absaetze: [
            'The “Links” view shows your notes as a network. Pick a folder or a tag, and the matching notes appear.',
          ],
        },
      ],
    },
    kalender: {
      titel: 'Events for you and everyone you plan with',
      abschnitte: [
        {
          titel: 'Your week at a glance',
          absaetze: [
            'Month, week or day: events with location, notes and repetition. One tap on the day is enough.',
          ],
          punkte: [
            'Several calendars side by side',
            '“Today” right on the home screen',
            'Encrypted like everything else',
            'Repeats such as “every 2 weeks on Tuesday, 5 times”',
            'On the phone: swipe sideways to change the month, swipe up to see the day’s events',
          ],
        },
        {
          titel: 'Share calendars in hubs',
          absaetze: [
            'With “view”, members see your events; with “edit”, they add their own. Only you change the calendar itself.',
          ],
        },
        {
          titel: 'In your device’s calendar and contacts',
          absaetze: [
            'On Android, your openany calendars and contacts appear in the phone’s apps – and what you change there comes back. On a computer, openany offers them to calendar and contacts programs, only on that computer.',
          ],
          punkte: [
            'Event reminders on your phone',
            'On a computer via CalDAV and CardDAV, for example for Thunderbird',
          ],
        },
      ],
    },
    hubs: {
      titel: 'Together, not side by side',
      abschnitte: [
        {
          titel: 'A place for your group',
          absaetze: [
            'A hub belongs to a club, a shared flat, a family or a project. You invite members by their openany name – nearby even without an account: both devices show 6 digits, and you confirm them. Name and chat are end-to-end encrypted.',
          ],
          punkte: [
            'Share folders, calendars, albums and records',
            'Per share: view or edit',
          ],
        },
        {
          titel: 'One board for everyone',
          absaetze: [
            'Every hub has a shared board. All members draw and write on it – via openany.de or directly nearby on the same network.',
          ],
          punkte: [
            'Shapes, arrows, text and pen',
            'Embed shared pictures, notes and files as cards',
            'Simultaneous changes are merged',
          ],
        },
        {
          titel: 'Coordinate in the hub chat',
          absaetze: [
            'Every hub has its own chat. Type `[[` to link the hub’s content right in a message.',
          ],
          punkte: [
            'End-to-end encrypted',
            'Pin important messages',
            'Notify members if you like',
          ],
        },
      ],
    },
    nachrichten: {
      titel: 'Every channel in one conversation list',
      abschnitte: [
        {
          titel: 'Direct messages, encrypted',
          absaetze: [
            'Messages between openany accounts are end-to-end encrypted, attachments included. Matrix and email join them – all in one list.',
          ],
          punkte: [
            'Filters: unread, with attachment, openany, nearby',
            'Nearby works without any server',
            'By conversation or by contact',
          ],
        },
        {
          titel: 'Matrix: reach people without openany',
          absaetze: [
            'Connect an account on matrix.org or another homeserver. Your device signs in by itself, with its own keys.',
          ],
          punkte: [
            'openany.de cannot read along',
            'The history stays on the device',
            'The password is not stored',
          ],
        },
        {
          titel: 'Email, with PGP if you want',
          absaetze: [
            'Your existing mailbox becomes the third channel in the list. The device talks to the mail server itself.',
            'Public OpenPGP keys belong to the contact: they arrive with emails by themselves and travel along with vCard and CardDAV. When you write encrypted to a new address, openany creates the contact right away.',
          ],
        },
      ],
    },
    mediathek: {
      titel: 'Files, pictures and recordings in one place',
      abschnitte: [
        {
          titel: 'One storage, three areas',
          absaetze: [
            'Files, media and documents appear one below the other in a single overview. One search finds everything at once, even words inside PDFs.',
          ],
          punkte: [
            'Create new folders, albums and records right in the overview, next to “Add”',
            'If a folder contains only photos, the app suggests moving it to Media as an album – only if you agree',
            'You decide per folder what is kept on just one device',
          ],
        },
        {
          titel: 'Photos, videos and audio in albums',
          absaetze: [
            'Albums with sub-albums, filled right from the app – with camera, video or microphone. Share albums in hubs.',
          ],
          punkte: [
            'Thumbnails are made on your device',
            'Location data kept if you want',
            'Stored encrypted',
          ],
        },
        {
          titel: 'Many files at once',
          absaetze: [
            'Add all photos and videos from your phone at once – as a copy or without one: then they stay on the phone and go to openany.de encrypted.',
          ],
          punkte: [
            'New photos automatically, if you like',
            'Share from other apps to openany',
            'On a computer, drag files and folders onto the window or keep a folder in sync',
          ],
        },
      ],
    },
    dokumente: {
      titel: 'Paperwork you can search',
      abschnitte: [
        {
          titel: 'Paperwork in records',
          absaetze: [
            'Letters, contracts and documents live in records. PDFs open right in openany: page through, search, fill in forms, highlight and comment.',
          ],
          punkte: [
            'Search inside PDFs and office files',
            'Share records in hubs',
          ],
        },
        {
          pille: 'Text recognition',
          titel: 'From photo to searchable PDF',
          absaetze: [
            'Take a photo of a letter and put it in a record. It becomes a PDF with an invisible text layer: search, highlight, copy.',
            'Recognition runs on your device. The image goes nowhere.',
          ],
        },
        {
          pille: 'PDF',
          titel: 'Every note as a PDF',
          absaetze: [
            'One tap turns a note into a PDF and puts it in your documents. Choose from four versions:',
          ],
          punkte: [
            'Standard, with title, date and sources',
            'Clean, just the text',
            'Letter, DIN 5008 layout',
            'Print version with a title page',
          ],
        },
      ],
    },
  },
  versprechen: {
    titel: 'Only you can read it.',
    text: 'Everything is encrypted on your device before it reaches the server. Hosted in Germany, without tracking and without data trading.',
    schritte: [
      { titel: 'What you see', text: 'Your note, just as you wrote it.' },
      { titel: 'What your device turns it into', text: 'It encrypts the whole note, including the title. Only your devices have the key.' },
      { titel: 'What reaches openany.de', text: 'Characters without meaning. No one there can read them.' },
    ],
  },
  fragen: {
    titel: 'Good to know',
    liste: [
      {
        frage: 'What happens if I lose my device?',
        antwort: 'If you have a second device, you revoke the lost one there, and the key changes. If you only have one, the backup file is the only way back: since there is no password, not even openany can restore your account. The app offers you the backup right when you create the account.',
      },
      {
        frage: 'Do I need openany.de?',
        antwort: 'No. Without an account everything stays on your device, and your devices sync directly on the same Wi-Fi. With an account you also get syncing on the go and hubs with people in other places.',
      },
      {
        frage: 'What does openany.de see of me?',
        antwort: 'Encrypted content that only your devices can read, and how much storage it takes up. No email address, no IP address, no login details for your mailbox or Matrix account.',
      },
      {
        frage: 'Is openany open source?',
        antwort: 'The source code is public, but under the Elastic License 2.0. The licence allows reading, checking and changing it, but not offering openany as a service of your own. By the strict definition, it is therefore not open source.',
      },
    ],
  },
  ios: {
    titel: 'iPhone and iPad',
    pille: 'In the works',
    text: 'The iOS app is in the works. As soon as it is ready, you will find it here.',
  },
  alleVersionen: {
    titel: 'All versions',
    text: 'Older versions and all files are on GitHub.',
    knopf: 'Go to GitHub',
  },
};
