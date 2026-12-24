# Instruções para agentes

## Contexto

Sashimi é um app desktop Linux (Debian-based na v1) para administrar máquinas
via SSH: inventário, comandos pontuais em lote, gestão de sudo, logs, chaves SSH,
SFTP e snippets. **Sem terminal interativo** e **sem Python** no projeto.

## Antes de trabalhar

1. Leia `README.md`, `docs/conventions.md` e este arquivo.
2. Verifique o estado do repositório: `git status` e `git log --oneline`.
3. Nunca commite direto na `master`; crie um branch por feature.

## Comandos

```bash
npm run build                       # tsc + vite build (frontend)
npm run dev                         # frontend no navegador (modo demo, sem Tauri)
cargo test -p sashimi-core    # testes da lógica de domínio
cargo fmt -p sashimi-core
cargo clippy -p sashimi-core --all-targets -- -D warnings
npm run tauri dev                   # app completo (requer libwebkit2gtk-4.1-dev)
```

Se `libwebkit2gtk-4.1-dev` não estiver instalado, `src-tauri` não compila no Linux.
Nesse caso, valide o frontend e o crate `core` e avise o usuário.

## Onde colocar código

- `crates/core/` — lógica de domínio testável (inventário, SSH, sudo, chaves, auditoria).
- `src-tauri/src/commands/` — wrappers IPC finos; sem regra de negócio.
- `src/features/<feature>/` — UI e hooks por funcionalidade.
- `src/ui/` — primitivas visuais reutilizáveis (Button, Input, Dialog...).
- `src/lib/` — IPC tipado, tipos compartilhados, utilitários.
- `docs/` — convenções e instruções versionadas.

## Estilo de código

- **Não use comentários no código**, incluindo doc comments, comentários inline,
  comentários de configuração e comentários em scripts.
- Priorize **encapsulamento** e **funções com nomes declarativos**. O código deve se
  explicar por si só.
- Se um bloco parecer precisar de comentário, extraia uma função ou renomeie conceitos
  até que o comentário seja desnecessário.

## Regras de segurança (não negociáveis)

- Senha de sudo apenas via stdin (`sudo -S`), nunca em argv; zerar memória depois.
- Segredos somente no keyring do sistema. Nunca em SQLite, log, evento IPC ou commit.
- Host key sempre verificada; divergência bloqueia até confirmação explícita.
- Edição de sudoers sempre validada com `visudo -cf` antes de escrever.

## Fluxo de trabalho

1. Branch: `feat/...`, `fix/...`, `docs/...` ou `chore/...`.
2. Commits pequenos em Conventional Commits.
3. Rodar build/testes relevantes.
4. Merge `--no-ff` na `master`.
