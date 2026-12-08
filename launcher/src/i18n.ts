export type Locale = "en" | "pt-BR" | "es";

export interface LauncherDict {
  brandSub: string;
  rail: {
    play: string;
    mods: string;
    studio: string;
    import: string;
    config: string;
  };
  tabs: {
    profiles: string;
    modHub: string;
    modStudio: string;
    importFighter: string;
    protocol: string;
  };
  actions: {
    play: string;
    launching: string;
    inGame: string;
    newProfile: string;
    duplicate: string;
    rename: string;
    delete: string;
    save: string;
    refresh: string;
    moveUp: string;
    moveDown: string;
    enable: string;
    disable: string;
    install: string;
    installed: string;
    installing: string;
    runImport: string;
    executeUri: string;
    checkUpdates: string;
    exportKpack: string;
    previewAudio: string;
    discord: string;
  };
  auth: {
    accountBtn: string;
    modalTitle: string;
    tabSignIn: string;
    tabSignUp: string;
    tabRecover: string;
    email: string;
    password: string;
    displayName: string;
    submitSignIn: string;
    submitSignUp: string;
    submitRecover: string;
    submitting: string;
    continueGoogle: string;
    guestOffline: string;
    guestActiveStatus: string;
    signedOutStatus: string;
    signOut: string;
    guestBadge: string;
    cloudBadge: string;
    close: string;
    googleHint: string;
    recoverySent: string;
    confirmEmailNotice: string;
    errors: {
      invalid_credentials: string;
      email_not_confirmed: string;
      email_already_registered: string;
      google_disabled: string;
      weak_password: string;
      rate_limited: string;
      network_error: string;
      timeout: string;
      unknown: string;
    };
  };
  studio: {
    title: string;
    subtitle: string;
    modeFighter: string;
    modeArena: string;
    modeRules: string;
    modIdLabel: string;
    modNameLabel: string;
    authorLabel: string;
    glbPickerLabel: string;
    archetypeLabel: string;
    hpLabel: string;
    speedLabel: string;
    jumpLabel: string;
    gravityLabel: string;
    hitboxTitle: string;
    moveNameLabel: string;
    startupLabel: string;
    activeLabel: string;
    recoveryLabel: string;
    damageLabel: string;
    reachLabel: string;
    radiusLabel: string;
    audioVfxTitle: string;
    sfxPickerLabel: string;
    bgmPickerLabel: string;
    vfxPrimaryLabel: string;
    vfxSecondaryLabel: string;
    arenaRadiusLabel: string;
    arenaShapeLabel: string;
    rulesPresetLabel: string;
    rulesHpScaleLabel: string;
    rulesDmgScaleLabel: string;
    rulesGravScaleLabel: string;
    rulesOneHitLabel: string;
    rulesInfKairosLabel: string;
    exportSuccessTitle: string;
    movesListTitle: string;
    addMoveBtn: string;
    removeMoveBtn: string;
    moveIdLabel: string;
    moveButtonLabel: string;
    moveKindLabel: string;
    meterCostLabel: string;
    flagLauncher: string;
    flagGroundBounce: string;
    flagAntiAir: string;
    flagGuardBreak: string;
    cancelIntoLabel: string;
    testTrainingBtn: string;
    testTrainingNeedExport: string;
  };
  hero: {
    activeLayers: string;
    copyHash: string;
    copiedHash: string;
    vfsTitle: string;
    playSubtitle: string;
    technicalDetails: string;
    modsActive: string;
    profileSelectLabel: string;
    statusReady: string;
    statusLaunching: string;
    statusRunning: string;
    fighterLabel: string;
    launchSuccess: string;
    gameReturned: string;
    alreadyRunning: string;
    trainingLaunched: string;
    autoSaved: string;
  };
  labels: {
    language: string;
    activeProfile: string;
    profilesTitle: string;
    profileName: string;
    logicBlake3: string;
    modOrder: string;
    priority: string;
    modId: string;
    modType: string;
    status: string;
    controlsCol: string;
    logicBadge: string;
    cosmeticBadge: string;
    hubIndexUrl: string;
    searchMods: string;
    allTypes: string;
    allCategories: string;
    catFighter: string;
    catArena: string;
    catBgm: string;
    catSfxVfx: string;
    examplesBannerTitle: string;
    examplesBannerHint: string;
    importTitle: string;
    glbPath: string;
    fighterId: string;
    outputDir: string;
    importHint: string;
    uriTitle: string;
    uriInput: string;
    uriHint: string;
    updaterTitle: string;
    updateUpToDate: string;
    updateAvailable: string;
    updateOffline: string;
    noModsInProfile: string;
    installedModsTitle: string;
    addModToProfile: string;
    ready: string;
    previewMode: string;
    runtimeNativeBadge: string;
    runtimePreviewBadge: string;
  };
}

