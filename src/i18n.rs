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
    Alemao,
    Frances,
    Russo,
    Japones,
    Coreano,
    ChinesSimplificado,
    ChinesTradicional,
    Tailandes,
}

/// Os idiomas, na ordem do indice interno (0 = portugues), com o nome no proprio idioma. Os
/// mesmos do Arke (pt-BR, en, es, de, fr, ru, ja, ko, zh-CN, zh-TW, th).
pub const IDIOMAS: [(Idioma, &str); 11] = [
    (Idioma::Portugues, "Português (Brasil)"),
    (Idioma::Ingles, "English"),
    (Idioma::Espanhol, "Español"),
    (Idioma::Alemao, "Deutsch"),
    (Idioma::Frances, "Français"),
    (Idioma::Russo, "Русский"),
    (Idioma::Japones, "日本語"),
    (Idioma::Coreano, "한국어"),
    (Idioma::ChinesSimplificado, "简体中文"),
    (Idioma::ChinesTradicional, "繁體中文"),
    (Idioma::Tailandes, "ไทย"),
];

/// Frases da interface numeradas: "numero<TAB>frase em portugues". So cresce: frase nova vai
/// no fim com o proximo numero (os arquivos de idioma apontam para os numeros).
const CHAVES: &str = include_str!("i18n/chaves.txt");

/// Traducoes dos idiomas 3.. (de, fr, ru, ja, ko, zh-CN, zh-TW, th): "numero<TAB>traducao".
/// Linhas vazias e comecando com # sao ignoradas; numero sem traducao cai no ingles.
const ARQUIVOS: [&str; 8] = [
    include_str!("i18n/de.txt"),
    include_str!("i18n/fr.txt"),
    include_str!("i18n/ru.txt"),
    include_str!("i18n/ja.txt"),
    include_str!("i18n/ko.txt"),
    include_str!("i18n/zh-CN.txt"),
    include_str!("i18n/zh-TW.txt"),
    include_str!("i18n/th.txt"),
];

/// Indice do idioma em uso em IDIOMAS (ja resolvido o "Sistema").
static ATUAL: AtomicU8 = AtomicU8::new(0);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

/// Idioma de exibicao do Windows (o que nao tiver traducao vira ingles).
pub fn do_sistema() -> Idioma {
    let id = unsafe { GetUserDefaultUILanguage() };
    match id & 0x3FF {
        0x16 => Idioma::Portugues,
        0x0A => Idioma::Espanhol,
        0x07 => Idioma::Alemao,
        0x0C => Idioma::Frances,
        0x19 => Idioma::Russo,
        0x11 => Idioma::Japones,
        0x12 => Idioma::Coreano,
        0x1E => Idioma::Tailandes,
        // Chines: Taiwan, Hong Kong e Macau usam o tradicional.
        0x04 if matches!(id, 0x0404 | 0x0C04 | 0x1404) => Idioma::ChinesTradicional,
        0x04 => Idioma::ChinesSimplificado,
        _ => Idioma::Ingles,
    }
}

pub fn definir(i: Idioma) {
    let real = if i == Idioma::Sistema { do_sistema() } else { i };
    let n = IDIOMAS.iter().position(|(x, _)| *x == real).unwrap_or(1);
    ATUAL.store(n as u8, Ordering::SeqCst);
}

/// Indice do idioma em uso (0 = portugues, 1 = ingles, ... como em IDIOMAS).
pub fn atual() -> usize {
    ATUAL.load(Ordering::Relaxed) as usize
}

/// Idioma em uso (ja resolvido).
pub fn idioma_atual() -> Idioma {
    IDIOMAS[atual().min(IDIOMAS.len() - 1)].0
}

fn mapa_tabela() -> &'static HashMap<&'static str, (&'static str, &'static str)> {
    static MAPA: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    MAPA.get_or_init(|| TABELA.iter().map(|&(pt, en, es)| (pt, (en, es))).collect())
}

