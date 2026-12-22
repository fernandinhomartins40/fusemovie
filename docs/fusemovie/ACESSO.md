# Acesso dos amigos aos apps Fuse: plano

Decisões do dono (2026-12-04):
- o servidor fica no VPS do fusai;
- o app abre sem internet por até 7 dias;
- há um login por amigo para todos os apps Fuse, liberado app por app;
- o dono administra por uma página web só dele.

O Fusemovie é o primeiro app; o Fuse Open Photo vem depois.

## Como funciona para o amigo

1. Instala o Fusemovie. Na primeira abertura aparece **Entrar no Fuse**, com e-mail e senha, antes da
   tela Início.
2. Se estiver liberado para o Fusemovie, o app abre e lembra o acesso. A senha nunca fica guardada; o app
   guarda só um passe assinado pelo servidor, que vale 7 dias.
3. A cada abertura com internet, o app renova o passe em segundo plano, sem atrasar a tela. Sem internet,
   abre enquanto o passe valer.
4. Bloqueado, ou com o passe vencido e sem conseguir renovar: tela "Seu acesso ao Fusemovie não está
   liberado. Fale com o Fernando." Os projetos dele continuam no disco.

## Como funciona para o dono

Endereço: página `https://acesso.fusai.com.br/admin`, com a senha de dono e um código do app
autenticador (TOTP).

- **Amigos:** nome, e-mail, criar e trocar senha.
- **Liberação por app:** chaves Fusemovie e Fuse Open Photo, e os próximos apps entram na lista.
- **Aparelhos de cada amigo**, com "desconectar". Limite padrão: 2 aparelhos por amigo.
- **Bloquear:** vale na próxima renovação, ou seja, em no máximo 7 dias se o amigo ficar offline.

## Servidor `fuse-acesso`

- **Repositório:** próprio, `fernandinhomartins40/fuse-acesso`, privado. Criar o repositório é uma
  ação que o dono confirma antes.
- **Stack:** Rust (axum) com SQLite num arquivo e senhas com Argon2id. O passe é assinado com Ed25519
  e leva amigo, aparelho, apps liberados e validade.
- **Hospedagem:** contêiner Docker ao lado do fusai, atrás do nginx do VPS. Usa o subdomínio
  `acesso.fusai.com.br` com o certificado HTTPS do próprio VPS. O backup diário do arquivo SQLite fica
  junto dos backups do fusai.
- **Deploy:** GitHub Actions, como o fusai (imagem no ghcr, `deploy.sh` com verificação de saúde).
- **API:**
  - `POST /v1/entrar {email, senha, app, aparelho}` devolve o passe.
  - `POST /v1/renovar {passe}` devolve um passe novo, ou "bloqueado".
  - `/admin` serve a página de administração.
- **Proteções:**
  - limite de tentativas por IP e por e-mail;
  - mensagens que não revelam se o e-mail existe;
  - nada de senha ou passe em log;
  - a chave privada de assinatura só existe no `.env` do VPS.

## No Fusemovie

- **Tela Entrar no Fuse** (Studio): e-mail, senha e Entrar. Strings pelo `tl!`, cores pelo
  `theme::Tokens`.
- **Passe:** fica em `%APPDATA%\Fusemovie\acesso.json`. O aparelho é identificado por um id aleatório
  gerado na instalação.
- **Verificação offline:** o app confere a assinatura com a chave pública embutida no build e a
  validade. A renovação roda em thread, com tempo limite e `catch_unwind`. Qualquer erro vira mensagem
  na tela, nunca trava.
- **Builds:** a chave pública entra por variável no build do instalador (`FUSE_ACESSO_CHAVE`).
  - Sem ela (desenvolvimento, testes e CI), a porta não aparece.
  - O `build-windows.yml` passa a chave, que é pública, então pode ficar no workflow.
- **Testes:**
  - passe válido, vencido, assinado por outra chave, corrompido e de outro app;
  - renovação bloqueada;
  - servidor fora do ar dentro e fora dos 7 dias.

## Limite honesto

O código do Fusemovie e do Fuse Open Photo está **público** no GitHub. Quem souber compilar consegue
gerar um app sem a porta de acesso. A porta impede o amigo comum de repassar o instalador, mas não um
programador decidido. Para fechar isso, os repositórios teriam de ficar privados (decisão do dono, fora
deste plano).

## Etapas

1. **S1 · Servidor:** API, passe, administração com TOTP, Docker, deploy no VPS e testes.
2. **S2 · Fusemovie:** tela Entrar no Fuse, passe, renovação, chave no instalador e testes. Feito em 2026-12-08
   (`apps/filmcraft/src/acesso.rs`, `crates/ui-egui/src/studio/gate.rs`; Sair do Fuse no menu ☰).
3. **S3 · Fuse Open Photo:** a mesma porta, reaproveitando o código da S2.

O dono confirma antes de cada passo que mexe fora deste repositório: criar o repositório, mexer no
VPS ou no DNS do subdomínio.