const EN: LauncherDict = {
  brandSub: "3D Fighting Arena",
  rail: {
    play: "PLAY",
    mods: "MODS",
    studio: "STUDIO",
    import: "IMPORT",
    config: "CONFIG",
  },
  tabs: {
    profiles: "Play",
    modHub: "Mod Hub",
    modStudio: "Mod Studio",
    importFighter: "Import Fighter",
    protocol: "Settings & Links",
  },
  actions: {
    play: "PLAY",
    launching: "LAUNCHING...",
    inGame: "IN GAME",
    newProfile: "NEW",
    duplicate: "DUPLICATE",
    rename: "RENAME",
    delete: "DELETE",
    save: "SAVE ORDER",
    refresh: "SYNC ALL",
    moveUp: "UP",
    moveDown: "DOWN",
    enable: "ENABLE",
    disable: "DISABLE",
    install: "INSTALL .KPACK",
    installed: "INSTALLED",
    installing: "INSTALLING...",
    runImport: "GENERATE MOD",
    executeUri: "DISPATCH URI",
    checkUpdates: "CHECK UPDATES",
    exportKpack: "VALIDATE & EXPORT .KPACK",
    previewAudio: "PREVIEW AUDIO",
    discord: "DISCORD",
  },
  auth: {
    accountBtn: "ACCOUNT",
    modalTitle: "UNIFIED KAIROS ACCOUNT",
    tabSignIn: "SIGN IN",
    tabSignUp: "CREATE ACCOUNT",
    tabRecover: "RECOVER",
    email: "EMAIL",
    password: "PASSWORD",
    displayName: "FIGHTER TAG (--user)",
    submitSignIn: "SIGN IN",
    submitSignUp: "CREATE ACCOUNT",
    submitRecover: "SEND RECOVERY EMAIL",
    submitting: "AUTHENTICATING...",
    continueGoogle: "CONTINUE WITH GOOGLE (OAUTH)",
    guestOffline: "GUEST MODE (OFFLINE)",
    guestActiveStatus: "Guest active",
    signedOutStatus: "Signed out",
    signOut: "SIGN OUT",
    guestBadge: "OFFLINE GUEST",
    cloudBadge: "SUPABASE",
    close: "CLOSE",
    googleHint: "Set VITE_SUPABASE_URL & VITE_SUPABASE_ANON_KEY to enable Google OAuth.",
    recoverySent: "Recovery email dispatched cleanly.",
    confirmEmailNotice: "Account created! Confirm your email before signing in.",
    errors: {
      invalid_credentials: "Incorrect email or password.",
      email_not_confirmed: "Check your inbox to confirm your email first.",
      email_already_registered: "This email is already registered.",
      google_disabled: "Google sign-in is disabled on this project.",
      weak_password: "Password must be at least 6 characters.",
      rate_limited: "Too many attempts. Wait a moment and try again.",
      network_error: "No connection to server. Check your internet.",
      timeout: "Authentication timed out. Please try again.",
      unknown: "Could not authenticate. Check your credentials.",
    },
  },
  studio: {
    title: "Mod Studio",
    subtitle: "Build custom Fighters (.glb + moves + SFX/BGM/VFX), Arenas, or Rules and export .kpack files.",
    modeFighter: "FIGHTER (.GLB)",
    modeArena: "ARENA (.TOML)",
    modeRules: "RULES (rules.toml)",
    modIdLabel: "MOD ID (SLUG)",
    modNameLabel: "DISPLAY NAME",
    authorLabel: "AUTHOR",
    glbPickerLabel: "SELECT .GLB MODEL",
    archetypeLabel: "ARCHETYPE TEMPLATE",
    hpLabel: "MAX HP",
    speedLabel: "RUN SPEED (UNIT/F)",
    jumpLabel: "JUMP VELOCITY",
    gravityLabel: "GRAVITY",
    hitboxTitle: "PRIMARY SIGNATURE MOVE & HITBOX",
    moveNameLabel: "MOVE NAME",
    startupLabel: "STARTUP (F)",
    activeLabel: "ACTIVE (F)",
    recoveryLabel: "RECOVERY (F)",
    damageLabel: "DAMAGE",
    reachLabel: "REACH (M)",
    radiusLabel: "CAPSULE RADIUS (M)",
    audioVfxTitle: "AUDIO PREVIEW & VFX PALETTE",
    sfxPickerLabel: "HIT SFX (.OGG / .WAV)",
    bgmPickerLabel: "BATTLE BGM (.OGG / .WAV)",
    vfxPrimaryLabel: "VFX PRIMARY HEX",
    vfxSecondaryLabel: "VFX SECONDARY HEX",
    arenaRadiusLabel: "ARENA BOUNDARY RADIUS (M)",
    arenaShapeLabel: "STAGE GEOMETRY",
    rulesPresetLabel: "RULESET TEMPLATE",
    rulesHpScaleLabel: "HP SCALE",
    rulesDmgScaleLabel: "DAMAGE SCALE",
    rulesGravScaleLabel: "GRAVITY SCALE",
    rulesOneHitLabel: "1-HIT KO",
    rulesInfKairosLabel: "INFINITE KAIROS",
    exportSuccessTitle: "VALIDATED & EXPORTED .KPACK",
    movesListTitle: "FIGHTER MOVESET & CANCEL CHAINS",
    addMoveBtn: "+ ADD MOVE",
    removeMoveBtn: "REMOVE MOVE",
    moveIdLabel: "MOVE ID",
    moveButtonLabel: "TRIGGER BUTTON",
    moveKindLabel: "MOVE KIND",
    meterCostLabel: "KAIROS COST (0/25/100)",
    flagLauncher: "Launcher",
    flagGroundBounce: "Ground Bounce",
    flagAntiAir: "Anti-Air",
    flagGuardBreak: "Guard Break",
    cancelIntoLabel: "CANCEL CHAINS (HIT -> NEXT MOVE)",
    testTrainingBtn: "TEST IN TRAINING MODE",
    testTrainingNeedExport: "Export .kpack first to test this fighter in 3D Training Mode.",
  },
  hero: {
    activeLayers: "ACTIVE MODS",
    copyHash: "COPY HASH",
    copiedHash: "COPIED",
    vfsTitle: "Profile Mods",
    playSubtitle: "Pick your mod profile, sign in or play as guest, and enter the arena.",
    technicalDetails: "Technical Details",
    modsActive: "mods active",
    profileSelectLabel: "Active Profile",
    statusReady: "READY",
    statusLaunching: "STARTING ENGINE",
    statusRunning: "KAIROS RUNNING",
    fighterLabel: "FIGHTER",
    launchSuccess: "KAIROS launched — launcher minimized.",
    gameReturned: "Session ended — welcome back.",
    alreadyRunning: "KAIROS is already running.",
    trainingLaunched: "Training Mode launched.",
    autoSaved: "Profile order saved.",
  },
  labels: {
    language: "LOCALE",
    activeProfile: "ACTIVE PROFILE",
    profilesTitle: "PROFILE ROSTER",
    profileName: "PROFILE NAME",
    logicBlake3: "LOGIC BLAKE3",
    modOrder: "VFS PRIORITY ORDER (TOP MOUNTS OVER BOTTOM)",
    priority: "PRIORITY",
    modId: "MOD ID",
    modType: "ISOLATION",
    status: "STATE",
    controlsCol: "CONTROLS",
    logicBadge: "LOGIC MOD",
    cosmeticBadge: "COSMETIC 100%",
    hubIndexUrl: "MOD HUB INDEX URL",
    searchMods: "SEARCH FIGHTERS, ARENAS, BGM, SFX/VFX...",
    allTypes: "ALL TYPES",
    allCategories: "ALL CATEGORIES",
    catFighter: "FIGHTERS",
    catArena: "ARENAS",
    catBgm: "SOUNDTRACK (BGM)",
    catSfxVfx: "AUDIO & VFX",
    examplesBannerTitle: "READY-TO-USE .KPACK EXAMPLES",
    examplesBannerHint: "Install any soundtrack, fighter template, or arena cleanly without altering online hashes.",
    importTitle: "AUTO-IMPORTER (.GLB -> .KPACK)",
    glbPath: "SOURCE .GLB MODEL PATH",
    fighterId: "TARGET FIGHTER ID",
    outputDir: "OUTPUT MOD DIRECTORY",
    importHint: "Runs kairos-import-fighter directly and scaffolds manifest.toml + fighter.toml + visuals.toml + anim_map.toml.",
    uriTitle: "DEEP LINK URI DISPATCHER",
    uriInput: "KAIROS:// URI",
    uriHint: "Handles kairos://lobby/<room> and kairos://install/<slug> directly from your browser.",
    updaterTitle: "ENGINE AUTO-UPDATER",
    updateUpToDate: "UP TO DATE",
    updateAvailable: "UPDATE AVAILABLE",
    updateOffline: "OFFLINE / SKIPPED",
    noModsInProfile: "NO MODS CONFIGURED IN THIS PROFILE",
    installedModsTitle: "LOCAL MODS DETECTED",
    addModToProfile: "MOUNT TO PROFILE",
    ready: "Ready to play",
    previewMode: "Web preview",
    runtimeNativeBadge: "DESKTOP NATIVE (TAURI)",
    runtimePreviewBadge: "BROWSER PREVIEW (NO DISK IPC)",
  },
};

