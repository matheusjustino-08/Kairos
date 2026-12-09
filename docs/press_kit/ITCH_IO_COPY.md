# KAIROS — Guia Completo para Publicar no itch.io (`https://itch.io/game/new`)

Todos os textos, tema visual, imagens e HTML trilíngue (**EN / PT-BR / ES**) já estão prontos em `docs/press_kit/`.  
Leva **~1 minuto** para deixar sua página com visual profissional idêntico ao site oficial do **KAIROS**.

---

## 1. Campos Principais (`Create / Edit Game`)

- **Title:**
  ```text
  KAIROS — 3D Open Arena Fighter
  ```
- **Project URL:**
  ```text
  kairos-arena
  ```
  *(ou `kairos` se estiver disponível)*
- **Short description or tagline:**
  ```text
  Free 3D open arena fighter with 60Hz GGRS rollback, 4 fighters, 3 arenas & Visual Mod Studio (.kpack) — EN/PT-BR/ES
  ```
- **Classification:** `Games`
- **Kind of project:** `Downloadable`
- **Release status:** `Released`
- **Pricing:** `$0 or donate` (ou *No payments* se preferir 100% gratuito sem doações)
- **Genre:** `Fighting`
- **Tags:**
  `fighting`, `3d`, `arena-fighter`, `modding`, `multiplayer`, `local-multiplayer`, `rollback-netcode`, `open-source`, `tournaments`, `indie`
- **Accessibility / Features (marque em Details/Metadata se aparecer):**
  - `Configurable controls`
  - `Gamepad support`
  - `Online multiplayer` / `Local multiplayer`

---

## 2. Imagens Reais & Banner (`docs/press_kit/`)

- **Upload Cover Image (`630x500`):**
  - `docs/press_kit/itch-cover-630x500.png`
- **Screenshots (5 capturas Full HD 1280x720 em ordem):**
  1. `docs/press_kit/01_combat_octagon_dojo.png`
  2. `docs/press_kit/02_combat_sky_platform.png`
  3. `docs/press_kit/03_combat_grand_hall.png`
  4. `docs/press_kit/04_training_framedata.png`
  5. `docs/press_kit/05_character_select.png`
- **Banner do Topo (`Edit Theme -> Banner` após salvar a página):**
  - `docs/press_kit/itch-banner-1280x400.png`

---

## 3. Links Externos de Download (`Uploads -> Add External File`)

Adicione estes 3 links externos apontando direto para as builds oficiais do GitHub:

1. **Display name:** `KAIROS Installer (Windows .exe)` · **Platform:** `Windows`  
   `https://github.com/matheusjustino-08/Kairos/releases/latest/download/KAIROS-Setup-v1.0.5.exe`
2. **Display name:** `KAIROS Portable (Windows .zip)` · **Platform:** `Windows`  
   `https://github.com/matheusjustino-08/Kairos/releases/latest/download/kairos-v1.0.5-windows.zip`
3. **Display name:** `KAIROS Portable (Linux .tar.gz)` · **Platform:** `Linux`  
   `https://github.com/matheusjustino-08/Kairos/releases/latest/download/kairos-v1.0.5-linux.tar.gz`

---

## 4. Descrição HTML Rica Trilíngue (`Description`)

1. No editor de **Description** do itch.io, clique no botão **`<>`** (canto esquerdo da barra, modo **HTML Source**).
2. Abra [ITCH_IO_DESCRIPTION.html](file:///e:/Kairos/docs/press_kit/ITCH_IO_DESCRIPTION.html), copie **todo o conteúdo** e cole dentro do editor HTML.
3. Clique em **`<>`** novamente para ver a prévia: já vem com o GIF/WebP ao vivo (`gameplay-reel.webp`), tabela dos 4 lutadores e seções completas em **English**, **Português (PT-BR)** e **Español**.

---

## 5. Tema Visual Oficial Swiss-Brutalist (`Edit Theme`)

Depois de clicar em **Save & view page**, clique em **`Edit theme`** no topo da página do jogo e aplique exatamente estas cores e fontes para sair do tema claro padrão do itch.io:

- **Banner:** faça upload de `docs/press_kit/itch-banner-1280x400.png`
- **Background:** `#090A0C`
- **Inner Background:** `#111318` (transparência ~94%)
- **Text:** `#F4F3EF`
- **Link / Accent Color:** `#FF4F17`
- **Button Color:** `#FF4F17` (texto `#090A0C`)
- **Heading Font:** `Big Shoulders Display` (ou `Bebas Neue` / `Oswald` caso o seletor do itch não liste Big Shoulders)
- **Body Font:** `Chakra Petch` (ou `Space Grotesk`)
- **Visibility (abaixo no Edit game):** mude para **Public**!

---

## 6. Conectar no Site Oficial (`site/site.config.json`)

Quando a página estiver no ar, me mande aqui no chat a URL final do seu projeto no itch.io (ex: `https://seuusuario.itch.io/kairos-arena`) e eu já conecto automaticamente em `site/site.config.json` (`itchUrl`) e subo o site!
