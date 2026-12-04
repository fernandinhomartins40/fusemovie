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