const PT_BR: LauncherDict = {
  brandSub: "Arena de Luta 3D",
  rail: {
    play: "JOGAR",
    mods: "MODS",
    studio: "STUDIO",
    import: "IMPORTAR",
    config: "CONFIG",
  },
  tabs: {
    profiles: "Jogar",
    modHub: "Hub de Mods",
    modStudio: "Mod Studio",
    importFighter: "Importar Lutador",
    protocol: "Opções e Links",
  },
  actions: {
    play: "JOGAR",
    launching: "ABRINDO...",
    inGame: "EM EXECUÇÃO",
    newProfile: "NOVO",
    duplicate: "DUPLICAR",
    rename: "RENOMEAR",
    delete: "EXCLUIR",
    save: "SALVAR ORDEM",
    refresh: "ATUALIZAR",
    moveUp: "SUBIR",
    moveDown: "DESCER",
    enable: "ATIVAR",
    disable: "DESATIVAR",
    install: "INSTALAR .KPACK",
    installed: "INSTALADO",
    installing: "INSTALANDO...",
    runImport: "GERAR MOD",
    executeUri: "DISPARAR URI",
    checkUpdates: "BUSCAR UPDATES",
    exportKpack: "VALIDAR & EXPORTAR .KPACK",
    previewAudio: "OUVIR AUDIO",
    discord: "DISCORD",
  },
  auth: {
    accountBtn: "CONTA",
    modalTitle: "CONTA UNIFICADA KAIROS",
    tabSignIn: "ENTRAR",
    tabSignUp: "CRIAR CONTA",
    tabRecover: "RECUPERAR",
    email: "E-MAIL",
    password: "SENHA",
    displayName: "APELIDO (--user)",
    submitSignIn: "ENTRAR",
    submitSignUp: "CRIAR CONTA",
    submitRecover: "ENVIAR LINK DE RECUPERACAO",
    submitting: "AUTENTICANDO...",
    continueGoogle: "CONTINUAR COM GOOGLE (OAUTH)",
    guestOffline: "MODO CONVIDADO (OFFLINE)",
    guestActiveStatus: "Convidado ativo",
    signedOutStatus: "Sessao encerrada",
    signOut: "SAIR",
    guestBadge: "CONVIDADO",
    cloudBadge: "SUPABASE",
    close: "FECHAR",
    googleHint: "Configure VITE_SUPABASE_URL e VITE_SUPABASE_ANON_KEY para habilitar Google OAuth.",
    recoverySent: "Instrucoes enviadas para o e-mail.",
    confirmEmailNotice: "Conta criada! Confirme seu e-mail na caixa de entrada antes de entrar.",
    errors: {
      invalid_credentials: "E-mail ou senha incorretos.",
      email_not_confirmed: "Verifique sua caixa de entrada para confirmar o e-mail.",
      email_already_registered: "Este e-mail ja esta cadastrado.",
      google_disabled: "Login com Google desativado neste projeto.",
      weak_password: "A senha deve ter pelo menos 6 caracteres.",
      rate_limited: "Muitas tentativas. Aguarde um instante e tente de novo.",
      network_error: "Sem conexao com o servidor. Verifique sua internet.",
      timeout: "Tempo esgotado ao autenticar. Tente novamente.",
      unknown: "Nao foi possivel autenticar. Confira os dados.",
    },
  },
  studio: {
    title: "Mod Studio",
    subtitle: "Crie Lutadores (.glb + golpes + áudio/VFX), Arenas ou Regras e exporte arquivos .kpack.",
    modeFighter: "LUTADOR (.GLB)",
    modeArena: "ARENA (.TOML)",
    modeRules: "REGRAS (rules.toml)",
    modIdLabel: "ID DO MOD (SLUG)",
    modNameLabel: "NOME EXIBIDO",
    authorLabel: "AUTOR",
    glbPickerLabel: "SELECIONAR MODELO .GLB",
    archetypeLabel: "ARQUETIPO BASE",
    hpLabel: "HP MAXIMO",
    speedLabel: "VELOCIDADE (UN/F)",
    jumpLabel: "PULO",
    gravityLabel: "GRAVIDADE",
    hitboxTitle: "GOLPE PRINCIPAL & HITBOX",
    moveNameLabel: "NOME DO GOLPE",
    startupLabel: "STARTUP (F)",
    activeLabel: "ATIVO (F)",
    recoveryLabel: "RECOVERY (F)",
    damageLabel: "DANO",
    reachLabel: "ALCANCE (M)",
    radiusLabel: "RAIO CAPSULA (M)",
    audioVfxTitle: "PREVIA DE AUDIO & CORES VFX",
    sfxPickerLabel: "SFX DE IMPACTO (.OGG / .WAV)",
    bgmPickerLabel: "MUSICA DE LUTA (.OGG / .WAV)",
    vfxPrimaryLabel: "VFX COR PRIMARIA",
    vfxSecondaryLabel: "VFX COR SECUNDARIA",
    arenaRadiusLabel: "RAIO DA ARENA (M)",
    arenaShapeLabel: "FORMATO DA ARENA",
    rulesPresetLabel: "MODELO DE REGRAS",
    rulesHpScaleLabel: "ESCALA DE HP",
    rulesDmgScaleLabel: "ESCALA DE DANO",
    rulesGravScaleLabel: "ESCALA DE GRAVIDADE",
    rulesOneHitLabel: "1-HIT KO",
    rulesInfKairosLabel: "KAIROS INFINITO",
    exportSuccessTitle: ".KPACK VALIDADO E EXPORTADO",
    movesListTitle: "GOLPES DO LUTADOR & CADEIAS DE CANCEL",
    addMoveBtn: "+ ADICIONAR GOLPE",
    removeMoveBtn: "REMOVER GOLPE",
    moveIdLabel: "ID DO GOLPE",
    moveButtonLabel: "BOTAO GATILHO",
    moveKindLabel: "TIPO DO GOLPE",
    meterCostLabel: "CUSTO KAIROS (0/25/100)",
    flagLauncher: "Launcher",
    flagGroundBounce: "Ground Bounce",
    flagAntiAir: "Antiaereo",
    flagGuardBreak: "Quebra de Guarda",
    cancelIntoLabel: "CADEIA DE CANCEL (HIT -> PROXIMO)",
    testTrainingBtn: "TESTAR NO MODO TREINO",
    testTrainingNeedExport: "Exporte o .kpack primeiro para testar este lutador no Treino 3D.",
  },
  hero: {
    activeLayers: "MODS ATIVOS",
    copyHash: "COPIAR HASH",
    copiedHash: "COPIADO",
    vfsTitle: "Mods do Perfil",
    playSubtitle: "Escolha seu perfil de mods, entre na conta ou jogue como convidado e vá para a arena.",
    technicalDetails: "Detalhes Técnicos",
    modsActive: "mods ativos",
    profileSelectLabel: "Perfil Ativo",
    statusReady: "PRONTO",
    statusLaunching: "INICIANDO ENGINE",
    statusRunning: "KAIROS EM EXECUÇÃO",
    fighterLabel: "JOGADOR",
    launchSuccess: "KAIROS iniciado — launcher minimizado.",
    gameReturned: "Sessão encerrada — bem-vindo de volta.",
    alreadyRunning: "KAIROS já está em execução.",
    trainingLaunched: "Modo Treino iniciado.",
    autoSaved: "Ordem do perfil salva.",
  },
  labels: {
    language: "IDIOMA",
    activeProfile: "PERFIL ATIVO",
    profilesTitle: "PERFIS DISPONIVEIS",
    profileName: "NOME DO PERFIL",
    logicBlake3: "BLAKE3 LOGICO",
    modOrder: "ORDEM DO VFS (ACIMA SOBRESCREVE ABAIXO)",
    priority: "PRIORIDADE",
    modId: "MOD ID",
    modType: "ISOLAMENTO",
    status: "ESTADO",
    controlsCol: "CONTROLES",
    logicBadge: "MOD LOGICO",
    cosmeticBadge: "COSMETICO 100%",
    hubIndexUrl: "URL DO INDICE DO HUB",
    searchMods: "BUSCAR LUTADORES, ARENAS, BGM, SFX/VFX...",
    allTypes: "TODOS OS TIPOS",
    allCategories: "TODAS AS CATEGORIAS",
    catFighter: "LUTADORES",
    catArena: "ARENAS",
    catBgm: "TRILHA SONORA (BGM)",
    catSfxVfx: "SONS & VFX",
    examplesBannerTitle: "MODS DE EXEMPLO (.KPACK) PRONTOS",
    examplesBannerHint: "Instale trilhas, lutadores e arenas com um clique sem alterar o hash logico.",
    importTitle: "AUTO-IMPORTER (.GLB -> .KPACK)",
    glbPath: "CAMINHO DO ARQUIVO .GLB",
    fighterId: "ID DO LUTADOR",
    outputDir: "PASTA DE SAIDA",
    importHint: "Executa kairos-import-fighter e gera manifest.toml, fighter.toml, visuals.toml e anim_map.toml automaticamente.",
    uriTitle: "DESPACHANTE DE PROTOCOLO KAIROS://",
    uriInput: "URI KAIROS://",
    uriHint: "Abre salas de fliperama (kairos://lobby/...) ou instala mods do site (kairos://install/...).",
    updaterTitle: "ATUALIZADOR DO LAUNCHER",
    updateUpToDate: "ATUALIZADO",
    updateAvailable: "ATUALIZACAO DISPONIVEL",
    updateOffline: "OFFLINE / IGNORADO",
    noModsInProfile: "NENHUM MOD MONTADO NESTE PERFIL",
    installedModsTitle: "MODS LOCAIS DETECTADOS",
    addModToProfile: "MONTAR NO PERFIL",
    ready: "Pronto para jogar",
    previewMode: "Preview web",
    runtimeNativeBadge: "MODO DESKTOP NATIVO (TAURI)",
    runtimePreviewBadge: "PREVIEW NAVEGADOR (SEM DISCO LOCAL)",
  },
};

