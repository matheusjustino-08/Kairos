export type Locale = "en" | "pt-BR" | "es";

export interface LauncherDict {
  brandSub: string;
  rail: {
    play: string;
    mods: string;
    import: string;
    config: string;
  };
  tabs: {
    profiles: string;
    modHub: string;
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
  };
}

const EN: LauncherDict = {
  brandSub: "OPEN 3D ARENA // 60HZ ROLLBACK LAUNCHER",
  rail: {
    play: "PLAY",
    mods: "MODS",
    import: "IMPORT",
    config: "CONFIG",
  },
  tabs: {
    profiles: "PLAY & PROFILES",
    modHub: "MOD HUB",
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
  },
};

const PT_BR: LauncherDict = {
  brandSub: "ARENA 3D ABERTA // LAUNCHER ROLLBACK 60HZ",
  rail: {
    play: "JOGAR",
    mods: "MODS",
    import: "IMPORTAR",
    config: "CONFIG",
  },
  tabs: {
    profiles: "JOGAR & PERFIS",
    modHub: "HUB DE MODS",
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
  },
};

const ES: LauncherDict = {
  brandSub: "ARENA 3D ABIERTA // LAUNCHER ROLLBACK 60HZ",
  rail: {
    play: "JUGAR",
    mods: "MODS",
    import: "IMPORTAR",
    config: "CONFIG",
  },
  tabs: {
    profiles: "JUGAR & PERFILES",
    modHub: "MOD HUB",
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
