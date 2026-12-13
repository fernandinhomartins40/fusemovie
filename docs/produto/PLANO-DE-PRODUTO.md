# Fusemovie: plano de produto
> Gerado em 13/12/2026 a partir da auditoria FUSE e de pesquisa de mercado. Commit: 6d3f2d5 (branch studio-redesign; o repositório não tem main). Para implementar com o Claude Code: comece pela seção 9.

## 1. Resumo em uma página

| Item | Resposta |
|---|---|
| O que é | Editor de vídeo profissional para Windows, em Rust puro, fork do FilmCraft (storytold, licença MIT OU Apache-2.0), com a tela "Studio" da família Fuse e, por cima, uma **equipe de agentes de IA** (Diretor, Montador, Grafismo, Som, Cor, Tomadas, Revisor) que edita o projeto ao mesmo tempo, cada um com o seu cursor real na tela. |
| Para quem (plano do repo) | Criadores de conteúdo, agências pequenas e pequenos negócios do Brasil que querem Reels e anúncios prontos sem saber editar (`docs/fusemovie/PLANO.md` seção 9). |
| Por que alguém pagaria | Porque "mande os clipes e um briefing de duas linhas, receba um Reel editado, com legenda, música e cor, num projeto que você ainda pode ajustar" resolve a dor de quem não sabe editar, e a edição acontece num editor de verdade, não numa caixa-preta. |
| Estado atual em uma frase | Motor de edição herdado muito amplo (alpha, cerca de 56% "pronto para trabalho real" segundo o upstream), recursos de IA da Fuse escritos mas **não testados no app real**, instalador Windows público sem login, e o dono registrou em 04/12/2026 que o Fusemovie "não será vendido". |
| Nota da matriz FUSE | 52 de 100 (em construção, classe E). |
| Recomendação | **Reposicionar, com uma condição.** O produto vendável não é "outro Premiere"; é "Reel pronto com uma equipe de IA, editável". Só vale investir como produto se o Charles reverter a decisão de 04/12 (uso pessoal) e aceitar as mudanças de licença e distribuição da seção 11. Se mantiver uso pessoal, o plano se reduz às Fases 0 e 1 técnicas, sem cobrança. |
| 3 próximos passos | 1) Charles testa a pré-release com 3 a 5 clipes reais e confirma se a "equipe de IA" funciona (etapa B0 e portão do dono do `PLANO.md`). 2) Charles decide: produto comercial ou uso pessoal (seção 11). 3) Fase 0: publicar o commit local que remove as marcas ArtCraft, criar `main` protegida e ligar o login do fuse-acesso (tarefas 1 a 3). |

## 2. Nome, marca e domínio

### 2.1 Diagnóstico

- O app não tem domínio no DNS da FUSE. `fusemovie.com.br` e `fusemovie.com` estão **livres** (Hostinger, 13/12/2026).
- O nome mistura "Fuse" com a palavra inglesa "movie" e não diz o diferencial (equipe de IA). O próprio plano registra que o dono "vai trocar depois" (`docs/fusemovie/PLANO.md` seção 9, item 5) e o nome já está isolado em `brand.env` (`BRAND_NAME=Fusemovie`), então trocar é barato.
- A família Fuse propôs nomes no padrão "Fuse Open Film" (`docs/fuse-suite/README.md` do repositório fuseopenphoto).

### 2.2 Nomes sugeridos (conferidos em 13/12/2026)

| Nome | .com.br | .com | Comentário |
|---|---|---|---|
| **Edita Junto** | livre | livre | Recomendado para o produto comercial: comunica a equipe de IA editando com você. |
| **Equipe de Corte** | livre | livre | Forte para vídeo de demonstração ("conheça sua equipe de corte"). |
| **Fusemovie** | livre | livre | Pode ficar se o Charles quiser manter a família Fuse; registrar os dois domínios já. |
| **Fuse Filme** | livre | livre | Versão em português do nome atual. |
| **Reel Pronto** | livre | ocupado | Descreve o resultado; só .com.br livre. |
| Montaia | ocupado | ocupado | Descartado. |

### 2.3 Riscos de marca e de terceiros

| Risco | Evidência | O que fazer |
|---|---|---|
| Marcas ArtCraft (nome, logotipo, símbolo) ainda no repositório público | `docs/brand/` com `LICENSE-brand.txt` e logotipos no clone; `docs/upstream-README.md` usa os logotipos | O piloto fez o commit local `0f0ded4` que remove `docs/brand` e ajusta textos; **ainda não está no GitHub** (o clone em 6d3f2d5 ainda tem a pasta). Publicar (tarefa 1). |
| O projeto se mede como clone do Adobe Premiere Pro | `docs/target-app-parity.md`, `ROADMAP.md` ("Progress toward parity with Adobe Premiere Pro") | Não usar "Premiere" em marketing; manter as regras de sala limpa do upstream (`AGENTS.md` seção 2: sem arte, ícones ou textos da Adobe) |
| Nome de comandos internos `lumetri.*` (Lumetri é nome de recurso da Adobe) | 184 linhas com "lumetri" em `crates/ui-egui/src`; nenhuma no catálogo pt-BR | Baixo risco porque não aparece ao usuário; se virar API pública documentada para terceiros, renomear |
| Codecs próprios H.264, HEVC e ProRes | `crates/h264`, `crates/h264enc`, `crates/hevc`, `crates/prores`; README do upstream ("codecs are our own") | Licença de software não cobre patentes. H.264: o pool da Via LA isenta as primeiras 100 mil unidades por ano e cobra US$ 0,20 por unidade depois (via-la.com). HEVC tem pools próprios e ProRes é tecnologia da Apple: **conferir com advogado antes de vender**. Alternativa: usar o codificador do sistema (Media Foundation no Windows) para exportar H.264/HEVC. |
| Binário proprietário do Claude Code embutido no instalador | `.github/workflows/build-windows.yml` (linha 78, `npm pack '@anthropic-ai/claude-code-win32-x64'`); `docs/fusemovie/DECISOES.md` (04/12/2026: "Licença do pacote: proprietária da Anthropic... entra por decisão do dono, para uso pessoal") | Para vender, **não redistribuir** o binário: pedir ao usuário que instale o Claude Code oficial, como o próprio `DECISOES.md` previa em 03/12 |
| npm (Artistic-2.0) embutido com o Node.js | `DECISOES.md` (06/12/2026) | Licença aberta e aprovada pela OSI; manter avisos de licença no instalador |

