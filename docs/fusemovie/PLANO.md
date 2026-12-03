# Fusemovie: plano único

**Este é o único plano do Fusemovie.** Juntou, em 2026-12-03, o plano antigo (tela Studio + Codex +
"Criar com IA", de 2026-11-11) e o plano da equipe de agentes com cursores (de 2026-11-24, revisado em
2026-12-03). Os arquivos `PLANO-EQUIPE-AGENTES.md` e `PROMPT-EQUIPE-AGENTES.md` foram apagados; o
prompt de início está em [`PROMPT.md`](PROMPT.md).

Fork de `storytold/filmcraft` (espelha o Adobe Premiere Pro, MIT OR Apache-2.0), seguindo o roteiro da
família Fuse em `C:/FuseDev/fuseopenphoto/docs/fuse-suite/`. Branch de trabalho: `studio-redesign`.
Como lançar agentes nesta máquina: [`ORQUESTRACAO.md`](ORQUESTRACAO.md), **só as regras** (seções 1, 5,
6 e 7); as Ondas 0 e 1 de lá já foram feitas e não se repetem.

## 0. Onde estamos

### 0.1 Feito (pré-release `latest-studio-redesign` do commit `860c8d7a`, 2026-11-12)

| Parte | Estado |
|---|---|
| Fork, build no GitHub (MSI + zip), marca Fusemovie, catálogos `{app}` | feito |
| Tela **Studio** (Início, Novo projeto, 5 modos, ferramentas, painéis, tema âmbar, modo compacto básico) | feito, **o dono ainda não viu no app real** |
| **Codex** dentro do app (`codex.rs`, `codex_panel.rs`, MCP `fusemovie`) | feito, **não testado de verdade** |
| **"Criar com IA"** com 1 agente (Codex) e o cursor âmbar na linha do tempo (`create_ai.rs`) | feito (commit `d2817019`), **não testado de verdade** |
| Transcrição (feature `whisper`) no instalador, `render_preview` de um clipe (`item`) | feito |
| Ondas 0 e 1 do `ORQUESTRACAO.md` (regras no `AGENTS.md`, catálogos sem conflito, T1 a T4) | feitas |

### 0.2 Teste do dono no instalador atual (etapa B0, não bloqueia o resto)

O dono instala a pré-release e manda print do que falhar:
1. Abre na Início; Novo projeto cria a sequência; arrastar um vídeo funciona; o vídeo toca.
2. Os 5 modos, as ferramentas e a linha do tempo no notebook (modo compacto).
3. Varinha › entrar com ChatGPT › "importe estes clipes e monte em sequência" (status "MCP conectado").
4. "Criar com IA" com 3 a 5 clipes curtos e um briefing de duas linhas.

O acabamento da tela sai desses prints (um agente Sonnet só, porque tudo cai em `studio/`). Erros do
Codex real: o orquestrador lê o log e corrige direto em `apps/filmcraft/src/codex.rs`.

### 0.3 O que este plano acrescenta

O **Claude Code** entra ao lado do Codex (seção 3.4), o "Criar com IA" de 1 agente vira a **equipe de
agentes com cursores reais** (seções 1 a 3), e o agente **Tomadas** gera clipes pelo **Higgsfield**
(seção 3.6). A tela Studio é a base: nada dela é refeito, só ganha "Criar com a equipe" e os cartões
dos agentes (seção 5).

## 1. O produto

O Fusemovie vira o editor de vídeo em que **uma equipe de agentes de IA edita o projeto ao mesmo
tempo, e cada agente aparece na tela com o seu cursor**: nome, cor e um balão dizendo o que está
fazendo. O usuário vê o roteiro virar cortes, títulos, legendas, música e cor, sem tocar em nada, e
pode parar, desfazer ou assumir a qualquer momento.

**Não é truque.** O cursor de um agente só se move em resposta a um comando real que ele executou pelo
MCP, e vai para o lugar real do efeito desse comando (o clipe na linha do tempo, a camada no monitor,
o botão do painel). Se o agente não fez nada, o cursor fica parado. Isso é o diferencial que vende: os
cursores dos vídeos virais de "Claude editando" são animação falsa; aqui é o app de verdade.

**Regra que não se negocia:** é proibido qualquer roteiro, animação gravada ou caminho pré-definido de
cursor. Posição, rótulo e balão saem só do comando que o agente acabou de executar e do resultado
dele. Se o teste de "nenhum cursor anda sem comando" (seção 10) falhar, a entrega não está pronta.

