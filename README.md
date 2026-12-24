<p align="center">
  <img src="src/assets/sashimi-mark.svg" width="112" alt="SaSHimi" />
</p>

<h1 align="center">SaSHimi</h1>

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
  <a href="https://github.com/sponsors/hengueier" target="_blank" rel="noopener">
    <img alt="GitHub Sponsors" src="https://img.shields.io/badge/Sponsor-GitHub-ea4aaa?logo=githubsponsors&logoColor=white" />
  </a>
</p>

---

## Por que SaSHimi?

Sysadmin vive com meia dúzia de terminais abertos: um `ssh` para cada host, planilha de
inventário, `sudoers` no editor, cron espalhado. O SaSHimi junta isso num console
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
- **SFTP**: navegue, edite, envie, baixe, renomeie e exclua arquivos e pastas remotas.
- **Auditoria local** das operações privilegiadas.

## Stack

Rust + [russh](https://github.com/Eugeny/russh) + SQLite no backend; Tauri 2 como shell;
React + TypeScript + Vite + Sass Modules no frontend.

## Instalação

### Debian / Ubuntu via repositório APT

```bash
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://hengueier.github.io/sashimi/apt/sashimi-archive-keyring.gpg \
  | sudo tee /etc/apt/keyrings/sashimi-archive-keyring.gpg >/dev/null
echo "deb [signed-by=/etc/apt/keyrings/sashimi-archive-keyring.gpg] https://hengueier.github.io/sashimi/apt stable main" \
  | sudo tee /etc/apt/sources.list.d/sashimi.list >/dev/null
sudo apt update
sudo apt install sashimi
```

Atualizações chegam pelo próprio APT (`sudo apt update && sudo apt upgrade`). O repositório é
assinado pela chave SaSHimi Archive (fingerprint
`1896 424F ABCD B60E F539 A9FA 440C D385 22E6 BCE6`).

### Download direto (.deb ou AppImage)

Baixe os artefatos na página de [Releases](https://github.com/hengueier/sashimi/releases/latest).

```bash
# .deb (Debian/Ubuntu)
sudo apt install ./SaSHimi_<versão>_amd64.deb

# AppImage
chmod +x SaSHimi_<versão>_amd64.AppImage
./SaSHimi_<versão>_amd64.AppImage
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

O SaSHimi é gratuito e de código aberto. Se ele economiza seu tempo, considere apoiar:

- 💖 **[Patrocine pelo GitHub Sponsors](https://github.com/sponsors/hengueier)**
- ⭐ Deixe uma estrela no repositório e compartilhe com outros sysadmins

## Licença

[MIT](LICENSE) © Hengueier