## 3. O que o produto faz hoje

Base herdada (upstream FilmCraft, medida pelo upstream em 10/10/2026): 45 crates, cerca de 343 mil linhas de Rust, 2.520 testes (`docs/target-app-parity.md`, tabela "Headline"). No clone: 51 itens em `crates/`, 3 apps em `apps/`, cerca de 474 mil linhas em arquivos `.rs` dentro de `crates/` (contagem direta com `find` e `wc`, inclui testes).

### 3.1 Funcionalidades herdadas (com evidência)

| Módulo | Funcionalidade | Evidência |
|---|---|---|
| Edição | Linha do tempo multifaixa, cortes, ferramentas, monitores Source e Program, marcadores, espaços de trabalho com painéis encaixáveis | `crates/edit`, `crates/engine`, `crates/ui-egui/src/panels`, `ROADMAP.md` (M3, UI.3, UI.6) |
| Formatos | Decodificação e codificação próprias: H.264, HEVC, ProRes, DNx, AV1, VP8, VP9, MPEG-2; contêineres MP4/ISOBMFF, Matroska, MXF, MPEG-TS, AVI, Ogg; áudio AAC, AC-3, FLAC, MP3, Opus | `crates/{h264,h264enc,hevc,prores,dnx,av1,vp8,vp9,mpeg2v,isobmff,matroska,mxf,mpegts,avi,ogg,aac,ac3,flac,mp3enc,opus}` |
| Cor | Gradação de cor, escopos | `crates/color`, `crates/scopes` |
| Áudio | DSP, medidores de loudness | `crates/audio-dsp`, `crates/audio` |
| Títulos e legendas | Texto, legendas, transcrição (feature `whisper`) | `crates/text`, `crates/captions`, `crates/speech`, `docs/captions.md`, `docs/transcripts.md` |
| Voz | Síntese de voz local (formante; Kokoro na feature `kokoro`) | `crates/tts`, `crates/tts-text` |
| Exportação e intercâmbio | Exportação e troca de projetos | `crates/export`, `crates/interchange`, `docs/project-files.md` |
| Controle por agentes | Todo comando é acessível por canal de controle JSON e servidor MCP (`filmcraft-cli mcp --bridge`) | `docs/agents.md`, `docs/control-protocol.md`, `apps/filmcraft/src/control_server.rs`, `crates/ui-egui/src/control.rs` |
| Idiomas | Catálogo pt-BR com 3.958 linhas e vários outros idiomas | `crates/ui-egui/src/i18n/pt-br.tsv`, `ATTRIBUTION.md` |
| Versão web | App em WebAssembly | `apps/filmcraft-web`, `docs/web.md` |

### 3.2 Funcionalidades acrescentadas pela Fuse

| Funcionalidade | Evidência | Estado declarado |
|---|---|---|
| Marca isolada em um arquivo | `brand.env`, lido por `crates/ui-egui/build.rs` e `packaging/windows/package.ps1` | feito |
| Tela Studio (Início, Novo projeto, 5 modos, barra superior, painéis, tema âmbar, modo compacto) | `crates/ui-egui/src/studio/{home,new_doc,mode_bar,top_bar,right,bottom,tools,style}.rs` | feito, "o dono ainda não viu no app real" (`PLANO.md` 0.1) |
| Codex dentro do app (painel de chat que opera o editor pelo MCP) | `apps/filmcraft/src/codex.rs` (816 linhas), `crates/ui-egui/src/codex_panel.rs` | feito, "não testado de verdade" |
| "Criar com IA" com 1 agente e cursor âmbar | `crates/ui-egui/src/create_ai.rs` (1.255 linhas) | feito, não testado de verdade |
| Equipe de agentes com cursores reais | `crates/ui-egui/src/team.rs` (1.128), `agent_cursors.rs` (398), `studio/team_screen.rs` (494), `team/tests.rs`, receitas em `crates/ui-egui/src/team/recipes/` (diretor, editor, grafismo, som, cor, tomadas, revisor, reel de fala, anúncio de produto, tutorial) | código presente; sem evidência de teste no app real |
| Claude Code como provedor (além do Codex) | `apps/filmcraft/src/claude.rs` (828 linhas), fixtures em `apps/filmcraft/src/claude/fixtures` | código presente |
| Agente Tomadas: gera clipes no Higgsfield com confirmação de créditos | `apps/filmcraft/src/higgsfield.rs`, `crates/ui-egui/src/team/shots.rs`, `DECISOES.md` (04/12/2026) | código presente |
| Motion graphics com HyperFrames (HTML animado renderizado em MP4) | `apps/filmcraft/src/motion.rs`, `skills.rs`, `skills_motion.rs`, `apps/filmcraft/vendor/hyperframes/`, `DECISOES.md` (05/12/2026) | código presente; "Nada disso foi rodado no desenvolvimento" |
| Instalador MSI e zip por GitHub Actions, pré-release contínua | `.github/workflows/build-windows.yml`, `packaging/windows/` | feito |
| Checks e testes | `.github/workflows/checks.yml`, `full-tests.yml` | feito; piloto: 34/34 e 72/72 testes filtrados passaram, clippy limpo |