**Gerar tomadas novas.** O Claude Code (Opus 5.5) é ótimo em motion, 3D e montagem, mas não gera vídeo
filmado. Quando a edição precisa de uma tomada que o material não tem (um drone sobre a cidade, uma
mão segurando o produto, um personagem), o agente Tomadas pede ao Higgsfield, pelo MCP dele, e o clipe
gerado entra na linha do tempo como qualquer outro (seção 3.6).

Quem compra (decisão do dono, seção 9): criadores de conteúdo, agências pequenas e pequenos
negócios do Brasil que querem Reels e anúncios prontos sem saber editar. Interface em pt-BR (os
catálogos `{app}` já existem).

## 2. O que já existe e será reaproveitado

| Peça | Onde | Uso aqui |
|---|---|---|
| Controle por MCP | `filmcraft-cli mcp --bridge`, `docs/agents.md`, `docs/control-protocol.md` | toda edição dos agentes passa por ele (`command_run`, `command_batch`, `doc_inspect`, `render_preview`, `ui_*`) |
| Canal de controle | `apps/filmcraft/src/control_server.rs`, `crates/ui-egui/src/control.rs`, `crates/ui-egui/src/app/control.rs` (`drain_control`, fila `deferred`) | até 16 conexões ao mesmo tempo: uma por agente |
| Criar com IA (1 agente) | `crates/ui-egui/src/create_ai.rs` | receita, etapas `[[n]]`, editor travado, ritmo `PACE`, e **o cursor âmbar** (`fn cursor`, `paint_pointer`, `spot_pos`) que vira o cursor de cada agente |
| Backend Codex | `apps/filmcraft/src/codex.rs`, `crates/ui-egui/src/codex_panel.rs` | modelo de como abrir um processo de agente com o MCP `fusemovie` e token pelo ambiente |
| Voz | `crates/tts` (voz formante; Kokoro na feature `kokoro`) | narração local; ElevenLabs entra como opção (seção 6) |
| Transcrição | feature `whisper`, `transcript.*` | legendas automáticas |

Não reescrever nada disso. O trabalho é **generalizar de 1 agente para N** e **acrescentar o Claude**
ao lado do Codex.

## 3. Arquitetura

### 3.1 Identidade do agente no canal de controle

- `filmcraft-cli mcp --bridge ADDR --agent ID` (novo argumento opcional; `ID` = `[a-z0-9-]{1,24}`).
  O bridge acrescenta `"agent": "<ID>"` em todo request JSON. Sem `--agent`, nada muda (compatível
  com o que existe).
- O servidor de controle valida o `agent` (mesmo formato; senão erro e fecha, como os outros erros de
  protocolo) e o passa adiante junto com o comando até `drain_control`.
- O app mantém `agents: Vec<AgentPresence>` registrado pelo orquestrador da equipe (3.3):
  `{ id, nome, cor, papel, trilhas_permitidas, estado: Pensando|Editando|Esperando|Pronto|Erro,
  ultimo_alvo, cursor (posição animada) }`.

### 3.2 Cursores (novo módulo `crates/ui-egui/src/agent_cursors.rs`)

- Extrair de `create_ai.rs` o cursor (`paint_pointer`, a mola `k = 1 - exp(-dt*9)`, o anel ao pousar,
  o chip com o rótulo) para este módulo e fazer o `create_ai` usá-lo (o Criar com IA continua igual,
  agora como uma equipe de 1).
- Um cursor por agente, na cor dele, com o nome no chip e uma linha curta do que está fazendo
  ("cortando em 00:12", "título: Abertura", "ajustando volume da música").
- **Modelo visual (imagem do Levi Lab, mas real):**
  - seta de mouse clássica, preenchida com a cor do agente e com contorno branco de 1,5 px e sombra
    leve, para aparecer em cima de qualquer vídeo;
  - logo abaixo e à direita da ponta, uma etiqueta em pílula na mesma cor, com o nome do agente em
    branco e negrito (ex.: **Montador**, **Grafismo**, **Tomadas**);
  - embaixo da pílula, um balão menor e claro com a ação atual em uma linha (no máximo 40
    caracteres, com reticências), que troca a cada comando;
  - enquanto o modelo pensa, o balão mostra "pensando…" com três pontos animados e a seta fica
    parada; ao pousar no alvo, um anel na cor do agente pulsa uma vez;
  - escala acompanha o zoom da interface; legível num print 1080×1920 do modo vitrine.
  Só o desenho do cursor vem da imagem. Não copiar a marca, a janela `VIDEO.TSX` nem as animações dele.
