# Registro de mudanças

[English](CHANGELOG.md) · **Português (Brasil)**

Todas as mudanças relevantes do Vbrowser ficam registradas aqui. O formato segue o
[Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/), e as versões seguem o
[Versionamento Semântico](https://semver.org/lang/pt-BR/). Enquanto o projeto for
experimental, as versões ficam em `0.x.y`.

## [Não publicado]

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

[Não publicado]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.1...main
[0.1.1]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/VitorSaucedo/vBrowser/releases/tag/v0.1.0