### 3.3 O que está no ar

Só a pré-release pública `latest-studio-redesign` na página de Releases do GitHub, que qualquer pessoa pode baixar (registro do piloto).

## 4. O que falta ou está quebrado

| # | Problema | Evidência | Gravidade |
|---|---|---|---|
| Q1 | Recursos de IA (Studio, Codex, Criar com IA, equipe, Tomadas, motion) nunca testados pelo dono no app real | `PLANO.md` 0.1 e 0.2; `DECISOES.md` 05/12 | Crítica |
| Q2 | Login "Entrar no Fuse" (fuse-acesso) não está no código; o instalador abre para qualquer pessoa | `docs/fusemovie/ACESSO.md`; nenhum `FUSE_ACESSO` ou "Entrar no Fuse" em `.rs` ou `.yml` | Alta |
| Q3 | Commit local que remove marcas ArtCraft (`0f0ded4`) não publicado | registro do piloto; `docs/brand/` presente no clone | Alta (licença de marca do upstream) |
| Q4 | Não há branch `main`; o padrão é `studio-redesign`; o build do instalador escuta `main` e `studio-redesign` | `git branch -a`; `build-windows.yml` linha 9 | Média |
| Q5 | Instalador sem assinatura de código (aviso do SmartScreen) | `PLANO.md` seção 9 item 6 | Alta para venda |
| Q6 | Só Windows; macOS fica para depois | `PLANO.md` seção 9 item 7 | Média |
| Q7 | Binário proprietário do Claude Code redistribuído no instalador | seção 2.3 | Bloqueia venda |
| Q8 | Possíveis obrigações de patente dos codecs próprios | seção 2.3 | A conferir antes de vender |
| Q9 | Depende do FFmpeg instalado pelo usuário para motion graphics (o FFmpeg não vai no instalador por ser GPL) | `DECISOES.md` 05/12 | Média |
| Q10 | Primeira execução de motion baixa CLI do HyperFrames e um Chrome, e exige FFmpeg | `DECISOES.md` 05/12 ("Primeira vez") | Média (atrito e tamanho) |
| Q11 | `cargo test -p filmcraft --bins` não compila no Linux sem a biblioteca alsa | registro do piloto | Baixa (o CI é Windows) |
| Q12 | Sem telemetria de falhas consentida nem canal de suporte | sem evidência no código de Fuse | Média |
| Q13 | Upstream em alpha: cerca de 56% pronto para trabalho real; lacunas de estabilidade no Windows/Intel listadas pelo upstream | `ROADMAP.md`, tabela "Readiness by audience" (Essentials: "Launch crashes on Windows / Intel / older macOS") | Alta para público leigo |
| Q14 | Upstream recebe muitas mudanças; o fork precisa de rotina de sincronização | `ROADMAP.md` (268 PRs, 69 autores) | Média |
| Q15 | Higgsfield exige conta e créditos do próprio usuário; termos para uso comercial a conferir | `PLANO.md` 9 item 4 | Média |
| Q16 | Assinaturas Claude/ChatGPT do usuário têm limites "para uso individual"; 6 agentes em paralelo gastam rápido | `DECISOES.md` 03/12 | Alta para a experiência |

## 5. Pesquisa de mercado

### 5.1 Público e problema

- **Problema:** vídeo curto vertical é o formato que mais circula no Instagram e no TikTok; quem não sabe editar paga editor freelancer ou usa ferramentas automáticas que entregam um resultado difícil de ajustar (inferido).
- **Público:** criador iniciante e intermediário, social media de agência pequena, dono de pequeno negócio que grava com o celular.
- O Instagram alcançava 147 milhões de usuários no Brasil no fim de 2025 (DataReportal, Digital 2026: Brazil), o que dá a escala do público que consome Reels.

### 5.2 Concorrentes

Preços vistos em 13/12/2026, salvo indicação.

