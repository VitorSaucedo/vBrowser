# CLAUDE.md — Vbrowser

> Guia para o Claude Code trabalhar neste repositório.
> **Para mudar uma regra:** edite a tabela de Configuração (seção 2) ou a regra pelo seu ID (ex.: `RUST-04`).
> Para desligar uma regra sem apagá-la, troque `[ativa]` por `[desativada]`. Registre a mudança no Histórico (seção 12).

---

## 1. O projeto

Vbrowser é um navegador de desktop **leve, privado e pronto para usar**, construído sobre o motor **Servo** (Rust).
É um projeto pessoal e experimental: a prioridade é aprender e se divertir, com código limpo o bastante para virar produto se ficar bom.

**Pilares, em ordem de prioridade (use para desempatar decisões):**

1. **Leveza:** rodar bem em PCs com 4 GB de RAM e processador dual core.
2. **Privacidade:** anúncios e rastreadores bloqueados por padrão. Nenhuma telemetria.
3. **Simplicidade:** recursos embutidos que se ligam e desligam. Sem extensões e sem loja de extensões.

**Fora do escopo agora:** Android, iOS, sincronização entre dispositivos, extensões, DRM (Widevine).

---

## 2. Configuração (edite aqui)

| Chave | Valor atual | Observação |
|---|---|---|
| `idioma_conversa` | pt-BR | Idioma das respostas do Claude |
| `idioma_codigo` | inglês | Nomes de variáveis, funções, comentários e docs no código |
| `idioma_commits` | inglês | Mensagens de commit |
| `idioma_interface` | inglês (padrão) e pt-BR (opção) | Textos visíveis ao usuário, sempre via arquivo de strings. Todo texto novo entra nos dois idiomas |
| `idioma_documentacao` | inglês (`README.md`, `CHANGELOG.md`) e pt-BR (`*.pt-BR.md`) | As duas versões são atualizadas juntas |
| `plataformas_alvo` | Linux (Mint, Arch, Ubuntu, Debian, Fedora), Windows | macOS opcional |
| `motor` | crate `servo`, versão fixada no `Cargo.toml` | Atualizar só em branch dedicada (GIT-07) |
| `ui_nativa` | `winit` + `egui` | Mesma base do servoshell. Alternativa: `iced` |
| `paginas_internas` | HTML + CSS + JS puro (ES modules) | Servidas pelo próprio Servo via `vbrowser://` |
| `busca_padrao` | Google | |
| `commits_automaticos` | sim, só local | O Claude faz commit após as verificações passarem. Nunca faz push |
| `nivel_autonomia` | médio | Pergunta antes de: adicionar dependência, mudar arquitetura, apagar arquivos |
| `cobertura_minima` | lógica pura: testes obrigatórios; UI: teste manual descrito | |

---

## 3. Arquitetura

Workspace Cargo com crates pequenos e responsabilidades claras:

```
vbrowser/
├─ Cargo.toml              workspace, dependências centralizadas em [workspace.dependencies]
├─ rust-toolchain.toml     toolchain fixada (compatível com a versão do servo)
├─ crates/
│  ├─ vb-app/              binário: janela (winit), loop de eventos, UI nativa (egui)
│  ├─ vb-engine/           ÚNICO crate que importa `servo`: Servo, WebViews, delegates
│  ├─ vb-shield/           bloqueio de anúncios/rastreadores (adblock-rust), contadores
│  ├─ vb-tabs/             modelo de abas, suspensão de abas paradas, política de memória
│  ├─ vb-features/         recursos ligáveis (modo escuro, captura de tela, downloads...)
│  ├─ vb-storage/          histórico, favoritos, configurações, senhas (persistência local)
│  └─ vb-theme/            tokens de design do visual C (cores, raios, espaçamentos)
├─ resources/
│  ├─ pages/               nova aba, configurações, painel de recursos (HTML/CSS/JS)
│  ├─ filters/             listas de bloqueio empacotadas
│  └─ i18n/                textos da interface (en padrão, pt-BR)
├─ docs/
│  └─ adr/                 registros de decisão (ADR): uma decisão por arquivo
└─ tests/                  testes de integração do workspace
```

**Regras de arquitetura:**

- `ARQ-01` [ativa] Só o `vb-engine` depende do crate `servo`. Os outros crates falam com o motor por tipos e traits próprios do `vb-engine`. Isso isola o projeto das mudanças de API do Servo.
- `ARQ-02` [ativa] Dependências fluem para baixo: `vb-app` → (`vb-engine`, `vb-tabs`, `vb-shield`, `vb-features`) → (`vb-storage`, `vb-theme`). Proibido ciclo e proibido crate de baixo importar crate de cima.
- `ARQ-03` [ativa] O bloqueio de conteúdo acontece no delegate de carregamento de recursos do Servo (`load_web_resource` / `WebResourceLoad::intercept`). A lógica de decisão fica no `vb-shield` e é testável sem o Servo.
- `ARQ-04` [ativa] Cada recurso embutido implementa uma trait comum (`Feature`: id, nome, ligado/desligado, custo de memória) e pode ser desligado sem afetar os outros.
- `ARQ-05` [ativa] Toda decisão estrutural nova vira um ADR curto em `docs/adr/NNNN-titulo.md` (contexto, decisão, consequências).
- `ARQ-06` [ativa] Orçamento de memória: qualquer recurso novo informa o impacto estimado. Na dúvida, ele começa desligado por padrão.