- **Alvo do cursor = efeito real do comando**, calculado depois que o comando roda:
  - edição de linha do tempo (`timeline.*`, `sequence.*`, `clip.*`): posição do clipe/corte na
    Timeline (o `spot_pos` atual já faz isso);
  - gráficos, texto, efeitos, cor (`graphics.*`, `effects.*`, `lumetri.*`): o retângulo da camada no
    Program monitor; se o painel Effect Controls estiver aberto, o parâmetro mexido;
  - `ui_click` / `ui_drag` / `ui_scroll` do agente: o ponto exato do clique;
  - comandos sem lugar na tela (`project_inspect`, `command_list`, `render_preview`): o cursor não
    anda; o chip mostra "olhando o projeto" / "conferindo o quadro".
- Desenho só na camada `Order::Tooltip`, sem pegar input; repintura só enquanto algum cursor se move
  (regra já seguida em `create_ai.rs`).
- Dois cursores nunca se escondem: se os alvos coincidem, o segundo desloca 18 px.
- O cursor do **usuário** continua o do sistema; o editor fica travado durante a corrida como no Criar
  com IA, com "Parar" e "Assumir" na barra.

### 3.3 Orquestrador da equipe (novo `crates/ui-egui/src/team.rs` + backend em `apps/filmcraft/src/team_backend.rs`)

Sem planejamento livre entre agentes: o app reparte o trabalho, o que torna a corrida previsível e
sem conflito.

1. **Diretor** (1 processo): lê o briefing e o material (`doc_inspect`, `render_preview` de cada
   clipe com `item`) e devolve um plano JSON validado pelo app:
   `{ duracao_alvo, tarefas: [{papel, descricao, depende_de: []}] }`. Não edita nada.
2. O app abre os **especialistas**, cada um com o seu processo, a sua conexão `--agent` e as suas
   trilhas:
   | Papel | Cor padrão | Pode mexer em |
   |---|---|---|
   | Montador | âmbar | V1, A1 (cortes, ordem, ritmo, transições) |
   | Grafismo | violeta | V2 e acima (títulos, textos, legendas queimadas, motion) |
   | Som | ciano | A2 e acima (música, narração, efeitos, ganho, ducking) |
   | Cor | rosa | efeitos `lumetri.*` nos clipes de V1 (sem mover clipes) |
   | Tomadas | verde | gera clipes no Higgsfield e os coloca em V1/V2 só nos buracos que o Diretor marcou (seção 3.6) |
3. **Revisor** (no fim): `render_preview` em pontos do vídeo, aponta problemas; o app devolve cada
   problema ao especialista dono da trilha (no máximo 2 voltas).
- **Trava por trilha no servidor**: um comando que mexe fora das trilhas do agente volta
  `{"ok": false, "error": "a trilha V1 é do Montador"}` sem rodar. Comandos de leitura são livres.
- **Desfazer por agente**: cada comando registra o `agent`; "Desfazer tudo do Som" desfaz só os dele.
- Ritmo: o `hold`/`PACE` atual vale por agente, para as edições aparecerem uma a uma mesmo com 4
  agentes em paralelo.
- Limite de concorrência: 5 especialistas + diretor = 6 conexões (o servidor aceita 16).
- O plano do Diretor pode pedir tomadas: `{papel: "Tomadas", descricao, prompt_visual, duracao_s,
  formato, onde: {trilha, tempo}}`. O Montador deixa o espaço; o Tomadas preenche.

### 3.4 Provedores de modelo

- **Codex** (já existe): `codex app-server` com o login ChatGPT do usuário. Cada agente é uma
  conversa/thread própria; mesmo `CODEX_HOME`.
- **Claude** (novo, `apps/filmcraft/src/claude.rs`): roda o **Claude Code CLI que o usuário instalou e
  em que ele mesmo entrou**, em modo não interativo com JSON em fluxo
  (`claude -p --input-format stream-json --output-format stream-json --verbose`), com
  `--mcp-config` apontando só para o `fusemovie` (bridge com `--agent`), `--strict-mcp-config`, e
  `--allowedTools` restrito a `mcp__fusemovie__*`. Token de controle só pelo ambiente, como no Codex.
  Conferir as flags na documentação atual do Claude Code antes de codar; se mudaram, siga a
  documentação.
