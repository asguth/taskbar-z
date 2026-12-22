<p align="right"><a href="README.md">English</a> · <b>Português</b></p>

<p align="center">
  <img src="assets/readme/cover.png" alt="Taskbar Z no Windows 11: barra de menus, menu Z, calendário e dock em Liquid Glass" width="100%">
</p>

<h1 align="center">Taskbar Z</h1>

<p align="center">
  <b>Barra de menus e dock em Liquid Glass para Windows 11.</b><br>
  Substituto gratuito e de código aberto da barra de tarefas do Windows 11, inspirado no macOS e feito para vários monitores.
</p>

<p align="center">
  <a href="https://github.com/asguth/taskbar-z/releases/latest"><img alt="Última versão" src="https://img.shields.io/github/v/release/asguth/taskbar-z?include_prereleases&style=for-the-badge&color=0A84FF"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078D4?style=for-the-badge&logo=windows11&logoColor=white">
  <img alt="Feito em Rust" src="https://img.shields.io/badge/Rust-2024-B7410E?style=for-the-badge&logo=rust&logoColor=white">
  <a href="LICENSE"><img alt="Licença GPL-3.0" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0-34C759?style=for-the-badge"></a>
  <a href="https://github.com/asguth/taskbar-z/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/asguth/taskbar-z/total?style=for-the-badge&color=8E8E93"></a>
</p>

<p align="center">
  <a href="https://github.com/asguth/taskbar-z/releases/latest"><b>Baixar para Windows 11</b></a> ·
  <a href="#o-que-ele-faz">Recursos</a> ·
  <a href="#desempenho">Desempenho</a> ·
  <a href="#instalação">Instalação</a> ·
  <a href="#perguntas-frequentes">Perguntas</a> ·
  <a href="https://github.com/asguth/taskbar-z/issues/new">Reportar erro</a>
</p>

---

## O que ele faz

O Taskbar Z troca a barra de tarefas do Windows 11 por uma barra de menus no topo e uma dock embaixo (ou num dos lados), nos monitores que você escolher. É um app nativo em Rust: sem Electron, sem navegador rodando por trás, sem Windhawk nem carregador de mods.

Fechou, a barra do Windows e o cursor voltam ao normal, até depois de um erro.

### Liquid Glass

Barra, dock, menus, miniaturas e Preferências usam o mesmo vidro. O Windows desfoca o que está atrás da janela e o Taskbar Z desenha uma lente por cima: mais fina nas bordas, com luz vinda de cima e uma leve separação de cores no contorno. Transparência, desfoque, brilho da borda e tinta são sliders em **Preferências → Aparência**, no tema claro ou escuro.

O Windows só entrega aos apps o fundo já desfocado, então o vidro não distorce o que está atrás como o da Apple.

### Barra de menus

- Nome e menus do app em foco. Apps Win32 clássicos mostram o próprio menu nativo.
- Ícones de status que você arrasta para reordenar: rede, Bluetooth, monitores (brilho DDC/CI por monitor), energia, som, bandeja e idioma do teclado.
- Central de Controle com Wi-Fi, Bluetooth, hotspot, Não Perturbe, brilho, volume, microfone e mídia tocando.
- Calendário no relógio, e um menu Z com configurações do sistema, suspender, reiniciar e desligar.

### Dock

- Apps fixados e abertos, lupa, miniaturas ao vivo das janelas e Lixeira.
- Arraste para reordenar, para fora para desafixar, solte um arquivo para fixar. Os separadores ficam no clique direito.
- Fixa, auto-ocultar ou sobreposta. Some sozinha com app em tela cheia.
- A dock de cada monitor pode mostrar só as janelas daquela tela.

### Animações de janela

- Minimizar com **Gênio** ou **Escala**, desenhado na GPU com a imagem real da janela. Restaurar pela dock faz o caminho contrário.
- Apps abertos pela dock saem do ícone, que pode quicar, pulsar, balançar, piscar ou subir.
- Maximizar e fechar continuam instantâneos. A animação de minimizar do Windows só fica desligada enquanto o Taskbar Z usa a dele.

### E mais