| Nome | País | O que faz | Preço público | Ponto forte | Ponto fraco | Fonte |
|---|---|---|---|---|---|---|
| CapCut | China (ByteDance) | Editor de vídeo móvel e desktop com IA | Não achei preço público fixo: o preço do CapCut Pro varia conforme canal, conta, região e período de cobrança | Gratuito para o básico, modelos virais, muito popular | Preço opaco; dados na ByteDance | pexo.ai (atualizado em 18/11/2026) |
| Adobe Premiere Pro | EUA | Editor profissional | R$ 65/mês no plano anual pago mensalmente; R$ 98 sem fidelidade (após redução de novembro de 2025) | Padrão da indústria | Curva de aprendizado alta | hardware.com.br (19/11/2025) |
| DaVinci Resolve | Austrália | Editor e corretor de cor profissional | Versão gratuita; Studio US$ 295 (promoção a US$ 236 em outubro de 2026), licença perpétua | Gratuito muito completo, cor excelente | Difícil para iniciante | blackmagicdesign.com (20/10/2026) |
| OpusClip | EUA | Recorta vídeos longos em clipes curtos com IA | Grátis; Starter US$ 15/mês; Pro US$ 29/mês; Business sob consulta (preços de 20/08/2026) | Automático, rápido | Pouco controle do resultado; não é editor | castmagic.io |
| Descript | EUA | Edição por texto com IA | Não conferi o preço nesta pesquisa | Edição por transcrição | Foco em fala e podcast | (não consultado) |

### 5.3 Tamanho e tendências

- Tendência: "IA que edita" saiu do recorte automático (OpusClip) para agentes que operam editores (o próprio plano cita vídeos virais de "Claude editando" com cursores falsos, `PLANO.md` seção 1).
- O Adobe baixou o preço no Brasil em até 39% em novembro de 2025 (hardware.com.br), sinal de pressão de concorrentes gratuitos e mais baratos.
- Não achei número com fonte do mercado brasileiro de software de edição de vídeo.

### 5.4 O que faz o cliente pagar e o que reclama

- Paga por: tempo economizado, resultado com cara profissional, legenda automática, formato vertical pronto, modelos.
- Reclama (inferido a partir dos pontos fracos acima): ferramentas automáticas entregam vídeo genérico e difícil de ajustar; editores profissionais exigem meses de aprendizado; preço em dólar ou opaco.

### 5.5 Diferencial possível

1. **Equipe de IA visível e real:** cada cursor só se move por um comando executado (regra do `PLANO.md` seção 1). Isso também gera o próprio marketing ("modo vitrine", seção 4 do plano).
2. **Resultado editável:** o Reel sai como sequência comum num editor completo.
3. **Sem créditos próprios:** o usuário usa a assinatura de IA que já tem (Claude ou ChatGPT) ou chave de API, e o Higgsfield com a conta dele.
4. **Local e offline para editar:** o vídeo não sobe para a nuvem para ser editado (só o que o usuário mandar para a IA).

## 6. Proposta de produto (se o Charles optar por vender)

**Posicionamento:** "Mande os clipes e duas linhas de briefing: sua equipe de IA edita o Reel na sua frente, e você ajusta o que quiser."

**Cliente ideal:** social media freelancer ou de agência pequena que entrega de 10 a 60 Reels por mês, e pequeno negócio que grava no celular.

**Requisitos para vender** (antes de qualquer cobrança): login e licença no app (fuse-acesso), instalador assinado, Claude Code instalado pelo usuário (não redistribuído), parecer sobre codecs, termos de uso e privacidade, suporte.

### 6.1 Planos sugeridos (a decidir)

| Plano | Preço sugerido | Inclui |
|---|---|---|
| Editor | Grátis | Editor completo sem a equipe de IA (atrai usuários e gera boca a boca) |
| Criador | R$ 29/mês | Equipe de IA com as 3 receitas (Reel de fala, anúncio, tutorial), legendas, exportação 1080×1920 |
| Profissional | R$ 59/mês | Tudo do Criador + agente Tomadas (Higgsfield do usuário), motion graphics, modo vitrine, receitas próprias, 3 dispositivos |
| Agência | R$ 149/mês | 5 usuários, kit de marca por cliente nas receitas, prioridade no suporte |

Lógica: abaixo do Premiere (R$ 65) para o plano principal, porque o custo da IA fica com o usuário. Validar com 10 usuários antes de fixar.

### 6.2 Canais

- Vídeos do modo vitrine no Instagram e TikTok (o próprio produto gera a propaganda).
- Comunidades de social media e cursos de criação de conteúdo.
- Parceria com criadores (licença grátis em troca de vídeo).

### 6.3 Funil

Download grátis do editor → tela "Criar com a equipe" mostra uma corrida de demonstração gravada como vídeo (rotulada como gravação, sem simular cursor no app) → teste de 7 dias do plano Criador → login com e-mail → assinatura.

## 7. Inventário completo de melhorias

