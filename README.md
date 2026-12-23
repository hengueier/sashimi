# Cluster Buddy

Aplicativo desktop Linux para administrar máquinas Debian-based via SSH: inventário de hosts, execução de comandos pontuais (host único ou em lote), gestão de sudo de usuários, logs de atividade, chaves SSH, SFTP e snippets.

## Stack

- **Tauri 2** (shell desktop) + **Rust/tokio** (backend)
- **russh** / **russh-sftp** para SSH e SFTP
- **SQLite** para o inventário local e auditoria
- **keyring** (Secret Service) para credenciais
- **React 19 + TypeScript + Vite**
- **Sass Modules + Radix UI** para a interface

## Desenvolvimento

Pré-requisitos (Debian-based):

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev openssh-client
# rustup + node + npm
```

```bash
npm install
npm run tauri dev   # app desktop completo
npm run dev         # somente o frontend no navegador
npm run build       # build do frontend
cargo test -p cluster-buddy-core   # testes da lógica de domínio
```

## Estrutura

```
src/          frontend React
src-tauri/    shell Tauri (comandos IPC)
crates/core/  lógica de domínio testável (inventário, ssh, sudo...)
docs/         convenções de código e instruções para agentes
```