fn mapa_arquivo(n: usize) -> &'static HashMap<&'static str, &'static str> {
    static MAPAS: OnceLock<Vec<HashMap<&'static str, &'static str>>> = OnceLock::new();
    let linhas = |texto: &'static str| {
        texto
            .lines()
            .map(|l| l.trim_end_matches('\r'))
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
            .filter_map(|(n, t)| Some((n.trim().parse::<u32>().ok()?, t)))
    };
    let mapas = MAPAS.get_or_init(|| {
        let chaves: HashMap<u32, &'static str> = linhas(CHAVES).collect();
        ARQUIVOS
            .iter()
            .map(|texto| linhas(texto).filter(|(_, t)| !t.trim().is_empty()).filter_map(|(n, t)| Some((*chaves.get(&n)?, t))).collect())
            .collect()
    });
    &mapas[n]
}

/// Traduz um texto da interface (o original portugues e a chave). Sem traducao no idioma,
/// usa a inglesa; sem nenhuma, o proprio texto (nomes de apps, caminhos).
pub fn tr(s: &str) -> &str {
    let i = atual();
    if i == 0 {
        return s;
    }
    let tabela = mapa_tabela().get(s);
    match i {
        1 => tabela.map_or(s, |t| t.0),
        2 => tabela.map_or(s, |t| t.1),
        _ => match mapa_arquivo(i - 3).get(s) {
            Some(t) => t,
            None => tabela.map_or(s, |t| t.0),
        },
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

/// Data por extenso do calendario ("quinta-feira, 10 de dezembro de 2026"), na ordem e no
/// jeito de cada idioma. `semana` ja traduzida; `mes` 1..12.
pub fn data_longa(semana: &str, dia: u16, mes: u16, ano: u16) -> String {
    let nome_mes = tr(MESES_PT[(mes as usize + 11) % 12]);
    match idioma_atual() {
        Idioma::Ingles => format!("{semana}, {nome_mes} {dia}, {ano}"),
        Idioma::Espanhol => format!("{semana}, {dia} de {} de {ano}", nome_mes.to_lowercase()),
        Idioma::Alemao => format!("{semana}, {dia}. {nome_mes} {ano}"),
        Idioma::Frances => format!("{semana} {dia} {} {ano}", nome_mes.to_lowercase()),
        Idioma::Russo => format!("{semana}, {dia} {} {ano}", MESES_RU_GENITIVO[(mes as usize + 11) % 12]),
        Idioma::Japones | Idioma::ChinesSimplificado | Idioma::ChinesTradicional => format!("{ano}年{mes}月{dia}日 {semana}"),
        Idioma::Coreano => format!("{ano}년 {mes}월 {dia}일 {semana}"),
        // Tailandes: ano budista (+543).
        Idioma::Tailandes => format!("{semana}ที่ {dia} {nome_mes} {}", ano as u32 + 543),
        _ => format!("{semana}, {dia} de {} de {ano}", nome_mes.to_lowercase()),
    }
}

/// Data curta do relogio da barra ("10 de dezembro"), com dois espacos antes da hora.
pub fn data_curta(dia: u16, mes: u16) -> String {
    let nome_mes = tr(MESES_PT[(mes as usize + 11) % 12]);
    match idioma_atual() {
        Idioma::Ingles => format!("{nome_mes} {dia}  "),
        Idioma::Alemao => format!("{dia}. {nome_mes}  "),
        Idioma::Frances => format!("{dia} {}  ", nome_mes.to_lowercase()),
        Idioma::Russo => format!("{dia} {}  ", MESES_RU_GENITIVO[(mes as usize + 11) % 12]),
        Idioma::Japones | Idioma::ChinesSimplificado | Idioma::ChinesTradicional => format!("{mes}月{dia}日  "),
        Idioma::Coreano => format!("{mes}월 {dia}일  "),
        Idioma::Tailandes => format!("{dia} {nome_mes}  "),
        _ => format!("{dia} de {}  ", nome_mes.to_lowercase()),
    }
}

/// Cabecalho do calendario ("Dezembro 2026"; "2026年12月" em chines e japones).
pub fn mes_ano(mes: u32, ano: i32) -> String {
    match idioma_atual() {
        Idioma::Japones | Idioma::ChinesSimplificado | Idioma::ChinesTradicional => format!("{ano}年{mes}月"),
        Idioma::Coreano => format!("{ano}년 {mes}월"),
        Idioma::Tailandes => format!("{} {}", tr(MESES_PT[(mes as usize + 11) % 12]), ano + 543),
        _ => format!("{} {ano}", tr(MESES_PT[(mes as usize + 11) % 12])),
    }
}

const MESES_PT: [&str; 12] = ["Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro"];
const MESES_RU_GENITIVO: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];

/// Iniciais dos dias no cabecalho do calendario (domingo primeiro).
pub fn iniciais_semana() -> [&'static str; 7] {
    match idioma_atual() {
        Idioma::Ingles => ["S", "M", "T", "W", "T", "F", "S"],
        Idioma::Espanhol => ["D", "L", "M", "X", "J", "V", "S"],
        Idioma::Alemao => ["S", "M", "D", "M", "D", "F", "S"],
        Idioma::Frances => ["D", "L", "M", "M", "J", "V", "S"],
        Idioma::Russo => ["В", "П", "В", "С", "Ч", "П", "С"],
        Idioma::Japones => ["日", "月", "火", "水", "木", "金", "土"],
        Idioma::Coreano => ["일", "월", "화", "수", "목", "금", "토"],
        Idioma::ChinesSimplificado | Idioma::ChinesTradicional => ["日", "一", "二", "三", "四", "五", "六"],
        Idioma::Tailandes => ["อา", "จ", "อ", "พ", "พฤ", "ศ", "ส"],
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
    ("Tempo com o mouse na borda de cima até a barra descer", "Mouse on the top edge until the bar slides down", "Ratón en el borde superior hasta que baja la barra"),
    ("Tempo com o mouse fora até a barra subir", "Mouse away until the bar slides up", "Tiempo con el ratón fuera hasta que la barra sube"),
    ("Tempo com o mouse na borda até a dock aparecer", "Mouse on the edge until the dock shows", "Tiempo con el ratón en el borde hasta que aparece el dock"),
    ("Tempo com o mouse fora até a dock sumir", "Mouse away until the dock hides", "Tiempo con el ratón fuera hasta que el dock se oculta"),
    ("Arraste pela alça para mudar a ordem na barra (de cima para baixo = da esquerda para a direita).", "Drag by the handle to reorder them in the bar (top to bottom = left to right).", "Arrastra por el asa para cambiar el orden en la barra (de arriba abajo = de izquierda a derecha)."),
    ("Participar das versões de teste (RC)", "Join test releases (RC)", "Participar en las versiones de prueba (RC)"),
    ("Recebe as versões candidatas antes de todo mundo. Podem ter bugs; desligar volta para a próxima versão estável", "Get release candidates before everyone else. They may have bugs; turning this off moves you to the next stable release", "Recibe las versiones candidatas antes que nadie. Pueden tener errores; al desactivarlo vuelves a la próxima versión estable"),
    ("versão de teste", "test release", "versión de prueba"),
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
    ("Explorador de arquivos", "File explorer", "Explorador de archivos"),
    (
        "Esconde o cursor parado depois de alguns segundos e o traz de volta no primeiro movimento. Vem desligado; ligue em Mouse Hider e escolha um atalho para esconder na hora.",
        "Hides the idle cursor after a few seconds and brings it back on the first movement. It ships off; turn it on in Mouse Hider and pick a shortcut to hide it instantly.",
        "Oculta el cursor quieto tras unos segundos y lo trae de vuelta con el primer movimiento. Viene desactivado; actívalo en Mouse Hider y elige un atajo para ocultarlo al instante.",
    ),
    ("Tudo seguro", "All safe", "Todo seguro"),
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
    // ---- pagina Arke, tutorial e listas arrastaveis
    ("Arraste arquivos do Explorer direto para a dock para fixar. Separadores: clique direito na própria dock. Aqui você reordena e remove.", "Drag files from File Explorer onto the dock to pin them. Separators: right-click the dock itself. Here you reorder and remove.", "Arrastra archivos desde el Explorador al dock para fijarlos. Separadores: clic derecho en el propio dock. Aquí reordenas y quitas."),
    ("Arraste pela alça para mudar a ordem na dock.", "Drag by the handle to reorder the dock.", "Arrastra por el asa para cambiar el orden en el dock."),
    ("Uma barra de menus no topo e uma dock embaixo, em vidro Liquid Glass, no lugar da barra de tarefas do Windows. Em um minuto você conhece o principal — ou pule e explore sozinho.", "A menu bar on top and a dock at the bottom, in Liquid Glass, replacing the Windows taskbar. In a minute you'll know the essentials — or skip and explore on your own.", "Una barra de menús arriba y un dock abajo, en Liquid Glass, en lugar de la barra de tareas de Windows. En un minuto conoces lo principal, o sáltalo y explora por tu cuenta."),
    ("O Z abre o menu do sistema; ao lado ficam o app em foco e os menus dele. Com um menu aberto, passar o mouse por outro item troca de menu, e parar o mouse no relógio mostra o calendário.", "The Z opens the system menu; next to it are the focused app and its menus. With a menu open, hovering another item switches menus, and resting on the clock shows the calendar.", "La Z abre el menú del sistema; al lado están la app activa y sus menús. Con un menú abierto, pasar el ratón por otro elemento cambia de menú, y detenerlo sobre el reloj muestra el calendario."),
    ("Clique para abrir ou alternar apps. Arraste para reordenar, arraste para fora para desafixar e solte arquivos nela para fixar. Parar o mouse num app aberto mostra as miniaturas das janelas.", "Click to open or switch apps. Drag to reorder, drag out to unpin and drop files on it to pin. Resting on an open app shows its window thumbnails.", "Haz clic para abrir o cambiar de app. Arrastra para reordenar, arrastra fuera para desfijar y suelta archivos para fijarlos. Detener el ratón en una app abierta muestra las miniaturas de sus ventanas."),
    ("Rede, monitores e brilho, energia, som (role a roda do mouse para o volume), bandeja e a Central de Controle. Em Barra de Menus você escolhe quais aparecem e, arrastando, a ordem.", "Network, displays and brightness, power, sound (scroll the wheel for volume), tray and Control Center. In Menu Bar you pick which ones show and, by dragging, their order.", "Red, pantallas y brillo, energía, sonido (gira la rueda para el volumen), bandeja y Centro de control. En Barra de menús eliges cuáles aparecen y, arrastrando, su orden."),
    ("Quer um explorador de arquivos mais moderno? Na página Arke indicamos o Arke: um projeto independente, de código aberto, rápido e bonito, que combina com a barra e a dock.", "Want a more modern file explorer? On the Arke page we recommend Arke: an independent, open-source, fast and good-looking project that matches the bar and the dock.", "¿Quieres un explorador de archivos más moderno? En la página Arke recomendamos Arke: un proyecto independiente, de código abierto, rápido y bonito, que combina con la barra y el dock."),
    ("Esconde o cursor parado depois de alguns segundos e o traz de volta no primeiro movimento. Vem desligado; ligue em Mouse Hider e escolha um atalho para esconder na hora.", "Hides the idle cursor after a few seconds and brings it back on the first move. It starts off; turn it on in Mouse Hider and pick a shortcut to hide it instantly.", "Oculta el cursor quieto tras unos segundos y lo devuelve al primer movimiento. Viene desactivado; actívalo en Mouse Hider y elige un atajo para ocultarlo al instante."),
    ("Para voltar à barra do Windows: clique no Z → Sair do Taskbar Z. Suas personalizações têm backup automático e dá para exportar em Geral, onde este tutorial também fica.", "To go back to the Windows taskbar: click the Z → Quit Taskbar Z. Your settings are backed up automatically and can be exported in General, where this tutorial also lives.", "Para volver a la barra de Windows: clic en la Z → Salir de Taskbar Z. Tu configuración tiene copia automática y se puede exportar en General, donde también está este tutorial."),
    ("Um explorador de arquivos para Windows que nunca trava.", "A file explorer for Windows that never freezes.", "Un explorador de archivos para Windows que nunca se congela."),
    ("Projeto independente de Koimsurai · código aberto (AGPL-3.0) · grátis, sem anúncios nem telemetria", "Independent project by Koimsurai · open source (AGPL-3.0) · free, no ads or telemetry", "Proyecto independiente de Koimsurai · código abierto (AGPL-3.0) · gratis, sin anuncios ni telemetría"),
    ("Ver no GitHub", "View on GitHub", "Ver en GitHub"),
    ("Por que o Arke", "Why Arke", "Por qué Arke"),
    ("Nunca trava", "Never freezes", "Nunca se congela"),
    ("Listar, ordenar, miniaturas, buscas e cópias rodam por trás. Uma pasta com 100 mil arquivos ou uma rede fora do ar não congela a janela.", "Listing, sorting, thumbnails, searches and copies run in the background. A folder with 100,000 files or an offline network share doesn't freeze the window.", "Listar, ordenar, miniaturas, búsquedas y copias van en segundo plano. Una carpeta con 100 000 archivos o una red caída no congelan la ventana."),
    ("Acha qualquer arquivo na hora", "Finds any file instantly", "Encuentra cualquier archivo al instante"),
    ("Mantém um índice dos nomes de todos os discos e mostra os resultados enquanto você digita.", "Keeps an index of file names on all drives and shows results as you type.", "Mantiene un índice de los nombres en todos los discos y muestra resultados mientras escribes."),
    ("Muitas pastas ao mesmo tempo", "Many folders at once", "Muchas carpetas a la vez"),
    ("Abas numa barra lateral, áreas de trabalho e tela dividida em dois painéis.", "Tabs in a sidebar, workspaces and a split view with two panes.", "Pestañas en una barra lateral, espacios de trabajo y vista dividida en dos paneles."),
    ("Espiar com a barra de espaço", "Peek with the space bar", "Vista previa con la barra espaciadora"),
    ("Imagens, PDF, Office, vídeos, áudio, código e arquivos compactados, sem abrir outro programa.", "Images, PDF, Office, video, audio, code and archives, without opening another program.", "Imágenes, PDF, Office, vídeo, audio, código y archivos comprimidos, sin abrir otro programa."),
    ("Seguro com o seu Windows", "Safe with your Windows", "Seguro con tu Windows"),
    ("Não muda nada no sistema sem você pedir; extensões de outros programas rodam em outro processo.", "Changes nothing in the system unless you ask; other programs' shell extensions run in a separate process.", "No cambia nada del sistema sin que lo pidas; las extensiones de otros programas se ejecutan en otro proceso."),
    ("Em números", "In numbers", "En números"),
    ("0,7 s", "0.7 s", "0,7 s"),
    ("0,2 s", "0.2 s", "0,2 s"),
    ("para abrir uma pasta com 100 mil arquivos", "to open a folder with 100,000 files", "para abrir una carpeta con 100 000 archivos"),
    ("para mandar 20 mil arquivos à Lixeira (Explorador: 47 s)", "to send 20,000 files to the Recycle Bin (File Explorer: 47 s)", "para enviar 20 000 archivos a la Papelera (Explorador: 47 s)"),
    ("para indexar um disco com 4 milhões de arquivos", "to index a disk with 4 million files", "para indexar un disco con 4 millones de archivos"),
    ("Medições publicadas pelo próprio projeto Arke.", "Measurements published by the Arke project itself.", "Mediciones publicadas por el propio proyecto Arke."),
    ("Com o Taskbar Z", "With Taskbar Z", "Con Taskbar Z"),
    ("O Taskbar Z cuida da barra de menus e da dock; o Arke cuida das pastas. Nas configurações do Arke dá para fazer as pastas abrirem nele no lugar do Explorador de Arquivos. O Arke não é feito pela equipe do Taskbar Z.", "Taskbar Z handles the menu bar and the dock; Arke handles your folders. In Arke's settings you can make folders open in it instead of File Explorer. Arke is not made by the Taskbar Z team.", "Taskbar Z se encarga de la barra de menús y el dock; Arke, de las carpetas. En la configuración de Arke puedes hacer que las carpetas se abran en él en lugar del Explorador de archivos. Arke no lo hace el equipo de Taskbar Z."),
    // ---- dock: animacao ao abrir; barra: Wi-Fi e Bluetooth
    ("Animação ao abrir", "Launch animation", "Animación al abrir"),
    ("Como o ícone reage quando o app abre", "How the icon reacts when the app opens", "Cómo reacciona el icono al abrir la app"),
    ("Quicar", "Bounce", "Rebotar"),
    ("Pulsar", "Pulse", "Pulsar"),
    ("Balançar", "Shake", "Sacudir"),
    ("Piscar", "Blink", "Parpadear"),
    ("Subir", "Rise", "Subir"),
    ("Nenhuma", "None", "Ninguna"),
    ("Animação das janelas", "Window animations", "Animación de ventanas"),
    ("Abrir, minimizar, restaurar, maximizar e fechar como no macOS. Gênio e Escala mudam o minimizar.", "Open, minimize, restore, maximize and close like macOS. Genie and Scale change how windows minimize.", "Abrir, minimizar, restaurar, maximizar y cerrar como en macOS. Genio y Escala cambian cómo se minimiza."),
    ("Gênio", "Genie", "Genio"),
    ("Escala", "Scale", "Escala"),
    ("Minimizar, restaurar e abrir apps pela dock como no macOS, com a imagem real da janela. Gênio e Escala mudam o efeito.", "Minimize, restore and open apps from the dock like macOS, with the window's real image. Genie and Scale change the effect.", "Minimizar, restaurar y abrir apps desde el dock como en macOS, con la imagen real de la ventana. Genio y Escala cambian el efecto."),
    ("Minimizar e restaurar pela dock como no macOS, com a imagem real da janela; fechar esmaece. Gênio e Escala mudam o minimizar.", "Minimize and restore from the dock like macOS, with the window's real image; closing fades out. Genie and Scale change how windows minimize.", "Minimizar y restaurar desde el dock como en macOS, con la imagen real de la ventana; cerrar se desvanece. Genio y Escala cambian cómo se minimiza."),
    // ---- pagina Argus
    ("Quer um gerenciador de tarefas melhor? Na página Argus indicamos o Argus: um projeto independente, de código aberto, rápido e com histórico de uso, que combina com a barra e a dock.", "Want a better Task Manager? On the Argus page we recommend Argus: an independent, open-source project that's fast, keeps a usage history and fits right in with the bar and the dock.", "¿Quieres un mejor administrador de tareas? En la página Argus recomendamos Argus: un proyecto independiente, de código abierto, rápido y con historial de uso, que combina con la barra y el dock."),
    ("Um gerenciador de tarefas moderno e rápido para Windows.", "A fast, modern task manager for Windows.", "Un administrador de tareas moderno y rápido para Windows."),
    ("Projeto independente de Ray-lea · código aberto (AGPL-3.0) · grátis, sem telemetria", "Independent project by Ray-lea · open source (AGPL-3.0) · free, no telemetry", "Proyecto independiente de Ray-lea · código abierto (AGPL-3.0) · gratis, sin telemetría"),
    ("Baixar o Argus", "Get Argus", "Descargar Argus"),
    ("Por que o Argus", "Why Argus", "Por qué Argus"),
    ("Rápido de verdade", "Really fast", "Rápido de verdad"),
    ("Abre em menos de um segundo; trocar de página e ordenar leva até 52 ms.", "Opens in under a second; switching pages and sorting takes at most 52 ms.", "Abre en menos de un segundo; cambiar de página y ordenar tarda como mucho 52 ms."),
    ("Volta no tempo", "Look back in time", "Vuelve atrás en el tiempo"),
    ("Guarda 30 dias de histórico: clique num momento da curva e veja o que pesava.", "Keeps 30 days of history: click a moment on the chart to see what was heavy.", "Guarda 30 días de historial: haz clic en un momento de la curva y mira qué pesaba."),
    ("Quem está usando o arquivo", "Who's using that file", "Quién está usando el archivo"),
    ("Arraste um arquivo ou pasta para a janela e veja qual processo está segurando.", "Drag a file or folder onto the window to see which process is holding it.", "Arrastra un archivo o carpeta a la ventana y mira qué proceso lo está usando."),
    ("Portas e conexões", "Ports and connections", "Puertos y conexiones"),
    ("Ache o programa que usa uma porta e derrube a conexão ali mesmo.", "Find the program using a port and drop the connection right there.", "Encuentra el programa que usa un puerto y corta la conexión ahí mismo."),
    ("Temperatura e saúde do disco", "Temperature and disk health", "Temperatura y salud del disco"),
    ("Temperatura e consumo da CPU, saúde e atributos SMART dos discos.", "CPU temperature and power, disk health and SMART attributes.", "Temperatura y consumo de la CPU, salud y atributos SMART de los discos."),
    ("para abrir (Gerenciador de Tarefas: 3 s)", "to open (Task Manager: 3 s)", "para abrir (Administrador de tareas: 3 s)"),
    ("para trocar de página e ordenar", "to switch pages and sort", "para cambiar de página y ordenar"),
    ("30 dias", "30 days", "30 días"),
    ("de histórico para revisar", "of history to look back on", "de historial para revisar"),
    ("Medições publicadas pelo próprio projeto Argus.", "Measurements published by the Argus project itself.", "Mediciones publicadas por el propio proyecto Argus."),
    ("O Argus pode tomar o lugar do Gerenciador de Tarefas e abrir com Ctrl+Shift+Esc; aí o item Gerenciador de Tarefas do menu Z também abre ele. O Argus não é feito pela equipe do Taskbar Z.", "Argus can replace Task Manager and open with Ctrl+Shift+Esc; then the Task Manager item in the Z menu opens it too. Argus is not made by the Taskbar Z team.", "Argus puede reemplazar al Administrador de tareas y abrirse con Ctrl+Shift+Esc; entonces el elemento Administrador de tareas del menú Z también lo abre. Argus no lo hace el equipo de Taskbar Z."),
    ("Redes Wi-Fi", "Wi-Fi Networks", "Redes Wi-Fi"),
    ("Procurando redes…", "Searching for networks…", "Buscando redes…"),
    ("Nenhuma rede encontrada", "No networks found", "No se encontraron redes"),
    ("Conectada", "Connected", "Conectada"),
    ("Protegida", "Secured", "Protegida"),
    ("Aberta", "Open", "Abierta"),
    ("Outras Redes…", "Other Networks…", "Otras redes…"),
    ("Procurando dispositivos…", "Searching for devices…", "Buscando dispositivos…"),
    ("Nenhum dispositivo encontrado", "No devices found", "No se encontraron dispositivos"),
    ("Conectado", "Connected", "Conectado"),
    ("Pareado", "Paired", "Emparejado"),
    ("Disponível", "Available", "Disponible"),
    ("Barra e Dock", "Menu Bar & Dock", "Barra y Dock"),
    ("Configurações de Bluetooth…", "Bluetooth Settings…", "Configuración de Bluetooth…"),
];

#[cfg(test)]
mod testes {
    use super::*;

    fn linhas(texto: &str) -> Vec<(u32, &str)> {
        texto.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| l.split_once('\t')).map(|(n, t)| (n.parse().expect("numero invalido"), t)).collect()
    }

    /// Toda frase da TABELA tem numero em chaves.txt (frase nova: acrescente no fim de la).
    #[test]
    fn chaves_cobrem_a_tabela() {
        let chaves: Vec<&str> = linhas(CHAVES).into_iter().map(|(_, t)| t).collect();
        for (pt, _, _) in TABELA {
            assert!(chaves.contains(pt), "falta em src/i18n/chaves.txt: {pt:?}");
        }
    }

    /// Traducoes apontam para numeros que existem e mantem os mesmos `{}` do original.
    #[test]
    fn traducoes_coerentes() {
        let chaves: HashMap<u32, &str> = linhas(CHAVES).into_iter().collect();
        for (i, arq) in ARQUIVOS.iter().enumerate() {
            for (n, t) in linhas(arq) {
                let pt = chaves.get(&n).unwrap_or_else(|| panic!("idioma {}: numero {n} nao existe", i + 3));
                assert_eq!(pt.matches("{}").count(), t.matches("{}").count(), "idioma {}: {{}} diferentes na frase {n}", i + 3);
            }
        }
    }

    #[test]
    fn traduz_em_cada_idioma() {
        for (idioma, esperado) in [(Idioma::Alemao, "Allgemein"), (Idioma::Japones, "一般"), (Idioma::Tailandes, "ทั่วไป"), (Idioma::Ingles, "General")] {
            definir(idioma);
            assert_eq!(tr("Geral"), esperado);
        }
        definir(Idioma::Portugues);
    }
}
