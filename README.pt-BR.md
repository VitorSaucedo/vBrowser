<p align="center">
  <img src="packaging/linux/vbrowser.svg" width="88" alt="Símbolo do Vbrowser: um V branco num círculo laranja">
</p>

<h1 align="center">Vbrowser</h1>

<p align="center">
  Um navegador leve e privado, feito para computadores simples.<br>
  Construído sobre o <a href="https://servo.org">Servo</a>, o motor de navegação independente escrito em Rust.
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Português (Brasil)</b>
</p>

<p align="center">
  <a href="https://github.com/VitorSaucedo/vBrowser/actions/workflows/ci.yml"><img src="https://github.com/VitorSaucedo/vBrowser/actions/workflows/ci.yml/badge.svg" alt="Status do CI"></a>
  <a href="https://github.com/VitorSaucedo/vBrowser/releases/latest"><img src="https://img.shields.io/github/v/release/VitorSaucedo/vBrowser?color=E2572B" alt="Última versão"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MPL--2.0-6B6158" alt="Licença: MPL-2.0"></a>
  <a href="https://servo.org"><img src="https://img.shields.io/badge/engine-Servo%200.9.0-24201C" alt="Motor: Servo 0.9.0"></a>
  <a href="#plataformas"><img src="https://img.shields.io/badge/platform-Linux%20x86__64-24201C" alt="Plataforma: Linux x86_64"></a>
  <a href="https://github.com/VitorSaucedo/vBrowser/discussions"><img src="https://img.shields.io/github/discussions/VitorSaucedo/vBrowser?color=C64A20" alt="GitHub Discussions"></a>
</p>

<p align="center">
  <a href="https://github.com/VitorSaucedo/vBrowser/releases/latest"><b>Baixar última versão</b></a> ·
  <a href="#o-que-ele-já-faz">Recursos</a> ·
  <a href="#limitações">Limitações</a> ·
  <a href="#arquitetura">Arquitetura</a> ·
  <a href="#próximos-passos">Próximos passos</a> ·
  <a href="https://github.com/VitorSaucedo/vBrowser/discussions">Discussões</a>
</p>

<p align="center">
  <img src="docs/images/pagina.png" alt="O Vbrowser mostrando o site do Servo, com duas abas na barra e o escudo indicando 2 itens bloqueados">
</p>

