//! Idiomas da interface. O texto-fonte e o portugues (como esta no codigo); `tr` devolve a
//! traducao do idioma escolhido, ou o proprio texto se nao houver (nomes de apps, caminhos).
//! "Seguir o Windows" usa o idioma de exibicao do usuario.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Idioma {
    #[default]
    Sistema,
    Portugues,
    Ingles,
    Espanhol,
}

/// 0 = portugues, 1 = ingles, 2 = espanhol (ja resolvido o "Sistema").
static ATUAL: AtomicU8 = AtomicU8::new(0);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

/// Idioma de exibicao do Windows: portugues e espanhol pelo codigo primario; o resto, ingles.
pub fn do_sistema() -> Idioma {
    match unsafe { GetUserDefaultUILanguage() } & 0x3FF {
        0x16 => Idioma::Portugues,
        0x0A => Idioma::Espanhol,
        _ => Idioma::Ingles,
    }
}

pub fn definir(i: Idioma) {
    let real = if i == Idioma::Sistema { do_sistema() } else { i };
    ATUAL.store(
        match real {
            Idioma::Ingles => 1,
            Idioma::Espanhol => 2,
            _ => 0,
        },
        Ordering::SeqCst,
    );
}

/// Traduz um texto da interface (o original portugues e a chave).
pub fn tr(s: &str) -> &str {
    let i = ATUAL.load(Ordering::Relaxed);
    if i == 0 {
        return s;
    }
    static MAPA: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    let m = MAPA.get_or_init(|| TABELA.iter().map(|&(pt, en, es)| (pt, (en, es))).collect());
    match m.get(s) {
        Some(&(en, es)) => {
            if i == 1 {
                en
            } else {
                es
            }
        }
        None => s,
    }
}

/// Traduz um modelo com `{}` e preenche os valores em ordem.
pub fn trf(modelo: &str, valores: &[&dyn std::fmt::Display]) -> String {
    let mut saida = String::new();
    let mut resto = tr(modelo);
    for v in valores {
        match resto.find("{}") {
            Some(p) => {
                saida.push_str(&resto[..p]);
                saida.push_str(&v.to_string());
                resto = &resto[p + 2..];
            }
            None => break,
        }
    }
    saida.push_str(resto);
    saida
}

/// Iniciais dos dias no cabecalho do calendario (domingo primeiro).
pub fn iniciais_semana() -> [&'static str; 7] {
    match ATUAL.load(Ordering::Relaxed) {
        1 => ["S", "M", "T", "W", "T", "F", "S"],
        2 => ["D", "L", "M", "X", "J", "V", "S"],
        _ => ["D", "S", "T", "Q", "Q", "S", "S"],
    }
}

