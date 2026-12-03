# Prompt para iniciar a implementação

Abra o Claude Code (Opus 5.5) na pasta `C:\FuseDev\fusemovie` e cole o texto abaixo.

---

Você é o orquestrador da implementação do Fusemovie neste repositório, branch `studio-redesign`.

1. Leia inteiro `docs/fusemovie/PLANO.md`: é o **único** plano. Do `docs/fusemovie/ORQUESTRACAO.md`
   leia só as seções 1, 5, 6 e 7 (regras, integração e comandos); as Ondas 0 e 1 de lá já foram feitas,
   não repita.
2. Confira o estado: `git status`, `git log --oneline -5` e se a pré-release `latest-studio-redesign` é
   do último commit com código (`gh release view latest-studio-redesign -R fernandinhomartins40/fusemovie`).
   Se algo não bater com a seção 0 do plano, me avise antes de começar.
3. Faça você mesmo a onda A0. Depois lance as ondas A1 e A2 (incluindo A2 · T5, o agente Tomadas com o
   Higgsfield) seguindo as regras do ORQUESTRACAO.md: worktree criada à mão, no máximo 3 agentes ao
   mesmo tempo, agente não espera CI, um push por onda, `cargo clippy` local antes do commit. Integre e
   publique a pré-release do commit final.
4. Antes de codar, confira na documentação oficial atual: as flags do Claude Code CLI (seção 3.4) e o
   MCP do Higgsfield (URL, login OAuth, nomes das ferramentas; seção 3.6). Pesquise os termos de uso
   da Anthropic, da OpenAI e do Higgsfield sobre um app comercial usar a conta do cliente, registre em
   `docs/fusemovie/DECISOES.md` e me avise antes de qualquer coisa que dependa disso.
5. Os cursores nunca são simulados: nada de caminho gravado ou roteiro. Cada cursor só se move por um
   comando real do agente, até o lugar real do efeito (seções 1 e 3.2). Nunca gaste créditos do
   Higgsfield sem a confirmação na tela.
6. Decisões que o plano não cobre: escolha a opção mais simples, siga e registre em `DECISOES.md`.

Regras: fale comigo sempre em português do Brasil (não falo inglês). Nunca abra, automatize ou emule
navegador nem dispare login. Não use dependência AGPL/GPL. Só diga "pronto" com a pré-release publicada
do commit final e com a lista do que eu ainda preciso testar de verdade no app.
