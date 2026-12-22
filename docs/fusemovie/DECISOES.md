# Fusemovie: decisões registradas

Decisões que o [`PLANO.md`](PLANO.md) não cobria, ou que dependem de documentação externa. A mais
recente fica no fim. Cada uma diz a fonte e a data em que foi conferida.

## 2026-12-03 · Termos de uso: login do cliente em app comercial

Conferido nas páginas oficiais em 2026-12-03. **Não é parecer jurídico**: o dono confirma antes de vender
(portão da seção 8 do plano).

### Anthropic (Claude Code)

Fonte: <https://code.claude.com/docs/en/legal-and-compliance>, seções "Can customers offer Claude Code in
their products?" e "Authentication and credential use".

- **Permitido:** o usuário final entra no **binário do Claude Code sem modificação** com a **própria
  assinatura** ("Nor does it prevent an end user from signing in to the unmodified Claude Code binary with
  their own Claude subscription, including where a platform hosts Claude Code"), ou usa a **própria chave
  de API**.
- **Condições** (para um produto que roda o Claude Code): aceitar os Commercial Terms of Service da
  Anthropic; não modificar o binário nem desativar métodos de login; **não pagar, revender ou
  intermediar** o uso do Claude pelo cliente; o login acontece só pelo fluxo da própria Anthropic; o app
  **nunca** coleta, guarda ou repassa credenciais ou tokens da conta Claude.
- **Proibido:** o app oferecer "entrar com Claude.ai" dentro dele, ou usar tokens OAuth da assinatura
  fora do Claude Code (por exemplo, no Agent SDK dentro do nosso processo).
- **Atenção:** os limites das assinaturas Pro/Max/Ultra "pressupõem uso individual comum"; uma equipe de
  6 agentes em paralelo gasta o limite mais rápido.

**Decisão:** o Fusemovie abre o `claude` que o usuário instalou, sem mexer nele, e o login é feito
pelo próprio usuário no Claude Code (`claude` / `/login`), fora do Fusemovie. O Fusemovie não lê nem
guarda credenciais. A chave de API do usuário é a alternativa (variável de ambiente
`ANTHROPIC_API_KEY` passada ao processo; nunca em arquivo do projeto). **Pendente do dono:** aceitar
os Commercial Terms da Anthropic antes de vender.

### OpenAI (Codex)

Fontes: <https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites>
(atualizada em 2026-12) e a documentação do `codex app-server`.

- O uso do plano ChatGPT em **apps comerciais** é pelo programa **"Sign in with ChatGPT"**, só para
  parceiros aprovados ("We've launched with a limited set of partners"; parceiros comerciais preenchem
  um formulário de interesse em <https://openai.com/form/sign-in-with-chatgpt-interest/>).
- Ferramentas **open source** suportadas continuam liberadas a todos os usuários do ChatGPT.
- A documentação oficial não diz que um app comercial fechado pode usar o login ChatGPT do próprio
  Codex. Relatos de terceiros (não oficiais) dizem que a OpenAI não aprova esse uso sem parceria.

**Decisão:** o Fusemovie é open source (MIT OR Apache-2.0), então o desenvolvimento e o uso do código
aberto seguem com o login ChatGPT do Codex. **Para a versão vendida por assinatura, o Codex usa a chave
de API do cliente** até a OpenAI aprovar o Fusemovie no "Sign in with ChatGPT". **Pendente do dono:**
preencher o formulário de interesse da OpenAI, se quiser o login ChatGPT no produto pago.

### Higgsfield (MCP)

Fontes: <https://higgsfield.ai/enterprise-help-center/platform/integrations>,
<https://higgsfield-enterprise-help.higgsfield.app/docs/mcp-cli-integrations>,
<https://beta.higgsfield.ai/terms-of-use-agreement> (versão beta dos termos; a página
`higgsfield.ai/terms-of-service` deu 404 em 2026-12-03).

- MCP oficial: `https://mcp.higgsfield.ai/mcp`, HTTP "streamable", login **OAuth** da conta do usuário
  (sem chave de API). As gerações gastam os créditos do workspace do usuário, com o preço normal.
- Para o Claude Code a documentação oficial indica o CLI + skills do Higgsfield; o MCP por HTTP
  (`claude mcp add --transport http higgsfield https://mcp.higgsfield.ai/mcp` e `/mcp` › Authenticate)
  é o caminho padrão de qualquer cliente MCP e está listado como suportado ("another MCP-compatible
  agent").
- **Os nomes das ferramentas não são publicados.** Só aparecem no `tools/list` depois do login.
- Os termos (versão beta) liberam o acesso "para fins pessoais ou internos do próprio negócio" e o uso
  comercial dos resultados. Não falam de apps de terceiros que usam a conta do cliente.

**Decisão:** o cliente conecta a **própria** conta Higgsfield pelo fluxo OAuth do Claude Code; o
Fusemovie não vê a senha nem o token, não revende créditos e pergunta antes de cada gasto. Como os
nomes das ferramentas não são fixos, o `--allowedTools` libera o servidor inteiro (`mcp__higgsfield`) e
a receita do Tomadas descreve as ferramentas pela função. **Pendente do dono:** confirmar com o
Higgsfield (suporte ou termos finais) que um app comercial pode usar o MCP com a conta do cliente.

## 2026-12-03 · Claude Code CLI: flags conferidas

Fonte: <https://code.claude.com/docs/en/cli-reference>. As flags da seção 3.4 do plano continuam
valendo: `-p`, `--input-format stream-json`, `--output-format stream-json`, `--verbose`, `--mcp-config`
(arquivos ou JSON em linha, separados por espaço), `--strict-mcp-config`, `--allowedTools` (lista
separada por espaço), `--permission-mode`, `--model`, `--append-system-prompt`. O
`claude mcp login <nome>` roda o OAuth de um servidor HTTP sem o painel `/mcp`.

**Decisão:** a configuração do Higgsfield fica no escopo do usuário (`claude mcp add --scope user`),
porque a documentação não garante que o login OAuth vale com `--strict-mcp-config` + JSON em linha. O
Tomadas então roda sem `--strict-mcp-config`, com `--allowedTools` limitado a `mcp__fusemovie` e
`mcp__higgsfield`; os outros agentes rodam com `--strict-mcp-config`.

## 2026-12-03 · Token de controle no `--mcp-config` (verificado)

Testado com o Claude Code 2.1.335 real: um servidor MCP stdio passado em `--mcp-config` (JSON em
linha, com `--strict-mcp-config`) recebe `${VAR}` **expandido** no `env` e nos `args`, e também
**herda** o ambiente do processo `claude`. Então o `claude.rs` põe `"${FILMCRAFT_CONTROL_TOKEN}"` no
`env` do servidor `fusemovie` e o token só existe no ambiente do processo, nunca na linha de comando.

## 2026-12-03 · Ordem da onda A2

T3 (orquestrador), T4 (tela) e T5 (Tomadas) mexem todos em `team.rs`. Para não haver conflito, a A2
roda em duas partes: primeiro T3 sozinho, que define a API de `team.rs`; depois T4 e T5 em paralelo.

## 2026-12-03 · Trava por trilha e desfazer por agente (A2 · T3)

**Trava.** Antes de rodar, o app lê nos parâmetros do comando de um agente da equipe as trilhas que
ele toca: `track`, `audioTrack`, `tracks`, `toTrack` ("V2", id da trilha, "new"; nos `graphics.*` o
número é o índice da trilha de vídeo), e `clip`/`clips` (a trilha onde o clipe está; legenda = "C").
Comandos de leitura (`journal = false`) são livres; se nada disso aparece e o comando não está na
lista curta dos que não mexem em trilha (`playhead.*`, seleção, `file.import`,
`transcript.generate`, `jobs.*`), o pedido é recusado ("diga em que trilha..."). Depois que o comando
roda, o app compara as trilhas antes e depois: se o efeito passou para uma trilha que não é do agente
(sync lock, destino implícito do áudio), o comando é desfeito (`Session::revert_to`) e volta a mesma
recusa. Cliques e teclas (`ui.click`, `ui.drag`, `ui.key`, `ui.type`) de agente da equipe são
recusados.

**Desfazer por agente.** Cada edição aceita de um agente guarda o projeto antes e depois (`Arc`, sem
cópia). "Desfazer tudo do X" devolve cada trilha (e as legendas) que X mudou ao estado de antes da
primeira mudança dele, num único passo de desfazer, e deixa o resto do projeto como está. Antes,
confere a corrente: em cada trilha, o "antes" de cada edição de X tem de ser igual ao "depois" da
edição anterior de X, e o estado atual igual ao "depois" da última. Se outra edição (de outro agente
ou do usuário) mexeu nessa trilha no meio ou depois, a operação é recusada com "Outra edição mexeu na
trilha V1 depois do Montador: desfaça essa primeiro" em vez de apagar o trabalho do outro. Itens
importados no painel do projeto e mudanças fora das trilhas não voltam por agente (use Desfazer).
Escolhido por ser o mais simples correto com edições intercaladas: não refaz comandos nem depende da
ordem do histórico global.

## 2026-12-04 · Agente Tomadas e Higgsfield (A2 · T5)

Fonte do `claude mcp`: <https://code.claude.com/docs/en/mcp>, conferida em 2026-12-04. O `claude mcp
list`/`get` mostra `✔ Connected`, `! Needs authentication` ou `✘ Failed to connect`; o
`claude mcp login <nome>` roda o OAuth do servidor fora do `/mcp`.

- **Onde fica.** Configurações › Plug-ins › grupo "Higgsfield": o estado (conectado / não conectado /
  créditos insuficientes), o botão "Conectar Higgsfield" e "Tomadas geradas por corrida"
  (`plugins.higgsfieldShotsPerRun`, padrão 5, de 1 a 20). Não há página de IA nas preferências, e
  criar uma categoria nova mexia na ordem das categorias testada pelo engine.
- **Conexão.** O estado vem de `claude mcp get higgsfield` (conectado = uma linha com "Connected" sem
  "Failed"). "Conectar Higgsfield" roda, só no clique, `claude mcp add --scope user --transport http
  higgsfield https://mcp.higgsfield.ai/mcp` (quando falta) e depois `claude mcp login higgsfield`,
  que abre o navegador pelo próprio Claude Code; o Fusemovie não vê senha nem token. Sem navegador
  local, o `login` pede para colar a URL num terminal: aí a conexão falha com a mensagem do Claude
  Code e o usuário roda o mesmo comando num terminal.
- **Créditos insuficientes.** O app não consulta saldo (não há como sem gastar nem sem as
  ferramentas, que só existem depois do login). O estado vira "créditos insuficientes" quando o
  Tomadas informa `team.shot {failed, credits: true}`; vale até a próxima verificação. Nesse estado
  `TeamStart::shots` é desligado.
- **Preço.** O custo de uma geração não é conhecível sem gastar nem sem as ferramentas. O diálogo
  mostra "Custo conforme o seu plano Higgsfield".
- **Confirmação e limite garantidos pelo app.** O processo do Tomadas só abre depois do "Gerar", e é
  um processo por tomada confirmada, encerrado quando o turno dele acaba (tomada na linha do tempo
  ou falha). O app abre no máximo `plugins.higgsfieldShotsPerRun` processos por corrida; as tomadas
  além do limite, as puladas e as que falham passam para o Montador como tarefa "feche o buraco"
  (só em V1; um buraco em V2 é só uma camada a menos). "Não perguntar nesta corrida" vale para a
  resposta dada (Gerar ou Pular). O Tomadas só entra com o provedor Claude; com Codex,
  `TeamStart::shots` vira falso no `team::start`.
- **Comandos novos (só no app, pelo canal de controle).** `team.shot {progress?, failed?, credits?}`
  (o Tomadas informa o andamento; o cursor verde vai para o buraco) e `media.importUrl {url, name?}`:
  só `https://`, nome simples terminado em `.mp4/.mov/.m4v/.webm` (sem `..`, barras ou `:`), tipo
  `video/*` ou `application/octet-stream`, começo de arquivo de vídeo (caixa ISO/QuickTime ou
  WebM), no máximo 512 MiB, dentro de 80 s (o bridge espera 90 s), nunca sobrescreve
  (`nome-2.mp4`), e não deixa arquivo parcial. O projeto precisa estar salvo (a pasta `Media` é ao
  lado do `.fcproj`); sem isso as tomadas não são oferecidas. O download roda no app desktop
  (`ureq` + rustls, o mesmo cliente do `filmcraft-speech`), porque o `filmcraft-ui-egui` também
  compila para a web.
- **Rótulo de origem.** O item importado pelo Tomadas leva nos metadados `Description` = "Gerado
  por IA (Higgsfield)" (coluna padrão do painel do projeto) e `Log Note` = o prompt; ficam salvos no
  projeto.

## 2026-12-04 · Uma geração paga por tomada confirmada (trava no app)

A receita do Tomadas proíbe gerar mais de uma vez por tomada, mas o app não confiava só nisso. O
`claude.rs` conta, em cada processo do Tomadas, as chamadas ao `higgsfield` que podem gastar
créditos. Como os nomes das ferramentas não são publicados, conta toda ferramenta cujo nome não é
claramente de leitura (`get`, `list`, `status`, `balance`, `credit`, `search`, `model`, `history`,
`result`, `wait`). Na segunda, o processo é encerrado e a tomada vira falha (o Montador fecha o
buraco). **Limite:** o Claude Code pode já ter começado a chamada quando a linha chega ao app; a
trava corta o resto do turno, mas não garante que a segunda chamada não saiu. Escolhida por ser a
mais simples sem conhecer os nomes reais; trocar por uma lista exata depois da primeira geração
real.

## 2026-12-04 · Claude Code no instalador, com login pelo app (decisão do dono)

O dono esclareceu que o Fusemovie **não será vendido**: é um projeto pessoal, distribuído a amigos.
Com isso, as pendências comerciais acima (Anthropic, OpenAI, Higgsfield) deixam de bloquear.

- O instalador e o zip portátil levam o `claude.exe` do pacote oficial
  `@anthropic-ai/claude-code-win32-x64` (o mesmo binário que a extensão do VS Code usa), ao lado do
  app, como o `codex.exe`. Licença do pacote: proprietária da Anthropic (`LICENSE.md` do pacote),
  fora da lista de licenças da casa; entra por decisão do dono, para uso pessoal.
- Como o Codex, o Claude Code roda com uma pasta própria do app
  (`CLAUDE_CONFIG_DIR=%APPDATA%\Fusemovie\claude-home`): login, conversas e o servidor Higgsfield
  ficam separados do Claude Code do usuário. `ANTHROPIC_API_KEY`, tokens e `ANTHROPIC_BASE_URL`
  do ambiente não chegam ao processo.
- **Entrar com o Claude** abre uma janela do PowerShell com o login oficial do próprio Claude Code
  (`claude auth login --claudeai`); o navegador e a conta são do Claude Code. O app só confere se o
  arquivo de login (`.credentials.json`) existe, nunca o lê, e espera até 10 minutos. **Sair** roda
  `claude auth logout`.

## 2026-12-05 · Motion graphics com HyperFrames (decisão do dono)

O Claude Code e o Codex do painel da IA fazem motion graphics (títulos animados, aberturas, lower
thirds, legendas e gráficos animados) com o **HyperFrames** (heygen-com/hyperframes, Apache-2.0): a
IA escreve uma composição HTML animada, o CLI do HyperFrames renderiza um MP4 (Chrome headless e
depois FFmpeg) e a IA importa o MP4 com `media_import` e o põe na timeline com os comandos do editor.

- **Skills:** `hyperframes` e `hyperframes-cli` do commit `e40861cbb219ba6c93e7a190a871566a41be5913`
  (CLI 0.10.15), sem alterações, em `apps/filmcraft/vendor/hyperframes/` com `LICENSE` e `NOTICE`.
  Ficaram de fora `media-use`, `figma`, os testes e as fontes `.woff2` do preset `code-editorial`
  (fontes não entram neste repositório). Vão embutidas no app (`apps/filmcraft/src/skills.rs`) e são
  escritas, só o que mudou, onde cada CLI documenta que lê skills de projeto: o Claude Code em
  `%APPDATA%\Fusemovie\claude\.claude\skills` (a pasta de trabalho do processo; `.claude` é caminho
  protegido, a IA não o edita) e o Codex em `<pasta Motion>\.agents\skills`. A doc do Claude Code não
  diz se `CLAUDE_CONFIG_DIR` muda a pasta de skills do usuário, e a do Codex não cita
  `$CODEX_HOME/skills`; por isso não usamos `claude-home\skills` nem `codex-home\skills`. Erro de
  escrita vira aviso no log.
- **Pasta Motion:** `<pasta do projeto>\Motion` quando o projeto está salvo; sem projeto salvo,
  `%APPDATA%\Fusemovie\motion`, e a IA sugere salvar e começar outra conversa. O painel avisa o
  backend do projeto aberto; o Claude passa a usar a pasta nova na mensagem seguinte (mesma sessão);
  o Codex, na conversa seguinte.
- **Permissões do Claude Code** (continua `--permission-mode dontAsk`; o que não está liberado é
  recusado): `--tools Read,Bash,PowerShell,Edit,Write,Skill` (PowerShell só no Windows, onde é o shell
  principal); `--allowedTools` com `Bash(...)` e `PowerShell(...)` só para
  `node "<skills>/hyperframes/scripts/plugin-cli.mjs" *` (o lançador das skills, pelo caminho exato,
  com barras normais e invertidas), `npx hyperframes *` e `ffprobe *` (as skills conferem o MP4 com
  ele); `Edit` e `Write` só em `//c/.../Motion/**`; `Skill(hyperframes)` e `Skill(hyperframes-cli)`;
  e `--add-dir <pasta Motion>`. **Desvio do pedido:** a cwd do processo continua sendo a pasta do app,
  não a pasta Motion, para que um `.claude/settings.json` deixado na pasta de um projeto não libere
  ferramentas. Risco que fica: o `--add-dir` carrega skills de `<Motion>\.claude\skills`, e o
  `allowed-tools` de uma skill plantada ali vale durante o turno dela.
- **Permissões do Codex:** com projeto, a conversa roda com `cwd` na pasta Motion,
  `sandbox: workspace-write`, `approvalPolicy: never`, rede liberada
  (`sandbox_workspace_write.network_access`, para o npx baixar o CLI e o HyperFrames baixar o Chrome),
  escrita também em `%USERPROFILE%\.cache\hyperframes` e `%LOCALAPPDATA%\npm-cache`, e o ambiente
  dos comandos por `shell_environment_policy.set` (chaves passadas no `config` do `thread/start`). O
  Codex tem shell livre dentro do sandbox; o limite é o sandbox e as instruções. Se o Chrome não
  abrir dentro do sandbox no Windows, fica para o teste real.
- **Node.js:** o app procura `FILMCRAFT_NODE`, depois `node\node.exe` ao lado do app, depois o
  `PATH`, e põe a pasta do Node (e a do FFmpeg) na frente do `PATH` dos dois processos. O workflow
  baixa o zip oficial `node-v26.14.0-win-x64.zip` (SHA-256 fixo, conferido também no
  `SHASUMS256.txt`) e o `package.ps1 -NodeDir` instala `node.exe`, `npm`/`npx` (`node_modules\npm`,
  `npm.cmd`, `npx.cmd`) e o `LICENSE` em `node\`. **Pendente do dono:** o Node é MIT, mas o npm (que o
  npx e o lançador das skills exigem) é **Artistic-2.0**, fora da lista de licenças da casa; o passo
  do workflow só roda com a variável do repositório `FUSEMOVIE_BUNDLE_NODE=1`. Sem Node, o painel
  avisa e as instruções dizem que motion graphics não estão disponíveis.
- **CLI do HyperFrames:** não vai no instalador. O npx baixa `hyperframes@0.10.15` na primeira vez
  (fixado por `HYPERFRAMES_STANDALONE_CLI_VERSION`). Assim a dependência opcional `sharp` e a
  `@img/sharp-libvips-*` (LGPL-3.0) não entram no instalador. Dependências diretas do CLI
  conferidas: MIT e Apache-2.0.
- **FFmpeg:** obrigatório para renderizar (com libx264 ou um encoder H.264 de GPU) e **nunca**
  embutido (AGENTS.md §2). O app procura `HYPERFRAMES_FFMPEG_PATH`/`HYPERFRAMES_FFPROBE_PATH`, o
  `PATH`, `%LOCALAPPDATA%\Microsoft\WinGet\Links` e `...\WinGet\Packages\Gyan.FFmpeg*\*\bin`, e passa
  os dois caminhos ao processo da IA. Sem FFmpeg, o painel mostra o aviso e o botão **Instalar
  FFmpeg**, que abre uma janela do PowerShell com `winget install --id Gyan.FFmpeg -e
  --accept-source-agreements --accept-package-agreements` (pausa se der erro); o app procura de novo
  a cada 3 s por 30 minutos. O Claude pega o FFmpeg novo na mensagem seguinte; o Codex, na conversa
  seguinte.
- **Telemetria desligada:** os processos recebem `HYPERFRAMES_NO_TELEMETRY=1` e `DO_NOT_TRACK=1` (as
  variáveis de opt-out que o CLI lê) e `HYPERFRAMES_NO_UPDATE_CHECK=1`. As instruções proíbem
  `events`, `feedback`, `telemetry`, `auth`, `share`, `publish`, `cloud`, `upgrade`, `preview` e
  `play`, e mandam pular as notas de uso das skills.
- **Primeira vez:** o npx baixa o CLI do npm, o HyperFrames baixa o Chrome fixado para
  `%USERPROFILE%\.cache\hyperframes`, e é preciso ter FFmpeg. Nada disso foi rodado no
  desenvolvimento.

## 2026-12-06 · Node.js e npm no instalador (decisão do dono)

O npm, que o `npx` do HyperFrames precisa, tem licença Artistic-2.0. É uma licença aberta e aprovada
pela OSI, mas não está na lista padrão do projeto. O dono decidiu incluir o Node.js (MIT) com o npm no
instalador, para que o motion graphics funcione sem instalar nada. O passo "Fetch Node.js" do
`build-windows.yml` roda sempre. O FFmpeg continua fora do instalador (GPL): o usuário instala pelo
botão "Instalar FFmpeg".

As skills do Fusemovie e do HyperFrames ficam nas pastas de skills documentadas de cada provedor:
- **Claude Code:** `.claude/skills` dentro da pasta de trabalho do processo.
- **Codex:** `$CODEX_HOME/skills` e `.agents/skills` dentro da pasta de trabalho.

## 2026-12-08 · Entrar no Fuse no app (S2)

- **Chave embutida inválida:** se `FUSE_ACESSO_CHAVE` existe mas não é uma chave Ed25519 válida, a
  porta fica fechada (a tela aparece e entrar sempre falha, com erro no log). É a opção segura: um
  build quebrado não abre sem passe. Um teste confere que a chave do `build-windows.yml` é válida.
- **Sair do Fuse** (menu ☰ do Studio) apaga só o passe de `acesso.json` e mantém o id do aparelho.
  Apagar o arquivo inteiro geraria um aparelho novo a cada saída e gastaria o limite de 2 aparelhos
  do amigo. O mesmo vale para o bloqueio na renovação.
- **Renovação:** só o 403 `{"bloqueado":true}` traz a porta de volta. Sem rede, erro do servidor, 401
  ou passe novo que não confere mantêm o passe guardado enquanto ele valer.
- **Dependências novas do app:** `ed25519-dalek` 2 (BSD-3-Clause) e `base64` 0.23 (MIT OR
  Apache-2.0), as duas já no `Cargo.lock`.
