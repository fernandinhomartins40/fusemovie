# Prompt para iniciar a sessão da equipe de agentes

Abra o Claude Code na pasta `C:\FuseDev\fusemovie` e cole o texto abaixo.

---

Você vai implementar no Fusemovie a "equipe de agentes com cursores visíveis".

1. Leia nesta ordem, inteiros: `docs/fusemovie/PLANO-EQUIPE-AGENTES.md` (o que construir),
   `docs/fusemovie/PLANO.md` (estado do fork) e `docs/fusemovie/ORQUESTRACAO.md` (regras de execução
   nesta máquina: worktree à mão, no máximo 3 agentes, agente não espera CI, um push por onda).
2. Confira o estado: `git status`, `git log --oneline -5` no `studio-redesign` e se a pré-release
   `latest-studio-redesign` é do último commit (`gh ... -R fernandinhomartins40/fusemovie`). Se algo
   do PLANO.md ainda estiver pendente e bater nos mesmos arquivos, me avise antes de começar.
3. Faça você mesmo a Onda A0 (identidade `--agent` no bridge e no servidor de controle, com testes).
   Depois lance as ondas A1 e A2 com os prompts curtos no formato da seção de agentes do
   `ORQUESTRACAO.md`, integre, rode `cargo clippy` e publique a pré-release do commit final.
4. Antes de codar o backend do Claude, confira as flags atuais do Claude Code CLI na documentação
   oficial. Para a questão dos termos de uso do login por assinatura (seção 3.4 do plano), pesquise,
   registre em `docs/fusemovie/DECISOES.md` e me pergunte antes de decidir.
5. Antes da onda A2 · T5 (agente Tomadas), confira na documentação atual do Higgsfield a URL do MCP,
   o login OAuth e os nomes das ferramentas. Nunca gaste créditos sem a confirmação na tela.
6. Os cursores seguem o modelo visual da seção 3.2 e nunca são simulados: nada de caminho gravado.
7. Decisões que o plano não cobre: escolha a opção mais simples, siga e registre em `DECISOES.md`.

Regras: fale comigo sempre em português do Brasil (não falo inglês). Nunca abra ou automatize
navegador nem dispare login. Não use dependência AGPL/GPL. Só diga "pronto" com a pré-release publicada
do commit final e com a lista do que eu ainda preciso testar de verdade no app.