---

## 4. Comandos

```bash
cargo run -p vb-app                         # rodar o navegador
cargo build --release -p vb-app             # build otimizado
cargo fmt --all                             # formatar
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                      # testes
cargo deny check                            # licenças e vulnerabilidades (se instalado)
```

**Verificação obrigatória antes de dizer que algo está pronto:**
`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`

Notas:

- A primeira compilação do Servo é longa (dezenas de minutos) e ocupa vários GB. Não interprete isso como travamento.
- As dependências de sistema do Servo variam por distro. Siga o guia oficial do Servo e registre aqui o que funcionou em cada uma.

**Dependências de sistema que funcionaram (servo 0.9.0):**

| Distro | Pacotes |
|---|---|
| Arch | Compilou com: `gcc`, `python`, `pkgconf`, `fontconfig`, `freetype2`, `libxkbcommon`, `wayland`, `mesa`, `libx11`. Não precisou de `clang`, `cmake` nem `nasm` (2026-12-14). |

---

## 5. Como o Claude deve trabalhar

- `FLUXO-01` [ativa] **Uma tarefa por vez.** Antes de codar algo com mais de ~3 arquivos, apresente um plano curto e espere o "ok".
- `FLUXO-02` [ativa] **Leia antes de escrever.** Entenda o código ao redor e siga os padrões já existentes.
- `FLUXO-03` [ativa] **Mudanças pequenas e verificáveis.** Rode a verificação da seção 4 a cada passo. Se falhar, conserte antes de seguir.
- `FLUXO-04` [ativa] **Pergunte antes de:** adicionar ou atualizar dependência, mudar a arquitetura (seção 3), apagar arquivos ou mudar a versão do Servo.
- `FLUXO-05` [ativa] **Não invente API.** Na dúvida sobre a API do Servo, consulte a documentação da versão fixada (docs.rs/servo) ou o código do servoshell. Nunca chute assinaturas.
- `FLUXO-06` [ativa] **Seja honesto sobre limitações.** Se algo não é suportado pelo Servo, diga isso e proponha alternativa. Não esconda com gambiarra.
- `FLUXO-07` [ativa] Ao terminar: resuma o que mudou, como testar manualmente e o que ficou pendente.
- `FLUXO-08` [ativa] Não deixe código morto, `TODO` sem contexto ou `println!` de debug. Um `TODO` precisa dizer o quê e por quê.

---

## 6. Rust

- `RUST-01` [ativa] Edition 2024. Toolchain fixada em `rust-toolchain.toml`, compatível com a versão do `servo`.
- `RUST-02` [ativa] `cargo fmt` padrão e `clippy` sem avisos (`-D warnings`). Lints extras vão em `[workspace.lints]` no `Cargo.toml` raiz, não espalhados no código.
- `RUST-03` [ativa] **Erros:** `thiserror` em bibliotecas (erros tipados) e `anyhow` só no `vb-app`. Use `?` e adicione contexto.
- `RUST-04` [ativa] **Sem `unwrap()`/`expect()`** fora de testes, exceto em invariantes impossíveis, e então com `expect("motivo")`.
- `RUST-05` [ativa] **`unsafe` proibido** sem pedir antes. Quando aprovado, leva um comentário `// SAFETY:` explicando a garantia.
- `RUST-06` [ativa] Logs com `tracing` (níveis corretos: `error`, `warn`, `info`, `debug`, `trace`). Nunca registre URLs completas, senhas ou dados pessoais em nível `info` ou acima.
- `RUST-07` [ativa] Itens públicos têm doc comment (`///`) com o que fazem e, quando útil, um exemplo.
- `RUST-08` [ativa] Prefira tipos que tornam estados inválidos impossíveis (enums, newtypes) a `bool`s e `String`s soltos.
- `RUST-09` [ativa] Funções curtas e focadas. Módulos com mais de ~400 linhas devem ser divididos.
- `RUST-10` [ativa] Desempenho: evite clones e alocações desnecessárias em caminhos quentes (cada requisição de rede, cada frame). Meça com `criterion` ou profiler antes de otimizar o que não é óbvio.
- `RUST-11` [ativa] Dependências: versões declaradas em `[workspace.dependencies]`, poucas e bem mantidas, licenças compatíveis (MIT, Apache-2.0, BSD, MPL-2.0). Verifique com `cargo deny`.
- `RUST-12` [ativa] Concorrência: siga o modelo de threads do Servo e do loop de eventos do winit. Não crie runtimes async paralelos sem ADR.

---

## 7. Páginas internas (HTML, CSS, JS)