- **Mouse Hider** (desligado por padrão) esconde o cursor parado e tem atalho global.
- **11 idiomas**: Português, English, Español, Deutsch, Français, Русский, 日本語, 한국어, 简体中文, 繁體中文 e ไทย.
- **Atualização automática** pelas releases do GitHub, com um canal de testes (RC) opcional.
- **Backup das personalizações** antes de cada atualização, e exportar e importar.
- Um **serviço do Windows** opcional reabre o Taskbar Z no logon e depois de um erro.

<p align="center">
  <img src="assets/readme/preferences.png" alt="Janela de Preferências do Taskbar Z em Liquid Glass, com idioma, inicialização e serviço do Windows" width="760">
</p>

### Combina com

Dois projetos de código aberto separados, também em Rust:

- **[Arke](https://github.com/Koimsurai/Arke)**, gerenciador de arquivos com abas, visualização rápida, temas e busca instantânea. O Taskbar Z não mexe no Explorador de Arquivos.
- **[Argus](https://github.com/Ray-lea/Argus)**, gerenciador de tarefas com 30 dias de histórico de uso. Se ele tomar o lugar do Gerenciador de Tarefas, o menu Z também abre ele.

## Desempenho

Sem nada se mexendo, o Taskbar Z dorme até o Windows mandar uma mensagem. As animações seguem o ritmo do monitor e param quando terminam.

Medido na 0.4.0 com 3 monitores (2560×1080, 1366×768 e 900×1440), em 22/12/2026, com o PC em uso normal:

| | Consumo |
|---|---|
| CPU, barra e dock nos 3 monitores, as duas em auto-ocultar | **0,05% a 0,16%** da CPU (0,6% a 1,9% de um núcleo) |
| Desenhar o vidro da dock | ~0,08 ms (0,73 ms na 0.3.2) |
| Animações de janela | ~60 fps em monitor de 60 Hz, ~0,2 ms de trabalho por quadro |
| Memória (privada) | **~150 MB** com as animações de janela ligadas, porque elas guardam imagens das janelas recentes |
| Preferências, só enquanto abertas | ~120 MB |
| Tamanho do app | 9,4 MB |

<sub>AMD Ryzen 5 1600 (12 threads), 24 GB de RAM, Windows 11. A memória cresce com a quantidade e a resolução dos monitores.</sub>

## Instalação

1. Baixe o **[`TaskbarZ-Setup.exe`](https://github.com/asguth/taskbar-z/releases/latest/download/TaskbarZ-Setup.exe)** (sempre a versão mais recente, também na [página de releases](https://github.com/asguth/taskbar-z/releases/latest)).
2. Rode. Ele instala só para o seu usuário (sem administrador) em `%LocalAppData%\Programs\TaskbarZ`, cria o atalho no Menu Iniciar e abre com o Windows.
3. O Taskbar Z abre com um tutorial curto. Dá para pular.
4. Opcional: instale o [Arke](https://github.com/Koimsurai/Arke) para ter um Explorador de Arquivos moderno.

**Atualizações** se instalam sozinhas em segundo plano (Preferências → Geral → Atualizar automaticamente).
**Desinstalar:** Configurações → Aplicativos → Aplicativos instalados → Taskbar Z → Desinstalar.
**Voltar para a barra do Windows a qualquer momento:** botão direito na barra de menus → **Sair do Taskbar Z**.

### Requisitos
- **Windows 11** (22H2 ou mais novo).
- 64 bits (x64).

## Perguntas frequentes

<details>
<summary><b>Funciona no Windows 10?</b></summary>

O Taskbar Z é feito para o **Windows 11**. Ele depende do compositor do Windows 11 para desfocar o fundo.
</details>

<details>
<summary><b>É seguro? Meu antivírus acusou.</b></summary>

O Taskbar Z é código aberto (GPL-3.0), e cada versão é compilada a partir deste repositório no GitHub Actions. Ele não injeta nada em outros programas. Programas novos e sem assinatura às vezes caem em heurísticas genéricas de aprendizado de máquina; se o seu acusar um falso positivo, [abra uma issue](https://github.com/asguth/taskbar-z/issues/new) com o nome do antivírus para reportarmos ao fabricante.
</details>

<details>
<summary><b>Como volto para a barra de tarefas original?</b></summary>

Feche o Taskbar Z (botão direito na barra → Sair do Taskbar Z). A barra do Windows e o cursor voltam ao padrão sozinhos. Em emergência, rode `TaskbarZ.exe --restaurar`.
</details>

<details>
<summary><b>Uma atualização apaga minhas personalizações?</b></summary>

Não. Elas ficam em `%AppData%\TaskbarZ`, fora da pasta do programa. Antes de uma versão nova gravar a configuração, a anterior vai para `%AppData%\TaskbarZ\backups`. Dá também para exportar e importar em Preferências → Geral.
</details>

<details>
<summary><b>Quais idiomas existem?</b></summary>

Português (Brasil), English, Español, Deutsch, Français, Русский, 日本語, 한국어, 简体中文, 繁體中文 e ไทย. Por padrão o Taskbar Z segue o idioma de exibição do Windows; dá para trocar em Preferências → Geral → Idioma.
</details>

## VirusTotal

O instalador de cada release vai sozinho para o [VirusTotal](https://www.virustotal.com) pelo [workflow de release](.github/workflows/release.yml). Se algum antivírus acusar, a release fica como rascunho até ser revisada; os falsos positivos conhecidos aparecem na tabela. Compare o SHA-256 abaixo (também nas notas da release) com `Get-FileHash TaskbarZ-Setup.exe` no PowerShell.

> **Falsos positivos conhecidos na 0.4.0-beta:** APEX (`Malicious`) e Bkav (`W32.Malware.754985B1`), 2 de 70 antivírus. Os dois nomes são genéricos, o que é comum em programas novos e sem assinatura. O instalador é compilado no GitHub a partir do código público, e você pode conferir o log da compilação e o SHA-256.

<!-- VT:LINHAS -->
| Versão | Data | SHA-256 | VirusTotal |
|---|---|---|---|
| [0.4.0-beta](https://github.com/asguth/taskbar-z/releases/tag/v0.4.0-beta) | 2026-12-22 | `ebe4dc43c01b3a7e893b89af96637a1ddd5f5ff55722d5976e666233f2da2448` | [2 / 70 · Ver análise](https://www.virustotal.com/gui/file/ebe4dc43c01b3a7e893b89af96637a1ddd5f5ff55722d5976e666233f2da2448) (falsos positivos do APEX e do Bkav) |
| [0.3.2-beta](https://github.com/asguth/taskbar-z/releases/tag/v0.3.2-beta) | 2026-12-15 | `662866af9f6273ed00130c9ce0d0c188aa0e08329fef14244bde54f8e58fad08` | [2 / 69 · Ver relatório](https://www.virustotal.com/gui/file/662866af9f6273ed00130c9ce0d0c188aa0e08329fef14244bde54f8e58fad08) (falsos positivos de ML do APEX e da Microsoft) |
| [0.2.5-beta](https://github.com/asguth/taskbar-z/releases/tag/v0.2.5-beta) | 2026-12-15 | `d9a2b3a875fdb7d22c137206ea8f1b550ebf71ec4b9ceae30779c65d759fbbcb` | [1 / 69 · Ver análise](https://www.virustotal.com/gui/file/d9a2b3a875fdb7d22c137206ea8f1b550ebf71ec4b9ceae30779c65d759fbbcb) (falso positivo do APEX) |

## Compilar

```powershell
# Precisa do Rust (stable, edition 2024) e do toolchain MSVC
cargo build --release
.\target\release\TaskbarZ.exe              # o shell (barra + dock)
.\target\release\TaskbarZ.exe --config     # Preferências
.\target\release\TaskbarZ.exe --sair       # fecha e devolve a barra do Windows
.\empacotar.ps1                            # gera dist\TaskbarZ-Setup-<versão>.exe
```

**As releases são compiladas pelo GitHub Actions**, numa máquina Windows limpa, direto do commit da tag ([workflow](.github/workflows/release.yml)). Cada release traz o link do log da compilação e o SHA-256 do instalador, para você conferir que o que baixou é exatamente o que saiu deste código.

Configuração e log: `%AppData%\TaskbarZ\`. O ícone do app sai do logo desenhado em código: `TaskbarZ.exe --makeicon assets/TaskbarZ.ico`.

### Estrutura
| Caminho | O que é |
|---|---|
| `src/shell` | Barra de menus, dock, menus e miniaturas (Win32 + tiny-skia) |
| `src/preferencias.rs` | Janela de Preferências (egui) |
| `src/i18n.rs`, `src/i18n/` | Idiomas (português como fonte + 10 traduções) |
| `src/shell/efeitos.rs`, `src/shell/gpu.rs` | Animações de janela (Gênio, Escala) desenhadas com Direct3D 11 + DirectComposition |
| `instalador` | Instalador por usuário com atualização automática |
| `src/atualizacao.rs` | Atualização automática pelas releases do GitHub |

## Limites conhecidos
- Brilho só em monitores com DDC/CI (normalmente os externos).
- Wi-Fi e Bluetooth dependem da API de rádios do Windows e aparecem como "Indisponível" sem permissão.

## Política de assinatura de código

O Taskbar Z ainda não tem assinatura digital. Quando tiver, as versões para Windows serão assinadas com um certificado de assinatura de código gratuito fornecido pela [SignPath Foundation](https://signpath.org), emitido pela [SignPath.io](https://signpath.io).

- Só são assinados os builds feitos pelo [workflow de release do GitHub Actions](.github/workflows/release.yml) a partir de uma tag deste repositório, nunca um build feito num computador pessoal. Cada release informa o commit de origem e o SHA-256 do instalador.
- O que é assinado: `TaskbarZ.exe` e o instalador `TaskbarZ-Setup.exe`.

**Papéis da equipe**

| Papel | Membros |
|---|---|
| Autores e revisores | [asguth](https://github.com/asguth) |
| Aprovadores (aprovam cada pedido de assinatura) | [asguth](https://github.com/asguth) |

Contribuições de outras pessoas entram por pull request, revisado por um autor antes de entrar. Todos os membros usam autenticação de dois fatores no GitHub e na SignPath.

## Política de privacidade

Este programa não transfere nenhuma informação para outros sistemas em rede, a não ser quando pedido especificamente pelo usuário ou por quem o instala ou opera.

O que o Taskbar Z faz pela rede, e como desligar:

- **Atualizações.** Com **Preferências → Atualizar automaticamente** ligado (dá para desligar), o Taskbar Z pergunta ao GitHub qual é a versão mais recente (`api.github.com/repos/asguth/taskbar-z/releases/latest`) 30 segundos depois de abrir e a cada 6 horas, e baixa o instalador novo do GitHub quando houver. **Verificar atualizações** faz o mesmo uma vez, quando você clica. São downloads HTTPS comuns, feitos com o `curl.exe` que vem no Windows: não enviam dados pessoais, configurações nem identificadores. O GitHub vê o pedido como qualquer visita a uma página ([declaração de privacidade do GitHub](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)).
- **Reportar erro.** **Preferências → Sobre → Reportar erro** só abre uma issue nova do GitHub no seu navegador, já preenchida com a versão do Taskbar Z, a versão e o build do Windows e o número de monitores. Nada é enviado até você mesmo publicar a issue.

Não há telemetria, estatísticas de uso, envio de erros nem conta. As configurações (`config.json`) e o log (`log.txt`) ficam no seu PC, em `%APPDATA%\TaskbarZ`.

## Contribuir

Relatos de erro, ideias, traduções e pull requests são bem-vindos. Veja o **[CONTRIBUTING.md](CONTRIBUTING.md)** para compilar, testar e mandar mudanças. No app, **Preferências → Sobre → Reportar erro** já preenche a versão do Taskbar Z e do Windows.

## Licença

[GNU GPL v3](LICENSE). Ícones da [Phosphor](https://phosphoricons.com) (MIT, `assets/icones/LICENSE-phosphor`). Os logos do Arke e do Argus são dos respectivos projetos (AGPL-3.0, veja `assets/arke` e `assets/argus`).

<sub>Palavras-chave: substituto da barra de tarefas do Windows 11, barra de menus do macOS no Windows, dock do macOS para Windows 11, Liquid Glass para Windows, barra de tarefas transparente, multi-monitor, app em Rust, código aberto.</sub>
