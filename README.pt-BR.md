<p align="right"><a href="README.md">English</a> · <b>Português</b></p>

<p align="center">
  <img src="assets/readme/cover.png" alt="Taskbar Z — barra de menus e dock estilo macOS em Liquid Glass no lugar da barra de tarefas do Windows 11" width="100%">
</p>

<h1 align="center">Taskbar Z</h1>

<p align="center">
  <b>Barra de menus e dock em Liquid Glass para Windows 11.</b><br>
  Substituto gratuito e de código aberto da barra de tarefas do Windows 11, com barra de menus no estilo do macOS e dock animada, pensado para vários monitores.
</p>

<p align="center">
  <a href="https://github.com/asguth/taskbar-z/releases/latest"><img alt="Última versão" src="https://img.shields.io/github/v/release/asguth/taskbar-z?include_prereleases&style=for-the-badge&color=0A84FF"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078D4?style=for-the-badge&logo=windows11&logoColor=white">
  <img alt="Feito em Rust" src="https://img.shields.io/badge/Rust-2024-B7410E?style=for-the-badge&logo=rust&logoColor=white">
  <a href="LICENSE"><img alt="Licença GPL-3.0" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0-34C759?style=for-the-badge"></a>
  <a href="https://github.com/asguth/taskbar-z/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/asguth/taskbar-z/total?style=for-the-badge&color=8E8E93"></a>
</p>

<p align="center">
  <a href="https://github.com/asguth/taskbar-z/releases/latest"><b>⬇ Baixar para Windows 11</b></a> ·
  <a href="#recursos">Recursos</a> ·
  <a href="#desempenho">Desempenho</a> ·
  <a href="#instalação">Instalação</a> ·
  <a href="#perguntas-frequentes">Perguntas</a> ·
  <a href="https://github.com/asguth/taskbar-z/issues/new">Reportar erro</a>
</p>

---

## Por que o Taskbar Z?