| ID | Área | Melhoria | Por que importa | Prio | Esf. | Critério de pronto |
|---|---|---|---|---|---|---|
| LIC-01 | Segurança | Publicar o commit `0f0ded4` (remove marcas ArtCraft) | Licença de marca do upstream | P0 | P | `docs/brand` ausente no GitHub; `cargo xtask assets` ok |
| LIC-02 | Segurança | Parar de redistribuir o binário do Claude Code; detectar o `claude` instalado pelo usuário e orientar a instalação oficial | Licença proprietária da Anthropic | P0 (para vender) | M | Instalador sem `claude.exe`; app encontra o Claude Code instalado e mostra instrução quando falta |
| LIC-03 | Segurança | Parecer jurídico sobre patentes de H.264, HEVC e ProRes; alternativa de exportação pelo codificador do Windows | Risco de patente | P0 (para vender) | M | Decisão registrada em `DECISOES.md`; opção de exportar via Media Foundation |
| LIC-04 | Segurança | Revisar termos de uso da Anthropic, OpenAI e Higgsfield para uso comercial (o `DECISOES.md` já começou) | Uso das contas dos clientes | P0 (para vender) | P | Decisão atualizada em `DECISOES.md` com data e fontes |
| LIC-05 | Segurança | Tela "Licenças de terceiros" no app com MIT, Apache, OFL, Artistic-2.0 (npm), Node | Obrigação das licenças | P1 | P | Janela Sobre lista as licenças |
| ACE-01 | Vendas/cobrança | Implementar "Entrar no Fuse" (passe assinado Ed25519, 7 dias offline, renovação em segundo plano) | Hoje qualquer um usa | P0 | G | Testes do `ACESSO.md` (válido, vencido, outra chave, corrompido, outro app, bloqueado, servidor fora) passam |
| ACE-02 | Vendas/cobrança | Servidor fuse-acesso em produção com painel do dono e TOTP | Base de licenças | P0 | G | Endereço no ar com HTTPS e backup (repositório próprio) |
| ACE-03 | Vendas/cobrança | Planos e recursos por plano no passe (`apps` e `recursos` liberados) | Diferenciar planos | P1 | M | Equipe de IA só aparece com o recurso no passe |
| ACE-04 | Vendas/cobrança | Cobrança recorrente ligada ao fuse-acesso (gateway em reais) | Receita | P1 | G | Pagamento libera o plano no passe; cancelamento expira |
| ACE-05 | Vendas/cobrança | Página de vendas e checkout | Aquisição | P1 | M | Página no domínio com planos |
| INF-01 | Infraestrutura | Criar `main` protegida, com `studio-redesign` mesclado por PR | Higiene e regra 8 da casa | P1 | P | `main` padrão e protegida; workflows escutando `main` |
| INF-02 | Infraestrutura | Assinatura de código do instalador Windows | SmartScreen afasta cliente | P0 (para vender) | M | MSI assinado; SmartScreen sem aviso após reputação |
| INF-03 | Infraestrutura | Canal de atualização estável (release estável separada da pré-release contínua) | Cliente não pode receber build quebrado | P1 | M | Release estável com versão semântica e notas |
| INF-04 | Infraestrutura | Atualização automática dentro do app (hoje desligada por decisão de fork) com verificação de assinatura | Manter clientes atualizados | P2 | M | App avisa e baixa versão nova verificada |
| INF-05 | Infraestrutura | Rotina mensal de sincronização com o upstream (`git remote upstream`), com checklist de conflitos em `studio/`, `team.rs` e marca | Correções gratuitas | P1 | P | Documento de rotina e primeira sincronização feita |
| INF-06 | Infraestrutura | Relatório de falhas opcional (com consentimento) | Estabilidade em máquinas de clientes | P2 | M | Falha gera arquivo e opção de enviar, sem dados pessoais |
| INF-07 | Infraestrutura | Build para macOS (Apple Silicon) | Muitos criadores usam Mac | P3 | G | DMG assinado e notarizado |
| INF-08 | Infraestrutura | Instalar FFmpeg com um clique já existe; alternativa sem FFmpeg para motion (codificador próprio H.264 ou do Windows) | Menos atrito | P2 | M | Motion funciona sem FFmpeg instalado |
| QUA-01 | Qualidade | Teste real do dono (etapa B0 e portão do `PLANO.md`) com roteiro escrito e prints | Nada de IA foi testado no app real | P0 | P | Roteiro executado; falhas viram issues |
| QUA-02 | Qualidade | Teste de ponta a ponta headless da equipe com modelo simulado (respostas gravadas) no CI | Regressões da equipe | P1 | M | Teste do `PLANO.md` A2·T3 roda no `checks.yml` |
| QUA-03 | Qualidade | Teste "nenhum cursor anda sem comando" no CI | Regra central do produto | P0 | P | Teste derruba o modelo no meio e confere cursores parados |
| QUA-04 | Qualidade | Matriz de máquinas de teste (Intel integrada, AMD, NVIDIA, notebook fraco) | O upstream aponta crashes no Windows/Intel | P1 | M | Relatório de 4 máquinas com abrir, editar, exportar |
| QUA-05 | Qualidade | Medir tempo de uma corrida da equipe e consumo de limite das assinaturas | Experiência e custo | P1 | P | Relatório com tempo e tokens por receita |
| PRD-01 | Produto | Fluxo "Criar com a equipe" de ponta a ponta: arrastar pasta, briefing, receita, formato, provedor | Coração do produto | P0 | M | Corrida com 3 a 5 clipes gera Reel 9:16 exportável (critério do `PLANO.md` seção 10) |
| PRD-02 | Produto | Modo de 1 agente econômico (para assinaturas com limite baixo) | Q16 | P1 | M | Receita roda com 1 agente sequencial e mesmo resultado aceitável |
| PRD-03 | Produto | Receitas novas: depoimento de cliente, antes e depois, carrossel em vídeo, abertura de podcast | Mais casos de uso | P2 | M | 4 receitas com teste headless |
| PRD-04 | Produto | Kit de marca nas receitas (fonte, cores, logo, vinheta) | Agências | P1 | M | Grafismo aplica o kit escolhido |
| PRD-05 | Produto | Modo vitrine (gravar a corrida em MP4 1080p com cursores) | Marketing orgânico | P1 | M | Vídeo gerado com nome e ação legíveis |
| PRD-06 | Produto | Legendas com estilos de Reel (palavra destacada, emoji opcional) | Recurso mais pedido em vídeo curto (inferido) | P1 | M | 5 estilos aplicáveis pelo Grafismo |
| PRD-07 | Produto | Biblioteca de músicas livres de direitos integrada (só fontes com licença clara) | Reels precisam de trilha | P2 | M | Músicas com licença registrada em `ATTRIBUTION.md` |
| PRD-08 | Produto | Exportação com presets de rede (Reels, TikTok, Shorts, Stories) | Facilidade | P1 | P | Presets no diálogo de exportação |
| PRD-09 | Produto | "Desfazer tudo do agente X" e "Assumir" bem visíveis | Controle do usuário | P1 | P | Testes do `PLANO.md` seção 10 |
| PRD-10 | Produto | Rótulo "Gerado por IA" em clipes do Higgsfield e no projeto exportado (metadado) | Transparência | P1 | P | Etiqueta visível e metadado no arquivo |
| PRD-11 | Produto | Tradução e revisão do catálogo pt-BR por falante nativo | O público é leigo | P1 | M | Revisão concluída do `pt-br.tsv` nas telas principais |
| PRD-12 | Produto | Abrir projetos de outros editores (`.prproj`, XML) | Upstream lista como lacuna | P3 | G | Importação de um projeto de teste |
| UX-01 | UX | Primeira execução guiada: escolher idioma, conectar IA, testar com clipes de exemplo | Ativação | P0 | M | Usuário novo faz a primeira corrida sem ajuda |
| UX-02 | UX | Modo simples (esconde painéis profissionais) como padrão do plano Criador | Público leigo | P1 | M | Modo simples mostra só Início, linha do tempo e exportar |
| UX-03 | UX | Mensagens de erro em pt-BR para falta de FFmpeg, Node, login de IA e créditos | Suporte | P1 | P | Cada erro tem texto e ação |
| ONB-01 | Onboarding | Clipes de exemplo livres embutidos para o primeiro teste | Ativação | P1 | P | Pasta de exemplo com licença registrada |
| ONB-02 | Onboarding | Vídeos tutoriais curtos gerados no próprio app | Ativação | P2 | P | 5 vídeos |
| LGP-01 | LGPD | Política de privacidade: o que vai para a IA (quadros, transcrições), o que fica local | Transparência | P0 (para vender) | P | Página publicada e link no app |
| LGP-02 | LGPD | Aviso antes de mandar quadros e áudio para provedores de IA | Consentimento | P1 | P | Diálogo na primeira corrida |
| SEG-01 | Segurança | Revisar a superfície das permissões do Claude Code e do Codex (riscos listados no `DECISOES.md`, como skill plantada na pasta Motion) | Execução de comandos na máquina do cliente | P1 | M | Riscos tratados ou documentados com mitigação |
| SEG-02 | Segurança | Token de controle nunca em argumento, log ou arquivo (teste) | Já é critério do plano | P1 | P | Teste automatizado |
| MKT-01 | Marketing/SEO | Site do produto com vídeos do modo vitrine | Aquisição | P1 | M | Site no domínio |
| MKT-02 | Marketing/SEO | Não citar Premiere nem Adobe no marketing; README próprio | Marca | P0 | P | README e site sem nomes de terceiros |
| SUP-01 | Suporte | Central de ajuda em pt-BR (instalação, IA, FFmpeg, exportar) | Suporte | P1 | M | 15 artigos |
| SUP-02 | Suporte | Botão "enviar diagnóstico" que junta log sem segredos | Suporte | P2 | M | Pacote de diagnóstico sem tokens |

