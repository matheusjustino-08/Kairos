export type Locale = "en" | "pt-BR" | "es";

export interface LauncherDict {
  brandSub: string;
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
  tabs: {
    profiles: "MODPACK PROFILES",
    modHub: "MOD HUB",
    importFighter: "IMPORT FIGHTER",
    protocol: "KAIROS:// LINK",
  },
  actions: {
    play: "PLAY KAIROS",
    newProfile: "NEW",
    duplicate: "DUPLICATE",
    rename: "RENAME",
    delete: "DELETE",
    save: "SAVE PROFILE",
    refresh: "REFRESH",
    moveUp: "UP",
    moveDown: "DOWN",
    enable: "ENABLE",
    disable: "DISABLE",
    install: "INSTALL VERIFIED",
    installed: "INSTALLED",
    installing: "VERIFYING...",
    runImport: "BAKE & IMPORT",
    executeUri: "DISPATCH URI",
    checkUpdates: "CHECK UPDATES",
  },
  labels: {
    language: "LOCALE",
    activeProfile: "ACTIVE PROFILE",
    profilesTitle: "PROFILES",
    profileName: "PROFILE NAME",
    logicBlake3: "COMBINED LOGIC BLAKE3",
    modOrder: "VFS LOAD STACK (TOP = BASE, BOTTOM = OVERRIDE)",
    priority: "PRIORITY",
    modId: "MOD ID",
    modType: "CLASS",
    status: "STATE",
    controlsCol: "STACK",
    logicBadge: "LOGIC",
    cosmeticBadge: "COSMETIC",
    hubIndexUrl: "MOD HUB INDEX URL",
    searchMods: "FILTER BY ID, NAME OR TAG...",
    allTypes: "ALL CLASSES",
    allCategories: "ALL CATEGORIES",
    catFighter: "FIGHTERS",
    catArena: "ARENAS",
    catBgm: "SOUNDTRACK (BGM)",
    catSfxVfx: "SFX & VFX",
    examplesBannerTitle: "OFFICIAL MOD EXAMPLES INCLUDED IN HUB",
    examplesBannerHint: "Filter BGM or SFX & VFX to install 1-click verified CC0 example packs.",
    importTitle: "FIGHTER ASSET BAKER (import-fighter)",
    glbPath: "SOURCE .GLB FILE",
    fighterId: "FIGHTER SLUG",
    outputDir: "TARGET MOD DIR",
    importHint:
      "Runs `import-fighter` to normalize skeleton clips (anim_map.toml), bake 60Hz fixed-point root motion, and validate the <= 30,000 triangle budget.",
    uriTitle: "DEEP-LINK DISPATCHER (kairos://)",
    uriInput: "URI TARGET",
    uriHint: "Accepted schemes: kairos://join/<ROOM_CODE> or kairos://mod/<MOD_ID>",
    updaterTitle: "UPDATER",
    updateUpToDate: "UP TO DATE",
    updateAvailable: "UPDATE AVAILABLE",
    updateOffline: "OFFLINE / UNCONFIGURED",
    noModsInProfile: "No layers configured in this profile.",
    installedModsTitle: "DETECTED LOCAL MODS",
    addModToProfile: "ADD TO PROFILE",
    ready: "READY",
    previewMode: "BROWSER PREVIEW MODE (RUN INSIDE TAURI FOR NATIVE EXECUTION)",
  },
};

const PT_BR: LauncherDict = {
  brandSub: "ARENA 3D ABERTA // LAUNCHER ROLLBACK 60HZ",
  tabs: {
    profiles: "PERFIS DE MODPACK",
    modHub: "MOD HUB",
    importFighter: "IMPORTAR LUTADOR",
    protocol: "LINK KAIROS://",
  },
  actions: {
    play: "JOGAR KAIROS",
    newProfile: "NOVO",
    duplicate: "DUPLICAR",
    rename: "RENOMEAR",
    delete: "EXCLUIR",
    save: "SALVAR PERFIL",
    refresh: "ATUALIZAR",
    moveUp: "SUBIR",
    moveDown: "DESCER",
    enable: "ATIVAR",
    disable: "DESATIVAR",
    install: "INSTALAR COM BLAKE3",
    installed: "INSTALADO",
    installing: "VERIFICANDO...",
    runImport: "BAKE E IMPORTAR",
    executeUri: "EXECUTAR URI",
    checkUpdates: "VERIFICAR ATUALIZAÇÃO",
  },
  labels: {
    language: "IDIOMA",
    activeProfile: "PERFIL ATIVO",
    profilesTitle: "PERFIS",
    profileName: "NOME DO PERFIL",
    logicBlake3: "BLAKE3 LÓGICO COMBINADO",
    modOrder: "PILHA VFS (TOPO = BASE, FUNDO = SOBRESCRITA)",
    priority: "PRIORIDADE",
    modId: "ID DO MOD",
    modType: "CLASSE",
    status: "ESTADO",
    controlsCol: "ORDEM",
    logicBadge: "LÓGICA",
    cosmeticBadge: "COSMÉTICO",
    hubIndexUrl: "URL DO ÍNDICE MOD HUB",
    searchMods: "FILTRAR POR ID, NOME OU TAG...",
    allTypes: "TODAS AS CLASSES",
    allCategories: "TODAS AS CATEGORIAS",
    catFighter: "LUTADORES",
    catArena: "ARENAS",
    catBgm: "TRILHA SONORA (BGM)",
    catSfxVfx: "SFX & VFX",
    examplesBannerTitle: "EXEMPLOS OFICIAIS DISPONÍVEIS NO HUB",
    examplesBannerHint: "Filtre por Trilha (BGM) ou SFX & VFX para testar pacotes CC0 em 1 clique.",
    importTitle: "BAKER DE LUTADOR (import-fighter)",
    glbPath: "ARQUIVO .GLB FONTE",
    fighterId: "ID DO LUTADOR",
    outputDir: "DIRETÓRIO DE SAÍDA",
    importHint:
      "Executa `import-fighter` para normalizar animações (anim_map.toml), fazer bake de root motion em 60Hz ponto fixo e validar limite de <= 30.000 triângulos.",
    uriTitle: "DESPACHANTE DEEP-LINK (kairos://)",
    uriInput: "DESTINO URI",
    uriHint: "Formatos aceitos: kairos://join/<SALA> ou kairos://mod/<MOD_ID>",
    updaterTitle: "ATUALIZADOR",
    updateUpToDate: "ATUALIZADO",
    updateAvailable: "ATUALIZAÇÃO DISPONÍVEL",
    updateOffline: "OFFLINE / NÃO CONFIGURADO",
    noModsInProfile: "Nenhuma camada configurada neste perfil.",
    installedModsTitle: "MODS LOCAIS DETECTADOS",
    addModToProfile: "ADICIONAR AO PERFIL",
    ready: "PRONTO",
    previewMode: "MODO PREVIEW WEB (EXECUTE VIA TAURI PARA COMANDOS NATIVOS)",
  },
};