- Alternativa com chave de API (`ANTHROPIC_API_KEY` do usuário, guardada no cofre do sistema
  operacional, nunca em arquivo do projeto): mesmo CLI, outra autenticação.
- **Antes de vender** (portão, seção 8): confirmar nos termos atuais da Anthropic e da OpenAI se um app
  comercial pode abrir o CLI com o login de assinatura do próprio usuário. Se não puder, o produto
  usa só chave de API. Registrar a decisão em `docs/fusemovie/DECISOES.md`.
- O usuário escolhe o provedor por agente (ex.: Diretor no Claude, Montador no Codex). Padrão: todos no
  mesmo provedor.

### 3.5 Receitas

Generalizar `RECIPE` de `create_ai.rs` em receitas por papel (`crates/ui-egui/src/team/recipes/*.md`,
incluídas com `include_str!`), em inglês para o modelo, com as etapas `[[n]]` que a barra de progresso
mostra. Começar com 3 receitas de produto:

1. **Reel de fala** (pessoa falando para a câmera): cortes de silêncio, legendas, títulos de ênfase,
   música com ducking, cor.
2. **Anúncio de produto** (clipes + fotos + briefing): montagem rítmica de 15 a 30 s, textos de oferta,
   chamada final.
3. **Antes e depois / tutorial**: passos numerados, setas, zoom.

### 3.6 Agente Tomadas: geração de vídeo pelo MCP do Higgsfield

- **Conexão.** O processo do Tomadas é um Claude Code com dois MCPs no `--mcp-config`: o `fusemovie`
  (bridge com `--agent tomadas`) e o **Higgsfield** (servidor MCP remoto oficial, por HTTP).
  `--allowedTools` = `mcp__fusemovie__*` + só as ferramentas de geração e consulta do Higgsfield.
  Conferir na documentação atual do Higgsfield a URL do MCP, o tipo de login (OAuth) e os nomes das
  ferramentas antes de codar.
- **Conta do próprio usuário.** O usuário conecta a conta Higgsfield dele uma vez, em Configurações ›
  "Conectar Higgsfield", que roda o fluxo OAuth do Claude Code (`claude mcp add --transport http …` e
  a autenticação do `/mcp`). O Fusemovie nunca vê nem guarda a senha. Os créditos gastos são do
  usuário. Confirmar que o login OAuth continua valendo com `--strict-mcp-config`; se não, gravar a
  configuração do servidor no escopo do usuário e passar só o nome.
- **Custo sob controle.** Antes de gerar, o app mostra "Gerar 3 tomadas no Higgsfield (≈ N créditos)?"
  com "Gerar" e "Pular". O padrão é perguntar sempre, com a opção "não perguntar nesta corrida". Há um
  limite por corrida (padrão: 5 tomadas). Sem conta conectada, o Tomadas não entra na equipe e o
  Diretor planeja só com o material.
- **Fluxo real, com cursor:**
  1. O cursor verde vai até o buraco marcado na linha do tempo e o app desenha ali um clipe
     provisório listrado, com "gerando: drone sobre a cidade" e o progresso que o Higgsfield
     informar.
  2. O Tomadas chama a geração (texto→vídeo ou imagem→vídeo, usando um quadro do material via
     `render_preview` quando fizer sentido manter o visual) e consulta o andamento.
  3. Pronto o clipe, o app baixa para `<projeto>/Media/Higgsfield/` (o link do resultado expira) e o
     agente chama `media_import` + o comando de colocar na trilha. O cursor pousa no clipe novo e o
     provisório some.
  4. Falha ou créditos acabaram: o provisório fica vermelho com o motivo, e o Montador fecha o buraco
     com o material que existe.
- **Rótulo de origem.** Todo clipe gerado leva no painel do projeto a etiqueta "Gerado por IA
  (Higgsfield)" e o prompt usado, para o usuário saber o que é filmado e o que é gerado.
- **Codex:** fica com os outros papéis. O Tomadas roda no Claude. Se o Codex aceitar o mesmo MCP sem
  gambiarra, pode virar opção depois.

## 4. Modo vitrine (o vídeo que vende o produto)

- "Gravar a corrida": exporta um MP4 da janela inteira durante a corrida, com os cursores, em 1080p
  (usar a captura que o app já tem em `crates/ui-egui/src/capture.rs` ou um quadro por `ui.screenshot`
  a cada N ms montado pelo exportador; escolher o mais simples que funcione).