> **Projeto experimental.** O Vbrowser é um projeto pessoal, em fase inicial. Ele já serve
> para ler, pesquisar e navegar em boa parte da web, mas ainda **não substitui** o
> Firefox, o Chrome ou o Edge. Leia a seção [Limitações](#limitações) antes de instalar.

## Em resumo

| Pilar | O que o Vbrowser entrega |
|---|---|
| **Leveza** | Suspensão de abas paradas (automática e sob demanda), limite de abas ativas e bloqueio embutido que reduziu a memória para menos da metade em 8 abas de notícias (~2 GB vs. ~4,5 GB, reproduzível com [`scripts/compare-memory.sh`](scripts/compare-memory.sh)). |
| **Privacidade** | EasyList + EasyPrivacy + EasyList Portuguese ligadas de fábrica, limpeza de parâmetros de rastreamento (`utm_*`, `fbclid`, `gclid`), janelas privadas, zero telemetria e sugestões 100% locais. |
| **Simplicidade** | Barra única compacta juntando abas e endereço, poucos recursos embutidos ligáveis com custo de memória declarado, sem extensões e sem conta. |
| **Independência** | Construído sobre o **Servo 0.9.0** em Rust (interface em `winit` + `egui`) — não é Chromium nem Gecko. |

## O que é

O Vbrowser é um navegador de computador pensado para três coisas, nesta ordem:

1. **Ser leve.** Ele precisa rodar bem num PC com 4 GB de memória e processador de dois
   núcleos, o tipo de máquina em que os navegadores comuns ficam lentos.
2. **Respeitar sua privacidade.** Anúncios e rastreadores já vêm bloqueados. Não há
   telemetria nem conta para criar, e nada do que você faz é enviado para o projeto.
3. **Ser simples.** O que você precisa já vem embutido e pode ser ligado ou desligado.
   Não há extensões nem loja de extensões para gerenciar.

Por baixo, ele usa o **Servo**, um motor de navegação independente: não é o Chromium
(usado pelo Chrome, Edge, Brave e Opera) nem o Gecko (usado pelo Firefox). O Servo é
mantido como projeto aberto pela Linux Foundation Europe.

## Para quem é

- Quem tem um **computador mais antigo ou modesto** e quer navegar sem travar a máquina.
- Quem quer **privacidade por padrão**, sem ter de instalar e configurar bloqueadores.
- Quem prefere uma ferramenta **pequena e direta**, com poucas opções, todas claras.
- Quem tem **curiosidade sobre o Servo** e quer acompanhar um navegador feito com ele.

Ainda **não é** para quem depende de vídeo e música no navegador (YouTube, Netflix,
Spotify), de downloads ou de sites muito complexos. Veja as [limitações](#limitações).

## Filosofia

- **Menos é mais.** Cada recurso novo precisa justificar o quanto custa em memória. Na
  dúvida, ele começa desligado.
- **Seus dados ficam no seu computador.** Histórico, favoritos e configurações são
  guardados só na sua máquina. As sugestões da barra de endereço vêm do seu histórico e dos
  seus favoritos: o que você digita não vai para nenhum servidor antes de você abrir a página.
- **O único acesso que o navegador faz por conta própria** é baixar as listas de bloqueio
  atualizadas direto dos autores (easylist.to). Esse acesso não envia nenhum dado seu e pode
  ser desligado.
- **Honestidade sobre o que não funciona.** Quando o motor ainda não sabe fazer algo, o
  Vbrowser diz isso em vez de esconder com remendos.
- **No seu idioma.** A interface vem em inglês, e o português do Brasil está a um clique nas
  configurações.

## O que ele já faz

<p align="center">
  <img src="docs/images/nova-aba-temas.png" alt="A página de nova aba do Vbrowser no tema claro e no tema escuro, lado a lado">
</p>

### Privacidade e bloqueio

- **Anúncios e rastreadores bloqueados** desde a primeira abertura, com as listas EasyList,
  EasyPrivacy e EasyList Portuguese.
- **Escudo na barra de endereço:** mostra quantos itens foram bloqueados na página. Um
  clique desliga o bloqueio só naquele site, se algo deixar de funcionar.
- **Listas sempre em dia:** elas se atualizam sozinhas a cada poucos dias, por conexão
  segura e com verificação, antes de substituir as que estão em uso.
- **Janelas pop-up bloqueadas,** a não ser que você tenha acabado de clicar na página ou que
  tenha liberado o site.
- **Limpeza de parâmetros de rastreamento:** remove `utm_*`, `fbclid`, `gclid` e similares
  dos endereços antes de abri-los (ligável nas configurações).
- **Aviso de HTTP inseguro:** mostra um ícone de alerta na barra de endereço em páginas
  remotas `http://` sem criptografia.
- **Histórico sob seu controle:** visitas com mais de 90 dias são apagadas sozinhas, e o
  histórico pode ser desligado ou apagado de uma vez.
- **Janela privada e perfil temporário:** pressione `Ctrl+Shift+N` (ou use
  `--temporary-profile`) para abrir uma janela isolada que não guarda nada.

### Leveza

- **Abas paradas dormem — sozinhas ou sob demanda.** Uma aba sem uso há 20 minutos é
  suspensa e libera a memória, e você também pode suspender uma aba ou todas as outras pelo
  menu dela. Ela volta ao ser clicada. Também há um limite de abas ativas ao mesmo tempo
  (6 por padrão). Os dois valores podem ser ajustados.
- **Um processo por perfil.** Clicar em links em outros aplicativos abre uma nova aba na
  janela já aberta em vez de iniciar outro processo do Servo.
- **Bloquear também economiza.** Em portais de notícias cheios de anúncios, oito abas
  abertas usaram menos da metade da memória com o bloqueio ligado (cerca de 2 GB em vez de
  4,5 GB, em medição do projeto).
- **Sem processos extras.** Não há extensões, sincronização nem serviços rodando em segundo
  plano.

### Navegação do dia a dia

<p align="center">
  <img src="docs/images/busca.png" alt="A busca na página aberta no canto superior direito, mostrando 2 de 5 ocorrências da palavra servidor numa página da Wikipédia">
</p>

- **Barra única e compacta:** abas, endereço e o menu principal "V" na mesma linha, deixando
  mais espaço para a página.
- **Busca na página** (Ctrl+F), que ignora acentos e maiúsculas: "acao" encontra "ação".
- **Favoritos** com a estrela da barra ou Ctrl+D, página para organizá-los e
  importação/exportação em HTML.
- **Busca e sugestões sem acentos** no histórico, nos favoritos e na barra de endereço.
- **Tema claro, escuro ou igual ao do sistema.** No tema escuro, os sites que têm versão
  escura também a usam, e há um modo escuro forçado opcional nas configurações para sites
  só claros.
- **Zoom por site:** o zoom escolhido para um site é lembrado.
- **Abas:** fixe abas importantes como chips compactos só com ícone, suspenda abas quando
  quiser, reabra a última fechada (Ctrl+Shift+T), arraste para reordenar, abra links em
  segundo plano com o botão do meio e volte às abas da última vez, se quiser.
- **Busca pelo Google, DuckDuckGo, Startpage, Brave Search ou Qwant,** à sua escolha.
- **Inglês ou português do Brasil,** com troca nas configurações, sem reiniciar.

<p align="center">
  <img src="docs/images/configuracoes.png" width="720" alt="A página de configurações do Vbrowser, com as seções Idioma, Busca e Aparência">
</p>

### Atalhos

| Atalho | Ação |
|---|---|
| Ctrl+T / Ctrl+W | Nova aba / fechar aba |
| Ctrl+Shift+N | Nova janela privada |
| Ctrl+Shift+T | Reabrir a última aba fechada |
| Ctrl+Tab / Ctrl+Shift+Tab | Próxima aba / aba anterior |
| Ctrl+1 … Ctrl+8, Ctrl+9 | Ir para a aba pelo número / para a última |
| Ctrl+L, Alt+D, F6 | Ir para a barra de endereço |
| Ctrl+F, F3 ou Ctrl+G / Shift+F3 ou Ctrl+Shift+G | Buscar na página / próxima / anterior |
| Ctrl+D | Adicionar ou remover dos favoritos |
| Ctrl+Shift+O / Ctrl+H | Favoritos / histórico |
| Ctrl+, | Configurações |
| F5 ou Ctrl+R / Esc | Recarregar / parar o carregamento |
| Alt+← / Alt+→ | Voltar / avançar |
| Ctrl+= / Ctrl+- / Ctrl+0 | Aumentar / diminuir / restaurar o zoom |
| F11 | Tela cheia |

## Limitações

O Vbrowser depende do Servo, e o Servo ainda está em desenvolvimento. Muita coisa que os
navegadores grandes fazem ainda não existe nele, e o Vbrowser não tenta esconder isso.

### Ainda não funciona

- **Vídeo e áudio.** Nenhum vídeo ou som toca por enquanto: nem YouTube, nem Netflix, nem
  Spotify, nem players embutidos em outros sites. A mídia no Servo depende do GStreamer, que
  o Vbrowser deixa de fora por enquanto. Mesmo com ele, o YouTube precisaria de recursos
  que o Servo ainda não implementa, por isso a decisão foi esperar o motor avançar.
- **Conteúdo protegido (DRM),** como o de serviços de streaming pagos. Não está nos planos.
- **Downloads.** Clicar num link para um arquivo (um `.zip`, um instalador) não faz nada
  visível. Por enquanto, copie o link e baixe com outro programa.
- **Gráficos 3D (WebGL),** usados por alguns mapas, jogos e editores online. Esse recurso
  foi desligado de propósito, para economizar memória.
- **Câmera, microfone, localização e notificações.** Os sites que pedem essas permissões
  recebem um "não".
- **Senhas.** O navegador não guarda nem preenche senhas.
- **Extensões e sincronização entre computadores.** Ficam de fora de propósito.

### Pode falhar

- **Sites complexos** (redes sociais, lojas grandes, bancos, ferramentas de escritório
  online) podem carregar pela metade, ficar com a aparência quebrada ou não carregar. Sites
  de leitura, como enciclopédias, blogs, documentação e notícias, costumam funcionar bem.
- **Ícones** de alguns sites aparecem como quadrados.
- **Páginas de erro** do motor (sem conexão, endereço inexistente) aparecem sempre em inglês.
- **A escolha de idioma não chega aos sites.** O motor informa a eles o idioma do
  sistema, qualquer que seja o idioma da interface do Vbrowser.

### Dependência do Servo

O Vbrowser usa uma versão fixa do Servo (hoje, a 0.9.0) e só a atualiza com cuidado, uma
versão de cada vez, testando tudo. Isso quer dizer que:

- **muitas melhorias chegam quando o Servo avança,** não quando o Vbrowser quer. Vídeo,
  downloads e compatibilidade com mais sites são exemplos;
- a cada nova versão do Servo, o Vbrowser revisa o que pode ganhar, e a lista acima tende a
  diminuir com o tempo;
- se um site não funciona, quase sempre o motivo está no motor. Vale relatar ao próprio
  [Servo](https://github.com/servo/servo/issues).

## Plataformas

- **Linux:** é onde o Vbrowser é desenvolvido (Arch Linux). O AppImage foi testado no Arch,
  no Ubuntu 22.04 e no Debian 12, e deve rodar em qualquer distribuição com glibc 2.35 ou
  mais nova: Linux Mint 21 ou mais novo, Ubuntu 22.04 ou mais novo, Debian 12 ou mais novo,
  Fedora.
- **Windows:** previsto, mas ainda não testado.
- **macOS:** opcional. Android e iOS estão fora do escopo.

## Como instalar

Baixe os pacotes mais recentes para Linux na
[última versão (latest release)](https://github.com/VitorSaucedo/vBrowser/releases/latest)
(todas as versões incluem o arquivo `SHA256SUMS`):

> Desde a versão 0.1.1, o Vbrowser abre em inglês. Para usar em português, abra as
> configurações (Ctrl+,) e escolha "Português (Brasil)" em "Language / Idioma".

**Qualquer distribuição Linux (AppImage).** Baixe `Vbrowser-0.2.1-x86_64.AppImage`, dê
permissão de execução e abra:

```bash
chmod +x Vbrowser-0.2.1-x86_64.AppImage
./Vbrowser-0.2.1-x86_64.AppImage
```

Se quiser que ele apareça no menu de aplicativos, use um gerenciador de AppImages, como o
Gear Lever.

**Arch Linux e derivados.** Baixe `vbrowser-0.2.1-1-x86_64.pkg.tar.zst` e instale com:

```bash
sudo pacman -U vbrowser-0.2.1-1-x86_64.pkg.tar.zst
```

O Vbrowser aparece no menu de aplicativos. Também dá para montar o pacote a partir do
código, com o `PKGBUILD` em `packaging/arch/`.

## Arquitetura

O Vbrowser é organizado como um workspace Cargo pequeno, com dependências estritamente em
uma direção. Apenas `vb-engine` importa o `servo`, isolando o restante do navegador das
mudanças de API do motor e permitindo testar a lógica pura em segundos:

```text
vb-app (interface desktop em winit + egui)
 ├─ vb-engine    ÚNICO crate que depende de `servo`
 ├─ vb-shield    bloqueio de anúncios/rastreadores (adblock-rust) e atualização de listas
 ├─ vb-tabs      modelo de abas, política de suspensão e limite de abas ativas
 ├─ vb-features  recursos embutidos ligáveis com custo de memória declarado
 └─ base comum:  vb-storage (SQLite: histórico, favoritos, configurações) · vb-theme (tokens)
```

- **Registros de decisão (ADRs):** 30 ADRs curtos explicando as escolhas de cada subsistema
  estão em [`docs/adr/`](docs/adr/).
- **Testes rápidos sem compilar o Servo:**
  ```bash
  cargo test -p vb-theme -p vb-tabs -p vb-storage -p vb-shield -p vb-features
  ```
- **Benchmark de memória reproduzível:** [`scripts/compare-memory.sh`](scripts/compare-memory.sh)
  compara RSS/PSS estabilizado entre duas versões do git em execuções alternadas.

### Compilar a partir do código

Para quem quer mexer no código:

1. Instale o [Rust](https://rustup.rs) e as dependências de sistema do Servo para a sua
   distribuição (veja o [guia do Servo](https://book.servo.org)).
2. Baixe este repositório e, dentro dele, rode:

   ```bash
   cargo run --release -p vb-app
   ```

A primeira compilação demora bastante (dezenas de minutos) e ocupa vários GB, porque o
Servo inteiro é compilado junto. As seguintes são rápidas. O AppImage é montado com
`packaging/appimage/build.sh`, que usa o podman.

Os textos da interface ficam em `resources/i18n/`, um arquivo por idioma.

## Próximos passos

O Vbrowser evolui com calma, mantendo o consumo de memória sob controle e revisando o que
cada nova versão do Servo libera:

- **Atualizações do motor:** acompanhar novas versões do Servo em branches dedicadas,
  verificando recursos e benchmarks de memória antes de atualizar.
- **Downloads de arquivos:** habilitar downloads assim que forem expostos de forma limpa
  pela versão fixada do Servo (veja o [ADR 0025](docs/adr/0025-downloads.md)).
- **Suporte ao Windows:** testar, empacotar e publicar builds para Windows junto ao Linux.
- **Memória e polimento:** continuar reduzindo o consumo em repouso e com várias abas, e
  ampliar recursos opcionais em `vb-features`.

## Como contribuir e comunidade

- Tem dúvida, ideia ou quer relatar como algum site se comportou? Participe nas
  [GitHub Discussions](https://github.com/VitorSaucedo/vBrowser/discussions).
- Encontrou um bug ou quer enviar código ou tradução? Veja [CONTRIBUTING.md](CONTRIBUTING.md).
- Encontrou uma falha de segurança? Relate de forma privada — veja [SECURITY.md](SECURITY.md).

## Licença

O Vbrowser é software livre, distribuído sob a [Mozilla Public License 2.0](LICENSE), a
mesma do Servo. Você pode usar, estudar, modificar e redistribuir o código. Quem distribuir
versões modificadas dos arquivos do Vbrowser precisa manter esses arquivos abertos, sob a
mesma licença.

O Vbrowser inclui material de terceiros, cada um com sua própria licença:

- as listas de bloqueio EasyList, EasyPrivacy e EasyList Portuguese (GPL-3.0 ou
  CC BY-SA 3.0);
- as fontes Inter e Space Grotesk (SIL Open Font License, em `resources/fonts/`);
- o motor Servo (MPL-2.0).