const ES: LauncherDict = {
  brandSub: "Arena de Lucha 3D",
  rail: {
    play: "JUGAR",
    mods: "MODS",
    studio: "STUDIO",
    import: "IMPORTAR",
    config: "CONFIG",
  },
  tabs: {
    profiles: "Jugar",
    modHub: "Hub de Mods",
    modStudio: "Mod Studio",
    importFighter: "Importar Luchador",
    protocol: "Opciones y Enlaces",
  },
  actions: {
    play: "JUGAR",
    launching: "INICIANDO...",
    inGame: "EN JUEGO",
    newProfile: "NUEVO",
    duplicate: "DUPLICAR",
    rename: "RENOMBRAR",
    delete: "ELIMINAR",
    save: "GUARDAR ORDEN",
    refresh: "ACTUALIZAR",
    moveUp: "SUBIR",
    moveDown: "BAJAR",
    enable: "ACTIVAR",
    disable: "DESACTIVAR",
    install: "INSTALAR .KPACK",
    installed: "INSTALADO",
    installing: "INSTALANDO...",
    runImport: "GENERAR MOD",
    executeUri: "EJECUTAR URI",
    checkUpdates: "BUSCAR UPDATES",
    exportKpack: "VALIDAR & EXPORTAR .KPACK",
    previewAudio: "ESCUCHAR AUDIO",
    discord: "DISCORD",
  },
  auth: {
    accountBtn: "CUENTA",
    modalTitle: "CUENTA UNIFICADA KAIROS",
    tabSignIn: "ENTRAR",
    tabSignUp: "CREAR CUENTA",
    tabRecover: "RECUPERAR",
    email: "CORREO",
    password: "CONTRASENA",
    displayName: "APODO (--user)",
    submitSignIn: "ENTRAR",
    submitSignUp: "CREAR CUENTA",
    submitRecover: "ENVIAR ENLACE DE RECUPERACION",
    submitting: "AUTENTICANDO...",
    continueGoogle: "CONTINUAR CON GOOGLE (OAUTH)",
    guestOffline: "MODO INVITADO (OFFLINE)",
    guestActiveStatus: "Invitado activo",
    signedOutStatus: "Sesion cerrada",
    signOut: "SALIR",
    guestBadge: "INVITADO",
    cloudBadge: "SUPABASE",
    close: "CERRAR",
    googleHint: "Configura VITE_SUPABASE_URL y VITE_SUPABASE_ANON_KEY para habilitar Google OAuth.",
    recoverySent: "Instrucciones enviadas al correo.",
    confirmEmailNotice: "Cuenta creada! Confirma tu correo antes de iniciar sesion.",
    errors: {
      invalid_credentials: "Correo o contrasena incorrectos.",
      email_not_confirmed: "Revisa tu correo para confirmar la cuenta antes de entrar.",
      email_already_registered: "Este correo ya esta registrado.",
      google_disabled: "Inicio con Google deshabilitado en este proyecto.",
      weak_password: "La contrasena debe tener al menos 6 caracteres.",
      rate_limited: "Demasiados intentos. Espera un momento e intentalo de nuevo.",
      network_error: "Sin conexion con el servidor. Verifica tu internet.",
      timeout: "Tiempo de espera agotado. Intentalo de nuevo.",
      unknown: "No se pudo autenticar. Verifica tus datos.",
    },
  },
  studio: {
    title: "Mod Studio",
    subtitle: "Crea Luchadores (.glb + golpes + audio/VFX), Arenas o Reglas y exporta archivos .kpack.",
    modeFighter: "LUCHADOR (.GLB)",
    modeArena: "ARENA (.TOML)",
    modeRules: "REGLAS (rules.toml)",
    modIdLabel: "ID DEL MOD (SLUG)",
    modNameLabel: "NOMBRE MOSTRADO",
    authorLabel: "AUTOR",
    glbPickerLabel: "SELECCIONAR MODELO .GLB",
    archetypeLabel: "ARQUETIPO BASE",
    hpLabel: "HP MAXIMO",
    speedLabel: "VELOCIDAD (UN/F)",
    jumpLabel: "SALTO",
    gravityLabel: "GRAVEDAD",
    hitboxTitle: "GOLPE PRINCIPAL & HITBOX",
    moveNameLabel: "NOMBRE DEL GOLPE",
    startupLabel: "STARTUP (F)",
    activeLabel: "ACTIVO (F)",
    recoveryLabel: "RECOVERY (F)",
    damageLabel: "DANO",
    reachLabel: "ALCANCE (M)",
    radiusLabel: "RADIO CAPSULA (M)",
    audioVfxTitle: "VISTA PREVIA AUDIO & COLORES VFX",
    sfxPickerLabel: "SFX DE IMPACTO (.OGG / .WAV)",
    bgmPickerLabel: "MUSICA DE COMBATE (.OGG / .WAV)",
    vfxPrimaryLabel: "VFX COLOR PRIMARIO",
    vfxSecondaryLabel: "VFX COLOR SECUNDARIO",
    arenaRadiusLabel: "RADIO DE LA ARENA (M)",
    arenaShapeLabel: "GEOMETRIA",
    rulesPresetLabel: "PLANTILLA DE REGLAS",
    rulesHpScaleLabel: "ESCALA HP",
    rulesDmgScaleLabel: "ESCALA DANO",
    rulesGravScaleLabel: "ESCALA GRAVEDAD",
    rulesOneHitLabel: "1-HIT KO",
    rulesInfKairosLabel: "KAIROS INFINITO",
    exportSuccessTitle: ".KPACK VALIDADO Y EXPORTADO",
    movesListTitle: "LISTA DE GOLPES Y CADENAS DE CANCEL",
    addMoveBtn: "+ ANADIR GOLPE",
    removeMoveBtn: "ELIMINAR GOLPE",
    moveIdLabel: "ID DEL GOLPE",
    moveButtonLabel: "BOTON GATILLO",
    moveKindLabel: "TIPO DE GOLPE",
    meterCostLabel: "COSTE KAIROS (0/25/100)",
    flagLauncher: "Launcher",
    flagGroundBounce: "Ground Bounce",
    flagAntiAir: "Antiaereo",
    flagGuardBreak: "Rompeguardia",
    cancelIntoLabel: "CADENA DE CANCEL (HIT -> SIGUIENTE)",
    testTrainingBtn: "PROBAR EN ENTRENAMIENTO",
    testTrainingNeedExport: "Exporta el .kpack primero para probar este luchador en Entrenamiento 3D.",
  },
  hero: {
    activeLayers: "MODS ACTIVOS",
    copyHash: "COPIAR HASH",
    copiedHash: "COPIADO",
    vfsTitle: "Mods del Perfil",
    playSubtitle: "Elige tu perfil de mods, inicia sesión o juega como invitado y entra a la arena.",
    technicalDetails: "Detalles Técnicos",
    modsActive: "mods activos",
    profileSelectLabel: "Perfil Activo",
    statusReady: "LISTO",
    statusLaunching: "INICIANDO MOTOR",
    statusRunning: "KAIROS EN JUEGO",
    fighterLabel: "JUGADOR",
    launchSuccess: "KAIROS iniciado — launcher minimizado.",
    gameReturned: "Sesión finalizada — bienvenido de vuelta.",
    alreadyRunning: "KAIROS ya está en ejecución.",
    trainingLaunched: "Modo Entrenamiento iniciado.",
    autoSaved: "Orden del perfil guardado.",
  },
  labels: {
    language: "IDIOMA",
    activeProfile: "PERFIL ACTIVO",
    profilesTitle: "PERFILES",
    profileName: "NOMBRE DEL PERFIL",
    logicBlake3: "BLAKE3 LOGICO",
    modOrder: "ORDEN VFS (ARRIBA ANULA A ABAJO)",
    priority: "PRIORIDAD",
    modId: "MOD ID",
    modType: "AISLAMIENTO",
    status: "ESTADO",
    controlsCol: "CONTROLES",
    logicBadge: "MOD LOGICO",
    cosmeticBadge: "COSMETICO 100%",
    hubIndexUrl: "URL DEL INDICE HUB",
    searchMods: "BUSCAR LUCHADORES, ARENAS, BGM, SFX/VFX...",
    allTypes: "TODOS LOS TIPOS",
    allCategories: "TODAS LAS CATEGORIAS",
    catFighter: "LUCHADORES",
    catArena: "ARENAS",
    catBgm: "BANDA SONORA (BGM)",
    catSfxVfx: "SONIDO & VFX",
    examplesBannerTitle: "PAQUETES DE EJEMPLO (.KPACK)",
    examplesBannerHint: "Instala musica, luchadores o arenas en un clic sin alterar el hash logico.",
    importTitle: "AUTO-IMPORTER (.GLB -> .KPACK)",
    glbPath: "RUTA DEL ARCHIVO .GLB",
    fighterId: "ID DEL LUCHADOR",
    outputDir: "CARPETA DE SALIDA",
    importHint: "Ejecuta kairos-import-fighter y genera manifest.toml, fighter.toml, visuals.toml y anim_map.toml.",
    uriTitle: "DESPACHADOR KAIROS://",
    uriInput: "URI KAIROS://",
    uriHint: "Abre salas arcade (kairos://lobby/...) o instala mods desde el sitio (kairos://install/...).",
    updaterTitle: "ACTUALIZADOR AUTOMATICO",
    updateUpToDate: "ACTUALIZADO",
    updateAvailable: "ACTUALIZACION DISPONIBLE",
    updateOffline: "OFFLINE / OMITIDO",
    noModsInProfile: "SIN MODS EN ESTE PERFIL",
    installedModsTitle: "MODS LOCALES DETECTADOS",
    addModToProfile: "ANADIR AL PERFIL",
    ready: "Listo para jugar",
    previewMode: "Vista web",
    runtimeNativeBadge: "MODO ESCRITORIO NATIVO (TAURI)",
    runtimePreviewBadge: "VISTA NAVEGADOR (SIN DISCO LOCAL)",
  },
};

const DICTS: Record<Locale, LauncherDict> = {
  en: EN,
  "pt-BR": PT_BR,
  es: ES,
};

export function getDict(locale: Locale): LauncherDict {
  return DICTS[locale] ?? EN;
}
