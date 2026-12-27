# Registro de mudanças

[English](CHANGELOG.md) · **Português (Brasil)**

Todas as mudanças relevantes do Vbrowser ficam registradas aqui. O formato segue o
[Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/), e as versões seguem o
[Versionamento Semântico](https://semver.org/lang/pt-BR/). Enquanto o projeto for
experimental, as versões ficam em `0.x.y`.

## [0.2.1] - 2026-12-26

### Segurança

- Atualizado `serde_json` (`1.0.154` → `1.0.157`) no `Cargo.lock` para corrigir
  `RUSTSEC-2026-0649`, `RUSTSEC-2026-0650` e `RUSTSEC-2026-0659`.

### Corrigido

- Corrigida a política do `cargo-deny` no `deny.toml` (`allow-wildcard-paths = true` para os
  crates internos do workspace, removida a exceção não usada de `libfuzzer-sys` e
  documentados os dois advisories transitivos do `servo 0.9.0` que dependem da atualização
  do motor).

## [0.2.0] - 2026-12-26

### Adicionado

- **Menu principal no botão da marca ("V"):** acesso rápido a nova aba, nova janela privada,
  favoritos, histórico, buscar na página, tela cheia, configurações e número da versão.
- **Janela privada pela interface:** `Ctrl+Shift+N` ou o menu principal abre uma janela
  isolada em `--temporary-profile` que não guarda nada em disco.
- **Abas fixadas:** fixe ou desafixe abas pelo menu da aba; abas fixadas ficam à esquerda
  como chips compactos só com ícone, protegidas contra "Fechar as outras abas" e "Fechar as
  abas à direita", e voltam fixadas ao restaurar a sessão.
- **Suspensão manual de abas:** suspenda uma aba ou todas as outras sob demanda pelo menu de
  contexto da aba, com indicador visual discreto e dica ao passar o mouse.
- **Recursos embutidos (`vb-features`):** recursos ligáveis em `vbrowser://settings` com
  custo de memória informado (ADR 0030):
  - **Limpeza de parâmetros de rastreamento** (ligado por padrão, 0 KB): remove `utm_*`,
    `fbclid`, `gclid` e similares dos endereços web antes de navegar.
  - **Modo escuro forçado em sites claros** (desligado por padrão, ~16 KB): inverte páginas
    só claras quando o navegador está no tema escuro, preservando sites que declaram
    `color-scheme: dark` e mídias como imagens e vídeos.
- **Mais mecanismos de busca focados em privacidade:** Startpage, Brave Search e Qwant além
  de Google e DuckDuckGo.
- **Importar e exportar favoritos:** importe e exporte arquivos HTML no formato padrão
  Netscape em `vbrowser://bookmarks` usando os diálogos nativos do sistema.
- **Busca sem acentos no histórico, favoritos e sugestões da barra de endereço:** digitar
  "cafe" ou "programacao" agora encontra "Café" e "Programação".
- **Instância única por perfil (ADR 0028):** clicar num link em outro aplicativo abre uma
  nova aba na janela já aberta em vez de iniciar outro processo completo do Servo no mesmo
  perfil.
- **Opções de linha de comando:** `--help`, `--version` e `--profile <DIR>` para escolher um
  diretório de perfil próprio.
- **Indicador de conexão insegura:** ícone de aviso na barra de endereço em páginas remotas
  `http://` sem criptografia.
- **Atalhos extras:** `Alt+D` e `F6` para focar a barra de endereço; `Ctrl+G` e
  `Ctrl+Shift+G` para próxima/anterior ocorrência na busca.

### Alterado

- **Atualizador de listas de bloqueio segue redirecionamentos HTTPS:** segue até 3
  redirecionamentos HTTPS ao verificar atualizações, recusando rebaixamentos para HTTP.
- **`scripts/compare-memory.sh`** passa a compilar e rodar em modo `--release` por padrão.
- Adicionado CI no GitHub Actions para checagens rápidas dos crates puros e arquivo
  `deny.toml` para `cargo-deny`.

### Desempenho

- **Remoção da feature `devtools` do Servo (ADR 0029):** reduz o código compilado e evita
  hooks de devtools não usados nas threads de rede, script e constellation do Servo.
- **Histórico e sessão mais rápidos:** índice composto `(url, visited_at)` no SQLite e
  deduplicação das gravações de sessão para evitar escritas desnecessárias ao digitar ou
  interagir fora das abas.

### Segurança

- **Content-Security-Policy nas páginas internas `vbrowser://`:** restringe as páginas HTML
  internas aos scripts, estilos, fontes e endpoints locais `vbrowser:`, bloqueando scripts
  inline e qualquer acesso externo.

## [0.1.2] - 2026-12-20

### Segurança

- **O `--temporary-profile` não deixa mais dados para trás.** Na 0.1.0 e na 0.1.1, dados que
  os sites guardam em IndexedDB ficavam numa pasta `bottles/` no lugar de onde o navegador foi
  aberto, e o cache das páginas podia ficar em `/tmp/cache.sqlite3`. Se você usou essa opção,
  apague os dois. O perfil normal não foi afetado.

## [0.1.1] - 2026-12-20

### Adicionado

- **Interface em inglês,** com escolha de idioma (inglês ou português do Brasil) em
  `vbrowser://settings`, que vale sem reiniciar.

### Alterado

- **O inglês passa a ser o idioma padrão.** Quem já usava o Vbrowser vai vê-lo em inglês
  depois de atualizar: para voltar ao português, abra as configurações (Ctrl+,) e escolha
  "Português (Brasil)" em "Language / Idioma".
- O README e este registro passam a ser em inglês, com versões em português do Brasil.

## [0.1.0] - 2026-12-17

Primeira versão pública, construída sobre o Servo 0.9.0.

### Adicionado

- **Bloqueio de anúncios e rastreadores** ligado por padrão, com as listas EasyList,
  EasyPrivacy e EasyList Portuguese. As listas se atualizam sozinhas e são verificadas antes
  de entrar em uso.
- **Escudo na barra de endereço:** mostra quantos itens foram bloqueados e desliga o
  bloqueio só no site atual.
- **Bloqueio de janelas pop-up,** com liberação por site.
- **Abas:** suspensão das abas paradas para liberar memória, limite de abas ativas,
  reabertura da última aba fechada, reordenação com o mouse, abertura de links em segundo
  plano, menu de aba e retomada das abas da última vez (desligada por padrão).
- **Barra única** com abas e endereço na mesma linha, e sugestões vindas só do histórico e
  dos favoritos.
- **Favoritos** (Ctrl+D) e página de favoritos.
- **Histórico** com busca, que apaga sozinho as visitas com mais de 90 dias e pode ser
  desligado.
- **Busca na página** (Ctrl+F), que ignora acentos e maiúsculas.
- **Temas claro, escuro e igual ao do sistema.**
- **Zoom por site,** tela cheia e atalhos de teclado.
- **Configurações** em `vbrowser://settings`: mecanismo de busca (Google ou DuckDuckGo),
  tema, bloqueio, abas, histórico e listas de bloqueio.
- **Pedido de senha** dos sites que usam autenticação HTTP, sem guardar o que foi digitado.
- **Perfil temporário** com `--temporary-profile`.
- **Pacotes para Linux:** AppImage e pacote do Arch, com atalho no menu de aplicativos.

### Limitações conhecidas

Vídeo e áudio não tocam, downloads não funcionam e sites complexos podem falhar. A lista
completa está na seção [Limitações](README.pt-BR.md#limitações) do README.

[0.2.1]: https://github.com/VitorSaucedo/vBrowser/compare/d5bb121...v0.2.1
[0.2.0]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.2...d5bb121
[0.1.2]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/VitorSaucedo/vBrowser/releases/tag/v0.1.0
