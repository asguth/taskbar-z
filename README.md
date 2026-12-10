<p align="center"><img src="assets/TaskbarZ.png" width="128" alt="Taskbar Z"></p>

# Taskbar Z

Substituto da barra de tarefas do Windows, em Rust: **barra de menus no topo + dock**, em
material **Liquid Glass** (vidro transparente com desfoque real do DWM, lente clara no topo e
aro especular), feito para **multi-monitor**.

## Recursos

- **Barra de menus** por monitor: logo Z (menu do sistema: Sobre este PC, Configurações, Store,
  Gerenciador de Tarefas, Suspender, Reiniciar, Desligar, Bloquear, Sair), nome do app em foco,
  menus do app (Arquivo/Editar/Visualizar/Janela/Ajuda; usa o menu Win32 real quando o app tem um).
- **Ícones de status**: rede (IP), monitores (brilho DDC/CI por monitor, projeção, modo escuro),
  energia (planos de energia/bateria), som (volume, mudo, troca de saída), bandeja (apps da área de
  notificação), idioma do teclado, pesquisa, Mouse Hider e **Central de Controle** (Wi-Fi,
  Bluetooth, Hotspot, Não Perturbe, brilho, volume + microfone, mídia tocando, atalhos).
- **Dock**: botão Iniciar, apps fixados, apps abertos com indicador, lixeira; lupa no hover,
  nome em vidro, arrastar para reordenar, arrastar para fora para remover, **soltar arquivos do
  Explorer para fixar**, menu de contexto (Executar de novo, Executar como administrador, Opções,
  Menu do programa, Manter na Dock, Encerrar). Embaixo, na esquerda ou na direita.
- **Comportamento** da barra e da dock, separado: *Fixa* (reserva espaço, AppBar), *Auto-ocultar*
  ou *Sobreposta*; esconde com app em tela cheia.
- **Multi-monitor**: todos, só o principal ou monitores escolhidos, separado para barra e dock;
  opção de cada dock mostrar só as janelas do próprio monitor.
- **Mouse Hider embutido**: esconde o cursor parado, atalho global para esconder na hora,
  restauração depois de crash.
- **Explorer em Liquid Glass**: acrílico/Mica na janela inteira, barras e cabeçalho das colunas
  transparentes, seleção em pílula na lateral, sem a divisória escura (tudo configurável).
- **Atualização automática** pelas releases deste repositório.
- **Preferências** com várias opções de personalização, incluindo **iniciar como serviço do Windows**.
- Esconde a barra do Windows e a **restaura sempre** ao sair, até depois de um crash.

## Instalação

Baixe o `TaskbarZ-Setup-<versão>.exe` da [última release](https://github.com/asguth/taskbar-z/releases/latest)
e rode. Instala por usuário (sem administrador) em `%LocalAppData%\Programs\TaskbarZ`, cria o
atalho no Menu Iniciar e abre com o Windows. Para remover: Configurações → Aplicativos →
Taskbar Z → Desinstalar.

Com **Preferências → Sobre → Atualizar automaticamente** ligado, o Taskbar Z procura versões
novas 30 s depois de abrir e a cada 6 horas, baixa o instalador e atualiza sozinho. O botão
**Verificar atualizações** faz isso na hora.

## Compilar

```powershell
.\empacotar.ps1   # gera dist\TaskbarZ-Setup-<versão>.exe
```

## Uso

```powershell
cargo build --release
.\target\release\TaskbarZ.exe              # o shell
.\target\release\TaskbarZ.exe --config     # Preferências (ou clique direito na barra)
.\target\release\TaskbarZ.exe --sair       # fecha o shell e devolve a barra do Windows
.\target\release\TaskbarZ.exe --restaurar  # emergência: devolve a barra do Windows e o cursor
```

Modo serviço: em Preferências → Geral → **Instalar serviço** (pede administrador). O serviço
roda como LocalSystem só para vigiar; o Taskbar Z abre na sua sessão com o seu usuário, sem
elevação, e volta sozinho se fechar por erro. "Sair do Taskbar Z" é respeitado até o próximo logon.

Configuração e log: `%AppData%\TaskbarZ\`. O ícone do exe é gerado pelo próprio logo em código:
`TaskbarZ.exe --makeicon assets/TaskbarZ.ico`.

## Limites conhecidos

- A lista da bandeja vem do registro do Windows 11 (apps com ícone de notificação que estão
  rodando); clicar abre o app de novo, que na maioria dos casos mostra a janela dele. Os ícones
  da bandeja em si não são reproduzidos.
- Brilho só em monitores com DDC/CI (externos); telas de notebook não aparecem.
- Wi-Fi e Bluetooth dependem da API de rádios do Windows; sem permissão aparecem "Indisponível".

## Licença

[GNU GPL v3](LICENSE). Ícones da [Phosphor](https://phosphoricons.com) (MIT, `assets/icones/LICENSE-phosphor`).
