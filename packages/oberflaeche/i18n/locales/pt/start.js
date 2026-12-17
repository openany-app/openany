// Startseite openany.de (frontend/start.html).
// Achtung vue-i18n: kein rohes @, | oder { in den Texten (außer Platzhaltern).
export default {
  seitentitel: 'openany – privado, cifrado, primeiro no teu dispositivo',
  kopf: 'As tuas notas, compromissos e ficheiros. Só contigo.',
  unterzeile: 'Tudo te pertence, só tu consegues ler – e funciona até sem servidor e sem palavra-passe. Sem rastreio, sem perfis.',
  ladenFuer: 'Transferir para {system}',
  alleDownloads: 'Todas as transferências',
  iosFolgt: 'O openany para iPhone e iPad está a caminho.',
  merkmale: {
    verschluesselt: {
      titel: 'Só tu o podes ler',
      text: 'Tudo é cifrado no teu dispositivo antes de chegar ao servidor. No servidor ninguém consegue ler os teus conteúdos – nem a openany.',
    },
    geraet: {
      titel: 'Primeiro no teu dispositivo',
      text: 'O openany funciona sem internet e sem conta. Os teus dispositivos sincronizam-se diretamente na mesma rede Wi-Fi, sem servidor nenhum. A sincronização através do openany.de é uma oferta, não uma obrigação.',
    },
    alles: {
      titel: 'Tudo num só lugar',
      text: 'Notas ligadas, calendário, contactos, ficheiros, fotos e documentos – mais as tuas mensagens por openany, Matrix e a tua própria caixa de correio, com PGP se quiseres. Numa só app em vez de dez.',
    },
    hubs: {
      titel: 'Juntos em hubs',
      text: 'Um espaço protegido para a família, a associação, a equipa ou um projeto com clientes: partilhem pastas de notas, calendários, álbuns, pastas e processos, desenhem juntos no quadro e escrevam no chat – através do openany.de ou diretamente no local.',
    },
    sparsam: {
      titel: 'Sem palavra-passe nem e-mail',
      text: 'Crias a tua conta na app, e ela fica ligada aos teus dispositivos: um dispositivo novo vinculas com 6 algarismos a um que já tens. Não são guardados endereços de e-mail nem endereços IP. As contas de correio e de Matrix configuras no dispositivo; é ele que fala com os servidores delas.',
    },
    beweglich: {
      titel: 'Os teus dados continuam livres',
      text: 'Calendários em ICS, contactos em vCard, notas no computador como pasta Markdown para Obsidian ou Zettlr. Além disso, um ficheiro encriptado guarda tudo de uma vez. Podes sair a qualquer momento e levar tudo contigo.',
    },
    quellcode: {
      titel: 'Código-fonte à vista',
      text: 'O código da app está publicado no GitHub, sob a Elastic License 2.0. Cada versão vem com uma soma de verificação, para veres que o ficheiro é autêntico.',
      link: 'Ver o código-fonte',
    },
    frei: {
      titel: 'Os teus dados não são um modelo de negócio',
      text: 'Sem rastreio, sem perfis, sem venda de dados. Para começar, cada conta inclui 100 MB de armazenamento em openany.de.',
    },
  },
  downloadsTitel: 'openany para o teu dispositivo',
  version: 'Versão {version}',
  empfohlen: 'Para o teu dispositivo',
  beiGithub: 'Os ficheiros estão alojados no GitHub.',
  keineListe: 'A lista atual não pode ser carregada neste momento.',
  dateien: {
    apk: 'Transferir APK',
    installer: 'Instalador (.exe)',
    msi: 'Pacote MSI',
    dmg: 'Transferir para Mac (.dmg)',
    appimage: 'AppImage',
    deb: 'Debian e Ubuntu (.deb)',
  },
  hinweise: {
    android: 'Diretamente como ficheiro, não na Play Store. Na primeira vez, o Android pergunta se queres permitir apps desta origem.',
    windows: 'Para Windows 10 e 11. A app ainda não está assinada: se o Windows avisar, escolhe «Mais informações» e depois «Executar mesmo assim».',
    macos: 'A partir do macOS 13.3, para chip Apple e Intel. A app ainda não está autenticada pela Apple: no primeiro arranque, permite-a em Definições do Sistema, Privacidade e segurança, «Abrir mesmo assim».',
    linux: 'AppImage para quase todas as distribuições, .deb para Debian e Ubuntu. 64 bits.',
  },
  fuss: {
    melden: 'Denunciar e contacto',
    agb: 'Termos de utilização',
    datenschutz: 'Privacidade',
    impressum: 'Informação legal',
    github: 'Todas as versões no GitHub',
  },
  recht: {
    zurueck: 'Voltar ao início',
    deutscheFassung: 'Versão alemã (vinculativa)',
    nurDeutsch: 'Este texto só é válido na versão alemã.',
    fehler: 'Não é possível carregar o texto neste momento. Tenta mais tarde.',
  },
  plattformen: 'Para Android, Windows, macOS e Linux. iPhone e iPad estão a caminho.',
  kopfAlt: [
    'Ecrã inicial da app com hoje, contactos, notas, armazenamento e hubs',
    'Álbum da secção Multimédia com paisagens',
  ],
  rundgangKnopf: 'Ver a visita guiada',
  rundgangLabel: 'Visita guiada',
  sprung: {
    notizen: 'Notas',
    kalender: 'Calendário',
    hubs: 'Hubs',
    nachrichten: 'Mensagens',
    mediathek: 'Armazenamento',
    dokumente: 'Documentos',
    downloads: 'Transferências',
  },
  rundgang: {
    notizen: {
      augenbraue: 'Notas',
      titel: 'Escrever e ligar as tuas ideias',
      abschnitte: [
        {
          titel: 'Escrever, organizar, ligar',
          absaetze: [
            'As notas ficam em pastas e são escritas em Markdown – com títulos, listas e tarefas para assinalar.',
          ],
          punkte: [
            'As `[[wikiligações]]` ligam as notas entre si',
            'As `#etiquetas` juntam o que pertence junto',
            'A pesquisa de texto completo encontra cada palavra',
          ],
          alt: [
            'Nota com lista, wikiligações, etiquetas e tarefas',
          ],
        },
        {
          titel: 'Ver como tudo se liga',
          absaetze: [
            'A vista «Ligações» mostra as tuas notas como uma rede. Escolhe uma pasta ou uma etiqueta e as notas correspondentes aparecem.',
          ],
          alt: [
            'Lista de notas com pastas e notas, nomes desfocados',
            'Grafo das ligações entre notas, etiquetas desfocadas',
          ],
        },
      ],
    },
    kalender: {
      augenbraue: 'Calendário',
      titel: 'Compromissos para ti e para quem planeia contigo',
      abschnitte: [
        {
          titel: 'A tua semana num relance',
          absaetze: [
            'Mês, semana ou dia: compromissos com local, notas e repetição. Basta tocar no dia.',
          ],
          punkte: [
            'Vários calendários lado a lado',
            '«Hoje» logo no ecrã inicial',
            'Cifrado como tudo o resto',
            'Repetições como «de 2 em 2 semanas à terça, 5 vezes»',
            'No telemóvel: desliza para o lado para mudar de mês; desliza para cima para ver os eventos do dia',
          ],
          alt: [
            'Vista mensal com compromissos de exemplo',
          ],
        },
        {
          titel: 'Partilhar calendários em hubs',
          absaetze: [
            'Com «ver», os membros veem os teus compromissos; com «editar», acrescentam os seus. Só tu alteras o calendário em si.',
          ],
          alt: [
            'Diálogo para partilhar um calendário num hub',
            'Hub com pasta, calendário, álbum e processo partilhados',
          ],
        },
        {
          titel: 'No calendário e nos contactos do teu dispositivo',
          absaetze: [
            'No Android, os teus calendários e contactos do openany aparecem nas apps do telemóvel – e o que alterares lá volta. No computador, o openany disponibiliza-os aos programas de calendário e contactos, só nesse computador.',
          ],
          punkte: [
            'Lembretes de eventos no telemóvel',
            'No computador via CalDAV e CardDAV, por exemplo para o Thunderbird',
          ],
        },
      ],
    },
    hubs: {
      augenbraue: 'Hubs',
      titel: 'Juntos, não lado a lado',
      abschnitte: [
        {
          titel: 'Um lugar para o teu grupo',
          absaetze: [
            'Um hub pertence a uma associação, uma casa partilhada, uma família ou um projeto. Convidas os membros pelo nome openany deles – no local, até sem conta: os dois dispositivos mostram 6 algarismos e vocês confirmam-nos. O nome e o chat são encriptados de ponta a ponta.',
          ],
          punkte: [
            'Partilhar pastas, calendários, álbuns e processos',
            'Em cada partilha: ver ou editar',
          ],
          alt: [
            'Lista de membros de um hub com pesquisa para convidar',
          ],
        },
        {
          titel: 'Um board para todos',
          absaetze: [
            'Cada hub tem um board comum. Todos os membros desenham e escrevem nele – através de openany.de ou diretamente por perto, na mesma rede.',
          ],
          punkte: [
            'Formas, setas, texto e caneta',
            'Integrar imagens, notas e ficheiros partilhados como cartões',
            'Alterações em simultâneo são combinadas',
          ],
          alt: [
            'Board com uma planta de canteiros desenhada',
          ],
        },
        {
          titel: 'Combinar no chat do hub',
          absaetze: [
            'Cada hub tem o seu próprio chat. Com `[[` ligas conteúdos do hub diretamente numa mensagem.',
          ],
          punkte: [
            'Cifrado de ponta a ponta',
            'Fixar mensagens importantes',
            'Avisar os membros, se quiseres',
          ],
          alt: [
            'Chat do hub com três mensagens de exemplo',
          ],
        },
      ],
    },
    nachrichten: {
      augenbraue: 'Mensagens',
      titel: 'Todos os canais numa só lista',
      abschnitte: [
        {
          titel: 'Mensagens diretas, cifradas',
          absaetze: [
            'As mensagens entre contas openany são cifradas de ponta a ponta, anexos incluídos. A elas juntam-se Matrix e e-mail – tudo numa só lista.',
          ],
          punkte: [
            'Filtros: não lidas, com anexo, openany, por perto',
            'Por perto funciona mesmo sem servidor',
            'Por conversa ou por contacto',
          ],
          alt: [
            'Lista de mensagens com pesquisa e filtros, em parte desfocada',
          ],
        },
        {
          titel: 'Matrix: chegar também a quem não usa openany',
          absaetze: [
            'Liga uma conta em matrix.org ou noutro servidor. O teu dispositivo inicia sessão sozinho, com as suas próprias chaves.',
          ],
          punkte: [
            'openany.de não lê nada',
            'O histórico fica no dispositivo',
            'A palavra-passe não é guardada',
          ],
          alt: [
            'Definições: ligar uma conta Matrix',
          ],
        },
        {
          titel: 'E-mail, com PGP se quiseres',
          absaetze: [
            'A tua caixa de correio de sempre torna-se o terceiro canal da lista. O dispositivo fala ele próprio com o servidor de correio.',
            'As chaves públicas OpenPGP ficam no contacto: chegam sozinhas com os e-mails e viajam com vCard e CardDAV. Se escreves encriptado para um endereço novo, o openany cria logo o contacto.',
          ],
          alt: [
            'Definições: ligar uma caixa de correio',
            'Contactos: chave PGP num contacto',
          ],
        },
      ],
    },
    mediathek: {
      augenbraue: 'Armazenamento',
      titel: 'Ficheiros, imagens e gravações num só lugar',
      abschnitte: [
        {
          titel: 'Um armazenamento, três áreas',
          absaetze: [
            'Ficheiros, multimédia e documentos aparecem uns por baixo dos outros numa só vista geral. Uma pesquisa encontra tudo de uma vez, até palavras dentro de PDF.',
          ],
          punkte: [
            'Cria novas pastas, álbuns e processos diretamente na vista geral, ao lado de “Adicionar”',
            'Se uma pasta só tem fotos, a app propõe movê-la para Multimédia como álbum – só se concordares',
            'Decides por pasta o que fica só num dispositivo',
          ],
          alt: [
            'Vista geral do armazenamento com ficheiros, multimédia e documentos, um nome desfocado',
          ],
        },
        {
          titel: 'Fotos, vídeos e som em álbuns',
          absaetze: [
            'Álbuns com subálbuns, preenchidos diretamente na app – com câmara, vídeo ou microfone. Os álbuns partilham-se em hubs.',
          ],
          punkte: [
            'As miniaturas são criadas no dispositivo',
            'Os dados de localização mantêm-se, se quiseres',
            'Guardado cifrado',
          ],
          alt: [
            'Álbum da secção Multimédia com paisagens',
          ],
        },
        {
          titel: 'Muitos ficheiros de uma vez',
          absaetze: [
            'Adiciona de uma vez todas as fotos e vídeos do telemóvel – como cópia ou sem ela: assim ficam no telemóvel e seguem cifrados para o openany.de.',
          ],
          punkte: [
            'Fotos novas automaticamente, se quiseres',
            'Partilhar com o openany a partir de outras apps',
            'No computador, arrastar ficheiros e pastas para a janela ou sincronizar uma pasta',
          ],
        },
      ],
    },
    dokumente: {
      augenbraue: 'Documentos',
      titel: 'Papelada onde se pode pesquisar',
      abschnitte: [
        {
          titel: 'A papelada em processos',
          absaetze: [
            'Cartas, contratos e documentos ficam em processos. Os PDF abrem diretamente no openany: folhear, pesquisar, preencher formulários, realçar e comentar.',
          ],
          punkte: [
            'Pesquisa também dentro de PDF e ficheiros de escritório',
            'Partilhar processos em hubs',
          ],
          alt: [
            'Documentos com uma lista de processos, nomes privados desfocados',
          ],
        },
        {
          pille: 'Reconhecimento de texto',
          titel: 'Da fotografia ao PDF pesquisável',
          absaetze: [
            'Fotografa uma carta e coloca-a num processo. Torna-se um PDF com uma camada de texto invisível: pesquisar, realçar, copiar.',
            'O reconhecimento é feito no teu dispositivo. A imagem não vai para lado nenhum.',
          ],
          alt: [
            'Aviso de que uma fotografia está a ser convertida',
            'Carta fotografada em PDF, a pesquisa realça uma palavra',
          ],
        },
        {
          pille: 'PDF',
          titel: 'Cada nota em PDF',
          absaetze: [
            'Um toque transforma uma nota num PDF e guarda-o nos teus documentos. Há quatro versões à escolha:',
          ],
          punkte: [
            'Padrão, com título, data e fontes',
            'Clean, só o texto',
            'Carta segundo a DIN 5008',
            'Versão de impressão com página de rosto',
          ],
          alt: [
            'Diálogo para criar um PDF com quatro versões',
            'Nota como PDF pronto no visualizador',
          ],
        },
      ],
    },
  },
  versprechen: {
    augenbraue: 'A promessa',
    titel: 'Só tu consegues ler.',
    text: 'Tudo é cifrado no teu dispositivo antes de chegar ao servidor. Alojado na Alemanha, sem rastreio e sem comércio de dados.',
  },
  fragen: {
    augenbraue: 'Perguntas frequentes',
    titel: 'É bom saber',
    liste: [
      {
        frage: 'O que acontece se eu perder o meu dispositivo?',
        antwort: 'Se tens um segundo dispositivo, retiras lá o perdido e a chave muda. Se só tens um, o ficheiro de cópia de segurança é o único caminho de volta: como não há palavra-passe, nem a openany consegue recuperar a tua conta. A app oferece-te a cópia logo ao criar a conta.',
      },
      {
        frage: 'Preciso do openany.de?',
        antwort: 'Não. Sem conta tudo fica no teu dispositivo, e os teus dispositivos sincronizam-se diretamente na mesma rede Wi-Fi. Com conta juntam-se a sincronização fora de casa e hubs com pessoas noutros lugares.',
      },
      {
        frage: 'O que vê o openany.de de mim?',
        antwort: 'Conteúdo encriptado que só os teus dispositivos conseguem ler, e quanto espaço ocupa. Nenhum endereço de e-mail, nenhum endereço IP, nenhuns dados de acesso à tua caixa de correio ou conta Matrix.',
      },
      {
        frage: 'O openany é open source?',
        antwort: 'O código-fonte é público, mas sob a Elastic License 2.0. A licença permite lê-lo, verificá-lo e alterá-lo, mas não oferecer o openany como serviço próprio. Pela definição estrita, por isso, não é open source.',
      },
    ],
  },
  downloadsAugenbraue: 'Transferências',
  ios: {
    titel: 'iPhone e iPad',
    pille: 'A caminho',
    text: 'A app para iOS está a caminho. Assim que estiver pronta, encontra-la aqui.',
  },
  alleVersionen: {
    titel: 'Todas as versões',
    text: 'As versões anteriores e todos os ficheiros estão no GitHub.',
    knopf: 'Ir para o GitHub',
  },
};