- Opção "acelerar": 4× nas esperas do modelo, 1× nas edições.
- Isso gera os vídeos de divulgação reais, no formato dos Reels "IA editando".

## 5. Interface (pt-BR, tokens do Studio em `crates/ui-egui/src/studio/`)

- Início › **"Criar com a equipe"** (substitui o "Criar com IA" desativado): material (arrastar
  pasta), briefing de 2 linhas, receita, duração, formato (9:16, 1:1, 16:9), provedor.
- Coluna direita durante a corrida: um cartão por agente (avatar com a cor, nome, papel, estado, última
  ação, tokens/tempo), e o plano do Diretor como lista de tarefas que vão sendo marcadas.
- Barra inferior: progresso, "Parar", "Assumir", "Desfazer tudo do <agente>".
- Fim: "Salvar", "Refazer com outro briefing", "Exportar Reel" (preset 1080×1920 H.264).
- Configurações › "Conectar Higgsfield" (estado: conectado / não conectado / créditos insuficientes) e
  o limite de tomadas por corrida.

## 6. Fora do Fusemovie, opcional (Onda 4)

- **ElevenLabs** como voz premium do agente Som (chave do usuário, cofre do sistema). A voz local
  (`crates/tts`, Kokoro) continua o padrão gratuito.
- **Pacote Motion** (animações prontas estilo "apps que não existem"): sidecar Remotion que renderiza
  clipes com alfa (ProRes 4444 ou WebM VP9 com alfa) e o Grafismo importa com `media_import`. Exige
  Node na máquina e **licença da Remotion para uso comercial por empresas de 4+ pessoas e para quem
  embute o render num produto** (conferir em remotion.pro antes). Modelos de referência:
  `C:\FuseDev\fuseaprova\marketing\stories-palmital\src` (V1 a V21), mas **sem nenhum asset ou marca
  do Fuse Aprova** no produto.

## 7. Licenças

- Fusemovie/FilmCraft: MIT OR Apache-2.0. Pode vender, com os avisos de licença e o `ATTRIBUTION.md`
  mantidos.
- Proibido acrescentar dependência AGPL ou GPL (ex.: OpenChatCut, VoiceStudio). Permitidas: MIT,
  Apache-2.0, BSD, MPL-2.0 (só se isolada em crate própria).
- Nada de tldraw (licença comercial paga) nem de copiar código de produtos fechados.

## 8. Ordem de implementação (ondas no formato do `ORQUESTRACAO.md`)

Regras de lá valem: no máximo 3 agentes ao mesmo tempo, worktree criada à mão, agente não espera CI,
um push por onda no `studio-redesign`, `cargo clippy` local antes do commit.

| Onda | Entrega | Arquivos principais | Pronto quando |
|---|---|---|---|
| B0 (dono, em paralelo) | testar o instalador atual (seção 0.2) e mandar prints; o acabamento da tela sai desses prints (um agente Sonnet só, arquivos de `studio/`) | `crates/ui-egui/src/studio/*` | dono aprovou a tela; não bloqueia A0 a A2 |
| A0 (orquestrador) | `--agent` no bridge e no servidor de controle; `agent` chega em `drain_control`; testes de protocolo (formato inválido fecha a conexão) | `apps/filmcraft-cli/src/{args,main}.rs`, `apps/filmcraft/src/control_server.rs`, `crates/ui-egui/src/control.rs` | teste com 2 conexões de agentes diferentes registra o `agent` certo em cada comando |
| A1 · T1 | `agent_cursors.rs` extraído; N cursores; alvo por tipo de comando; `create_ai` usando o módulo sem mudar o comportamento | `crates/ui-egui/src/{agent_cursors,create_ai}.rs` | teste de UI (padrão `crates/ui-egui/tests/it/`) com 3 agentes falsos mandando comandos: cada cursor termina no retângulo do clipe/camada certo; print em `docs/redesign/fusemovie/equipe-cursores.png` |
| A1 · T2 | backend Claude (`claude.rs`) no mesmo formato do `codex.rs`, escolha de provedor | `apps/filmcraft/src/claude.rs`, `crates/ui-egui/src/codex_panel.rs` (renomear o que for de provedor) | teste de unidade dos argumentos e do parse do stream JSON com uma gravação de saída real |
| A2 · T3 | orquestrador da equipe: Diretor → plano JSON validado → especialistas → Revisor; trava por trilha; desfazer por agente | `crates/ui-egui/src/team.rs`, `apps/filmcraft/src/team_backend.rs`, receitas | teste headless com modelo simulado (respostas gravadas) monta um Reel e nenhum agente edita fora das suas trilhas |
| A2 · T4 | interface "Criar com a equipe" e cartões dos agentes, pt-BR | `crates/ui-egui/src/studio/*`, catálogos | prints das telas; textos em `pt-br.tsv` com `{app}` |
| A2 · T5 | agente Tomadas: Higgsfield no `--mcp-config` do Claude, "Conectar Higgsfield", confirmação de créditos, clipe provisório na timeline, download e `media_import`, etiqueta "Gerado por IA" | `apps/filmcraft/src/claude.rs`, `crates/ui-egui/src/team.rs`, `crates/ui-egui/src/agent_cursors.rs`, tela de configurações | teste headless com o Higgsfield simulado (respostas gravadas: sucesso, demora e falha) coloca o clipe no buraco certo; 1 geração real feita pelo dono no portão |
| A3 | modo vitrine (gravar a corrida) | `capture.rs` / exportador | MP4 1080p de uma corrida com os cursores visíveis |
| portão do dono | instalar a pré-release e rodar "Criar com a equipe" de verdade com Claude e com Codex; confirmar termos de uso dos logins (3.4) | — | dono aprovou por print/vídeo |
| A4 (opcional) | ElevenLabs; Pacote Motion | seção 6 | conforme decisão do dono |

