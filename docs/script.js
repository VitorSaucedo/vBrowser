const STRINGS = {
  en: {
    skip: "Skip to content",
    nav_features: "Features",
    nav_memory: "Memory",
    nav_screenshots: "Screenshots",
    nav_limitations: "Limitations",
    nav_install: "Install",
    theme_dark: "Dark",
    theme_light: "Light",
    hero_eyebrow: "Experimental · Servo 0.9.0 · Rust",
    hero_title: "A light, private browser made for simple computers.",
    hero_lead:
      "Built on Servo, the independent web engine written in Rust. Ads and trackers are blocked from the first launch, with zero telemetry and no Chromium.",
    cta_download: "Download for Linux",
    cta_github: "View on GitHub",
    hero_note:
      "Free software under MPL-2.0 · AppImage & Arch package · Read Limitations before installing.",
    pillars_heading: "Designed around three priorities",
    pillars_intro:
      "Every decision in Vbrowser follows this order: lightness first, privacy second, simplicity third.",
    pillar1_tag: "1 · Lightness",
    pillar1_title: "Built for 4 GB RAM PCs",
    pillar1_body:
      "Idle tabs suspend automatically after 20 minutes or on demand from the tab menu, active tabs are capped, and one process serves each profile.",
    pillar2_tag: "2 · Privacy",
    pillar2_title: "Blocking on from launch",
    pillar2_body:
      "EasyList, EasyPrivacy and EasyList Portuguese ship built in, alongside a tracking parameter cleaner (utm_*, fbclid, gclid), private windows and local-only suggestions.",
    pillar3_tag: "3 · Simplicity",
    pillar3_title: "Single bar, no bloat",
    pillar3_body:
      "Tabs and address live on one compact line. Built-in features declare their memory cost and can be toggled off — no extensions, no store, no account.",
    memory_heading: "Blocking saves real memory",
    memory_body:
      "On 8 ad-heavy news portals opened at once, built-in ad and tracker blocking cut settled memory usage by more than half. You can reproduce the benchmark locally with the repository script.",
    memory_link: "Inspect scripts/compare-memory.sh →",
    bench_off_label: "8 news tabs · blocking off",
    bench_on_label: "8 news tabs · blocking on (default)",
    bench_caption:
      "Measured by the project on Linux with alternating runs in temporary profiles.",
    shots_heading: "Inside Vbrowser",
    shots_intro:
      "Warm light and dark palettes, accent-insensitive search, pinned tabs, and clear settings in English or Brazilian Portuguese.",
    shot1_caption:
      "Light and warm dark themes — synced with the system or forced on light-only sites.",
    shot2_caption:
      "Accent- and case-insensitive search in pages, bookmarks, history and suggestions.",
    shot3_caption:
      "Internal vbrowser://settings page locked down with a strict Content-Security-Policy.",
    limits_heading: "Honest about limitations",
    limits_intro:
      "Vbrowser is experimental and depends on Servo 0.9.0. It works well for reading, documentation, blogs, search and news, but does not replace Firefox or Chrome yet.",
    limit1_title: "No video or audio yet:",
    limit1_body:
      "YouTube, Netflix, Spotify and embedded players do not play yet.",
    limit2_title: "No file downloads yet:",
    limit2_body:
      "Waiting on download support in the pinned Servo engine release.",
    limit3_title: "No WebGL, DRM, passwords or extensions:",
    limit3_body:
      "DRM, extensions and sync are intentionally out of scope; WebGL is off to save RAM.",
    limit4_title: "Complex web apps may break:",
    limit4_body:
      "Social networks, online banks and heavy editors can fail depending on Servo support.",
    install_heading: "Install on Linux",
    install_intro:
      "Tested on Arch Linux, Ubuntu 22.04 and Debian 12 (glibc 2.35+). Every release includes a SHA256SUMS file.",
    install_appimage_title: "Any Linux distribution (AppImage)",
    install_appimage_body:
      "Download the AppImage from the latest release, make it executable and run:",
    install_arch_title: "Arch Linux and derivatives",
    install_arch_body:
      "Download the prebuilt package from the latest release and install with pacman:",
    install_cta: "Go to Latest Release",
    install_discussions: "Join GitHub Discussions",
    footer_license: "Free software under MPL-2.0",
    footer_privacy: "This page loads zero external scripts, fonts, or trackers.",
    footer_releases: "Releases",
    footer_changelog: "Changelog",
    footer_contributing: "Contributing",
    footer_security: "Security",
  },
  pt: {
    skip: "Ir para o conteúdo",
    nav_features: "Recursos",
    nav_memory: "Memória",
    nav_screenshots: "Telas",
    nav_limitations: "Limitações",
    nav_install: "Instalar",
    theme_dark: "Escuro",
    theme_light: "Claro",
    hero_eyebrow: "Experimental · Servo 0.9.0 · Rust",
    hero_title: "Um navegador leve e privado, feito para computadores simples.",
    hero_lead:
      "Construído sobre o Servo, o motor independente escrito em Rust. Anúncios e rastreadores bloqueados desde a primeira abertura, zero telemetria e sem Chromium.",
    cta_download: "Baixar para Linux",
    cta_github: "Ver no GitHub",
    hero_note:
      "Software livre sob MPL-2.0 · AppImage e pacote Arch · Leia as Limitações antes de instalar.",
    pillars_heading: "Pensado em três prioridades",
    pillars_intro:
      "Toda decisão no Vbrowser segue esta ordem: leveza primeiro, privacidade em segundo, simplicidade em terceiro.",
    pillar1_tag: "1 · Leveza",
    pillar1_title: "Feito para PCs com 4 GB de RAM",
    pillar1_body:
      "Abas paradas dormem sozinhas após 20 minutos ou sob demanda no menu da aba, há limite de abas ativas e um único processo por perfil.",
    pillar2_tag: "2 · Privacidade",
    pillar2_title: "Bloqueio ativo de fábrica",
    pillar2_body:
      "EasyList, EasyPrivacy e EasyList Portuguese embutidas, limpeza de parâmetros de rastreamento (utm_*, fbclid, gclid), janelas privadas e sugestões só locais.",
    pillar3_tag: "3 · Simplicidade",
    pillar3_title: "Barra única, sem excessos",
    pillar3_body:
      "Abas e endereço na mesma linha compacta. Recursos embutidos informam o custo de memória e podem ser desligados — sem extensões, sem loja e sem conta.",
    memory_heading: "Bloquear economiza memória de verdade",
    memory_body:
      "Em 8 portais de notícias cheios de anúncios abertos ao mesmo tempo, o bloqueio embutido reduziu o consumo estabilizado de memória para menos da metade. O teste é reproduzível pelo script do repositório.",
    memory_link: "Ver scripts/compare-memory.sh →",
    bench_off_label: "8 abas de notícias · bloqueio desligado",
    bench_on_label: "8 abas de notícias · bloqueio ligado (padrão)",
    bench_caption:
      "Medição do projeto no Linux com execuções alternadas em perfis temporários.",
    shots_heading: "Por dentro do Vbrowser",
    shots_intro:
      "Temas claro e escuro quente, busca que ignora acentos, abas fixadas e configurações claras em inglês ou português do Brasil.",
    shot1_caption:
      "Temas claro e escuro quente — sincronizados com o sistema ou forçados em sites só claros.",
    shot2_caption:
      "Busca sem acentos nem maiúsculas nas páginas, favoritos, histórico e sugestões.",
    shot3_caption:
      "Página interna vbrowser://settings protegida por Content-Security-Policy restrita.",
    limits_heading: "Honesto sobre as limitações",
    limits_intro:
      "O Vbrowser é experimental e depende do Servo 0.9.0. Já serve bem para leitura, documentação, blogs, buscas e notícias, mas ainda não substitui Firefox ou Chrome.",
    limit1_title: "Sem vídeo nem áudio por enquanto:",
    limit1_body:
      "YouTube, Netflix, Spotify e players embutidos ainda não reproduzem.",
    limit2_title: "Sem downloads por enquanto:",
    limit2_body:
      "Aguardando suporte a downloads na versão fixada do motor Servo.",
    limit3_title: "Sem WebGL, DRM, senhas ou extensões:",
    limit3_body:
      "DRM, extensões e sincronização ficam de fora de propósito; WebGL está desligado para poupar RAM.",
    limit4_title: "Sites muito complexos podem falhar:",
    limit4_body:
      "Redes sociais, bancos online e editores pesados podem quebrar conforme o suporte do Servo.",
    install_heading: "Instalar no Linux",
    install_intro:
      "Testado no Arch Linux, Ubuntu 22.04 e Debian 12 (glibc 2.35+). Toda versão inclui o arquivo SHA256SUMS.",
    install_appimage_title: "Qualquer distribuição Linux (AppImage)",
    install_appimage_body:
      "Baixe o AppImage na última versão, dê permissão de execução e abra:",
    install_arch_title: "Arch Linux e derivados",
    install_arch_body:
      "Baixe o pacote pronto na última versão e instale com o pacman:",
    install_cta: "Ir para a Última Versão",
    install_discussions: "Participar das Discussões",
    footer_license: "Software livre sob MPL-2.0",
    footer_privacy:
      "Esta página carrega zero scripts externos, fontes remotas ou rastreadores.",
    footer_releases: "Versões",
    footer_changelog: "Histórico",
    footer_contributing: "Contribuir",
    footer_security: "Segurança",
  },
};