Total: 50 itens.

## 8. Roteiro em fases

| Fase | Objetivo | Itens | Critério de saída |
|---|---|---|---|
| **0. Arrumar a casa** | Repositório limpo e o dono sabe se a IA funciona | LIC-01, QUA-01, QUA-03, INF-01, MKT-02 | Commit das marcas publicado; dono testou a pré-release; decisão "vender ou não" tomada |
| **1. Produto vendável mínimo** (só se for vender) | Licenças resolvidas, login, fluxo principal estável | LIC-02 a LIC-05, ACE-01 a ACE-03, INF-02, INF-03, PRD-01, PRD-02, PRD-09, UX-01, UX-03, LGP-01, LGP-02, QUA-02, QUA-04, QUA-05, SEG-01, SEG-02 | 10 testadores fazem 5 corridas cada com taxa de sucesso acima de 80% |
| **2. Lançamento** | Primeiros pagantes | ACE-04, ACE-05, PRD-04 a PRD-08, PRD-10, PRD-11, UX-02, ONB-01, MKT-01, SUP-01, INF-05 | 50 assinantes |
| **3. Crescimento** | Ampliar | PRD-03, PRD-12, INF-04, INF-06, INF-07, INF-08, ONB-02, SUP-02 | Churn mensal abaixo de 8%; macOS lançado |

Se o Charles mantiver uso pessoal: fazer só a Fase 0, mais ACE-01 e ACE-02 (porta de acesso dos amigos, já decidida no `ACESSO.md`), QUA-02 e PRD-01.

## 9. Plano de execução para o Claude Code

