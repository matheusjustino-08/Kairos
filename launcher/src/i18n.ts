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
    continueGoogle: string;
    guestOffline: string;
    signOut: string;
    guestBadge: string;
    cloudBadge: string;
    close: string;
    googleHint: string;
    recoverySent: string;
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
  brandSub: "OPEN 3D ARENA // 60HZ ROLLBACK LAUNCHER",
  rail: {
    play: "PLAY",
    mods: "MODS",
    studio: "STUDIO",
    import: "IMPORT",
    config: "CONFIG",
  },
  tabs: {
    profiles: "PLAY & PROFILES",
    modHub: "MOD HUB",
    modStudio: "MOD STUDIO",
    importFighter: "IMPORT .GLB",
    protocol: "CONFIG & PROTOCOL",
  },
  actions: {
    play: "PLAY NOW",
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
    continueGoogle: "CONTINUE WITH GOOGLE (OAUTH)",
    guestOffline: "GUEST MODE (OFFLINE)",
    signOut: "SIGN OUT",
    guestBadge: "OFFLINE GUEST",
    cloudBadge: "SUPABASE",
    close: "CLOSE",
    googleHint: "Set VITE_SUPABASE_URL & VITE_SUPABASE_ANON_KEY to enable Google OAuth.",
    recoverySent: "Recovery email dispatched cleanly.",
  },
  studio: {
    title: "VISUAL MOD STUDIO // ZERO CLI NEEDED",
    subtitle: "Author Fighters (.glb + Frame Data + Hitboxes + SFX/BGM/VFX), Arenas, or Custom Rules and export signed .kpack builds.",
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
    activeLayers: "ACTIVE VFS LAYERS",
    copyHash: "COPY HASH",
    copiedHash: "COPIED",
    vfsTitle: "MOUNTED VFS STACK",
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
    ready: "READY",
    previewMode: "BROWSER PREVIEW (RUN WITH TAURI FOR NATIVE IPC)",
    runtimeNativeBadge: "DESKTOP NATIVE (TAURI)",
    runtimePreviewBadge: "BROWSER PREVIEW (NO DISK IPC)",
  },
};

const PT_BR: LauncherDict = {
  brandSub: "ARENA 3D ABERTA // LAUNCHER ROLLBACK 60HZ",
  rail: {
    play: "JOGAR",
    mods: "MODS",
    studio: "STUDIO",
    import: "IMPORTAR",
    config: "CONFIG",
  },
  tabs: {
    profiles: "JOGAR & PERFIS",
    modHub: "HUB DE MODS",
    modStudio: "MOD STUDIO",
    importFighter: "IMPORTAR .GLB",
    protocol: "CONFIG & PROTOCOLO",
  },
  actions: {
    play: "JOGAR AGORA",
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
    continueGoogle: "CONTINUAR COM GOOGLE (OAUTH)",
    guestOffline: "MODO CONVIDADO (OFFLINE)",
    signOut: "SAIR",
    guestBadge: "CONVIDADO",
    cloudBadge: "SUPABASE",
    close: "FECHAR",
    googleHint: "Configure VITE_SUPABASE_URL e VITE_SUPABASE_ANON_KEY para habilitar Google OAuth.",
    recoverySent: "Instrucoes enviadas para o e-mail.",
  },
  studio: {
    title: "MOD STUDIO VISUAL // ZERO TERMINAL",
    subtitle: "Crie Lutadores (.glb + Frame Data + Hitboxes + SFX/BGM/VFX), Arenas ou Regras Custom e exporte .kpack assinados.",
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
    activeLayers: "CAMADAS VFS ATIVAS",
    copyHash: "COPIAR HASH",
    copiedHash: "COPIADO",
    vfsTitle: "PILHA VFS MONTADA",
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
    ready: "PRONTO",
    previewMode: "PREVIEW WEB (EXECUTE VIA TAURI PARA COMANDOS NATIVOS)",
    runtimeNativeBadge: "MODO DESKTOP NATIVO (TAURI)",
    runtimePreviewBadge: "PREVIEW NAVEGADOR (SEM DISCO LOCAL)",
  },
};

const ES: LauncherDict = {
  brandSub: "ARENA 3D ABIERTA // LAUNCHER ROLLBACK 60HZ",
  rail: {
    play: "JUGAR",
    mods: "MODS",
    studio: "STUDIO",
    import: "IMPORTAR",
    config: "CONFIG",
  },
  tabs: {
    profiles: "JUGAR & PERFILES",
    modHub: "MOD HUB",
    modStudio: "MOD STUDIO",
    importFighter: "IMPORTAR .GLB",
    protocol: "CONFIG & PROTOCOLO",
  },
  actions: {
    play: "JUGAR AHORA",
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
    continueGoogle: "CONTINUAR CON GOOGLE (OAUTH)",
    guestOffline: "MODO INVITADO (OFFLINE)",
    signOut: "SALIR",
    guestBadge: "INVITADO",
    cloudBadge: "SUPABASE",
    close: "CERRAR",
    googleHint: "Configura VITE_SUPABASE_URL y VITE_SUPABASE_ANON_KEY para habilitar Google OAuth.",
    recoverySent: "Instrucciones enviadas al correo.",
  },
  studio: {
    title: "MOD STUDIO VISUAL // SIN TERMINAL",
    subtitle: "Crea Luchadores (.glb + Frame Data + Hitboxes + SFX/BGM/VFX), Arenas o Reglas Custom y exporta .kpack firmados.",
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
    activeLayers: "CAPAS VFS ACTIVAS",
    copyHash: "COPIAR HASH",
    copiedHash: "COPIADO",
    vfsTitle: "PILA VFS MONTADA",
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
    ready: "LISTO",
    previewMode: "VISTA WEB (EJECUTA VIA TAURI PARA ACCIONES NATIVAS)",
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
