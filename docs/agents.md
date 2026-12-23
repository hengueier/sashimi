# Instruções para agentes

## Contexto

Cluster Buddy é um app desktop Linux (Debian-based na v1) para administrar máquinas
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
cargo test -p cluster-buddy-core    # testes da lógica de domínio
cargo fmt -p cluster-buddy-core
cargo clippy -p cluster-buddy-core --all-targets -- -D warnings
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
