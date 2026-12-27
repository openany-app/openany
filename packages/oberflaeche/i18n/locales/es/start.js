// Startseite openany.de (frontend/start.html).
// Achtung vue-i18n: kein rohes @, | oder { in den Texten (außer Platzhaltern).
export default {
  seitentitel: 'openany – privado, cifrado, primero en tu dispositivo',
  kopf: 'Tus notas, citas y archivos. Solo contigo.',
  unterzeile: 'Todo es tuyo, solo tú puedes leerlo, y funciona incluso sin servidor y sin contraseña. Sin rastreo, sin perfiles.',
  ladenFuer: 'Descargar para {system}',
  alleDownloads: 'Todas las descargas',
  merkmale: {
    alles: {
      titel: 'Todo en un solo lugar',
      text: 'Notas enlazadas, calendario, contactos, archivos, fotos y documentos, además de tus mensajes por openany, Matrix y tu propio buzón de correo, con PGP si quieres. En una app en lugar de diez.',
    },
    hubs: {
      titel: 'Juntos en hubs',
      text: 'Un espacio protegido para la familia, la asociación, el equipo o un proyecto con clientes: compartid carpetas de notas, calendarios, álbumes, carpetas y expedientes, dibujad juntos en la pizarra y escribíos en el chat, a través de openany.de o directamente en el lugar.',
    },
    sparsam: {
      titel: 'Sin contraseña ni correo electrónico',
      text: 'Creas tu cuenta en la app y queda ligada a tus dispositivos: un dispositivo nuevo lo vinculas con 6 cifras a uno que ya tienes. No se guardan direcciones de correo ni direcciones IP. Las cuentas de correo y de Matrix las configuras en el dispositivo, que habla él mismo con sus servidores.',
    },
    beweglich: {
      titel: 'Tus datos siguen siendo tuyos',
      text: 'Calendarios como ICS, contactos como vCard, notas en el ordenador como carpeta Markdown para Obsidian o Zettlr. Además, un archivo cifrado guarda todo de una vez. Puedes irte cuando quieras y llevártelo todo.',
    },
    quellcode: {
      titel: 'Código fuente a la vista',
      text: 'El código de la app está publicado en GitHub, bajo la Elastic License 2.0. Cada versión viene con suma de comprobación, para que veas que el archivo es auténtico.',
      link: 'Ver el código fuente',
    },
    frei: {
      titel: 'Tus datos no son un modelo de negocio',
      text: 'Sin rastreo, sin perfiles, sin venta de datos. openany funciona también sin internet y sin cuenta; sincronizar a través de openany.de es una opción, no una obligación. Para empezar, una cuenta incluye 100 MB de almacenamiento.',
    },
  },
  downloadsTitel: 'openany para tu dispositivo',
  version: 'Versión {version}',
  empfohlen: 'Para tu dispositivo',
  keineListe: 'La lista actual no se puede cargar en este momento.',
  dateien: {
    apk: 'Descargar APK',
    installer: 'Instalador (.exe)',
    msi: 'Paquete MSI',
    dmg: 'Descargar para Mac (.dmg)',
    appimage: 'AppImage',
    deb: 'Debian y Ubuntu (.deb)',
  },
  hinweise: {
    android: 'Directamente como archivo, no en Play Store. La primera vez, Android pregunta si quieres permitir apps de esta fuente.',
    windows: 'Para Windows 10 y 11. La app aún no está firmada: si Windows muestra un aviso, elige «Más información» y luego «Ejecutar de todas formas».',
    macos: 'Desde macOS 13.3, para chip de Apple e Intel. La app aún no está notarizada por Apple: en el primer inicio, permítela en Ajustes del Sistema, Privacidad y seguridad, «Abrir igualmente».',
    linux: 'AppImage para casi cualquier distribución, .deb para Debian y Ubuntu. 64 bits.',
  },
  fuss: {
    melden: 'Denunciar y contacto',
    agb: 'Condiciones de uso',
    datenschutz: 'Privacidad',
    impressum: 'Aviso legal',
    github: 'Todas las versiones en GitHub',
  },
  recht: {
    zurueck: 'Volver al inicio',
    deutscheFassung: 'Versión alemana (vinculante)',
    nurDeutsch: 'Este texto solo es válido en su versión alemana.',
    fehler: 'El texto no se puede cargar en este momento. Inténtalo más tarde.',
  },
  weg: {
    titel: 'Así funcionan el cifrado y el zero knowledge',
    text: 'Zero knowledge significa: el servidor guarda tus contenidos, pero no puede leerlos.',
    label: 'El camino de una nota',
    schreiben: 'Escribes en el teléfono.',
    verschluesseln: 'Se cifra antes de que nada salga del dispositivo.',
    server: 'Así queda en el servidor.',
    schluessel: 'Solo tus dispositivos tienen la clave.',
    lesbar: 'En tu tableta todo vuelve a ser legible.',
    direkt: 'Sin internet va directamente por la wifi, igual de cifrado.',
    ohneServer: 'El servidor no se entera de nada.',
    serverDa: 'Servidor',
    serverWeg: 'no disponible',
    wlan: 'en la misma wifi',
    internet: 'Internet',
    feld: 'Escribe algo tú',
    losschicken: 'Enviar',
    anhalten: 'Pausar',
    abspielen: 'Reproducir',
    hinweis: 'Aquí se cifra de verdad, en tu navegador. No se envía nada.',
  },
  tausch: {
    titel: 'Del Mac al teléfono Android, y de vuelta',
    text: 'openany funciona en Android, Windows, macOS y Linux. En la misma wifi o punto de acceso, las fotos, los archivos, las notas y las citas van directamente de un dispositivo a otro, sin cable, sin nube y sin cuenta. Fuera de casa, openany.de mantiene al día tus notas, citas y contactos, si quieres.',
    losschicken: 'Enviar desde este dispositivo: {geraet}',
    foto: 'La foto llega enseguida a todos los dispositivos.',
    pdf: 'El PDF también.',
    notiz: 'Sigues con la nota en cualquier dispositivo.',
    termin: 'La cita está en todos los calendarios.',
    fertig: 'Cuatro sistemas, todos al día.',
    hinweis: 'Toca un dispositivo y envía algo tú. En la app, openany tiene que estar abierto en los dos dispositivos.',
  },
  // Beispielinhalte in den gezeichneten Geräten; kurz halten, die Felder sind schmal.
  // Das Wort in Backticks markiert die Suche im PDF.
  beispiel: {
    notiz: [
      'Llevar el mapa',
      'Probar el hornillo',
      'Ferry a las 9:40',
      'Ben tiene la tienda',
      'Comprar café',
      'Ben tiene la llave',
    ],
    koepfe: [
      'Acampar en julio',
      'Conexiones',
      'Julio de 2027',
      'Board',
      'Grupo de verano',
      'Mensajes',
      'Acampada',
      'Reserva.pdf',
    ],
    liste: [
      'Reservar el ferry',
      'Airear la tienda',
      'Probar el hornillo',
      'Llevar el mapa',
      'Llamar a Ben',
      'Mirar el tiempo',
    ],
    netz: [
      'Ferry',
      'Tienda',
      'Hornillo',
      'Mapa',
      'Ben',
      'Tiempo',
    ],
    termine: [
      'Ferry',
      'Carpa',
      'Acampada',
      'Jardín',
      'Cita',
      'Cine',
    ],
    board: [
      'Ferry 9:40',
      'Tienda',
      'Acampada',
      'Comida',
      'Senderismo',
      'Regreso',
    ],
    chat: [
      '¿Quién lleva el mapa?',
      '¡Yo! Y el hornillo.',
      'El ferry sale a las 9:40.',
      'Entonces quedamos a las 9.',
      'Fotos en el álbum',
      'Va a estar muy bien.',
    ],
    post: [
      { von: 'Anna', text: '¡Hasta el jueves!', weg: 'openany' },
      { von: 'Ben', text: 'La tienda está seca', weg: 'cerca' },
      { von: 'Camping', text: 'Su reserva', weg: 'Correo' },
      { von: 'Coro', text: 'No hay ensayo', weg: 'Matrix' },
      { von: 'Carla', text: 'Foto de ayer', weg: 'openany' },
      { von: 'Asociación', text: 'Invitación a la fiesta', weg: 'Correo' },
    ],
    brief: [
      'Buenos días:',
      'Gracias por su reserva.',
      'Su `parcela` es la número 14',
      'y está junto al lago. La llegada',
      'es posible a partir de las 14 h.',
      'Un cordial saludo',
    ],
  },
  rundgangKnopf: 'Ver el recorrido',
  rundgangLabel: 'Recorrido',
  sprung: {
    notizen: 'Notas',
    kalender: 'Calendario',
    hubs: 'Hubs',
    nachrichten: 'Mensajes',
    mediathek: 'Almacenamiento',
    dokumente: 'Documentos',
    downloads: 'Descargas',
  },
  rundgang: {
    notizen: {
      titel: 'Escribir y conectar tus ideas',
      abschnitte: [
        {
          titel: 'Escribir, ordenar, conectar',
          absaetze: [
            'Las notas se guardan en carpetas y se escriben en Markdown, con títulos, listas y tareas para marcar.',
          ],
          punkte: [
            'Los `[[wikienlaces]]` conectan unas notas con otras',
            'Las `#etiquetas` reúnen lo que va junto',
            'La búsqueda de texto completo encuentra cada palabra',
          ],
        },
        {
          titel: 'Ver cómo se conecta todo',
          absaetze: [
            'La vista «Conexiones» muestra tus notas como una red. Elige una carpeta o una etiqueta y aparecen las notas correspondientes.',
          ],
        },
      ],
    },
    kalender: {
      titel: 'Citas para ti y para quienes planifican contigo',
      abschnitte: [
        {
          titel: 'Tu semana de un vistazo',
          absaetze: [
            'Mes, semana o día: citas con lugar, notas y repetición. Basta con tocar el día.',
          ],
          punkte: [
            'Varios calendarios a la vez',
            '«Hoy» directamente en la pantalla de inicio',
            'Cifrado como todo lo demás',
            'Repeticiones como «cada 2 semanas los martes, 5 veces»',
            'En el móvil: desliza a los lados para cambiar de mes; desliza hacia arriba para ver los eventos del día',
          ],
        },
        {
          titel: 'Compartir calendarios en hubs',
          absaetze: [
            'Con «ver», los miembros ven tus citas; con «editar», añaden las suyas. Solo tú cambias el calendario en sí.',
          ],
        },
        {
          titel: 'En el calendario y los contactos de tu dispositivo',
          absaetze: [
            'En Android, tus calendarios y contactos de openany aparecen en las apps del teléfono, y lo que cambies allí vuelve. En el ordenador, openany los ofrece a los programas de calendario y contactos, solo en ese equipo.',
          ],
          punkte: [
            'Recordatorios de eventos en el teléfono',
            'En el ordenador mediante CalDAV y CardDAV, por ejemplo para Thunderbird',
          ],
        },
      ],
    },
    hubs: {
      titel: 'Juntos, no uno al lado del otro',
      abschnitte: [
        {
          titel: 'Un lugar para tu grupo',
          absaetze: [
            'Un hub pertenece a una asociación, un piso compartido, una familia o un proyecto. Invitas a los miembros por su nombre de openany; en el lugar, incluso sin cuenta: ambos dispositivos muestran 6 cifras y las confirmáis. El nombre y el chat están cifrados de extremo a extremo.',
          ],
          punkte: [
            'Compartir carpetas, calendarios, álbumes y expedientes',
            'En cada uso compartido: ver o editar',
          ],
        },
        {
          titel: 'Un board para todos',
          absaetze: [
            'Cada hub tiene un board común. Todos los miembros dibujan y escriben en él, a través de openany.de o directamente cerca, en la misma red.',
          ],
          punkte: [
            'Formas, flechas, texto y lápiz',
            'Integrar imágenes, notas y archivos compartidos como tarjetas',
            'Los cambios simultáneos se combinan',
          ],
        },
        {
          titel: 'Coordinarse en el chat del hub',
          absaetze: [
            'Cada hub tiene su propio chat. Con `[[` enlazas contenido del hub directamente en un mensaje.',
          ],
          punkte: [
            'Cifrado de extremo a extremo',
            'Fijar mensajes importantes',
            'Avisar a los miembros si quieres',
          ],
        },
      ],
    },
    nachrichten: {
      titel: 'Todos los canales en una sola lista',
      abschnitte: [
        {
          titel: 'Mensajes directos, cifrados',
          absaetze: [
            'Los mensajes entre cuentas de openany están cifrados de extremo a extremo, incluidos los adjuntos. Se suman Matrix y el correo, todo en una sola lista.',
          ],
          punkte: [
            'Filtros: no leídos, con adjunto, openany, cerca',
            'Cerca funciona incluso sin servidor',
            'Por conversación o por contacto',
          ],
        },
        {
          titel: 'Matrix: llegar también a quien no usa openany',
          absaetze: [
            'Conecta una cuenta de matrix.org o de otro servidor. Tu dispositivo inicia sesión por sí mismo, con sus propias claves.',
          ],
          punkte: [
            'openany.de no lee nada',
            'El historial se queda en el dispositivo',
            'La contraseña no se guarda',
          ],
        },
        {
          titel: 'Correo, con PGP si quieres',
          absaetze: [
            'Tu buzón de siempre se convierte en el tercer canal de la lista. El dispositivo habla él mismo con el servidor de correo.',
            'Las claves públicas OpenPGP van con el contacto: llegan solas con los correos y viajan con vCard y CardDAV. Si escribes cifrado a una dirección nueva, openany crea el contacto en el acto.',
          ],
        },
      ],
    },
    mediathek: {
      titel: 'Archivos, imágenes y grabaciones en un solo lugar',
      abschnitte: [
        {
          titel: 'Un almacenamiento, tres áreas',
          absaetze: [
            'Archivos, medios y documentos aparecen uno debajo de otro en una sola vista. Una búsqueda lo encuentra todo a la vez, incluso palabras dentro de los PDF.',
          ],
          punkte: [
            'Crea carpetas, álbumes y expedientes nuevos directamente en la vista general, junto a «Añadir»',
            'Si en una carpeta solo hay fotos, la app propone moverla a Medios como álbum, solo si estás de acuerdo',
            'Decides por carpeta qué se guarda solo en un dispositivo',
          ],
        },
        {
          titel: 'Fotos, vídeos y audio en álbumes',
          absaetze: [
            'Álbumes con subálbumes, llenados directamente desde la app: con cámara, vídeo o micrófono. Los álbumes se comparten en hubs.',
          ],
          punkte: [
            'Las miniaturas se crean en el dispositivo',
            'Los datos de ubicación se conservan si quieres',
            'Guardado cifrado',
          ],
        },
        {
          titel: 'Muchos archivos a la vez',
          absaetze: [
            'Añade de una vez todas las fotos y vídeos de tu teléfono, como copia o sin ella: entonces se quedan en el teléfono y van cifrados a openany.de.',
          ],
          punkte: [
            'Fotos nuevas automáticamente, si quieres',
            'Compartir con openany desde otras apps',
            'En el ordenador, arrastrar archivos y carpetas a la ventana o sincronizar una carpeta',
          ],
        },
      ],
    },
    dokumente: {
      titel: 'Papeles en los que puedes buscar',
      abschnitte: [
        {
          titel: 'Los papeles en expedientes',
          absaetze: [
            'Cartas, contratos y documentos se guardan en expedientes. Los PDF se abren directamente en openany: hojear, buscar, rellenar formularios, resaltar y comentar.',
          ],
          punkte: [
            'Búsqueda también dentro de PDF y archivos de oficina',
            'Compartir expedientes en hubs',
          ],
        },
        {
          pille: 'Reconocimiento de texto',
          titel: 'De la foto al PDF con búsqueda',
          absaetze: [
            'Fotografía una carta y guárdala en un expediente. Se convierte en un PDF con una capa de texto invisible: buscar, resaltar, copiar.',
            'El reconocimiento se hace en tu dispositivo. La imagen no va a ninguna parte.',
          ],
        },
        {
          pille: 'PDF',
          titel: 'Cada nota como PDF',
          absaetze: [
            'Un toque convierte una nota en PDF y la guarda en tus documentos. Hay cuatro versiones:',
          ],
          punkte: [
            'Estándar, con título, fecha y fuentes',
            'Clean, solo el texto',
            'Carta según DIN 5008',
            'Versión impresa con portada',
          ],
        },
      ],
    },
  },
  versprechen: {
    titel: 'Solo tú puedes leerlo.',
    text: 'Todo se cifra en tu dispositivo antes de llegar al servidor. Alojado en Alemania, sin rastreo y sin comercio de datos.',
    schritte: [
      { titel: 'Lo que ves', text: 'Tu nota, tal como la escribiste.' },
      { titel: 'Lo que hace tu dispositivo con ella', text: 'Cifra la nota entera, también el título. Solo tus dispositivos tienen la clave.' },
      { titel: 'Lo que llega a openany.de', text: 'Caracteres sin sentido. Allí nadie puede leerlos.' },
    ],
  },
  fragen: {
    titel: 'Conviene saberlo',
    liste: [
      {
        frage: '¿Qué pasa si pierdo mi dispositivo?',
        antwort: 'Si tienes un segundo dispositivo, retiras allí el perdido y la clave cambia. Si solo tienes uno, el archivo de copia de seguridad es el único camino de vuelta: como no hay contraseña, ni siquiera openany puede recuperar tu cuenta. La app te ofrece la copia nada más crear la cuenta.',
      },
      {
        frage: '¿Necesito openany.de?',
        antwort: 'No. Sin cuenta todo se queda en tu dispositivo, y tus dispositivos se sincronizan directamente en la misma wifi. Con cuenta se añaden la sincronización desde cualquier lugar y los hubs con personas en otros sitios.',
      },
      {
        frage: '¿Qué ve openany.de de mí?',
        antwort: 'Contenido cifrado que solo tus dispositivos pueden leer, y cuánto espacio ocupa. Ni dirección de correo, ni dirección IP, ni datos de acceso a tu buzón o tu cuenta de Matrix.',
      },
      {
        frage: '¿Es openany de código abierto?',
        antwort: 'El código fuente es público, pero bajo la Elastic License 2.0. La licencia permite leerlo, revisarlo y modificarlo, pero no ofrecer openany como servicio propio. Según la definición estricta, por eso no es código abierto.',
      },
    ],
  },
  ios: {
    titel: 'iPhone y iPad',
    pille: 'En camino',
    text: 'La app para iOS está en camino. En cuanto esté lista, la encontrarás aquí.',
  },
  alleVersionen: {
    titel: 'Todas las versiones',
    text: 'Las versiones anteriores y todos los archivos están en GitHub.',
    knopf: 'Ir a GitHub',
  },
};