Regras do repositório (`AGENTS.md`, seção do fork, que vale acima do resto): branch padrão `studio-redesign`; agentes trabalham em `worktree-agent-<nome>`; rodar `cargo clippy -p <crates tocados> --all-targets -- -D warnings` antes de cada commit; nunca abrir ou automatizar navegador nem disparar login; `gh` sempre com `-R fernandinhomartins40/fusemovie`; nunca escrever "FilmCraft" em texto visível (usar `{app}` e `crate::brand::APP_NAME`); toda string nova passa por `tl!` e ganha linha em `crates/ui-egui/src/i18n/pt-br.tsv`; cores só por `theme::Tokens`; sem `unwrap`, `expect`, `panic` ou `unsafe` em código de produção; não ler inteiros os arquivos grandes (`menus.rs`, `effect_controls.rs`, `monitor.rs`). O plano único do fork é `docs/fusemovie/PLANO.md`; decisões novas vão para `docs/fusemovie/DECISOES.md`.

### Tarefa 1: Publicar a remoção das marcas ArtCraft
- **Fecha:** LIC-01.
- **Passos:** o piloto deixou o patch `0001-sem-marcas-artcraft.patch` e o commit local `0f0ded4`. Aplicar num branch, rodar `cargo xtask assets` e os testes de marca, abrir PR.
- **Aceite:** `docs/brand` ausente; testes de marca do ui-egui passam; gitleaks limpo.
- **Prompt para o Claude Code:**
```
Leia AGENTS.md (seção do fork). Num branch worktree-agent-marcas a partir de studio-redesign, remova
docs/brand/ e ajuste ATTRIBUTION.md, NOTICE, AGENTS.md (§1.8), docs/fusemovie/ORQUESTRACAO.md e
docs/upstream-README.md para não usar nome, logotipo ou símbolo ArtCraft, mantendo em texto que o
projeto se baseia no FilmCraft do time ArtCraft e mantendo copyright e licenças MIT e Apache. Se o
arquivo 0001-sem-marcas-artcraft.patch estiver disponível, aplique-o em vez de refazer. Rode
cargo xtask assets e os testes de brand do filmcraft-ui-egui. Não faça push em studio-redesign.
```

### Tarefa 2: Roteiro de teste real do dono
- **Fecha:** QUA-01.
- **Arquivos:** `docs/fusemovie/TESTE-DO-DONO.md` (novo).
- **Prompt para o Claude Code:**
```
Escreva docs/fusemovie/TESTE-DO-DONO.md em pt-BR simples: passo a passo para o dono instalar a
pré-release latest-studio-redesign, abrir, criar projeto, arrastar vídeos, tocar, entrar no Claude
Code e no Codex (pelo fluxo oficial de cada um, fora do app), rodar "Criar com a equipe" com 3 a 5
clipes e um briefing, gerar uma tomada no Higgsfield (opcional), gerar motion graphics (exige FFmpeg)
e exportar um Reel 9:16. Para cada passo: o que deve acontecer, que print mandar se falhar e onde
fica o log. Baseie-se em docs/fusemovie/PLANO.md seções 0.2, 5 e 10 e em DECISOES.md. Não altere código.
```

### Tarefa 3: Login "Entrar no Fuse" no app
- **Fecha:** ACE-01 (lado do app; o servidor é do repositório fuse-acesso).
- **Arquivos:** novo módulo em `crates/ui-egui/src/studio/` para a tela, novo `apps/filmcraft/src/acesso.rs`, `crates/ui-egui/src/i18n/pt-br.tsv`, `build-windows.yml` (variável `FUSE_ACESSO_CHAVE`).
- **Aceite:** testes listados em `docs/fusemovie/ACESSO.md` seção "Testes"; sem a chave no build, a porta não aparece.
- **Prompt para o Claude Code:**
```
Implemente a etapa S2 de docs/fusemovie/ACESSO.md no app: tela "Entrar no Fuse" (e-mail, senha,
Entrar) antes da Início, strings por tl! com linhas em pt-br.tsv, cores por theme::Tokens; passe
guardado em %APPDATA%\<marca>\acesso.json (use o diretório de dados que a marca já define); id de
aparelho aleatório; verificação offline da assinatura Ed25519 com a chave pública embutida no build
via FUSE_ACESSO_CHAVE e da validade; renovação em thread com tempo limite e catch_unwind, sem travar a
tela; sem a variável no build, a porta não aparece. Use só crates com licença da allowlist do
AGENTS.md. Escreva os testes da seção "Testes" do ACESSO.md com um servidor simulado. Não guarde
senha. Rode clippy -D warnings nos crates tocados.
```

### Tarefa 4: Teste "nenhum cursor anda sem comando" no CI
- **Fecha:** QUA-03, parte de QUA-02.
- **Arquivos:** `crates/ui-egui/src/team/tests.rs`, `crates/ui-egui/tests/it/`, `.github/workflows/checks.yml`.
- **Prompt para o Claude Code:**
```
Confira se já existe em crates/ui-egui/src/team/tests.rs ou em crates/ui-egui/tests/it/ um teste que
derruba o modelo no meio da corrida e verifica que todos os cursores param onde estavam, e outro que
manda comandos de 3 agentes falsos e confere que cada cursor termina no retângulo do alvo real
(PLANO.md seção 10). Se faltar, escreva. Garanta que o filtro de testes do checks.yml inclui esses
testes. Rode os testes e o clippy dos crates tocados.
```

