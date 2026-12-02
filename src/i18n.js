/*
 * Window language. The interface is written in English; this swaps whole text labels (and
 * placeholder, title and aria-label attributes) for their translation as they appear, so no
 * code has to change to be translatable. A string without a translation stays in English.
 *
 *   SleekI18n.use(code)      "" follows Windows, "en" turns translation off, or "de", "fr"…
 *   SleekI18n.detect()       the language Windows asks for, if Sleekmeeter has it
 *   SleekI18n.languages()    [[code, name]] for the Settings menu
 *   SleekI18n.extend(code, {english: translated})   add or correct words (the lang folder)
 *   SleekI18n.t(text)        one string, for code that builds text itself
 *
 * Translations are keyed by the exact English text. KEYS and each language's list line up.
 */
(function () {
  "use strict";

  const KEYS = [
    // header and mixer
    "Settings", "More actions", "Inputs", "Outputs", "Scenes", "Apps", "Stream", "Mix", "Mute", "Solo", "Mono",
    "Quick Actions…", "Quick Actions", "Close", "Cancel", "Apply", "Back", "Save", "Remove", "Clear", "On", "Off",
    "Open mixer", "Live", "Recording", "BRB", "Undo mixer change",
    // ⋯ menu
    "Microphone & mix", "Mic Chain…", "Mic coach…", "Hear yourself…", "Game / Chat balance…", "Spectrum analyzer…",
    "Clear all solos", "Set up", "Setup templates…", "VBAN network audio…", "Audio troubleshooting",
    "Setup guide…", "Crackle doctor…", "Audio Event History…", "Level history", "Restart audio engine", "Mixer layout",
    "Show / hide all device names", "Focused mixer", "Reset channel order", "Voicemeeter", "Show Voicemeeter window",
    "Voicemeeter options…",
    // settings categories
    "Appearance & layout", "Mixer & devices", "Microphone", "Streaming", "Controls & remote", "System & backup",
    "Themes, animation, mixer layout, the tray panel and the volume overlay.",
    "Mixing tools, fader behaviour, audio devices and output recovery.",
    "Your mic, the muted-mic warning, levels, noise clean-up and VST3 processing.",
    "Be right back, going live, stream loudness and instant replay.",
    "Shortcuts, MIDI controllers, Stream Deck and Sleekmeeter Remote.",
    "Startup, language, privacy, updates, backups and diagnostics.",
    "Search results", "Search settings…",
    // settings sections
    "Appearance", "Theme motion", "Subtle", "Full", "Connected apps", "Linked fader groups", "Smooth fades",
    "Talk-over ducking", "Streamer mode", "Stream mode: Be right back", "Going live", "Instant replay", "OBS Studio",
    "Twitch chat commands", "Mic Chain & levels", "Clean-up and plugins", "Audio devices", "Startup",
    "Tray volume panel", "Extra outputs", "Channel arrangement", "Volume overlay", "Privacy",
    "Updates", "Shortcuts", "MIDI controller", "Stream Deck", "Sleekmeeter Remote", "Backups", "About",
    "Language", "VBAN network audio", "Discord", "Webhooks and MQTT", "Setup templates", "Spectrum analyzer",
    "Check my setup", "Crackle doctor", "Mic coach", "Recorder", "Soundboard", "What's new", "Open log file",
    "Check for updates", "Save a backup…", "Restore from a backup…", "Reset the layout", "Add shortcut",
    "Start Sleekmeeter with Windows", "Start in the tray instead of opening the window",
    "Start Voicemeeter if it isn't running", "Hide Voicemeeter's own window when it starts",
    "Turn other audio down while you talk", "Rows (sliders across)", "Columns (sliders up and down)", "Size",
    "Opacity", "Layout", "Show it on", "When this talks", "Or when these talk", "Turn down", "By", "Starts at",
    // new in beta 4
    "Listen to", "Peak hold", "Freeze", "Resume", "Streams", "Quick setup", "Control another PC", "Incoming",
    "Outgoing", "Set it up", "Add a PC", "Add a command", "Saved commands", "Send", "Add a webhook", "Send a test",
    "Webhooks", "MQTT", "Broker", "User name", "Password", "Topic prefix", "My mic", "Client ID", "Client secret",
    "Sign out of Discord", "Open a template file…", "Share your setup", "Save as a template…", "What will change",
    "Wait after waking", "Open VBAN…", "Leave out", "Stream name", "Port", "I want to", "Other PC's address",
    "Send an output to another PC", "Receive audio from another PC", "Mute or unmute me in Discord",
    "Discord muted", "Discord deafened", "Everything", "Went live", "Stream ended", "Mic muted", "Mic unmuted",
    "Be right back on", "Back live", "Scene loaded", "PC woke up",
    "OBS Studio, Twitch chat, Discord, webhooks and MQTT.", "Your mic",
    "Mixing", "Linked faders, smooth fades and talk-over ducking.", "Devices coming back, waking from sleep, Windows sound, output profiles and fallbacks.", "Startup, language, privacy, updates, backups, performance and diagnostics.", "Tools", "Every tool in Sleekmeeter, one click away. They're also in the ⋯ menu and Quick Actions (Ctrl+K).", "Microphone tools", "Mixing and routing", "Set up and network", "Troubleshooting", "Performance", "Performance…", "Output profiles…", "Device fallbacks…",
  ];

  const LANGS = {
    de: ["Deutsch", [
      "Einstellungen", "Weitere Aktionen", "Eingänge", "Ausgänge", "Szenen", "Apps", "Stream", "Mix", "Stumm", "Solo", "Mono",
      "Schnellaktionen…", "Schnellaktionen", "Schließen", "Abbrechen", "Übernehmen", "Zurück", "Speichern", "Entfernen", "Leeren", "An", "Aus",
      "Mixer öffnen", "Live", "Aufnahme", "BRB", "Mixer-Änderung rückgängig",
      "Mikrofon & Mix", "Mic-Kette…", "Mic-Coach…", "Selbst anhören…", "Spiel/Chat-Balance…", "Spektrumanalyse…",
      "Alle Solos aufheben", "Einrichten", "Setup-Vorlagen…", "VBAN-Netzwerkaudio…", "Audio-Fehlersuche",
      "Einrichtungsassistent…", "Knackser-Doktor…", "Audio-Ereignisverlauf…", "Pegelverlauf", "Audio-Engine neu starten", "Mixer-Layout",
      "Alle Gerätenamen ein/aus", "Fokussierter Mixer", "Kanalreihenfolge zurücksetzen", "Voicemeeter", "Voicemeeter-Fenster zeigen",
      "Voicemeeter-Optionen…",
      "Aussehen & Layout", "Mixer & Geräte", "Mikrofon", "Streaming", "Steuerung & Fernbedienung", "System & Sicherung",
      "Designs, Animation, Mixer-Layout, Tray-Panel und Lautstärke-Overlay.",
      "Mixer-Werkzeuge, Fader-Verhalten, Audiogeräte und Ausgangs-Wiederherstellung.",
      "Dein Mikro, Warnung bei stummem Mikro, Pegel, Rauschunterdrückung und VST3-Verarbeitung.",
      "Gleich zurück, Live gehen, Stream-Lautheit und Instant Replay.",
      "Tastenkürzel, MIDI-Controller, Stream Deck und Sleekmeeter Remote.",
      "Start, Sprache, Datenschutz, Updates, Sicherungen und Diagnose.",
      "Suchergebnisse", "Einstellungen durchsuchen…",
      "Aussehen", "Design-Bewegung", "Dezent", "Voll", "Verbundene Apps", "Verknüpfte Fader-Gruppen", "Sanfte Blenden",
      "Talk-over-Ducking", "Streamer-Modus", "Stream-Modus: Gleich zurück", "Live gehen", "Instant Replay", "OBS Studio",
      "Twitch-Chatbefehle", "Mic-Kette & Pegel", "Bereinigung und Plugins", "Audiogeräte", "Start",
      "Tray-Lautstärkepanel", "Zusätzliche Ausgänge", "Kanalanordnung", "Lautstärke-Overlay", "Datenschutz",
      "Updates", "Tastenkürzel", "MIDI-Controller", "Stream Deck", "Sleekmeeter Remote", "Sicherungen", "Über",
      "Sprache", "VBAN-Netzwerkaudio", "Discord", "Webhooks und MQTT", "Setup-Vorlagen", "Spektrumanalyse",
      "Setup prüfen", "Knackser-Doktor", "Mic-Coach", "Rekorder", "Soundboard", "Neuigkeiten", "Logdatei öffnen",
      "Nach Updates suchen", "Sicherung speichern…", "Aus Sicherung wiederherstellen…", "Layout zurücksetzen", "Tastenkürzel hinzufügen",
      "Sleekmeeter mit Windows starten", "Im Tray starten statt das Fenster zu öffnen",
      "Voicemeeter starten, falls es nicht läuft", "Voicemeeters eigenes Fenster beim Start ausblenden",
      "Andere Audioquellen absenken, während du sprichst", "Zeilen (Regler quer)", "Spalten (Regler senkrecht)", "Größe",
      "Deckkraft", "Layout", "Anzeigen auf", "Wenn dies spricht", "Oder wenn diese sprechen", "Absenken", "Um", "Beginnt bei",
      "Anhören", "Spitzenwert halten", "Einfrieren", "Fortsetzen", "Streams", "Schnelleinrichtung", "Anderen PC steuern", "Eingehend",
      "Ausgehend", "Einrichten", "PC hinzufügen", "Befehl hinzufügen", "Gespeicherte Befehle", "Senden", "Webhook hinzufügen", "Test senden",
      "Webhooks", "MQTT", "Broker", "Benutzername", "Passwort", "Topic-Präfix", "Mein Mikro", "Client-ID", "Client-Secret",
      "Von Discord abmelden", "Vorlagendatei öffnen…", "Setup teilen", "Als Vorlage speichern…", "Was sich ändert",
      "Warten nach dem Aufwachen", "VBAN öffnen…", "Weglassen", "Stream-Name", "Port", "Ich möchte", "Adresse des anderen PCs",
      "Einen Ausgang an einen anderen PC senden", "Audio von einem anderen PC empfangen", "Mich in Discord stumm/laut schalten",
      "Discord stumm", "Discord taub", "Alles", "Live gegangen", "Stream beendet", "Mikro stumm", "Mikro an",
      "Gleich zurück an", "Wieder live", "Szene geladen", "PC aufgewacht",
      "OBS Studio, Twitch-Chat, Discord, Webhooks und MQTT.", "Dein Mikro",
      "Mischen", "Verknüpfte Fader, sanfte Übergänge und Ducking beim Sprechen.", "Zurückkehrende Geräte, Aufwachen aus dem Ruhezustand, Windows-Sound, Ausgangsprofile und Ausweichgeräte.", "Start, Sprache, Datenschutz, Updates, Sicherungen, Leistung und Diagnose.", "Werkzeuge", "Alle Werkzeuge von Sleekmeeter, einen Klick entfernt. Sie sind auch im ⋯-Menü und in den Schnellaktionen (Strg+K).", "Mikrofon-Werkzeuge", "Mischen und Routing", "Einrichtung und Netzwerk", "Fehlersuche", "Leistung", "Leistung…", "Ausgangsprofile…", "Ausweichgeräte…",
    ]],
    fr: ["Français", [
      "Paramètres", "Plus d'actions", "Entrées", "Sorties", "Scènes", "Apps", "Stream", "Mix", "Muet", "Solo", "Mono",
      "Actions rapides…", "Actions rapides", "Fermer", "Annuler", "Appliquer", "Retour", "Enregistrer", "Supprimer", "Effacer", "Activé", "Désactivé",
      "Ouvrir le mixeur", "En direct", "Enregistrement", "Pause", "Annuler la modification",
      "Micro et mix", "Chaîne micro…", "Coach micro…", "S'écouter…", "Équilibre jeu / chat…", "Analyseur de spectre…",
      "Désactiver tous les solos", "Configurer", "Modèles de configuration…", "Audio réseau VBAN…", "Dépannage audio",
      "Guide de configuration…", "Docteur des craquements…", "Historique des évènements audio…", "Historique des niveaux", "Redémarrer le moteur audio", "Disposition du mixeur",
      "Afficher / masquer les noms des périphériques", "Mixeur simplifié", "Rétablir l'ordre des canaux", "Voicemeeter", "Afficher la fenêtre de Voicemeeter",
      "Options de Voicemeeter…",
      "Apparence et disposition", "Mixeur et périphériques", "Microphone", "Streaming", "Contrôles et télécommande", "Système et sauvegarde",
      "Thèmes, animation, disposition du mixeur, panneau de la barre des tâches et affichage du volume.",
      "Outils de mixage, comportement des faders, périphériques audio et récupération des sorties.",
      "Votre micro, l’alerte micro coupé, niveaux, réduction du bruit et traitement VST3.",
      "Je reviens, passage en direct, loudness du stream et replay instantané.",
      "Raccourcis, contrôleurs MIDI, Stream Deck et Sleekmeeter Remote.",
      "Démarrage, langue, confidentialité, mises à jour, sauvegardes et diagnostic.",
      "Résultats de la recherche", "Rechercher dans les paramètres…",
      "Apparence", "Animation du thème", "Discrète", "Complète", "Applications connectées", "Groupes de faders liés", "Fondus doux",
      "Atténuation quand vous parlez", "Mode streamer", "Mode stream : Je reviens", "Passer en direct", "Replay instantané", "OBS Studio",
      "Commandes du chat Twitch", "Chaîne micro et niveaux", "Nettoyage et plugins", "Périphériques audio", "Démarrage",
      "Panneau de volume", "Sorties supplémentaires", "Disposition des canaux", "Affichage du volume", "Confidentialité",
      "Mises à jour", "Raccourcis", "Contrôleur MIDI", "Stream Deck", "Sleekmeeter Remote", "Sauvegardes", "À propos",
      "Langue", "Audio réseau VBAN", "Discord", "Webhooks et MQTT", "Modèles de configuration", "Analyseur de spectre",
      "Vérifier ma configuration", "Docteur des craquements", "Coach micro", "Enregistreur", "Soundboard", "Nouveautés", "Ouvrir le journal",
      "Rechercher des mises à jour", "Enregistrer une sauvegarde…", "Restaurer une sauvegarde…", "Réinitialiser la disposition", "Ajouter un raccourci",
      "Lancer Sleekmeeter avec Windows", "Démarrer dans la barre des tâches sans ouvrir la fenêtre",
      "Lancer Voicemeeter s'il n'est pas ouvert", "Masquer la fenêtre de Voicemeeter au démarrage",
      "Baisser les autres sons quand vous parlez", "Lignes (curseurs horizontaux)", "Colonnes (curseurs verticaux)", "Taille",
      "Opacité", "Disposition", "Afficher sur", "Quand celui-ci parle", "Ou quand ceux-ci parlent", "Baisser", "De", "Commence à",
      "Écouter", "Maintien des crêtes", "Figer", "Reprendre", "Flux", "Configuration rapide", "Contrôler un autre PC", "Entrants",
      "Sortants", "Configurer", "Ajouter un PC", "Ajouter une commande", "Commandes enregistrées", "Envoyer", "Ajouter un webhook", "Envoyer un test",
      "Webhooks", "MQTT", "Broker", "Nom d'utilisateur", "Mot de passe", "Préfixe des topics", "Mon micro", "ID client", "Secret client",
      "Se déconnecter de Discord", "Ouvrir un modèle…", "Partager votre configuration", "Enregistrer comme modèle…", "Ce qui va changer",
      "Attendre après le réveil", "Ouvrir VBAN…", "Ne pas utiliser", "Nom du flux", "Port", "Je veux", "Adresse de l'autre PC",
      "Envoyer une sortie vers un autre PC", "Recevoir l'audio d'un autre PC", "Me rendre muet / audible dans Discord",
      "Discord muet", "Discord sourd", "Tout", "En direct", "Stream terminé", "Micro coupé", "Micro actif",
      "Je reviens activé", "De retour", "Scène chargée", "Le PC s'est réveillé",
      "OBS Studio, chat Twitch, Discord, webhooks et MQTT.", "Votre micro",
      "Mixage", "Faders liés, fondus doux et ducking quand vous parlez.", "Périphériques qui reviennent, sortie de veille, son de Windows, profils de sortie et périphériques de secours.", "Démarrage, langue, confidentialité, mises à jour, sauvegardes, performances et diagnostics.", "Outils", "Tous les outils de Sleekmeeter, à un clic. Ils sont aussi dans le menu ⋯ et les actions rapides (Ctrl+K).", "Outils micro", "Mixage et routage", "Configuration et réseau", "Dépannage", "Performances", "Performances…", "Profils de sortie…", "Périphériques de secours…",
    ]],
    es: ["Español", [
      "Ajustes", "Más acciones", "Entradas", "Salidas", "Escenas", "Apps", "Stream", "Mezcla", "Silenciar", "Solo", "Mono",
      "Acciones rápidas…", "Acciones rápidas", "Cerrar", "Cancelar", "Aplicar", "Atrás", "Guardar", "Quitar", "Borrar", "Sí", "No",
      "Abrir mezclador", "En directo", "Grabando", "Vuelvo", "Deshacer cambio",
      "Micrófono y mezcla", "Cadena del micro…", "Coach del micro…", "Escucharte…", "Balance juego / chat…", "Analizador de espectro…",
      "Quitar todos los solos", "Configurar", "Plantillas de configuración…", "Audio en red VBAN…", "Solución de problemas de audio",
      "Guía de configuración…", "Doctor de chasquidos…", "Historial de eventos de audio…", "Historial de niveles", "Reiniciar el motor de audio", "Diseño del mezclador",
      "Mostrar / ocultar nombres de dispositivos", "Mezclador simplificado", "Restablecer orden de canales", "Voicemeeter", "Mostrar ventana de Voicemeeter",
      "Opciones de Voicemeeter…",
      "Apariencia y diseño", "Mezclador y dispositivos", "Micrófono", "Streaming", "Controles y remoto", "Sistema y copia de seguridad",
      "Temas, animación, diseño del mezclador, panel de la bandeja y la superposición de volumen.",
      "Herramientas de mezcla, comportamiento de los faders, dispositivos de audio y recuperación de salidas.",
      "Tu micro, el aviso de micro silenciado, niveles, limpieza de ruido y procesamiento VST3.",
      "Vuelvo enseguida, salir en directo, sonoridad del stream y repetición instantánea.",
      "Atajos, controladores MIDI, Stream Deck y Sleekmeeter Remote.",
      "Inicio, idioma, privacidad, actualizaciones, copias de seguridad y diagnóstico.",
      "Resultados de búsqueda", "Buscar en los ajustes…",
      "Apariencia", "Movimiento del tema", "Sutil", "Completo", "Apps conectadas", "Grupos de faders vinculados", "Fundidos suaves",
      "Atenuar al hablar", "Modo streamer", "Modo stream: Vuelvo enseguida", "Salir en directo", "Repetición instantánea", "OBS Studio",
      "Comandos del chat de Twitch", "Cadena del micro y niveles", "Limpieza y plugins", "Dispositivos de audio", "Inicio",
      "Panel de volumen de la bandeja", "Salidas adicionales", "Orden de canales", "Superposición de volumen", "Privacidad",
      "Actualizaciones", "Atajos", "Controlador MIDI", "Stream Deck", "Sleekmeeter Remote", "Copias de seguridad", "Acerca de",
      "Idioma", "Audio en red VBAN", "Discord", "Webhooks y MQTT", "Plantillas de configuración", "Analizador de espectro",
      "Revisar mi configuración", "Doctor de chasquidos", "Coach del micro", "Grabadora", "Soundboard", "Novedades", "Abrir registro",
      "Buscar actualizaciones", "Guardar copia…", "Restaurar copia…", "Restablecer diseño", "Añadir atajo",
      "Iniciar Sleekmeeter con Windows", "Iniciar en la bandeja sin abrir la ventana",
      "Iniciar Voicemeeter si no está abierto", "Ocultar la ventana de Voicemeeter al iniciarse",
      "Bajar el resto del audio mientras hablas", "Filas (deslizadores horizontales)", "Columnas (deslizadores verticales)", "Tamaño",
      "Opacidad", "Diseño", "Mostrar en", "Cuando este habla", "O cuando estos hablan", "Bajar", "En", "Empieza en",
      "Escuchar", "Mantener picos", "Congelar", "Reanudar", "Flujos", "Configuración rápida", "Controlar otro PC", "Entrantes",
      "Salientes", "Configurar", "Añadir PC", "Añadir comando", "Comandos guardados", "Enviar", "Añadir webhook", "Enviar prueba",
      "Webhooks", "MQTT", "Broker", "Usuario", "Contraseña", "Prefijo de topics", "Mi micro", "ID de cliente", "Secreto de cliente",
      "Cerrar sesión en Discord", "Abrir plantilla…", "Comparte tu configuración", "Guardar como plantilla…", "Qué cambiará",
      "Esperar tras despertar", "Abrir VBAN…", "No usar", "Nombre del flujo", "Puerto", "Quiero", "Dirección del otro PC",
      "Enviar una salida a otro PC", "Recibir audio de otro PC", "Silenciarme / activarme en Discord",
      "Discord silenciado", "Discord ensordecido", "Todo", "En directo", "Stream terminado", "Micro silenciado", "Micro activo",
      "Vuelvo enseguida activado", "De vuelta", "Escena cargada", "El PC despertó",
      "OBS Studio, chat de Twitch, Discord, webhooks y MQTT.", "Tu micro",
      "Mezcla", "Faders vinculados, fundidos suaves y ducking al hablar.", "Dispositivos que vuelven, salida de suspensión, sonido de Windows, perfiles de salida y dispositivos de respaldo.", "Inicio, idioma, privacidad, actualizaciones, copias de seguridad, rendimiento y diagnóstico.", "Herramientas", "Todas las herramientas de Sleekmeeter, a un clic. También están en el menú ⋯ y en las acciones rápidas (Ctrl+K).", "Herramientas de micrófono", "Mezcla y enrutamiento", "Configuración y red", "Solución de problemas", "Rendimiento", "Rendimiento…", "Perfiles de salida…", "Dispositivos de respaldo…",
    ]],
    "pt-BR": ["Português (Brasil)", [
      "Configurações", "Mais ações", "Entradas", "Saídas", "Cenas", "Apps", "Live", "Mix", "Mudo", "Solo", "Mono",
      "Ações rápidas…", "Ações rápidas", "Fechar", "Cancelar", "Aplicar", "Voltar", "Salvar", "Remover", "Limpar", "Ligado", "Desligado",
      "Abrir mixer", "Ao vivo", "Gravando", "Já volto", "Desfazer alteração",
      "Microfone e mix", "Cadeia do microfone…", "Coach do microfone…", "Ouvir você mesmo…", "Equilíbrio jogo / chat…", "Analisador de espectro…",
      "Limpar todos os solos", "Configurar", "Modelos de configuração…", "Áudio em rede VBAN…", "Solução de problemas de áudio",
      "Guia de configuração…", "Doutor de estalos…", "Histórico de eventos de áudio…", "Histórico de níveis", "Reiniciar o motor de áudio", "Layout do mixer",
      "Mostrar / ocultar nomes dos dispositivos", "Mixer simplificado", "Redefinir ordem dos canais", "Voicemeeter", "Mostrar janela do Voicemeeter",
      "Opções do Voicemeeter…",
      "Aparência e layout", "Mixer e dispositivos", "Microfone", "Transmissão", "Controles e remoto", "Sistema e backup",
      "Temas, animação, layout do mixer, painel da bandeja e o indicador de volume.",
      "Ferramentas de mixagem, comportamento dos faders, dispositivos de áudio e recuperação de saídas.",
      "Seu microfone, o aviso de microfone mudo, níveis, limpeza de ruído e processamento VST3.",
      "Já volto, entrar ao vivo, loudness da live e replay instantâneo.",
      "Atalhos, controladores MIDI, Stream Deck e Sleekmeeter Remote.",
      "Inicialização, idioma, privacidade, atualizações, backups e diagnóstico.",
      "Resultados da busca", "Buscar nas configurações…",
      "Aparência", "Movimento do tema", "Sutil", "Completo", "Apps conectados", "Grupos de faders vinculados", "Transições suaves",
      "Abaixar ao falar", "Modo streamer", "Modo live: Já volto", "Entrar ao vivo", "Replay instantâneo", "OBS Studio",
      "Comandos do chat da Twitch", "Cadeia do microfone e níveis", "Limpeza e plugins", "Dispositivos de áudio", "Inicialização",
      "Painel de volume da bandeja", "Saídas extras", "Ordem dos canais", "Indicador de volume", "Privacidade",
      "Atualizações", "Atalhos", "Controlador MIDI", "Stream Deck", "Sleekmeeter Remote", "Backups", "Sobre",
      "Idioma", "Áudio em rede VBAN", "Discord", "Webhooks e MQTT", "Modelos de configuração", "Analisador de espectro",
      "Verificar minha configuração", "Doutor de estalos", "Coach do microfone", "Gravador", "Soundboard", "Novidades", "Abrir arquivo de log",
      "Procurar atualizações", "Salvar backup…", "Restaurar backup…", "Redefinir layout", "Adicionar atalho",
      "Iniciar o Sleekmeeter com o Windows", "Iniciar na bandeja sem abrir a janela",
      "Iniciar o Voicemeeter se não estiver aberto", "Ocultar a janela do Voicemeeter ao iniciar",
      "Abaixar os outros sons enquanto você fala", "Linhas (controles na horizontal)", "Colunas (controles na vertical)", "Tamanho",
      "Opacidade", "Layout", "Mostrar em", "Quando este falar", "Ou quando estes falarem", "Abaixar", "Em", "Começa em",
      "Ouvir", "Manter picos", "Congelar", "Retomar", "Fluxos", "Configuração rápida", "Controlar outro PC", "Entrada",
      "Saída", "Configurar", "Adicionar PC", "Adicionar comando", "Comandos salvos", "Enviar", "Adicionar webhook", "Enviar teste",
      "Webhooks", "MQTT", "Broker", "Usuário", "Senha", "Prefixo dos tópicos", "Meu microfone", "ID do cliente", "Segredo do cliente",
      "Sair do Discord", "Abrir modelo…", "Compartilhe sua configuração", "Salvar como modelo…", "O que vai mudar",
      "Esperar depois de acordar", "Abrir VBAN…", "Não usar", "Nome do fluxo", "Porta", "Eu quero", "Endereço do outro PC",
      "Enviar uma saída para outro PC", "Receber áudio de outro PC", "Ativar / desativar meu mudo no Discord",
      "Discord no mudo", "Discord surdo", "Tudo", "Entrou ao vivo", "Live encerrada", "Microfone no mudo", "Microfone ativo",
      "Já volto ligado", "De volta", "Cena carregada", "O PC acordou",
      "OBS Studio, chat da Twitch, Discord, webhooks e MQTT.", "Seu microfone",
      "Mixagem", "Faders vinculados, transições suaves e ducking ao falar.", "Dispositivos que voltam, saída da suspensão, som do Windows, perfis de saída e dispositivos reserva.", "Inicialização, idioma, privacidade, atualizações, backups, desempenho e diagnóstico.", "Ferramentas", "Todas as ferramentas do Sleekmeeter, a um clique. Elas também estão no menu ⋯ e nas ações rápidas (Ctrl+K).", "Ferramentas de microfone", "Mixagem e roteamento", "Configuração e rede", "Solução de problemas", "Desempenho", "Desempenho…", "Perfis de saída…", "Dispositivos reserva…",
    ]],
    ja: ["日本語", [
      "設定", "その他の操作", "入力", "出力", "シーン", "アプリ", "配信", "ミックス", "ミュート", "ソロ", "モノラル",
      "クイック操作…", "クイック操作", "閉じる", "キャンセル", "適用", "戻る", "保存", "削除", "クリア", "オン", "オフ",
      "ミキサーを開く", "配信中", "録音中", "離席中", "ミキサーの変更を元に戻す",
      "マイクとミックス", "マイクチェーン…", "マイクコーチ…", "自分の声を聞く…", "ゲーム / チャットのバランス…", "スペクトラムアナライザー…",
      "ソロをすべて解除", "セットアップ", "セットアップテンプレート…", "VBAN ネットワークオーディオ…", "オーディオのトラブルシューティング",
      "セットアップガイド…", "ノイズ診断…", "オーディオイベント履歴…", "レベル履歴", "オーディオエンジンを再起動", "ミキサーのレイアウト",
      "デバイス名の表示 / 非表示", "シンプルミキサー", "チャンネルの順番をリセット", "Voicemeeter", "Voicemeeter のウィンドウを表示",
      "Voicemeeter のオプション…",
      "外観とレイアウト", "ミキサーとデバイス", "マイク", "配信", "操作とリモート", "システムとバックアップ",
      "テーマ、アニメーション、ミキサーのレイアウト、トレイパネル、音量オーバーレイ。",
      "ミキシングツール、フェーダーの動作、オーディオデバイス、出力の復旧。",
      "自分のマイク、ミュート中の発話警告、レベル、ノイズ除去、VST3 処理。",
      "離席中、配信開始、配信のラウドネス、インスタントリプレイ。",
      "ショートカット、MIDI コントローラー、Stream Deck、Sleekmeeter Remote。",
      "起動、言語、プライバシー、アップデート、バックアップ、診断。",
      "検索結果", "設定を検索…",
      "外観", "テーマのモーション", "控えめ", "フル", "連携アプリ", "リンクしたフェーダーグループ", "なめらかなフェード",
      "トークオーバー・ダッキング", "配信者モード", "配信モード：離席中", "配信開始", "インスタントリプレイ", "OBS Studio",
      "Twitch チャットコマンド", "マイクチェーンとレベル", "ノイズ除去とプラグイン", "オーディオデバイス", "起動",
      "トレイの音量パネル", "追加の出力", "チャンネルの並び", "音量オーバーレイ", "プライバシー",
      "アップデート", "ショートカット", "MIDI コントローラー", "Stream Deck", "Sleekmeeter Remote", "バックアップ", "このアプリについて",
      "言語", "VBAN ネットワークオーディオ", "Discord", "Webhook と MQTT", "セットアップテンプレート", "スペクトラムアナライザー",
      "セットアップを確認", "ノイズ診断", "マイクコーチ", "レコーダー", "サウンドボード", "新機能", "ログファイルを開く",
      "アップデートを確認", "バックアップを保存…", "バックアップから復元…", "レイアウトをリセット", "ショートカットを追加",
      "Windows の起動時に Sleekmeeter を起動", "ウィンドウを開かずにトレイで起動",
      "Voicemeeter が起動していなければ起動", "起動時に Voicemeeter のウィンドウを隠す",
      "話している間はほかの音を下げる", "行（横向きのスライダー）", "列（縦向きのスライダー）", "サイズ",
      "不透明度", "レイアウト", "表示する画面", "このチャンネルが話したら", "またはこれらが話したら", "下げるもの", "下げる量", "開始レベル",
      "聞くデバイス", "ピークホールド", "一時停止", "再開", "ストリーム", "かんたん設定", "別の PC を操作", "受信",
      "送信", "設定する", "PC を追加", "コマンドを追加", "保存したコマンド", "送信", "Webhook を追加", "テスト送信",
      "Webhook", "MQTT", "ブローカー", "ユーザー名", "パスワード", "トピックのプレフィックス", "自分のマイク", "クライアント ID", "クライアントシークレット",
      "Discord からサインアウト", "テンプレートファイルを開く…", "セットアップを共有", "テンプレートとして保存…", "変更内容",
      "スリープ解除後の待ち時間", "VBAN を開く…", "使わない", "ストリーム名", "ポート", "やりたいこと", "相手の PC のアドレス",
      "出力を別の PC に送る", "別の PC から音声を受け取る", "Discord でミュート / ミュート解除",
      "Discord ミュート中", "Discord スピーカーミュート中", "すべて", "配信開始", "配信終了", "マイクをミュート", "マイクのミュート解除",
      "離席中オン", "配信に復帰", "シーンを読み込み", "PC がスリープから復帰",
      "OBS Studio、Twitch チャット、Discord、Webhook、MQTT。", "自分のマイク",
      "ミキシング", "リンクしたフェーダー、スムーズなフェード、話している間のダッキング。", "デバイスの復帰、スリープからの復帰、Windows のサウンド、出力プロファイルと代替デバイス。", "起動、言語、プライバシー、アップデート、バックアップ、パフォーマンス、診断。", "ツール", "Sleekmeeter のすべてのツールにワンクリックで。⋯ メニューとクイックアクション (Ctrl+K) にもあります。", "マイクツール", "ミキシングとルーティング", "セットアップとネットワーク", "トラブルシューティング", "パフォーマンス", "パフォーマンス…", "出力プロファイル…", "代替デバイス…",
    ]],
  };

  const NAMES = { en: "English" };
  for (const [code, [name, list]] of Object.entries(LANGS)) {
    NAMES[code] = name;
    if (list.length !== KEYS.length) console.warn(`i18n: ${code} has ${list.length} strings for ${KEYS.length} keys`);
  }
  const extra = {};
  const ATTRS = ["placeholder", "title", "aria-label"];
  let dict = null;
  let current = "en";
  // node → { orig, shown } so the English comes back when the language changes, and so a
  // change the app makes is told apart from one this file made.
  const textState = new WeakMap();
  const attrState = new WeakMap();

  function build(code) {
    if (!LANGS[code] && !extra[code]) return null;
    const map = new Map();
    if (LANGS[code]) KEYS.forEach((k, i) => { if (LANGS[code][1][i]) map.set(k, LANGS[code][1][i]); });
    for (const [k, v] of Object.entries(extra[code] || {})) if (typeof v === "string" && v) map.set(k, v);
    return map;
  }
  function t(text) {
    if (!dict || !text) return text;
    const trimmed = text.trim();
    const hit = dict.get(trimmed);
    if (!hit) return text;
    const start = text.indexOf(trimmed);
    return text.slice(0, start) + hit + text.slice(start + trimmed.length);
  }
  const skip = (el) => !el || el.closest?.("script, style, textarea, [data-no-i18n], .meter, .readout, .db, output, code, kbd");

  function doText(node) {
    const st = textState.get(node);
    if (st && node.data === st.shown) return;
    const orig = node.data;
    if (!orig.trim() || orig.length > 200) { textState.delete(node); return; }
    const shown = t(orig);
    if (shown !== orig) {
      textState.set(node, { orig, shown });
      node.data = shown;
    } else textState.delete(node);
  }
  function doAttrs(el) {
    let st = attrState.get(el);
    for (const a of ATTRS) {
      const v = el.getAttribute(a);
      if (v == null) continue;
      if (st && st[a] && st[a].shown === v) continue;
      const shown = t(v);
      if (shown !== v) {
        st = st || {};
        st[a] = { orig: v, shown };
        attrState.set(el, st);
        el.setAttribute(a, shown);
      }
    }
  }
  function walk(root) {
    if (!root) return;
    if (root.nodeType === 3) { if (!skip(root.parentElement)) doText(root); return; }
    if (root.nodeType !== 1 || skip(root)) return;
    doAttrs(root);
    const w = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
      acceptNode: (n) => (n.nodeType === 1 && skip(n) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
    });
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      if (n.nodeType === 3) doText(n);
      else doAttrs(n);
    }
  }
  // Put the English back everywhere (before switching to another language).
  function restore(root) {
    const w = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
    for (let n = w.currentNode; n; n = w.nextNode()) {
      if (n.nodeType === 3) {
        const st = textState.get(n);
        if (st && n.data === st.shown) n.data = st.orig;
        textState.delete(n);
      } else {
        const st = attrState.get(n);
        if (st) for (const [a, v] of Object.entries(st)) if (n.getAttribute(a) === v.shown) n.setAttribute(a, v.orig);
        attrState.delete(n);
      }
    }
  }
  const observer = new MutationObserver((list) => {
    for (const m of list) {
      if (m.type === "characterData") { if (!skip(m.target.parentElement)) doText(m.target); }
      else if (m.type === "attributes") { if (!skip(m.target)) doAttrs(m.target); }
      else for (const n of m.addedNodes) walk(n);
    }
  });

  function detect() {
    for (const want of navigator.languages || [navigator.language || "en"]) {
      const lc = String(want).toLowerCase();
      const code = Object.keys(NAMES).find((c) => c.toLowerCase() === lc) || Object.keys(NAMES).find((c) => lc.split("-")[0] === c.toLowerCase().split("-")[0]);
      if (code) return code;
    }
    return "en";
  }
  function use(code) {
    const want = code || detect();
    const next = want === "en" ? null : build(want);
    observer.disconnect();
    restore(document.body);
    dict = next;
    current = next ? want : "en";
    document.documentElement.lang = current;
    if (dict) {
      walk(document.body);
      observer.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRS });
    }
    return current;
  }
  function extend(code, words) {
    if (!code || !words || typeof words !== "object") return;
    extra[code] = Object.assign(extra[code] || {}, words);
    if (!NAMES[code]) NAMES[code] = String(words["@name"] || code);
  }

  window.SleekI18n = {
    use, detect, extend, t,
    current: () => current,
    label: (code) => NAMES[code] || code,
    languages: () => Object.entries(NAMES),
    keys: () => KEYS.slice(),
  };
})();