/// (portugues, ingles, espanhol)
const TABELA: &[(&str, &str, &str)] = &[
    // ---- paginas e geral
    ("Geral", "General", "General"),
    ("Aparência", "Appearance", "Apariencia"),
    ("Barra de Menus", "Menu Bar", "Barra de menús"),
    ("Dock", "Dock", "Dock"),
    ("Apps Fixados", "Pinned Apps", "Apps fijadas"),
    ("Monitores", "Displays", "Monitores"),
    ("Explorer", "Explorer", "Explorador"),
    ("Sobre", "About", "Acerca de"),
    ("Extras", "Extras", "Extras"),
    ("versão {}", "version {}", "versión {}"),
    ("Inicialização", "Startup", "Inicio"),
    ("Abrir com o Windows", "Open with Windows", "Abrir con Windows"),
    ("Entrada em HKCU\\…\\Run, só para o seu usuário", "Entry in HKCU\\…\\Run, only for your user", "Entrada en HKCU\\…\\Run, solo para tu usuario"),
    ("Iniciar minimizado", "Start minimized", "Iniciar minimizado"),
    ("Ao abrir, fica só a barra e a dock, sem esta janela", "On launch, only the bar and the dock show up, without this window", "Al abrir, solo aparecen la barra y el dock, sin esta ventana"),
    ("Idioma", "Language", "Idioma"),
    ("Idioma da interface", "Interface language", "Idioma de la interfaz"),
    ("\"Seguir o Windows\" usa o idioma de exibição do sistema", "\"Follow Windows\" uses the system display language", "\"Seguir Windows\" usa el idioma de visualización del sistema"),
    ("Português", "Português", "Português"),
    ("English", "English", "English"),
    ("Español", "Español", "Español"),
    ("Barra de tarefas do Windows", "Windows taskbar", "Barra de tareas de Windows"),
    ("Ocultar a barra do Windows", "Hide the Windows taskbar", "Ocultar la barra de Windows"),
    ("Restaurada ao sair do Taskbar Z (até depois de um crash)", "Restored when Taskbar Z quits (even after a crash)", "Se restaura al salir de Taskbar Z (incluso tras un fallo)"),
    ("Backup das personalizações", "Settings backup", "Copia de seguridad de la personalización"),
    (
        "Suas personalizações ficam em %AppData%\\TaskbarZ, fora da pasta do programa: atualizações não as apagam. Antes de cada versão nova gravar a configuração, uma cópia da anterior é guardada em backups.",
        "Your settings live in %AppData%\\TaskbarZ, outside the program folder: updates never erase them. Before a new version writes the configuration, a copy of the previous one is kept in backups.",
        "Tu personalización está en %AppData%\\TaskbarZ, fuera de la carpeta del programa: las actualizaciones no la borran. Antes de que una versión nueva guarde la configuración, se guarda una copia de la anterior en backups.",
    ),
    ("Exportar…", "Export…", "Exportar…"),
    ("Importar…", "Import…", "Importar…"),
    ("Abrir backups", "Open backups", "Abrir copias"),
    ("Configuração do Taskbar Z", "Taskbar Z configuration", "Configuración de Taskbar Z"),
    ("Personalizações exportadas.", "Settings exported.", "Personalización exportada."),
    ("Não deu para exportar: {}", "Could not export: {}", "No se pudo exportar: {}"),
    ("Personalizações importadas e aplicadas.", "Settings imported and applied.", "Personalización importada y aplicada."),
    ("Não deu para importar: {}", "Could not import: {}", "No se pudo importar: {}"),
    ("Mostrar tutorial", "Show tutorial", "Mostrar tutorial"),
    ("Reiniciar o Taskbar Z", "Restart Taskbar Z", "Reiniciar Taskbar Z"),
    ("Abrir pasta de configuração", "Open settings folder", "Abrir carpeta de configuración"),
    ("Restaurar padrões", "Restore defaults", "Restaurar valores predeterminados"),
    ("Serviço do Windows", "Windows service", "Servicio de Windows"),
    ("Iniciar como serviço", "Run as a service", "Iniciar como servicio"),
    ("Rodando", "Running", "En ejecución"),
    ("Parado", "Stopped", "Detenido"),
    ("Iniciando", "Starting", "Iniciando"),
    ("Parando", "Stopping", "Deteniendo"),
    ("Pausado", "Paused", "En pausa"),
    ("Instalado · {}", "Installed · {}", "Instalado · {}"),
    ("Não instalado", "Not installed", "No instalado"),
    ("Remover serviço", "Remove service", "Quitar servicio"),
    ("Instalar serviço", "Install service", "Instalar servicio"),
    ("Reabre o Taskbar Z a cada logon, antes da área de trabalho aparecer", "Reopens Taskbar Z at every sign-in, before the desktop shows up", "Vuelve a abrir Taskbar Z en cada inicio de sesión, antes de que aparezca el escritorio"),
    ("Se ele fechar por erro, volta sozinho em segundos", "If it closes by mistake, it comes back by itself in seconds", "Si se cierra por un error, vuelve solo en segundos"),
    ("Instalar ou remover pede administrador uma vez", "Installing or removing asks for administrator once", "Instalar o quitar pide administrador una vez"),
    ("Com o serviço instalado, \"Abrir com o Windows\" pode ficar desligado.", "With the service installed, \"Open with Windows\" can stay off.", "Con el servicio instalado, \"Abrir con Windows\" puede quedar desactivado."),
    ("Confirme o pedido de administrador do Windows.", "Confirm the Windows administrator prompt.", "Confirma la solicitud de administrador de Windows."),
    // ---- aparencia
    ("Modo de cor da interface", "Interface color mode", "Modo de color de la interfaz"),
    ("Claro", "Light", "Claro"),
    ("Escuro", "Dark", "Oscuro"),
    ("Automático", "Automatic", "Automático"),
    ("Seguir o Windows", "Follow Windows", "Seguir Windows"),
    ("Liquid Glass", "Liquid Glass", "Liquid Glass"),
    ("Desfoque do fundo", "Background blur", "Desenfoque del fondo"),
    ("Desfoque real do Windows atrás do vidro (DWM)", "Real Windows blur behind the glass (DWM)", "Desenfoque real de Windows detrás del vidrio (DWM)"),
    ("Transparência do vidro", "Glass transparency", "Transparencia del vidrio"),
    ("Brilho da borda", "Edge shine", "Brillo del borde"),
    ("Matiz do vidro", "Glass tint", "Tinte del vidrio"),
    ("Cor misturada ao vidro", "Color mixed into the glass", "Color mezclado en el vidrio"),
    ("Força da matiz", "Tint strength", "Intensidad del tinte"),
    ("Cor de destaque", "Accent color", "Color de énfasis"),
    ("Seleção nos menus e controles ligados", "Menu selection and enabled controls", "Selección en los menús y controles activados"),
    ("Animações", "Animations", "Animaciones"),
    ("Lupa, deslizar do auto-ocultar e entrada dos menus", "Magnification, auto-hide sliding and menu entrance", "Lupa, deslizamiento del ocultar automático y entrada de los menús"),
    // ---- barra
    ("Mostrar em", "Show on", "Mostrar en"),
    ("Em \"Escolhidos\", marque os monitores na página Monitores", "With \"Selected\", tick the displays on the Displays page", "Con \"Elegidos\", marca los monitores en la página Monitores"),
    ("Todos", "All", "Todos"),
    ("Principal", "Main", "Principal"),
    ("Escolhidos", "Selected", "Elegidos"),
    ("Comportamento", "Behavior", "Comportamiento"),
    ("Fixa reserva espaço; Sobreposta fica por cima das janelas", "Fixed reserves space; Overlay stays above windows", "Fija reserva espacio; Superpuesta queda encima de las ventanas"),
    ("Fixa", "Fixed", "Fija"),
    ("Auto-ocultar", "Auto-hide", "Ocultar auto."),
    ("Sobreposta", "Overlay", "Superpuesta"),
    ("Barra de menus", "Menu bar", "Barra de menús"),
    ("Mostrar a barra de menus", "Show the menu bar", "Mostrar la barra de menús"),
    ("Estilo", "Style", "Estilo"),
    ("Largura total", "Full width", "Ancho completo"),
    ("Flutuante", "Floating", "Flotante"),
    ("Altura", "Height", "Altura"),
    ("Tamanho do texto", "Text size", "Tamaño del texto"),
    ("Ocultar com app em tela cheia", "Hide when an app is full screen", "Ocultar con app en pantalla completa"),
    ("Jogos e vídeos em tela cheia escondem a barra", "Full-screen games and videos hide the bar", "Los juegos y videos en pantalla completa ocultan la barra"),
    ("Menus do app", "App menus", "Menús de la app"),
    ("Mostrar menus do app em foco", "Show the focused app's menus", "Mostrar los menús de la app activa"),
    ("Arquivo, Editar, Visualizar, Janela, Ajuda", "File, Edit, View, Window, Help", "Archivo, Editar, Ver, Ventana, Ayuda"),
    ("Usar o menu nativo quando existir", "Use the native menu when available", "Usar el menú nativo cuando exista"),
    ("Apps Win32 clássicos (Bloco de Notas antigo, MMC…) mostram os menus reais", "Classic Win32 apps (old Notepad, MMC…) show their real menus", "Las apps Win32 clásicas (Bloc de notas antiguo, MMC…) muestran sus menús reales"),
    ("Ícones de status", "Status icons", "Iconos de estado"),
    ("Rede", "Network", "Red"),
    ("Monitores e brilho", "Displays and brightness", "Monitores y brillo"),
    ("Energia", "Power", "Energía"),
    ("Som", "Sound", "Sonido"),
    ("Role a roda do mouse sobre o ícone para mudar o volume", "Scroll the mouse wheel over the icon to change the volume", "Gira la rueda del ratón sobre el icono para cambiar el volumen"),
    ("Área de notificação (bandeja)", "Notification area (tray)", "Área de notificación (bandeja)"),
    ("Idioma do teclado", "Keyboard language", "Idioma del teclado"),
    ("Central de Controle", "Control Center", "Centro de control"),
    ("Relógio", "Clock", "Reloj"),
    ("24 horas", "24-hour", "24 horas"),
    ("Mostrar segundos", "Show seconds", "Mostrar segundos"),
    ("Mostrar data", "Show date", "Mostrar fecha"),
    ("Mostrar dia da semana", "Show weekday", "Mostrar día de la semana"),
    // ---- dock
    ("Mostrar a dock", "Show the dock", "Mostrar el dock"),
    ("Posição na tela", "Position on screen", "Posición en la pantalla"),
    ("Esquerda", "Left", "Izquierda"),
    ("Embaixo", "Bottom", "Abajo"),
    ("Direita", "Right", "Derecha"),
    ("Só janelas deste monitor", "Only windows on this display", "Solo ventanas de este monitor"),
    ("Em multi-monitor, cada dock mostra os apps abertos no próprio monitor", "With multiple displays, each dock shows the apps open on its own display", "Con varios monitores, cada dock muestra las apps abiertas en su propio monitor"),
    ("Tamanho e lupa", "Size and magnification", "Tamaño y lupa"),
    ("Tamanho dos ícones", "Icon size", "Tamaño de los iconos"),
    ("Ampliação (lupa)", "Magnification", "Ampliación (lupa)"),
    ("Ampliação máxima", "Maximum magnification", "Ampliación máxima"),
    ("Espaço entre ícones", "Space between icons", "Espacio entre iconos"),
    ("Distância da borda", "Distance from edge", "Distancia del borde"),
    ("Arredondamento", "Corner radius", "Redondeo"),
    ("Conteúdo", "Content", "Contenido"),
    ("Botão Iniciar", "Start button", "Botón Inicio"),
    ("Apps abertos não fixados", "Open apps that aren't pinned", "Apps abiertas no fijadas"),
    ("Lixeira", "Recycle Bin", "Papelera"),
    ("Indicador de app aberto", "Open-app indicator", "Indicador de app abierta"),
    ("Nome do app ao passar o mouse", "App name on hover", "Nombre de la app al pasar el ratón"),
    ("Desligue para esconder o rótulo com o nome em cima do ícone", "Turn off to hide the name label above the icon", "Desactívalo para ocultar la etiqueta con el nombre sobre el icono"),
    ("Título das janelas nas miniaturas", "Window titles on thumbnails", "Título de las ventanas en las miniaturas"),
    ("Nome da janela em cima de cada miniatura ao vivo", "Window name above each live thumbnail", "Nombre de la ventana sobre cada miniatura en vivo"),
    ("Travar arrasto dos ícones", "Lock icon dragging", "Bloquear arrastre de iconos"),
    ("Clicar no app ativo minimiza", "Clicking the active app minimizes it", "Hacer clic en la app activa la minimiza"),
    ("Atraso para mostrar", "Show delay", "Retraso para mostrar"),
    ("Atraso para ocultar", "Hide delay", "Retraso para ocultar"),
    // ---- fixados e monitores
    (
        "Arraste arquivos do Explorer direto para a dock para fixar. Separadores: clique direito na própria dock. Aqui você reordena e remove.",
        "Drag files from Explorer straight onto the dock to pin them. Separators: right-click the dock itself. Here you reorder and remove.",
        "Arrastra archivos del Explorador directamente al dock para fijarlos. Separadores: clic derecho en el propio dock. Aquí reordenas y quitas.",
    ),
    ("Adicionar app…", "Add app…", "Añadir app…"),
    ("Apps e atalhos", "Apps and shortcuts", "Apps y accesos directos"),
    ("Tudo", "All files", "Todo"),
    ("Nenhum app fixado.", "No pinned apps.", "No hay apps fijadas."),
    ("———  separador  ———", "———  separator  ———", "———  separador  ———"),
    ("Remover", "Remove", "Quitar"),
    ("Selecione um monitor para escolher se ele mostra a barra de menus e a dock.", "Select a display to choose whether it shows the menu bar and the dock.", "Selecciona un monitor para elegir si muestra la barra de menús y el dock."),
    ("  ·  monitor principal", "  ·  main display", "  ·  monitor principal"),
    ("escala", "scale", "escala"),
    ("Barra de menus neste monitor", "Menu bar on this display", "Barra de menús en este monitor"),
    ("Dock neste monitor", "Dock on this display", "Dock en este monitor"),
    ("Em todos os monitores", "On every display", "En todos los monitores"),
    ("Cada dock mostra só as janelas do próprio monitor", "Each dock shows only the windows on its own display", "Cada dock muestra solo las ventanas de su propio monitor"),
    // ---- mouse hider
    ("Esconde o cursor depois de alguns segundos sem uso e o traz de volta no primeiro movimento.", "Hides the cursor after a few idle seconds and brings it back on the first movement.", "Oculta el cursor tras unos segundos sin uso y lo trae de vuelta con el primer movimiento."),
    ("Esconder o cursor parado", "Hide the idle cursor", "Ocultar el cursor quieto"),
    ("Esconder depois de", "Hide after", "Ocultar después de"),
    ("Cursor escondido", "Cursor hidden", "Cursor oculto"),
    ("Esconde em", "Hides in", "Se oculta en"),
    ("Atalho global", "Global shortcut", "Atajo global"),
    ("Esconder agora", "Hide now", "Ocultar ahora"),
    ("Precisa de Ctrl, Alt ou Shift", "Needs Ctrl, Alt or Shift", "Necesita Ctrl, Alt o Shift"),
    ("Pressione o atalho…", "Press the shortcut…", "Pulsa el atajo…"),
    // ---- explorer (indica o Arke)
    (
        "Para um Explorador de Arquivos moderno, rápido e bonito, recomendamos o Arke: um projeto de código aberto, separado do Taskbar Z, que combina com a barra e a dock.",
        "For a modern, fast and good-looking File Explorer, we recommend Arke: a separate open-source project that fits right in with the menu bar and the dock.",
        "Para un Explorador de archivos moderno, rápido y bonito, recomendamos Arke: un proyecto de código abierto, aparte de Taskbar Z, que combina con la barra y el dock.",
    ),
    ("Explorador de arquivos para Windows", "File explorer for Windows", "Explorador de archivos para Windows"),
    ("Abas, visualização rápida, temas e busca instantânea. Feito em Rust, por Koimsurai.", "Tabs, quick look, themes and instant search. Built in Rust by Koimsurai.", "Pestañas, vista rápida, temas y búsqueda instantánea. Hecho en Rust por Koimsurai."),
    ("Baixar o Arke", "Get Arke", "Descargar Arke"),
    // ---- sobre
    ("Versão {}", "Version {}", "Versión {}"),
    ("Barra de menus + dock em Liquid Glass para Windows 11, feita em Rust.", "Liquid Glass menu bar + dock for Windows 11, made in Rust.", "Barra de menús + dock en Liquid Glass para Windows 11, hecha en Rust."),
    ("Atualizações", "Updates", "Actualizaciones"),
    ("Baixando {}… {} de {} MB", "Downloading {}… {} of {} MB", "Descargando {}… {} de {} MB"),
    ("Baixando {}…", "Downloading {}…", "Descargando {}…"),
    ("Instalando {}… o Taskbar Z fecha e abre de novo sozinho.", "Installing {}… Taskbar Z closes and reopens by itself.", "Instalando {}… Taskbar Z se cierra y se vuelve a abrir solo."),
    ("{} instalada. Reabrindo…", "{} installed. Reopening…", "{} instalada. Reabriendo…"),
    ("Atualizar automaticamente", "Update automatically", "Actualizar automáticamente"),
    ("Procura versões novas no GitHub e instala sozinho", "Looks for new versions on GitHub and installs them by itself", "Busca versiones nuevas en GitHub y las instala solo"),
    ("Versão instalada", "Installed version", "Versión instalada"),
    ("Instalar {}", "Install {}", "Instalar {}"),
    ("Verificar atualizações", "Check for updates", "Buscar actualizaciones"),
    ("Verificando…", "Checking…", "Comprobando…"),
    ("Você já tem a versão mais recente.", "You already have the latest version.", "Ya tienes la versión más reciente."),
    ("Versão {} disponível.", "Version {} available.", "Versión {} disponible."),
    ("Não foi possível verificar: {}", "Could not check: {}", "No se pudo comprobar: {}"),
    ("Ajuda", "Help", "Ayuda"),
    ("Encontrou um problema?", "Found a problem?", "¿Encontraste un problema?"),
    ("Abre uma issue no GitHub do projeto com a versão já preenchida", "Opens an issue on the project's GitHub with the version already filled in", "Abre una issue en el GitHub del proyecto con la versión ya completada"),
    ("Reportar erro", "Report a bug", "Informar de un error"),
    ("Arquivos", "Files", "Archivos"),
    ("Configuração: {}", "Settings: {}", "Configuración: {}"),
    ("Log: {}", "Log: {}", "Registro: {}"),
    // ---- tutorial
    ("Pular", "Skip", "Omitir"),
    ("Começar", "Get started", "Empezar"),
    ("Próximo", "Next", "Siguiente"),
    ("Voltar", "Back", "Atrás"),
    ("Bem-vindo ao Taskbar Z", "Welcome to Taskbar Z", "Bienvenido a Taskbar Z"),
    (
        "Uma barra de menus no topo e uma dock embaixo, em vidro Liquid Glass, no lugar da barra de tarefas do Windows. Em um minuto você conhece o principal — ou pule e explore sozinho.",
        "A menu bar on top and a dock at the bottom, in Liquid Glass, replacing the Windows taskbar. In a minute you'll know the essentials — or skip and explore on your own.",
        "Una barra de menús arriba y un dock abajo, en vidrio Liquid Glass, en lugar de la barra de tareas de Windows. En un minuto conoces lo principal — o sáltalo y explora por tu cuenta.",
    ),
    (
        "O Z abre o menu do sistema; ao lado ficam o app em foco e os menus dele. Com um menu aberto, passar o mouse por outro item troca de menu, e parar o mouse no relógio mostra o calendário.",
        "The Z opens the system menu; next to it are the focused app and its menus. With a menu open, hovering another item switches menus, and resting on the clock shows the calendar.",
        "La Z abre el menú del sistema; al lado están la app activa y sus menús. Con un menú abierto, pasar el ratón por otro elemento cambia de menú, y detenerse en el reloj muestra el calendario.",
    ),
    (
        "Clique para abrir ou alternar apps. Arraste para reordenar, arraste para fora para desafixar e solte arquivos nela para fixar. Parar o mouse num app aberto mostra as miniaturas das janelas.",
        "Click to open or switch apps. Drag to reorder, drag out to unpin and drop files on it to pin. Resting on an open app shows its window thumbnails.",
        "Haz clic para abrir o cambiar de app. Arrastra para reordenar, arrastra hacia fuera para desfijar y suelta archivos para fijar. Detenerse en una app abierta muestra las miniaturas de sus ventanas.",
    ),
    (
        "Rede (com botão para ligar e desligar), monitores e brilho, energia, som (role a roda do mouse para o volume), bandeja e a Central de Controle. Escolha quais aparecem em Barra de Menus.",
        "Network (with an on/off switch), displays and brightness, power, sound (scroll the wheel for volume), tray and the Control Center. Choose which ones show up in Menu Bar.",
        "Red (con interruptor para activar y desactivar), monitores y brillo, energía, sonido (gira la rueda para el volumen), bandeja y el Centro de control. Elige cuáles aparecen en Barra de menús.",
    ),
    ("Explorador de arquivos", "File explorer", "Explorador de archivos"),
    (
        "Quer um Explorador mais moderno? Em Explorer indicamos o Arke, um explorador de arquivos de código aberto que combina com a barra e a dock.",
        "Want a more modern File Explorer? The Explorer page points you to Arke, an open-source file explorer that fits right in with the menu bar and the dock.",
        "¿Quieres un Explorador más moderno? En Explorador te recomendamos Arke, un explorador de archivos de código abierto que combina con la barra y el dock.",
    ),
    (
        "Esconde o cursor parado depois de alguns segundos e o traz de volta no primeiro movimento. Vem desligado; ligue em Mouse Hider e escolha um atalho para esconder na hora.",
        "Hides the idle cursor after a few seconds and brings it back on the first movement. It ships off; turn it on in Mouse Hider and pick a shortcut to hide it instantly.",
        "Oculta el cursor quieto tras unos segundos y lo trae de vuelta con el primer movimiento. Viene desactivado; actívalo en Mouse Hider y elige un atajo para ocultarlo al instante.",
    ),
    ("Tudo seguro", "All safe", "Todo seguro"),
    (
        "Para voltar à barra do Windows: botão direito na barra → Sair do Taskbar Z. Suas personalizações têm backup automático e dá para exportar em Geral, onde este tutorial também fica.",
        "To get the Windows taskbar back: right-click the bar → Quit Taskbar Z. Your settings are backed up automatically and can be exported in General, where this tutorial also lives.",
        "Para volver a la barra de Windows: clic derecho en la barra → Salir de Taskbar Z. Tu personalización tiene copia automática y se puede exportar en General, donde también está este tutorial.",
    ),
    // ---- menus da barra
    ("Sobre este PC", "About This PC", "Acerca de este equipo"),
    ("Configurações do Sistema…", "System Settings…", "Configuración del sistema…"),
    ("Microsoft Store…", "Microsoft Store…", "Microsoft Store…"),
    ("Gerenciador de Tarefas…", "Task Manager…", "Administrador de tareas…"),
    ("Preferências do Taskbar Z…", "Taskbar Z Preferences…", "Preferencias de Taskbar Z…"),
    ("Suspender", "Sleep", "Suspender"),
    ("Reiniciar…", "Restart…", "Reiniciar…"),
    ("Desligar…", "Shut Down…", "Apagar…"),
    ("Bloquear Tela", "Lock Screen", "Bloquear pantalla"),
    ("Sair da Conta…", "Sign Out…", "Cerrar sesión…"),
    ("Sobre o Taskbar Z", "About Taskbar Z", "Acerca de Taskbar Z"),
    ("Preferências…", "Preferences…", "Preferencias…"),
    ("Esvaziar Lixeira", "Empty Recycle Bin", "Vaciar papelera"),
    ("Mostrar Barra do Windows", "Show Windows Taskbar", "Mostrar barra de Windows"),
    ("Ocultar Barra do Windows", "Hide Windows Taskbar", "Ocultar barra de Windows"),
    ("Mostrar Área de Trabalho", "Show Desktop", "Mostrar escritorio"),
    ("Sair do Taskbar Z", "Quit Taskbar Z", "Salir de Taskbar Z"),
    ("Nova Janela", "New Window", "Nueva ventana"),
    ("Abrir Local do Arquivo", "Open File Location", "Abrir ubicación del archivo"),
    ("Salvar", "Save", "Guardar"),
    ("Imprimir…", "Print…", "Imprimir…"),
    ("Fechar Janela", "Close Window", "Cerrar ventana"),
    ("Encerrar {}", "Quit {}", "Salir de {}"),
    ("Desfazer", "Undo", "Deshacer"),
    ("Refazer", "Redo", "Rehacer"),
    ("Recortar", "Cut", "Cortar"),
    ("Copiar", "Copy", "Copiar"),
    ("Colar", "Paste", "Pegar"),
    ("Selecionar Tudo", "Select All", "Seleccionar todo"),
    ("Localizar…", "Find…", "Buscar…"),
    ("Emojis e Símbolos", "Emoji & Symbols", "Emojis y símbolos"),
    ("Tela Cheia", "Full Screen", "Pantalla completa"),
    ("Ampliar", "Zoom In", "Ampliar"),
    ("Reduzir", "Zoom Out", "Reducir"),
    ("Tamanho Real", "Actual Size", "Tamaño real"),
    ("Atualizar", "Refresh", "Actualizar"),
    ("Minimizar", "Minimize", "Minimizar"),
    ("Maximizar / Restaurar", "Maximize / Restore", "Maximizar / Restaurar"),
    ("Sempre no Topo", "Always on Top", "Siempre visible"),
    ("Visão de Tarefas", "Task View", "Vista de tareas"),
    ("Ajuda do {}", "{} Help", "Ayuda de {}"),
    ("Arquivo", "File", "Archivo"),
    ("Editar", "Edit", "Editar"),
    ("Visualizar", "View", "Ver"),
    ("Janela", "Window", "Ventana"),
    ("Rede desligada", "Network off", "Red desactivada"),
    ("Sem conexão", "No connection", "Sin conexión"),
    ("Sem internet", "No internet", "Sin internet"),
    ("Sem IPv4", "No IPv4", "Sin IPv4"),
    ("Desligada", "Off", "Desactivada"),
    ("Ligada", "On", "Activada"),
    ("Configurações de Rede…", "Network Settings…", "Configuración de red…"),
    ("Brilho via DDC/CI indisponível", "Brightness via DDC/CI unavailable", "Brillo vía DDC/CI no disponible"),
    ("Projeção", "Projection", "Proyección"),
    ("Somente tela do PC", "PC screen only", "Solo pantalla del PC"),
    ("Duplicar", "Duplicate", "Duplicar"),
    ("Estender", "Extend", "Extender"),
    ("Somente segunda tela", "Second screen only", "Solo segunda pantalla"),
    ("Modo Escuro", "Dark Mode", "Modo oscuro"),
    ("Configurações de Tela…", "Display Settings…", "Configuración de pantalla…"),
    ("Bateria {}%", "Battery {}%", "Batería {}%"),
    ("Conectado à energia", "Plugged in", "Conectado a la corriente"),
    ("Usando bateria", "On battery", "Usando batería"),
    ("Configurações de Energia…", "Power Settings…", "Configuración de energía…"),
    ("Saída", "Output", "Salida"),
    ("Mixer de Volume…", "Volume Mixer…", "Mezclador de volumen…"),
    ("Configurações de Som…", "Sound Settings…", "Configuración de sonido…"),
    ("Nenhum app na área de notificação", "No apps in the notification area", "No hay apps en el área de notificación"),
    ("Ícones da Área de Notificação…", "Notification Area Icons…", "Iconos del área de notificación…"),
    ("App não encontrado", "App not found", "App no encontrada"),
    ("Abrir", "Open", "Abrir"),
    ("Encerrar", "Quit", "Salir"),
    ("Forçar Encerramento", "Force Quit", "Forzar cierre"),
    ("Mostrar Emojis e Símbolos", "Show Emoji & Symbols", "Mostrar emojis y símbolos"),
    ("Mostrar Teclado Virtual", "Show On-Screen Keyboard", "Mostrar teclado en pantalla"),
    ("Configurações de Teclado…", "Keyboard Settings…", "Configuración del teclado…"),
    ("Esconder cursor parado", "Hide idle cursor", "Ocultar cursor quieto"),
    ("Depois de {} s sem mexer", "After {} s without moving", "Tras {} s sin moverse"),
    ("Atalho para esconder já: {}", "Shortcut to hide now: {}", "Atajo para ocultar ya: {}"),
    ("Preferências do Mouse Hider…", "Mouse Hider Preferences…", "Preferencias de Mouse Hider…"),
    ("Ligado", "On", "Activado"),
    ("Desligado", "Off", "Desactivado"),
    ("Desconectado", "Disconnected", "Desconectado"),
    ("Bluetooth", "Bluetooth", "Bluetooth"),
    ("Dispositivos", "Devices", "Dispositivos"),
    ("Hotspot", "Hotspot", "Zona con cobertura"),
    ("Configurar", "Set up", "Configurar"),
    ("Não Perturbe", "Do Not Disturb", "No molestar"),
    ("Notificações", "Notifications", "Notificaciones"),
    ("Tarefas", "Tasks", "Tareas"),
    ("Projetar", "Project", "Proyectar"),
    ("Tela", "Display", "Pantalla"),
    ("Preferências", "Preferences", "Preferencias"),
    ("Agenda", "Calendar", "Agenda"),
    ("Data e Hora", "Date & Time", "Fecha y hora"),
    ("Travar Arrasto dos Ícones", "Lock Icon Dragging", "Bloquear arrastre de iconos"),
    ("Remover Separador", "Remove Separator", "Quitar separador"),
    ("Executar Novamente", "Run Again", "Ejecutar de nuevo"),
    ("Executar como Administrador", "Run as Administrator", "Ejecutar como administrador"),
    ("Opções", "Options", "Opciones"),
    ("Adicionar Separador Depois", "Add Separator After", "Añadir separador después"),
    ("Menu do Programa", "Program Menu", "Menú del programa"),
    ("Remover da Dock", "Remove from Dock", "Quitar del dock"),
    ("Manter na Dock", "Keep in Dock", "Mantener en el dock"),
    ("Adicionar Separador", "Add Separator", "Añadir separador"),
    ("Iniciar", "Start", "Inicio"),
    ("Separador", "Separator", "Separador"),
    ("Minimizada", "Minimized", "Minimizada"),
    ("Forçar encerramento", "Force quit", "Forzar cierre"),
    ("Finalizar {} agora? Dados não salvos serão perdidos.", "End {} now? Unsaved data will be lost.", "¿Finalizar {} ahora? Se perderán los datos no guardados.", ),
    ("Reiniciar", "Restart", "Reiniciar"),
    ("Reiniciar o computador agora?", "Restart the computer now?", "¿Reiniciar el equipo ahora?"),
    ("Desligar", "Shut down", "Apagar"),
    ("Desligar o computador agora?", "Shut down the computer now?", "¿Apagar el equipo ahora?"),
    ("Taskbar Z — Preferências", "Taskbar Z — Preferences", "Taskbar Z — Preferencias"),
    ("Serviço do Taskbar Z instalado e iniciado.", "Taskbar Z service installed and started.", "Servicio de Taskbar Z instalado e iniciado."),
    ("Serviço do Taskbar Z removido.", "Taskbar Z service removed.", "Servicio de Taskbar Z quitado."),
    ("Desinstalar o Taskbar Z", "Uninstall Taskbar Z", "Desinstalar Taskbar Z"),
    ("Remover o Taskbar Z deste computador? A barra do Windows volta ao normal.", "Remove Taskbar Z from this computer? The Windows taskbar goes back to normal.", "¿Quitar Taskbar Z de este equipo? La barra de Windows vuelve a la normalidad."),
    ("Não deu certo: {}", "It didn't work: {}", "No funcionó: {}"),
    ("Segurança do Windows", "Windows Security", "Seguridad de Windows"),
    ("Seguir \"Fixar na barra de tarefas\" do Windows", "Follow Windows \"Pin to taskbar\"", "Seguir \"Anclar a la barra de tareas\" de Windows"),
    ("Fixar ou desafixar um app pelo menu do Iniciar ou do Windows também muda a dock", "Pinning or unpinning an app from the Start menu or anywhere in Windows also updates the dock", "Anclar o desanclar una app desde el menú Inicio o Windows también cambia el dock"),
    // ---- datas
    ("Domingo", "Sunday", "Domingo"),
    ("Segunda-feira", "Monday", "Lunes"),
    ("Terça-feira", "Tuesday", "Martes"),
    ("Quarta-feira", "Wednesday", "Miércoles"),
    ("Quinta-feira", "Thursday", "Jueves"),
    ("Sexta-feira", "Friday", "Viernes"),
    ("Sábado", "Saturday", "Sábado"),
    ("{}, {} de {} de {}", "{}, {} {}, {}", "{}, {} de {} de {}"),
    ("Janeiro", "January", "Enero"),
    ("Fevereiro", "February", "Febrero"),
    ("Março", "March", "Marzo"),
    ("Abril", "April", "Abril"),
    ("Maio", "May", "Mayo"),
    ("Junho", "June", "Junio"),
    ("Julho", "July", "Julio"),
    ("Agosto", "August", "Agosto"),
    ("Setembro", "September", "Septiembre"),
    ("Outubro", "October", "Octubre"),
    ("Novembro", "November", "Noviembre"),
    ("Dezembro", "December", "Diciembre"),
    ("dom", "Sun", "dom"),
    ("seg", "Mon", "lun"),
    ("ter", "Tue", "mar"),
    ("qua", "Wed", "mié"),
    ("qui", "Thu", "jue"),
    ("sex", "Fri", "vie"),
    ("sáb", "Sat", "sáb"),
    ("jan", "Jan", "ene"),
    ("fev", "Feb", "feb"),
    ("mar", "Mar", "mar"),
    ("abr", "Apr", "abr"),
    ("mai", "May", "may"),
    ("jun", "Jun", "jun"),
    ("jul", "Jul", "jul"),
    ("ago", "Aug", "ago"),
    ("set", "Sep", "sep"),
    ("out", "Oct", "oct"),
    ("nov", "Nov", "nov"),
    ("dez", "Dec", "dic"),
    ("{} de {}  ", "{} {}  ", "{} de {}  "),
];