const ES: LauncherDict = {
  brandSub: "ARENA 3D ABIERTA // LANZADOR ROLLBACK 60HZ",
  tabs: {
    profiles: "PERFILES DE MODPACK",
    modHub: "MOD HUB",
    importFighter: "IMPORTAR LUCHADOR",
    protocol: "ENLACE KAIROS://",
  },
  actions: {
    play: "JUGAR KAIROS",
    newProfile: "NUEVO",
    duplicate: "DUPLICAR",
    rename: "RENOMBRAR",
    delete: "ELIMINAR",
    save: "GUARDAR PERFIL",
    refresh: "ACTUALIZAR",
    moveUp: "SUBIR",
    moveDown: "BAJAR",
    enable: "ACTIVAR",
    disable: "DESACTIVAR",
    install: "INSTALAR VERIFICADO",
    installed: "INSTALADO",
    installing: "VERIFICANDO...",
    runImport: "BAKE E IMPORTAR",
    executeUri: "EJECUTAR URI",
    checkUpdates: "BUSCAR ACTUALIZACIÓN",
  },
  labels: {
    language: "IDIOMA",
    activeProfile: "PERFIL ACTIVO",
    profilesTitle: "PERFILES",
    profileName: "NOMBRE DEL PERFIL",
    logicBlake3: "BLAKE3 LÓGICO COMBINADO",
    modOrder: "PILA VFS (ARRIBA = BASE, ABAJO = PRIORITARIO)",
    priority: "PRIORIDAD",
    modId: "ID DEL MOD",
    modType: "CLASE",
    status: "ESTADO",
    controlsCol: "ORDEN",
    logicBadge: "LÓGICA",
    cosmeticBadge: "COSMÉTICO",
    hubIndexUrl: "URL DEL ÍNDICE MOD HUB",
    searchMods: "FILTRAR POR ID, NOMBRE O TAG...",
    allTypes: "TODAS LAS CLASES",
    allCategories: "TODAS LAS CATEGORÍAS",
    catFighter: "LUCHADORES",
    catArena: "ARENAS",
    catBgm: "MÚSICA (BGM)",
    catSfxVfx: "SFX Y VFX",
    examplesBannerTitle: "EJEMPLOS OFICIALES INCLUIDOS EN EL HUB",
    examplesBannerHint: "Filtra por Música (BGM) o SFX y VFX para probar paquetes CC0 verificados.",
    importTitle: "BAKER DE LUCHADOR (import-fighter)",
    glbPath: "ARCHIVO .GLB ORIGEN",
    fighterId: "ID DEL LUCHADOR",
    outputDir: "DIRECTORIO DESTINO",
    importHint:
      "Ejecuta `import-fighter` para normalizar clips (anim_map.toml), hornear root motion a 60Hz en punto fijo y validar el límite de <= 30.000 triángulos.",
    uriTitle: "DESPACHADOR DEEP-LINK (kairos://)",
    uriInput: "URI DESTINO",
    uriHint: "Formatos válidos: kairos://join/<SALA> o kairos://mod/<MOD_ID>",
    updaterTitle: "ACTUALIZADOR",
    updateUpToDate: "AL DÍA",
    updateAvailable: "ACTUALIZACIÓN DISPONIBLE",
    updateOffline: "SIN CONEXIÓN / NO CONFIGURADO",
    noModsInProfile: "Sin capas configuradas en este perfil.",
    installedModsTitle: "MODS LOCALES DETECTADOS",
    addModToProfile: "AÑADIR AL PERFIL",
    ready: "LISTO",
    previewMode: "VISTA PREVIA WEB (EJECUTAR CON TAURI PARA ACCIONES NATIVAS)",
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