const root = document.documentElement;
const langButton = document.getElementById("lang-toggle");
const themeButton = document.getElementById("theme-toggle");

function detectInitialLang() {
  try {
    const saved = localStorage.getItem("vb-site-lang");
    if (saved === "en" || saved === "pt") return saved;
  } catch {
    // Storage may be disabled in strict privacy modes.
  }
  return navigator.language && navigator.language.toLowerCase().startsWith("pt")
    ? "pt"
    : "en";
}

function detectInitialTheme() {
  try {
    const saved = localStorage.getItem("vb-site-theme");
    if (saved === "light" || saved === "dark") return saved;
  } catch {
    // Storage may be disabled in strict privacy modes.
  }
  return window.matchMedia &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

let currentLang = detectInitialLang();
let currentTheme = detectInitialTheme();

function updateThemeButton() {
  if (!themeButton) return;
  const dict = STRINGS[currentLang];
  themeButton.textContent =
    currentTheme === "dark" ? dict.theme_light : dict.theme_dark;
  themeButton.setAttribute("aria-pressed", String(currentTheme === "dark"));
}

function applyTheme(theme) {
  currentTheme = theme;
  root.setAttribute("data-theme", theme);
  updateThemeButton();
}

function applyLang(lang) {
  currentLang = lang;
  const dict = STRINGS[lang];
  root.lang = lang === "pt" ? "pt-BR" : "en";

  for (const el of document.querySelectorAll("[data-i18n]")) {
    const key = el.getAttribute("data-i18n");
    if (key && Object.hasOwn(dict, key)) {
      el.textContent = dict[key];
    }
  }

  for (const img of document.querySelectorAll("img[data-src-en]")) {
    const nextSrc = img.getAttribute(lang === "pt" ? "data-src-pt" : "data-src-en");
    const nextAlt = img.getAttribute(lang === "pt" ? "data-alt-pt" : "data-alt-en");
    if (nextSrc) img.setAttribute("src", nextSrc);
    if (nextAlt) img.setAttribute("alt", nextAlt);
  }

  if (langButton) {
    langButton.textContent = lang === "pt" ? "EN" : "PT-BR";
  }

  updateThemeButton();
}

applyTheme(currentTheme);
applyLang(currentLang);

if (langButton) {
  langButton.addEventListener("click", () => {
    const next = currentLang === "pt" ? "en" : "pt";
    try {
      localStorage.setItem("vb-site-lang", next);
    } catch {
      // Ignore storage failures.
    }
    applyLang(next);
  });
}

if (themeButton) {
  themeButton.addEventListener("click", () => {
    const next = currentTheme === "dark" ? "light" : "dark";
    try {
      localStorage.setItem("vb-site-theme", next);
    } catch {
      // Ignore storage failures.
    }
    applyTheme(next);
  });
}
