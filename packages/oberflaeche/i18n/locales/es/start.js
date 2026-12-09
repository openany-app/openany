// Startseite openany.de (frontend/start.html).
// Achtung vue-i18n: kein rohes @, | oder { in den Texten (außer Platzhaltern).
export default {
  seitentitel: 'openany – privado, cifrado, primero en tu dispositivo',
  kopf: 'Tus notas, citas y archivos. Solo contigo.',
  unterzeile: 'Todo es tuyo, solo tú puedes leerlo, y funciona incluso sin servidor y sin contraseña. Sin rastreo, sin perfiles.',
  ladenFuer: 'Descargar para {system}',
  alleDownloads: 'Todas las descargas',
  iosFolgt: 'openany para iPhone y iPad está en camino.',
  merkmale: {
    verschluesselt: {
      titel: 'Solo tú puedes leerlo',
      text: 'Todo se cifra en tu dispositivo antes de llegar al servidor. En el servidor nadie puede leer tus contenidos, ni siquiera openany.',
    },
    geraet: {
      titel: 'Primero en tu dispositivo',
      text: 'openany funciona sin internet y sin cuenta. Tus dispositivos se sincronizan directamente en la misma wifi, sin ningún servidor. Sincronizar a través de openany.de es una opción, no una obligación.',
    },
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
      text: 'Creas tu cuenta en la app y queda ligada a tus dispositivos: un dispositivo nuevo lo activas con 6 cifras en uno que ya tienes. No se guardan direcciones de correo ni direcciones IP. Las cuentas de correo y de Matrix las configuras en el dispositivo, que habla él mismo con sus servidores.',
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
      text: 'Sin rastreo, sin perfiles, sin venta de datos. Para empezar, cada cuenta incluye 100 MB de almacenamiento en openany.de.',
    },
  },
  downloadsTitel: 'openany para tu dispositivo',
  version: 'Versión {version}',
  empfohlen: 'Para tu dispositivo',
  beiGithub: 'Los archivos están alojados en GitHub.',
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
  plattformen: 'Para Android, Windows, macOS y Linux. iPhone y iPad están en camino.',
  kopfAlt: [
    'Pantalla de inicio de la app con hoy, agenda, notas, almacenamiento y hubs',
    'Álbum de la sección Medios con paisajes',
  ],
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
      augenbraue: 'Notas',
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
          alt: [
            'Nota con lista, wikienlaces, etiquetas y tareas',
          ],
        },
        {
          titel: 'Ver cómo se conecta todo',
          absaetze: [
            'La vista «Conexiones» muestra tus notas como una red. Elige una carpeta o una etiqueta y aparecen las notas correspondientes.',
          ],
          alt: [
            'Lista de notas con carpetas y notas, nombres difuminados',
            'Grafo de conexiones entre notas, etiquetas difuminadas',
          ],
        },
      ],
    },
    kalender: {
      augenbraue: 'Calendario',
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
          alt: [
            'Vista mensual con citas de ejemplo',
          ],
        },
        {
          titel: 'Compartir calendarios en hubs',
          absaetze: [
            'Con «ver», los miembros ven tus citas; con «editar», añaden las suyas. Solo tú cambias el calendario en sí.',
          ],
          alt: [
            'Diálogo para compartir un calendario en un hub',
            'Hub con carpeta, calendario, álbum y expediente compartidos',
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
      augenbraue: 'Hubs',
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
          alt: [
            'Lista de miembros de un hub con búsqueda para invitar',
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
          alt: [
            'Board con un plano de bancales dibujado',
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
          alt: [
            'Chat del hub con tres mensajes de ejemplo',
          ],
        },
      ],
    },
    nachrichten: {
      augenbraue: 'Mensajes',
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
          alt: [
            'Lista de mensajes con búsqueda y filtros, en parte difuminada',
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
          alt: [
            'Ajustes: conectar una cuenta de Matrix',
          ],
        },
        {
          titel: 'Correo, con PGP si quieres',
          absaetze: [
            'Tu buzón de siempre se convierte en el tercer canal de la lista. El dispositivo habla él mismo con el servidor de correo.',
            'Las claves públicas OpenPGP van con el contacto: llegan solas con los correos y viajan con vCard y CardDAV. Si escribes cifrado a una dirección nueva, openany crea el contacto en el acto.',
          ],
          alt: [
            'Ajustes: conectar un buzón de correo',
            'Agenda: clave PGP en un contacto',
          ],
        },
      ],
    },
    mediathek: {
      augenbraue: 'Almacenamiento',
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
          alt: [
            'Vista general del almacenamiento con archivos, medios y documentos, un nombre difuminado',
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
          alt: [
            'Álbum de la sección Medios con paisajes',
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
      augenbraue: 'Documentos',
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
          alt: [
            'Documentos con una lista de expedientes, nombres privados difuminados',
          ],
        },
        {
          pille: 'Reconocimiento de texto',
          titel: 'De la foto al PDF con búsqueda',
          absaetze: [
            'Fotografía una carta y guárdala en un expediente. Se convierte en un PDF con una capa de texto invisible: buscar, resaltar, copiar.',
            'El reconocimiento se hace en tu dispositivo. La imagen no va a ninguna parte.',
          ],
          alt: [
            'Aviso de que se está convirtiendo una foto',
            'Carta fotografiada como PDF, la búsqueda resalta una palabra',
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
          alt: [
            'Diálogo para crear un PDF con cuatro versiones',
            'Nota como PDF terminado en el visor',
          ],
        },
      ],
    },
  },
  versprechen: {
    augenbraue: 'La promesa',
    titel: 'Solo tú puedes leerlo.',
    text: 'Todo se cifra en tu dispositivo antes de llegar al servidor. Alojado en Alemania, sin rastreo y sin comercio de datos.',
  },
  fragen: {
    augenbraue: 'Preguntas frecuentes',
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
  downloadsAugenbraue: 'Descargas',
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
