<p align="center">
  <img src="src/assets/sashimi-mark.svg" width="112" alt="Sashimi" />
</p>

<h1 align="center">Sashimi</h1>

<p align="center">
  <strong>Console desktop para administrar máquinas Debian-based via SSH.</strong><br/>
  Inventário, execução em lote, sudo, agendamentos, chaves, snippets e SFTP em um só lugar.
</p>

<p align="center">
  <a href="https://hengueier.github.io/sashimi/">Site</a> ·
  <a href="https://hengueier.github.io/sashimi/docs/">Documentação</a> ·
  <a href="#instalação">Instalação</a> ·
  <a href="#apoie-o-projeto">Apoie</a>
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-SSH-000?logo=rust&logoColor=white" />
  <img alt="Tauri" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" />
  <img alt="React" src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" />
  <img alt="Licença MIT" src="https://img.shields.io/badge/licen%C3%A7a-MIT-ef7566" />
</p>

---

## Por que Sashimi?

Sysadmin vive com meia dúzia de terminais abertos: um `ssh` para cada host, planilha de
inventário, `sudoers` no editor, cron espalhado. O Sashimi junta isso num console
desktop só seu, sem abrir mão do SSH de verdade:

- **Tudo local**: o app fala SSH com as máquinas, nada passa por servidor intermediário.
- **Segredos no keyring** do sistema (Secret Service), nunca no banco.
- **Host key verificada**: trust-on-first-use, divergência bloqueia a conexão.
- **Operações privilegiadas via `sudo`** do usuário administrador do host, com senha
  enviada por stdin (nunca em argv) e histórico de auditoria.

## Funcionalidades

- **Inventário de máquinas** com tags, notas, status online/offline e latência.
- **Importar / exportar `~/.ssh/config`** com a semântica real do OpenSSH (blocos por
  prefixo, curingas, negações e `Include`).
- **Runner de comandos** em um host ou em lote paralelo, com saída ao vivo e cancelamento.
- **Gestão de usuários e sudo**: listar usuários humanos, conceder/revogar sudo e
  concessão temporária que expira sozinha (timer systemd persistente no host).
- **Agendamentos remotos**: comandos pontuais via systemd que rodam mesmo com o app fechado.
- **Chaves SSH**: gerar, listar, copiar, testar, instalar em hosts e excluir.
- **Snippets** de comandos reutilizáveis.
- **SFTP**: navegar e editar arquivos remotos.
- **Auditoria local** das operações privilegiadas.

## Stack

Rust + [russh](https://github.com/Eugeny/russh) + SQLite no backend; Tauri 2 como shell;
React + TypeScript + Vite + Sass Modules no frontend.

## Instalação

Baixe o `.deb` ou o AppImage na página de [Releases](https://github.com/hengueier/sashimi/releases).

```bash
# .deb (Debian/Ubuntu)
sudo apt install ./Sashimi_0.1.0_amd64.deb

# AppImage
chmod +x Sashimi_0.1.0_amd64.AppImage
./Sashimi_0.1.0_amd64.AppImage
```

### Rodando do fonte

Pré-requisitos (Debian-based):

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev openssh-client
# rustup + node + npm
```

```bash
npm install
npm run tauri dev
```

## Apoie o projeto

O Sashimi é gratuito e de código aberto. Se ele economiza seu tempo, considere apoiar:

- ⭐ Deixe uma estrela no repositório
- 💸 Links de doação em breve (GitHub Sponsors / Pix) — configure em `.github/FUNDING.yml`

## Licença

[MIT](LICENSE) © Hengueier