As páginas `vbrowser://newtab`, `vbrowser://settings` etc. ficam em `resources/pages/` e são renderizadas pelo próprio Servo.

- `WEB-01` [ativa] HTML semântico e acessível: `<button>`, `<label>`, `<nav>`, contraste mínimo de 4.5:1, navegação por teclado funcionando.
- `WEB-02` [ativa] CSS com variáveis (`--vb-*`) geradas a partir dos tokens do `vb-theme`. Nada de cor hardcoded.
- `WEB-03` [ativa] JS puro em ES modules, sem framework e sem etapa de build. Sem `eval` nem `innerHTML` com dados externos.
- `WEB-04` [ativa] **Zero rede externa:** nada de CDN, fontes remotas ou analytics. Tudo é empacotado no binário.
- `WEB-05` [ativa] Teste cada página no próprio Vbrowser. O Servo não implementa tudo da web, então prefira CSS e APIs consolidadas.

---

## 8. Git

- `GIT-01` [ativa] `main` está sempre compilando e com testes passando.
- `GIT-02` [ativa] Trabalho em branches curtas: `feat/…`, `fix/…`, `refactor/…`, `docs/…`, `chore/…`.
- `GIT-03` [ativa] Commits no padrão **Conventional Commits**, no idioma de `idioma_commits`: `feat(shield): block third-party trackers by default`. Assunto com até 72 caracteres, no imperativo. O corpo explica o porquê quando não for óbvio.
- `GIT-04` [ativa] Commits pequenos e atômicos: uma mudança lógica por commit, sempre compilando.
- `GIT-05` [ativa] Nunca commitar `target/`, segredos, `.env`, dumps de perfil ou binários grandes. Mantenha o `.gitignore` atualizado.
- `GIT-06` [ativa] O Claude **nunca** faz `push`, `push --force`, `rebase` de branch publicada ou `reset --hard` sem pedido explícito.
- `GIT-07` [ativa] Atualizar o Servo sempre em branch própria (`chore/servo-X.Y`): ler o changelog, ajustar o `vb-engine`, rodar tudo e registrar no Histórico.
- `GIT-08` [ativa] Versões do Vbrowser em SemVer (`v0.x.y` enquanto experimental), com tag anotada e `CHANGELOG.md` atualizado.

---

## 9. Testes

- `TEST-01` [ativa] Testes unitários no próprio módulo (`#[cfg(test)]`). Testes de integração em `tests/`.
- `TEST-02` [ativa] Lógica pura (regras de bloqueio, política de suspensão, parsing de configurações) é **sempre** testada, inclusive os casos de borda.
- `TEST-03` [ativa] Bug corrigido ganha um teste que reproduz o bug antes da correção.
- `TEST-04` [ativa] Partes visuais sem teste automatizado recebem, no resumo da tarefa, um roteiro de teste manual (passos e resultado esperado).
- `TEST-05` [ativa] Testes rápidos e determinísticos: sem rede real, sem `sleep`. Use dados e fixtures locais.

---

## 10. Privacidade e segurança

- `SEG-01` [ativa] Nenhuma telemetria, nenhum envio de dados para servidores do projeto.
- `SEG-02` [ativa] Senhas guardadas via keyring do sistema operacional ou criptografadas localmente. Nunca em texto puro.
- `SEG-03` [ativa] Toda entrada vinda da web (URLs, cabeçalhos, conteúdo) é tratada como não confiável.
- `SEG-04` [ativa] Listas de bloqueio são atualizadas por download verificado (HTTPS e checagem de integridade).
- `SEG-05` [ativa] Acompanhar os avisos de segurança do Servo e das dependências (`cargo deny`, `cargo audit`).

---

## 11. Design (visual C, "compacto, barra única")

- Abas e endereço na mesma barra. Interface mínima, mais espaço para a página.
- **Claro:** fundo `#FBF7F2`, superfície `#FFFFFF`, chip `#F3ECE3`, borda `#E6DCD0`, texto `#24201C`, texto suave `#6B6158`, destaque `#E2572B`, destaque em texto e botões `#C64A20`.
- **Escuro quente:** fundo `#1C1814`, superfície `#27211B`, borda `#3A3129`, texto `#F2EAE0`, texto suave `#B5A898`, destaque `#F07A4A`.
- Tipografia: Space Grotesk (títulos e marca) e Inter (interface), empacotadas localmente.
- Símbolo: um "V" de traço único num círculo laranja.
- A fonte de verdade dos tokens é o crate `vb-theme`. Se mudar aqui, mude lá também.

---

## 12. Histórico de mudanças nas regras

| Data | Mudança | Motivo |
|---|---|---|
| 2026-12-14 | Criação do documento | Início do projeto sobre o Servo |
| 2026-12-14 | Servo fixado em 0.9.0, toolchain 1.99.1, tabela de dependências de sistema na seção 4 | Primeira integração do motor (ADR 0001) |
| 2026-12-20 | `idioma_interface` passa a inglês com pt-BR como opção; criada `idioma_documentacao` | Inglês como idioma padrão do projeto (ADR 0026) |
