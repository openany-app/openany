// Startseite openany.de (frontend/start.html).
// Achtung vue-i18n: kein rohes @, | oder { in den Texten (außer Platzhaltern).
export default {
  seitentitel: 'openany – prywatnie, szyfrowane, najpierw na twoim urządzeniu',
  kopf: 'Twoje notatki, terminy i pliki. Tylko u ciebie.',
  unterzeile: 'Wszystko należy do ciebie, tylko ty możesz to przeczytać – i działa nawet bez serwera i bez hasła. Bez śledzenia, bez profili.',
  ladenFuer: 'Pobierz na {system}',
  alleDownloads: 'Wszystkie pliki',
  merkmale: {
    alles: {
      titel: 'Wszystko w jednym miejscu',
      text: 'Połączone notatki, kalendarz, kontakty, pliki, zdjęcia i dokumenty – do tego wiadomości przez openany, Matrix i twoją własną skrzynkę pocztową, w razie potrzeby z PGP. W jednej aplikacji zamiast dziesięciu.',
    },
    hubs: {
      titel: 'Razem w hubach',
      text: 'Chroniona przestrzeń dla rodziny, stowarzyszenia, zespołu albo projektu dla klienta: udostępniajcie teczki, kalendarze, albumy, foldery i akta, rysujcie razem na tablicy i piszcie na czacie – przez openany.de albo bezpośrednio na miejscu.',
    },
    sparsam: {
      titel: 'Bez hasła, bez adresu e-mail',
      text: 'Konto zakładasz w aplikacji i jest ono związane z twoimi urządzeniami: nowe urządzenie wiążesz 6 cyframi z tym, które już masz. Nie są przechowywane ani adresy e-mail, ani adresy IP. Konta pocztowe i Matrix konfigurujesz na urządzeniu; ono samo łączy się z ich serwerami.',
    },
    beweglich: {
      titel: 'Twoje dane możesz zabrać',
      text: 'Kalendarze jako ICS, kontakty jako vCard, notatki na komputerze jako folder Markdown dla Obsidian albo Zettlr. Do tego zaszyfrowany plik zabezpiecza wszystko naraz. Możesz odejść w każdej chwili i zabrać wszystko ze sobą.',
    },
    quellcode: {
      titel: 'Kod źródłowy do wglądu',
      text: 'Kod aplikacji jest dostępny na GitHubie na licencji Elastic License 2.0. Każda wersja ma sumę kontrolną, żebyś widział, że plik jest prawdziwy.',
      link: 'Zobacz kod źródłowy',
    },
    frei: {
      titel: 'Twoje dane to nie model biznesowy',
      text: 'Bez śledzenia, bez profili, bez sprzedaży danych. openany działa też bez internetu i bez konta; synchronizacja przez openany.de to propozycja, nie obowiązek. Konto ma na start 100 MB miejsca.',
    },
  },
  downloadsTitel: 'openany na twoje urządzenie',
  version: 'Wersja {version}',
  empfohlen: 'Na twoje urządzenie',
  keineListe: 'Nie można teraz wczytać aktualnej listy.',
  dateien: {
    apk: 'Pobierz APK',
    installer: 'Instalator (.exe)',
    msi: 'Pakiet MSI',
    dmg: 'Pobierz na Maca (.dmg)',
    appimage: 'AppImage',
    deb: 'Debian i Ubuntu (.deb)',
  },
  hinweise: {
    android: 'Bezpośrednio jako plik, nie ze Sklepu Play. Za pierwszym razem Android zapyta, czy zezwolić na aplikacje z tego źródła.',
    windows: 'Dla Windows 10 i 11. Aplikacja nie jest jeszcze podpisana: jeśli Windows ostrzega, wybierz „Więcej informacji”, a potem „Uruchom mimo to”.',
    macos: 'Od macOS 13.3, dla procesorów Apple i Intel. Aplikacja nie jest jeszcze poświadczona przez Apple: przy pierwszym uruchomieniu zezwól na nią w Ustawieniach systemowych, Prywatność i ochrona, „Otwórz mimo to”.',
    linux: 'AppImage dla prawie każdej dystrybucji, .deb dla Debiana i Ubuntu. 64 bity.',
  },
  fuss: {
    melden: 'Zgłoszenia i kontakt',
    agb: 'Warunki korzystania',
    datenschutz: 'Prywatność',
    impressum: 'Nota prawna',
    github: 'Wszystkie wersje w serwisie GitHub',
  },
  recht: {
    zurueck: 'Do strony głównej',
    deutscheFassung: 'Wersja niemiecka (wiążąca)',
    nurDeutsch: 'Ten tekst obowiązuje tylko w wersji niemieckiej.',
    fehler: 'Nie można teraz wczytać tekstu. Spróbuj później.',
  },
  weg: {
    titel: 'Tak działają szyfrowanie i zero knowledge',
    text: 'Zero knowledge oznacza: serwer przechowuje twoje treści, ale nie może ich odczytać.',
    label: 'Droga notatki',
    schreiben: 'Piszesz na telefonie.',
    verschluesseln: 'Szyfrowanie następuje, zanim cokolwiek opuści urządzenie.',
    server: 'Tak to wygląda na serwerze.',
    schluessel: 'Klucz mają tylko twoje urządzenia.',
    lesbar: 'Na twoim tablecie wszystko znów można przeczytać.',
    direkt: 'Bez internetu idzie prosto przez Wi-Fi, tak samo zaszyfrowane.',
    ohneServer: 'Serwer nic o tym nie wie.',
    serverDa: 'Serwer',
    serverWeg: 'nieosiągalny',
    wlan: 'w tej samej sieci Wi-Fi',
    internet: 'Internet',
    feld: 'Napisz coś',
    losschicken: 'Wyślij',
    anhalten: 'Zatrzymaj',
    abspielen: 'Odtwórz',
    hinweis: 'Szyfrowanie dzieje się tu naprawdę, w twojej przeglądarce. Nic nie jest wysyłane.',
  },
  tausch: {
    titel: 'Z Maca na telefon z Androidem – i z powrotem',
    text: 'openany działa na Androidzie, Windows, macOS i Linuksie. W tej samej sieci Wi-Fi lub hotspocie zdjęcia, pliki, notatki i terminy przechodzą bezpośrednio z urządzenia na urządzenie, bez kabla, bez chmury i bez konta. Poza domem openany.de na życzenie dba o aktualność notatek, terminów i kontaktów.',
    losschicken: 'Wyślij z tego urządzenia: {geraet}',
    foto: 'Zdjęcie szybko trafia na wszystkie urządzenia.',
    pdf: 'PDF też.',
    notiz: 'Notatkę piszesz dalej na dowolnym urządzeniu.',
    termin: 'Termin jest w każdym kalendarzu.',
    fertig: 'Cztery systemy, wszystko aktualne.',
    hinweis: 'Dotknij urządzenia i wyślij coś. W aplikacji openany musi działać na obu urządzeniach.',
  },
  // Beispielinhalte in den gezeichneten Geräten; kurz halten, die Felder sind schmal.
  // Das Wort in Backticks markiert die Suche im PDF.
  beispiel: {
    notiz: [
      'Spakować mapę',
      'Sprawdzić palnik',
      'Prom o 9:40',
      'Ben ma namiot',
      'Kupić kawę',
      'Ben ma klucz',
    ],
    koepfe: [
      'Biwak w lipcu',
      'Powiązania',
      'Lipiec 2027',
      'Board',
      'Letnia grupa',
      'Wiadomości',
      'Biwak',
      'Rezerwacja.pdf',
    ],
    liste: [
      'Zarezerwować prom',
      'Wywietrzyć namiot',
      'Sprawdzić palnik',
      'Spakować mapę',
      'Zadzwonić do Bena',
      'Sprawdzić pogodę',
    ],
    netz: [
      'Prom',
      'Namiot',
      'Palnik',
      'Mapa',
      'Ben',
      'Pogoda',
    ],
    termine: [
      'Prom',
      'Obóz',
      'Biwak',
      'Ogród',
      'Kino',
      'Targ',
    ],
    board: [
      'Prom 9:40',
      'Namiot',
      'Biwak',
      'Jedzenie',
      'Wędrówka',
      'Powrót',
    ],
    chat: [
      'Kto bierze mapę?',
      'Ja! I palnik.',
      'Prom odpływa o 9:40.',
      'To spotkajmy się o 9.',
      'Zdjęcia są w albumie',
      'Będzie dobrze.',
    ],
    post: [
      { von: 'Anna', text: 'Do czwartku!', weg: 'openany' },
      { von: 'Ben', text: 'Namiot jest suchy', weg: 'w pobliżu' },
      { von: 'Kemping', text: 'Państwa rezerwacja', weg: 'E-mail' },
      { von: 'Chór', text: 'Próba odwołana', weg: 'Matrix' },
      { von: 'Carla', text: 'Zdjęcie z wczoraj', weg: 'openany' },
      { von: 'Klub', text: 'Zaproszenie na festyn', weg: 'E-mail' },
    ],
    brief: [
      'Dzień dobry,',
      'dziękujemy za rezerwację.',
      'Państwa `miejsce` ma numer 14',
      'i leży nad samym jeziorem.',
      'Przyjazd możliwy od godz. 14.',
      'Z poważaniem',
    ],
  },
  rundgangKnopf: 'Zobacz przewodnik',
  rundgangLabel: 'Przewodnik',
  sprung: {
    notizen: 'Notatki',
    kalender: 'Kalendarz',
    hubs: 'Huby',
    nachrichten: 'Wiadomości',
    mediathek: 'Pamięć',
    dokumente: 'Dokumenty',
    downloads: 'Pobieranie',
  },
  rundgang: {
    notizen: {
      titel: 'Pisz i łącz swoje myśli',
      abschnitte: [
        {
          titel: 'Pisz, porządkuj, łącz',
          absaetze: [
            'Notatki leżą w teczkach i są pisane w Markdownie – z nagłówkami, listami i zadaniami do odhaczenia.',
          ],
          punkte: [
            '`[[Wikilinki]]` łączą notatki ze sobą',
            '`#Tagi` zbierają to, co do siebie pasuje',
            'Wyszukiwanie pełnotekstowe znajdzie każde słowo',
          ],
        },
        {
          titel: 'Zobacz, jak wszystko się łączy',
          absaetze: [
            'Widok „Powiązania” pokazuje twoje notatki jako sieć. Wybierz teczkę albo tag, a pojawią się pasujące notatki.',
          ],
        },
      ],
    },
    kalender: {
      titel: 'Terminy dla ciebie i dla wszystkich, z którymi planujesz',
      abschnitte: [
        {
          titel: 'Twój tydzień w pigułce',
          absaetze: [
            'Miesiąc, tydzień lub dzień: terminy z miejscem, notatkami i powtarzaniem. Wystarczy dotknąć dnia.',
          ],
          punkte: [
            'Kilka kalendarzy obok siebie',
            '„Dzisiaj” od razu na ekranie startowym',
            'Zaszyfrowane jak wszystko inne',
            'Powtórzenia, np. „co 2 tygodnie we wtorek, 5 razy”',
            'Na telefonie: przesuń w bok, aby zmienić miesiąc; przesuń w górę, aby zobaczyć wydarzenia dnia',
          ],
        },
        {
          titel: 'Udostępniaj kalendarze w hubach',
          absaetze: [
            'Z prawem „podgląd” członkowie widzą twoje terminy, z prawem „edycja” sami je dodają. Sam kalendarz zmieniasz tylko ty.',
          ],
        },
        {
          titel: 'W kalendarzu i kontaktach urządzenia',
          absaetze: [
            'Na Androidzie twoje kalendarze i kontakty z openany pojawiają się w aplikacjach telefonu – a to, co tam zmienisz, wraca. Na komputerze openany udostępnia je programom do kalendarza i kontaktów, tylko na tym komputerze.',
          ],
          punkte: [
            'Przypomnienia o wydarzeniach w telefonie',
            'Na komputerze przez CalDAV i CardDAV, np. dla Thunderbirda',
          ],
        },
      ],
    },
    hubs: {
      titel: 'Razem, a nie obok siebie',
      abschnitte: [
        {
          titel: 'Miejsce dla twojej grupy',
          absaetze: [
            'Hub należy do stowarzyszenia, wspólnego mieszkania, rodziny albo projektu. Członków zapraszasz po ich nazwie w openany – na miejscu nawet bez konta: oba urządzenia pokazują 6 cyfr, a wy je potwierdzacie. Nazwa i czat są szyfrowane end-to-end.',
          ],
          punkte: [
            'Udostępniaj teczki, kalendarze, albumy i akta',
            'Przy każdym udostępnieniu: podgląd lub edycja',
          ],
        },
        {
          titel: 'Jeden board dla wszystkich',
          absaetze: [
            'Każdy hub ma wspólny board. Wszyscy członkowie rysują i piszą na nim – przez openany.de albo bezpośrednio w pobliżu, w tej samej sieci.',
          ],
          punkte: [
            'Kształty, strzałki, tekst i pióro',
            'Udostępnione obrazy, notatki i pliki jako karty',
            'Równoczesne zmiany są scalane',
          ],
        },
        {
          titel: 'Ustalenia na czacie hubu',
          absaetze: [
            'Każdy hub ma własny czat. Wpisując `[[`, wstawiasz link do zawartości hubu prosto w wiadomość.',
          ],
          punkte: [
            'Szyfrowany end-to-end',
            'Przypinanie ważnych wiadomości',
            'Powiadamianie członków na życzenie',
          ],
        },
      ],
    },
    nachrichten: {
      titel: 'Wszystkie kanały na jednej liście',
      abschnitte: [
        {
          titel: 'Wiadomości bezpośrednie, szyfrowane',
          absaetze: [
            'Wiadomości między kontami openany są szyfrowane end-to-end, razem z załącznikami. Dochodzą do tego Matrix i e-mail – wszystko na jednej liście.',
          ],
          punkte: [
            'Filtry: nieprzeczytane, z załącznikiem, openany, w pobliżu',
            'W pobliżu działa nawet bez serwera',
            'Według rozmowy lub kontaktu',
          ],
        },
        {
          titel: 'Matrix: dotrzyj też do osób bez openany',
          absaetze: [
            'Połącz konto na matrix.org lub innym serwerze. Twoje urządzenie loguje się samo, z własnymi kluczami.',
          ],
          punkte: [
            'openany.de niczego nie czyta',
            'Historia zostaje na urządzeniu',
            'Hasło nie jest zapisywane',
          ],
        },
        {
          titel: 'E-mail, na życzenie z PGP',
          absaetze: [
            'Twoja dotychczasowa skrzynka staje się trzecim kanałem na liście. Urządzenie samo łączy się z serwerem poczty.',
            'Publiczne klucze OpenPGP są przypisane do kontaktu: przychodzą same z e-mailami i przenoszą się z vCard i CardDAV. Gdy piszesz zaszyfrowaną wiadomość na nowy adres, openany od razu zakłada kontakt.',
          ],
        },
      ],
    },
    mediathek: {
      titel: 'Pliki, obrazy i nagrania w jednym miejscu',
      abschnitte: [
        {
          titel: 'Jedna pamięć, trzy obszary',
          absaetze: [
            'Pliki, multimedia i dokumenty widać jeden pod drugim w jednym przeglądzie. Jedno wyszukiwanie znajduje wszystko naraz, nawet słowa w plikach PDF.',
          ],
          punkte: [
            'Nowe foldery, albumy i akta tworzysz od razu w przeglądzie, obok „Dodaj”',
            'Jeśli w folderze są same zdjęcia, aplikacja proponuje przeniesienie go do Multimediów jako album – tylko jeśli się zgodzisz',
            'Dla każdego folderu decydujesz, co zostaje tylko na jednym urządzeniu',
          ],
        },
        {
          titel: 'Zdjęcia, filmy i dźwięk w albumach',
          absaetze: [
            'Albumy z podalbumami, uzupełniane prosto z aplikacji – aparatem, kamerą lub mikrofonem. Albumy udostępniasz w hubach.',
          ],
          punkte: [
            'Miniatury powstają na urządzeniu',
            'Dane o lokalizacji zostają, jeśli chcesz',
            'Zapisane w postaci zaszyfrowanej',
          ],
        },
        {
          titel: 'Wiele plików naraz',
          absaetze: [
            'Dodaj naraz wszystkie zdjęcia i filmy z telefonu – jako kopię albo bez niej: wtedy zostają w telefonie i trafiają zaszyfrowane do openany.de.',
          ],
          punkte: [
            'Nowe zdjęcia automatycznie, jeśli chcesz',
            'Udostępnianie do openany z innych aplikacji',
            'Na komputerze przeciąganie plików i folderów do okna lub synchronizacja folderu',
          ],
        },
      ],
    },
    dokumente: {
      titel: 'Papiery, które da się przeszukać',
      abschnitte: [
        {
          titel: 'Papiery w aktach',
          absaetze: [
            'Listy, umowy i dokumenty leżą w aktach. PDF-y otwierają się bezpośrednio w openany: przeglądanie, wyszukiwanie, wypełnianie formularzy, zaznaczanie i komentowanie.',
          ],
          punkte: [
            'Wyszukiwanie także w treści PDF-ów i plików biurowych',
            'Udostępnianie akt w hubach',
          ],
        },
        {
          pille: 'Rozpoznawanie tekstu',
          titel: 'Ze zdjęcia do przeszukiwalnego PDF-a',
          absaetze: [
            'Zrób zdjęcie listu i włóż je do akt. Powstaje PDF z niewidoczną warstwą tekstu: można go przeszukiwać, zaznaczać i kopiować.',
            'Rozpoznawanie działa na twoim urządzeniu. Obraz nigdzie nie trafia.',
          ],
        },
        {
          pille: 'PDF',
          titel: 'Każda notatka jako PDF',
          absaetze: [
            'Jedno dotknięcie zamienia notatkę w PDF i zapisuje go w twoich dokumentach. Do wyboru są cztery wersje:',
          ],
          punkte: [
            'Standardowa, z tytułem, datą i źródłami',
            'Clean, sam tekst',
            'List według DIN 5008',
            'Wersja do druku ze stroną tytułową',
          ],
        },
      ],
    },
  },
  versprechen: {
    titel: 'Tylko ty możesz to przeczytać.',
    text: 'Wszystko jest szyfrowane na twoim urządzeniu, zanim trafi na serwer. Hosting w Niemczech, bez śledzenia i bez handlu danymi.',
    schritte: [
      { titel: 'Co widzisz', text: 'Twoja notatka, dokładnie tak, jak ją zapisano.' },
      { titel: 'Co robi z niej twoje urządzenie', text: 'Szyfruje całą notatkę, także tytuł. Klucz mają tylko twoje urządzenia.' },
      { titel: 'Co dociera do openany.de', text: 'Znaki bez sensu. Nikt tam nie może ich odczytać.' },
    ],
  },
  fragen: {
    titel: 'Dobrze wiedzieć',
    liste: [
      {
        frage: 'Co się stanie, jeśli zgubię urządzenie?',
        antwort: 'Jeśli masz drugie urządzenie, odłączasz tam zgubione, a klucz się zmienia. Jeśli masz tylko jedno, jedyną drogą powrotu jest plik kopii zapasowej: ponieważ nie ma hasła, nawet openany nie może przywrócić twojego konta. Aplikacja proponuje kopię zaraz po założeniu konta.',
      },
      {
        frage: 'Czy potrzebuję openany.de?',
        antwort: 'Nie. Bez konta wszystko zostaje na twoim urządzeniu, a twoje urządzenia synchronizują się bezpośrednio w tej samej sieci Wi-Fi. Z kontem dochodzi synchronizacja w drodze i huby z ludźmi w innych miejscach.',
      },
      {
        frage: 'Co openany.de widzi o mnie?',
        antwort: 'Zaszyfrowane treści, które mogą odczytać tylko twoje urządzenia, i ile miejsca zajmują. Żadnego adresu e-mail, żadnego adresu IP, żadnych danych logowania do skrzynki pocztowej ani konta Matrix.',
      },
      {
        frage: 'Czy openany to open source?',
        antwort: 'Kod źródłowy jest jawny, ale na licencji Elastic License 2.0. Licencja pozwala go czytać, sprawdzać i zmieniać, ale nie oferować openany jako własnej usługi. Według ścisłej definicji nie jest to więc open source.',
      },
    ],
  },
  ios: {
    titel: 'iPhone i iPad',
    pille: 'W przygotowaniu',
    text: 'Aplikacja na iOS jest w przygotowaniu. Gdy będzie gotowa, znajdziesz ją tutaj.',
  },
  alleVersionen: {
    titel: 'Wszystkie wersje',
    text: 'Starsze wersje i wszystkie pliki są na GitHubie.',
    knopf: 'Przejdź do GitHuba',
  },
};