O Taskbar Z **substitui a barra de tarefas do Windows 11** por uma barra de menus e uma dock inspiradas no macOS. As superfícies são de **vidro**: desfoque real do DWM sob um corpo fumê escuro, uma luz suave no topo e um aro fino e claro (inspirado no [Glass Dock](https://github.com/Nixouuu/glass-dock)). É um app nativo em Rust, sem Electron e sem navegador rodando por trás, e não depende de Windhawk nem de carregadores de mods.

- 🪟 **Barra de menus no topo**, com os menus reais do app em foco, ícones de status e calendário no relógio.
- 🚀 **Dock embaixo** (ou na esquerda ou na direita), com lupa, miniaturas ao vivo das janelas e fixar arrastando.
- 🪄 **Animações de janela como no macOS**: a janela minimiza para a dock com o efeito Gênio e volta do mesmo jeito, desenhada com a imagem real dela, na resolução e no ritmo do monitor.
- 🗂 **Quer um Explorador de Arquivos moderno também?** Use junto o [Arke](https://github.com/Koimsurai/Arke) (veja [abaixo](#explorador-de-arquivos-arke)).
- 📈 **E um Gerenciador de Tarefas melhor?** Recomendamos o [Argus](https://github.com/Ray-lea/Argus) (veja [abaixo](#gerenciador-de-tarefas-argus)).
- 🖥 **Feito para vários monitores**: escolha quais telas têm barra e dock, e cada dock com as janelas da própria tela.
- 🌎 **11 idiomas**: Português, English, Español, Deutsch, Français, Русский, 日本語, 한국어, 简体中文, 繁體中文 e ไทย, ou o idioma do Windows.
- 🔒 **Sempre reversível**: fechou o Taskbar Z, a barra do Windows e o cursor voltam ao padrão de fábrica, até depois de um crash.

## Recursos

### Barra de menus
- **Menu Z**: Sobre este PC, Configurações, Microsoft Store, Gerenciador de Tarefas, Suspender, Reiniciar, Desligar, Bloquear e Sair da Conta.
- **Nome e menus do app em foco** (Arquivo, Editar, Visualizar, Janela, Ajuda). Apps Win32 clássicos mostram o **menu nativo de verdade**.
- **Ícones de status**:
  - Rede, com botão de ligar e desligar.
  - Monitores, com brilho DDC/CI por monitor, projeção e modo escuro.
  - Energia, com planos de energia e bateria.
  - Som, com volume, mudo e saída. A roda do mouse em cima do ícone muda o volume.
  - Bluetooth, com dispositivos pareados e próximos; o menu de Rede lista as redes Wi-Fi em PCs com Wi-Fi.
  - Área de notificação (inclusive ícones do Explorador, como Dispositivos Bluetooth), idioma do teclado e Mouse Hider.
  - Arraste para reordenar em Preferências → Barra de Menus.
- **Ícones animados**: mudanças de estado se transformam e cada ícone tem seu toque (o Z gira, a seta da bandeja vira, a rede manda ondas, o som pulsa).
- **Central de Controle**: Wi-Fi, Bluetooth, Hotspot, Não Perturbe, brilho, volume, microfone e mídia tocando.
- **Calendário**: aparece ao parar o mouse no relógio. Com um menu aberto, passar por outro item troca de menu, como no macOS.

### Dock
- Botão Iniciar, apps fixados, apps abertos com indicador e Lixeira.
- **Lupa**, nome ao passar o mouse e **miniaturas ao vivo das janelas**.
- **Fixar e organizar**:
  - Arraste para reordenar, ou para fora para desafixar.
  - Solte arquivos do Explorador para fixar.
  - Separadores pelo clique direito.
- Menu de contexto: Executar de novo, Executar como administrador, Opções, menu do próprio programa, Manter na Dock e Encerrar.
- Posição: embaixo, esquerda ou direita. Comportamento: **Fixa** (reserva espaço), **Auto-ocultar** (com atrasos para mostrar e esconder) ou **Sobreposta**. Some sozinha com app em tela cheia.
- **Animação ao abrir**: Quicar (macOS), Pulsar, Balançar, Piscar, Subir ou Nenhuma (Preferências → Animações).

### Animações de janela
Inspiradas no macOS, desenhadas com a imagem real da janela, na resolução do monitor, com bordas suaves e no ritmo dele (**Preferências → Animações**, com prévia ao vivo de cada opção):
- **Minimizar**: **Gênio** (a janela entorta e escoa para o ícone da dock, com a imagem real dela) ou **Escala**.
- **Restaurar pela dock**: o Gênio ao contrário, saindo do ícone.
- **Abrir pela dock**: a primeira janela do app sai do ícone.

Maximizar e fechar continuam instantâneos, como o Windows faz: o Taskbar Z nunca desenha por cima de uma janela que já está aberta.

Ligada, a animação de minimizar/maximizar do Windows fica desligada só na sessão; volta ao escolher Nenhuma ou sair do Taskbar Z.

### Explorador de Arquivos: Arke
O Taskbar Z não mexe no Explorador de Arquivos. Para um gerenciador de arquivos moderno, rápido e bonito, que combina com a barra de menus e a dock, recomendamos o **[Arke](https://github.com/Koimsurai/Arke)**, um projeto de código aberto separado, feito em Rust: abas, visualização rápida, temas e busca instantânea.

<p>
  <a href="https://github.com/Koimsurai/Arke/releases/latest"><b>⬇ Baixar o Arke</b></a> · <a href="https://github.com/Koimsurai/Arke">github.com/Koimsurai/Arke</a>
</p>

Na instalação nova, o instalador do Taskbar Z oferece abrir a página do Arke, e **Preferências → Arke** também tem o link.

### Gerenciador de Tarefas: Argus
Para um Gerenciador de Tarefas rápido e moderno, recomendamos o **[Argus](https://github.com/Ray-lea/Argus)**, um projeto de código aberto separado, feito em Rust: abre em menos de um segundo, guarda 30 dias de histórico de uso, mostra qual processo está segurando um arquivo, lista portas e conexões e lê temperatura da CPU e saúde dos discos. Ele pode tomar o lugar do Gerenciador de Tarefas (Ctrl+Shift+Esc), e aí o item Gerenciador de Tarefas do menu Z também abre ele.

<p>
  <a href="https://github.com/Ray-lea/Argus/releases/latest"><b>⬇ Baixar o Argus</b></a> · <a href="https://github.com/Ray-lea/Argus">github.com/Ray-lea/Argus</a>
</p>

**Preferências → Argus** tem os detalhes e o link.

### E mais
- **Mouse Hider** embutido (desligado por padrão): esconde o cursor parado, com atalho global para esconder na hora.
- **Desfoque do fundo ajustável**, de nítido a todo borrado (Preferências → Aparência).
- **Preferências** em janela de vidro com prévia ao vivo: a dock e a barra aparecem enquanto você mexe nos sliders.
- **Tutorial de primeira abertura**, que dá para rever em Geral.
- **Backup das personalizações**: cópia automática antes de cada atualização, e exportar e importar.
- **Atualização automática** pelas releases do GitHub, e um **canal de testes (RC)** opcional para receber versões candidatas antes (Preferências → Sobre).
- **Serviço do Windows** opcional, que reabre o Taskbar Z a cada logon e depois de um erro.

<p align="center">
  <img src="assets/readme/preferences.png" alt="Janela de Preferências do Taskbar Z com idioma, inicialização e serviço do Windows" width="720">
</p>

## Desempenho

O Taskbar Z é um app nativo em Rust. Não tem Electron, navegador embutido nem runtime para carregar: ele desenha o próprio vidro com o [tiny-skia](https://github.com/linebender/tiny-skia) e deixa o desfoque para o compositor do Windows (DWM). Sem nada se mexendo, ele dorme até o Windows mandar alguma mensagem. As animações rodam no ritmo do monitor e param assim que terminam.

Medido na versão 0.3.2 com 3 monitores (2560×1080 + 1366×768 + 900×1440), em 15/12/2026:

| | Consumo |
|---|---|
| CPU parado (barra + dock nos 3 monitores, os dois em auto-ocultar), 60 s | **~0,065%** da CPU (0,8% de um núcleo) |
| CPU com o mouse parado na dock | ~0,03% da CPU |
| Animações de janela (Gênio, Escala, abrir pela dock) | **no ritmo do monitor** (55 a 60 fps em 60 Hz), desenhadas na GPU na resolução real, ~0,2 ms de trabalho por quadro |
| Memória (privada) | **~150 MB** com as animações de janela ligadas (guardam uma imagem das janelas recentes e minimizadas, ~10 MB cada numa janela grande); ~70 MB com elas desligadas |
| Janela de Preferências (só enquanto aberta) | ~120 MB, 0,17% de CPU |
| Serviço do Windows (opcional) | ~2 MB, 0% de CPU |
| Download | instalador de 9,6 MB (app de 9,3 MB) |

<sub>Máquina de teste: AMD Ryzen 5 1600 (6 núcleos / 12 threads), 24 GB de RAM, Windows 11. A memória cresce com a quantidade e a resolução dos monitores, porque cada barra e cada dock guardam a própria imagem.</sub>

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

O Taskbar Z é feito para o **Windows 11**. Ele usa os materiais do DWM do Windows 11 (Mica, fundo acrílico, cantos arredondados).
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

O instalador de cada release vai sozinho para o [VirusTotal](https://www.virustotal.com) pelo [workflow de release](.github/workflows/release.yml). Se algum antivírus acusar, a release fica retida como rascunho e não é publicada. Compare o SHA-256 abaixo (também nas notas da release) com `Get-FileHash TaskbarZ-Setup.exe` no PowerShell.

> Programas novos e sem assinatura às vezes recebem detecções genéricas de machine learning (nomes terminados em `!ml`, como `Wacatac.B!ml`). São falsos positivos e são reportados ao fabricante sempre que aparecem.

<!-- VT:LINHAS -->
| Versão | Data | SHA-256 | VirusTotal |
|---|---|---|---|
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

<sub>Palavras-chave: substituto da barra de tarefas do Windows 11, barra de menus do macOS no Windows, dock do macOS para Windows 11, tema Liquid Glass para Windows, Mica, barra de tarefas transparente, multi-monitor, app em Rust, código aberto.</sub>