## 9. Decisões do dono (respondidas em 2026-12-03)

1. **Público:** criadores de conteúdo, agências pequenas e pequenos negócios, os três.
2. **Venda:** assinatura mensal.
3. **Login dos modelos:** a assinatura do próprio cliente (Claude/ChatGPT). Se os termos atuais da
   Anthropic ou da OpenAI não permitirem num app comercial, cai para chave de API do cliente e o dono é
   avisado (portão da seção 8).
4. **Higgsfield:** a conta do próprio cliente, que paga os créditos dele. O produto não revende
   créditos. Conferir nos termos do Higgsfield que o uso do MCP com a conta do cliente é permitido.
5. **Nome:** continua Fusemovie por enquanto; o dono vai trocar depois. Manter o nome só nos catálogos
   `{app}`, sem espalhar no código, para a troca ser simples.
6. **Assinatura de código do instalador Windows:** não por enquanto (o cliente verá o aviso do
   SmartScreen).
7. **macOS:** fica para depois; agora só Windows.

## 10. Critérios de aceite

- Com 4 especialistas rodando, cada comando executado move só o cursor do agente que o enviou, até o
  lugar real do efeito; nenhum cursor anda sem comando.
- Nenhum agente consegue editar trilha de outro (o servidor recusa com mensagem clara).
- Cursores no modelo visual da seção 3.2 (seta na cor do agente, pílula com o nome, balão com a ação);
  num print do modo vitrine dá para ler o nome e a ação de cada um.
- Não existe no código nenhum caminho de cursor gravado ou roteirizado: um teste derruba o modelo no
  meio da corrida e confere que todos os cursores param onde estavam.
- Com o Higgsfield conectado, o Diretor pede uma tomada, o app pergunta dos créditos, o clipe aparece
  como provisório, vira um clipe real no lugar marcado, e o arquivo fica em `Media/Higgsfield/` com a
  etiqueta "Gerado por IA". Sem conta conectada, a corrida termina normal sem o Tomadas.
- "Parar" encerra todos os processos de agente em até 2 s; "Desfazer tudo do <agente>" desfaz só as
  edições dele.
- O projeto final é uma sequência comum, editável, que abre de novo depois de salvo.
- Corrida de 3 a 5 clipes + briefing gera um Reel 9:16 exportável, com legendas, títulos, música e cor.
- Funciona com Claude e com Codex; o token de controle nunca aparece em argumento, log ou arquivo.
- `cargo clippy -D warnings` limpo; testes novos passam no `checks.yml`; pré-release publicada do commit
  final.

## 11. Fora deste plano

Abrir `.prproj`, vozes neurais (`neural-voices`), datas na lista de conversas do Codex, coluna do Codex
redimensionável no layout clássico, builds para macOS e Linux, assinatura de código do instalador
(decisões do dono na seção 9).