### Tarefa 5: Claude Code instalado pelo usuário (sem redistribuir)
- **Fecha:** LIC-02.
- **Arquivos:** `apps/filmcraft/src/claude.rs`, `.github/workflows/build-windows.yml`, `packaging/windows/package.ps1`, tela de configurações.
- **Aceite:** instalador sem `claude.exe`; o app procura o `claude` no PATH e em locais documentados, e mostra instrução de instalação oficial quando não acha; nada muda para quem já tem o Claude Code.
- **Prompt para o Claude Code:**
```
Só execute esta tarefa se docs/fusemovie/DECISOES.md tiver uma decisão do dono de vender o app.
Remova do build-windows.yml e do package.ps1 o empacotamento de @anthropic-ai/claude-code-win32-x64.
Em apps/filmcraft/src/claude.rs, procure o executável claude instalado pelo usuário (variável
FILMCRAFT_CLAUDE, depois PATH, depois os locais de instalação oficiais documentados pela Anthropic;
confira a documentação atual antes de codar). Sem Claude Code, o painel mostra em pt-BR como instalar
pelo canal oficial, sem abrir navegador automaticamente. Mantenha CLAUDE_CONFIG_DIR próprio do app.
Registre a decisão em DECISOES.md. Testes de unidade para a busca do executável.
```

### Tarefa 6: Modo de 1 agente econômico
- **Fecha:** PRD-02.
- **Prompt para o Claude Code:**
```
Em crates/ui-egui/src/team.rs, adicione a opção "Econômico" na tela Criar com a equipe: um único
processo de agente executa as tarefas do plano do Diretor em sequência, respeitando a trava por trilha
de cada papel e mostrando um cursor por papel conforme o comando executado. Reaproveite as receitas
existentes. Teste headless com respostas gravadas mostrando que o resultado tem os mesmos tipos de
edição que o modo equipe. Strings novas em pt-br.tsv.
```

### Tarefa 7: Branch main protegida
- **Fecha:** INF-01.
- **Passos:** decisão e configuração no GitHub são do Charles; o Claude Code ajusta workflows e `AGENTS.md`.
- **Prompt para o Claude Code:**
```
Prepare o repositório para ter main como branch padrão: ajuste checks.yml e build-windows.yml para
rodar em pull_request para main e em push para main (mantendo studio-redesign até a troca), e
atualize a seção do fork no AGENTS.md explicando o novo fluxo (agentes abrem PR para main). Não crie
o branch nem mude configurações do GitHub: isso é do dono.
```

### Tarefas seguintes
Seguir a seção 8. Itens que dependem de decisão (LIC-03, LIC-04, INF-02, ACE-04) só depois de registrada em `DECISOES.md`.

## 10. Métricas de sucesso

| Métrica | Meta |
|---|---|
| Taxa de corridas da equipe que terminam com Reel exportável | acima de 80% |
| Tempo médio de uma corrida (3 a 5 clipes) | abaixo de 10 minutos (a medir) |
| Falhas por 100 sessões (relatório opcional) | abaixo de 2 |
| Testadores ativos semanais na Fase 1 | 10 |
| Assinantes 6 meses após o lançamento | 300 (a validar) |
| Visualizações dos vídeos do modo vitrine | métrica de aquisição principal |

## 11. Riscos, dependências e decisões do Charles

| Decisão ou risco | Por que importa | Sugestão |
|---|---|---|
| **Vender ou manter uso pessoal** (o `DECISOES.md` de 04/12/2026 diz "não será vendido") | Muda tudo: licenças, login, assinatura de código | Decidir após o teste real (QUA-01) |
| Redistribuir o Claude Code | Licença proprietária | Para vender, deixar o usuário instalar |
| Patentes de codecs | Risco jurídico | Consultar advogado; considerar codificador do sistema |
| Assinatura de código do instalador | Custo anual de certificado | Necessária para vender |
| Repositório público | O `ACESSO.md` reconhece que quem compila tira a porta de acesso | Para vender, tornar o código da Fuse privado ou aceitar o risco |
| Nome e domínio | Registro com CPF/CNPJ | Edita Junto ou manter Fusemovie (ambos livres em 13/12/2026) |
| Higgsfield | Conta e termos | Confirmar termos para uso comercial |
| Dependência do upstream | Ritmo alto de mudanças | Sincronização mensal (INF-05) |
| Limites das assinaturas de IA | Experiência | Modo econômico (PRD-02) e orientação de chave de API |

## 12. Fontes

Consultadas em 13/12/2026, salvo indicação.
- DaVinci Resolve Studio, preço (20/10/2026): https://www.blackmagicdesign.com/media/partial/release/20261020-02
- Adobe no Brasil, redução de preços (19/11/2025): https://www.hardware.com.br/noticias/photoshop-illustrator-premiere-pro-mais-barato-brasil/amp/
- CapCut, preço variável (atualizado em 18/11/2026): https://pexo.ai/pt/blog/capcut-pro-pricing-brazil-2290
- OpusClip, preços (conferidos pela fonte em 20/08/2026): https://www.castmagic.io/blog/opus-clip-pricing
- Via LA, taxas do pool AVC/H.264: https://www.via-la.com/licensing-2/avc-h-264/avc-h-264-license-fees
- DataReportal, Digital 2026: Brazil: https://datareportal.com/reports/digital-2026-brazil
- Disponibilidade de domínios: ferramenta Hostinger `domains_availability_check`, 13/12/2026
- Documentos do repositório: `docs/fusemovie/PLANO.md`, `DECISOES.md`, `ACESSO.md`, `ROADMAP.md`, `docs/target-app-parity.md`, `AGENTS.md`
