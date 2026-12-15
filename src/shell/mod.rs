//! O shell: uma janela principal escondida (timers, mensagens do sistema), e por monitor uma
//! barra de menus e uma dock. Uma thread so (a da interface); o estado mora num thread_local
//! e as acoes que podem abrir loops modais (MessageBox, menu nativo) rodam fora do emprestimo.

pub mod barra;
pub mod dock;
pub mod efeitos;
pub mod gpu;
pub mod fundo;
pub mod menus;
pub mod popup;
pub mod previa;
pub mod superficie;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::time::{Instant, SystemTime};

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::core::GUID;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DragFinish, DragQueryFileW, DragQueryPoint, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::config::{self, Comportamento, Config, Lado, Monitores, Tema, log};
use crate::gfx::Estilo;
use crate::mouse_hider;
use crate::win::{self, Monitor, appbar, assinc, audio, icones, janelas, sistema};
use barra::{Barra, Parte};
use dock::{Arrasto, Dock, ItemDock, Tipo};
use popup::{Alvo, Dono, Item, Popup, SliderId};

pub const CLASSE_PRINCIPAL: &str = "TaskbarZ.Principal";
pub const MSG_RECARREGAR: &str = "TaskbarZ.Recarregar";
pub const MSG_PREFERENCIAS: &str = "TaskbarZ.AbrirPreferencias";
/// Preferencias mexendo em algo da dock (wParam 1) ou da barra (2): mostra por uns segundos.
pub const MSG_PREVIA: &str = "TaskbarZ.Previa";

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_ACORDAR: u32 = WM_APP + 1;
const WM_FOCO: u32 = WM_APP + 2;
const T_SEGUNDO: usize = 1;
const T_RECONSTRUIR: usize = 3;
const HOTKEY_MOUSE: i32 = 1;

/// O cubic-bezier(.175,.885,.32,2.2) do CSS: sai rapido, passa do alvo e acomoda.
pub fn mola(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 2.2;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub fn suavizar(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Nada,
    Abrir(String),
    AbrirAdmin(String),
    MostrarNaPasta(String),
    Preferencias,
    Reiniciar,
    Desligar,
    Dormir,
    Bloquear,
    SairConta,
    EsvaziarLixeira,
    BarraWindows(bool),
    MostrarDesktop,
    ReiniciarShell,
    Sair,
    Teclas(isize, Vec<u16>),
    Minimizar(isize),
    Maximizar(isize),
    Fechar(isize),
    Topo(isize),
    Ativar(isize),
    FecharApp(String),
    MenuNativo(isize, isize, i32, i32),
    Saida(String),
    Mudo,
    Microfone,
    Plano(u32, u16, u16, [u8; 8]),
    Projecao(u32),
    ModoEscuro,
    Layout(isize),
    Emoji,
    Wifi,
    /// Desliga/religa os adaptadores de rede conectados.
    Rede,
    Bluetooth,
    /// Conecta numa rede Wi-Fi pelo perfil salvo.
    ConectarWifi(String),
    Midia(u8),
    MouseHider,
    Fixar(String),
    Desafixar(String),
    TravarIcones,
    Iniciar,
    Busca,
    Notificacoes,
    /// Navega o calendario: -1/+1 mes, 0 = volta para hoje.
    Calendario(i32),
    /// Pede para fechar todas as janelas (ate as escondidas) dos processos com este nome de exe.
    EncerrarProcesso(String),
    /// Finaliza na marra (como o Gerenciador de Tarefas).
    ForcarEncerramento(String),
    /// Separador na posicao dada de cfg.fixados.
    AdicionarSeparador(usize),
    RemoverFixado(usize),
    /// Clique num icone da bandeja (hwnd, uID, botao direito), como a barra do Windows faz.
    Bandeja(isize, u32, bool),
}

/// O que a barra precisa saber para desenhar.
#[derive(Clone, Debug, Default)]
pub struct Dados {
    pub app_nome: String,
    pub menus: Vec<String>,
    pub relogio: String,
    pub rede: sistema::Rede,
    pub volume: (f32, bool),
    pub teclado: String,
    /// Quantos layouts de teclado o sistema tem (o item so aparece com 2 ou mais).
    pub teclados: usize,
    pub bateria: (bool, bool, u8),
    pub mouse_hider: bool,
    /// Radio Bluetooth: None = sem adaptador.
    pub bluetooth: Option<bool>,
}

pub struct App {
    pub cfg: Config,
    cfg_mod: Option<SystemTime>,
    pub principal: isize,
    pub barras: Vec<Barra>,
    pub docks: Vec<Dock>,
    pub popup: Option<Popup>,
    pub janelas: Vec<janelas::Janela>,
    /// Ultima janela de app em foco (fora as nossas): alvo dos menus.
    pub alvo: isize,
    pub alvo_exe: String,
    pub menu_nativo: Option<Vec<(String, isize)>>,
    pub dados: Dados,
    pub estilo: Estilo,
    icones: RefCell<CacheIcones>,
    nomes: HashMap<String, String>,
    fechado_em: (Instant, String),
    /// Quando o popup atual abriu (passar o mouse troca o menu; o clique logo depois nao fecha).
    aberto_em: Instant,
    ultimo_quadro: Instant,
    /// Medicao de fps durante animacoes: (quadros, inicio, tempo de desenho acumulado).
    medidor: (u32, Instant, f32),
    pub previa: Option<previa::Previa>,
    /// Item da dock com o mouse parado em cima (dock, item, desde) e quando o mouse saiu da previa.
    previa_pend: Option<(usize, usize, Instant)>,
    previa_saida: Option<Instant>,
    /// Mes mostrado no calendario (ano, mes).
    cal: (i32, u32),
    /// Calendario aberto so por passar o mouse no relogio (sem foco; fecha ao sair).
    cal_hover: bool,
    /// Mouse parado no relogio desde (barra, quando) e quando saiu do calendario de hover.
    cal_pend: Option<(usize, Instant)>,
    cal_saida: Option<Instant>,
    msg_appbar: u32,
    msg_recarregar: u32,
    msg_preferencias: u32,
    msg_previa: u32,
    /// Ate quando a dock / a barra ficam a mostra (prévia das Preferencias), mesmo em auto-ocultar.
    previa_dock_ate: Option<Instant>,
    previa_barra_ate: Option<Instant>,
    /// Icones de status que ja estavam na barra (os novos entram com animacao).
    status_vistos: Option<HashSet<String>>,
    tique: u64,
    tela_cheia: HashSet<isize>,
    lixeira_cheia: bool,
    /// Animacoes de janela (abrir, minimizar, restaurar, maximizar, fechar).
    efeitos: efeitos::Efeitos,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static FILA: RefCell<VecDeque<Cmd>> = const { RefCell::new(VecDeque::new()) };
}

pub static VEIO_DO_SERVICO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn com_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

pub fn enfileirar(c: Cmd) {
    FILA.with(|f| f.borrow_mut().push_back(c));
}

fn lo(l: LPARAM) -> i32 {
    (l & 0xFFFF) as i16 as i32
}
fn hi(l: LPARAM) -> i32 {
    ((l >> 16) & 0xFFFF) as i16 as i32
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(Some(r)) = com_app(|a| a.mensagem(hwnd as isize, msg, w, l)) {
        return r;
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

unsafe extern "system" fn evento_foco(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    if let Some(p) = com_app(|a| a.principal) {
        unsafe { PostMessageW(p as HWND, WM_FOCO, 0, 0) };
    }
}

/// Barra do Windows reaparecendo: some antes do proximo quadro (sem o piscar sem tema).
unsafe extern "system" fn evento_mostrar(_: HWINEVENTHOOK, _: u32, hwnd: HWND, obj: i32, filho: i32, _: u32, _: u32) {
    if obj == OBJID_WINDOW && filho == 0 && !hwnd.is_null() {
        appbar::barra_windows_apareceu(hwnd);
    }
}

pub fn sessao() -> u32 {
    let mut s = 0u32;
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut s) };
    s
}

pub fn arquivo_saida_intencional() -> std::path::PathBuf {
    config::pasta_comum().join(format!("quit-{}.flag", sessao()))
}

/// Ponto de entrada do shell. Devolve o codigo de saida.
pub fn rodar() -> i32 {
    win::dpi_por_monitor();
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }

    // Instancia unica. O nome Global deixa o servico enxergar que o shell esta vivo nesta sessao.
    let nome = win::wide(format!("Global\\TaskbarZ.Shell.{}", sessao()));
    let mut mutex = unsafe { CreateMutexW(null(), 1, nome.as_ptr()) };
    // Acesso negado = ja existe, criado por um shell com outros direitos (o do servico,
    // elevado): e outro shell rodando, nao motivo para abrir um segundo com mutex Local.
    if mutex.is_null() && unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
        return 0;
    }
    if mutex.is_null() {
        mutex = unsafe { CreateMutexW(null(), 1, win::wide("Local\\TaskbarZ.Shell").as_ptr()) };
    }
    if mutex.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // Ja rodando: abrir o exe de novo = abrir as preferencias.
        let alvo = unsafe { FindWindowW(win::wide(CLASSE_PRINCIPAL).as_ptr(), null()) };
        if !alvo.is_null() {
            let m = unsafe { RegisterWindowMessageW(win::wide(MSG_PREFERENCIAS).as_ptr()) };
            unsafe { PostMessageW(alvo, m, 0, 0) };
        }
        return 0;
    }
    // O Explorer acabou de ser reiniciado por nos (barra vazia ao sair) e rodou as entradas de
    // inicializacao: o usuario tinha saido, entao nao abre de novo.
    let marca = appbar::marca_reinicio_explorer();
    if let Ok(m) = std::fs::metadata(&marca) {
        let _ = std::fs::remove_file(&marca);
        if !VEIO_DO_SERVICO.load(std::sync::atomic::Ordering::SeqCst) && m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() < 30) {
            log("aberto pelo Explorer reiniciado logo depois de sair: nao abre");
            return 0;
        }
    }
    let _ = std::fs::remove_file(arquivo_saida_intencional());
    // Diz ao servico qual exe reabrir nesta sessao: a copia instalada, mesmo que o servico
    // tenha sido instalado de outra pasta (build de desenvolvimento, versao antiga).
    if crate::atualizacao::instalado()
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = std::fs::create_dir_all(config::pasta_comum());
        let _ = std::fs::write(config::pasta_comum().join(format!("shell-{}.txt", sessao())), exe.to_string_lossy().as_bytes());
    }

    // Todo caminho de saida devolve a barra do Windows e o cursor.
    let anterior = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log(&format!("crash: {info}"));
        efeitos::devolver_todas();
        appbar::restaurar_barra_windows();
        mouse_hider::cursor::restaurar();
        anterior(info);
    }));

    superficie::registrar_classe(Some(wndproc));
    let classe = win::wide(CLASSE_PRINCIPAL);
    let principal = unsafe {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: classe.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
        CreateWindowExW(WS_EX_TOOLWINDOW, classe.as_ptr(), win::wide("Taskbar Z").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), GetModuleHandleW(null()), null())
    };

    let cfg = Config::carregar();
    // Primeira abertura (tutorial ainda nao visto) ou "Iniciar minimizado" desligado: abre as
    // Preferencias junto. Um reinicio pelo proprio Taskbar Z nao conta.
    let abrir_prefs = (!cfg.tutorial_visto || !cfg.iniciar_minimizado) && !std::env::args().any(|a| a == "--reiniciar");
    let reg = |s: &str| unsafe { RegisterWindowMessageW(win::wide(s).as_ptr()) };
    let mut app = App {
        estilo: estilo(&cfg),
        cfg,
        cfg_mod: config::modificado(),
        principal: principal as isize,
        barras: Vec::new(),
        docks: Vec::new(),
        popup: None,
        janelas: Vec::new(),
        alvo: 0,
        alvo_exe: String::new(),
        menu_nativo: None,
        dados: Dados::default(),
        icones: RefCell::new(CacheIcones::default()),
        nomes: HashMap::new(),
        fechado_em: (Instant::now(), String::new()),
        aberto_em: Instant::now(),
        ultimo_quadro: Instant::now(),
        medidor: (0, Instant::now(), 0.0),
        cal: (0, 0),
        cal_hover: false,
        cal_pend: None,
        cal_saida: None,
        previa: None,
        previa_pend: None,
        previa_saida: None,
        msg_appbar: reg("TaskbarZ.AppBar"),
        msg_recarregar: reg(MSG_RECARREGAR),
        msg_preferencias: reg(MSG_PREFERENCIAS),
        msg_previa: reg(MSG_PREVIA),
        previa_dock_ate: None,
        previa_barra_ate: None,
        status_vistos: None,
        tique: 0,
        tela_cheia: HashSet::new(),
        lixeira_cheia: sistema::lixeira_cheia(),
        efeitos: efeitos::Efeitos::novo(),
    };
    // O Settings (processo comum) manda mensagens mesmo se o shell estiver elevado.
    unsafe {
        for m in [app.msg_recarregar, app.msg_preferencias, app.msg_previa] {
            ChangeWindowMessageFilterEx(principal, m, MSGFLT_ALLOW, null_mut());
        }
    }
    app.aplicar_config_global();
    app.atualizar_foco();
    app.atualizar_janelas();
    app.atualizar_dados(true);
    app.construir();
    APP.with(|a| *a.borrow_mut() = Some(app));

    win::bandeja::iniciar();
    let p = principal as isize;
    assinc::iniciar(move || unsafe {
        PostMessageW(p as HWND, WM_ACORDAR, 0, 0);
    });
    unsafe {
        SetTimer(principal, T_SEGUNDO, 500, None);
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(evento_foco), 0, 0, WINEVENT_OUTOFCONTEXT);
        SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, null_mut(), Some(evento_foco), 0, 0, WINEVENT_OUTOFCONTEXT);
        SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, null_mut(), Some(evento_mostrar), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
    }
    log(&format!("shell iniciado {}", env!("CARGO_PKG_VERSION")));
    if abrir_prefs {
        abrir_preferencias();
    }

    // Laco no ritmo do monitor: animando, um quadro por composicao do DWM (DwmFlush espera o
    // vblank: 60, 144, 240 Hz, o que o monitor tiver). Parado, dorme ate chegar mensagem; com
    // auto-ocultar acorda a cada 40 ms para sentir o mouse na borda (sem ele, nada precisa
    // de sondagem: o relogio e o resto vem pelo timer de 500 ms).
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    'laco: loop {
        let animando = com_app(|a| a.animando()).unwrap_or(false);
        if !animando {
            let sondar = com_app(|a| a.cfg.dock.comportamento == Comportamento::AutoOcultar || a.cfg.barra.comportamento == Comportamento::AutoOcultar).unwrap_or(true);
            unsafe { MsgWaitForMultipleObjects(0, null(), 0, if sondar { 40 } else { windows_sys::Win32::System::Threading::INFINITE }, QS_ALLINPUT) };
        }
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if msg.message == WM_QUIT {
                break 'laco;
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            processar_fila();
        }
        com_app(|a| a.quadro());
        processar_fila();
        if animando {
            unsafe { windows_sys::Win32::Graphics::Dwm::DwmFlush() };
        }
    }

    encerrar();
    0
}

fn encerrar() {
    APP.with(|a| {
        if let Some(app) = a.borrow_mut().as_mut() {
            app.desmontar();
        }
        *a.borrow_mut() = None;
    });
    let estava = appbar::restaurar_barra_windows();
    mouse_hider::cursor::restaurar();
    // Se a barra voltar vazia, so da para recriar reiniciando o Explorer, e isso tem que ser
    // depois de este processo (e o Shell_TrayWnd da bandeja) sumir: um ajudante espera.
    if estava
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = std::process::Command::new(exe).arg("--reparar-barra").arg(std::process::id().to_string()).spawn();
    }
    log("shell encerrado");
}

fn processar_fila() {
    loop {
        let Some(c) = FILA.with(|f| f.borrow_mut().pop_front()) else { break };
        if let Some(c) = executar_fora(c) {
            com_app(|a| a.executar(c));
        }
    }
}

/// Acoes que nao precisam do estado (e algumas abrem loops modais): rodam sem emprestimo.
fn executar_fora(c: Cmd) -> Option<Cmd> {
    match c {
        Cmd::Nada => {}
        Cmd::Abrir(a) => {
            win::abrir(&a);
        }
        Cmd::AbrirAdmin(a) => {
            win::abrir_admin(&a, "");
        }
        Cmd::MostrarNaPasta(a) => win::mostrar_na_pasta(&a),
        Cmd::Reiniciar => sistema::reiniciar(),
        Cmd::Desligar => sistema::desligar(),
        Cmd::Dormir => sistema::dormir(),
        Cmd::Bloquear => sistema::bloquear(),
        Cmd::SairConta => sistema::sair_da_conta(),
        Cmd::EsvaziarLixeira => sistema::esvaziar_lixeira(),
        Cmd::MostrarDesktop => sistema::mostrar_desktop(),
        Cmd::Teclas(alvo, vks) => {
            if alvo != 0 {
                janelas::ativar(alvo);
            }
            win::teclas(&vks);
        }
        Cmd::Minimizar(h) => janelas::minimizar(h),
        Cmd::Maximizar(h) => janelas::maximizar(h),
        Cmd::Fechar(h) => janelas::fechar(h),
        Cmd::Topo(h) => janelas::alternar_sempre_no_topo(h),
        Cmd::Ativar(h) => janelas::ativar(h),
        Cmd::MenuNativo(alvo, sub, x, y) => {
            let dono = com_app(|a| a.barras.first().map(|b| b.sup.hwnd)).flatten().unwrap_or(0);
            janelas::abrir_menu_nativo(dono, alvo, sub, x, y);
        }
        Cmd::Emoji => sistema::painel_emoji(),
        Cmd::Bandeja(h, u, d) => win::bandeja::clicar(h, u, d),
        Cmd::EncerrarProcesso(n) => sistema::encerrar_processo(&n, false),
        Cmd::ForcarEncerramento(n) => {
            if sistema::confirmar(crate::i18n::tr("Forçar encerramento"), &crate::i18n::trf("Finalizar {} agora? Dados não salvos serão perdidos.", &[&n])) {
                sistema::encerrar_processo(&n, true);
            }
        }
        Cmd::Iniciar => sistema::menu_iniciar(),
        Cmd::Busca => sistema::busca(),
        Cmd::Notificacoes => sistema::central_notificacoes(),
        Cmd::Wifi => assinc::pedir(assinc::Pedido::AlternarWifi),
        Cmd::Rede => sistema::alternar_rede(),
        Cmd::Bluetooth => assinc::pedir(assinc::Pedido::AlternarBluetooth),
        Cmd::ConectarWifi(perfil) => assinc::pedir(assinc::Pedido::ConectarWifi(perfil)),
        Cmd::Midia(n) => assinc::pedir(match n {
            1 => assinc::Pedido::Proxima,
            2 => assinc::Pedido::Anterior,
            _ => assinc::Pedido::TocarPausar,
        }),
        Cmd::Preferencias => abrir_preferencias(),
        outro => return Some(outro),
    }
    None
}

pub fn abrir_preferencias() {
    if let Ok(exe) = std::env::current_exe() {
        win::abrir_com(&exe.to_string_lossy(), "--config");
    }
}

pub fn estilo(cfg: &Config) -> Estilo {
    let a = &cfg.aparencia;
    let escuro = match a.tema {
        Tema::Claro => false,
        Tema::Escuro => true,
        Tema::Auto => {
            let h = win::hora_local().wHour;
            !(7..18).contains(&h)
        }
        Tema::SeguirSistema => win::sistema_escuro(),
    };
    Estilo {
        escuro,
        transparencia: a.transparencia,
        borda: a.brilho_borda,
        tinta: a.tinta,
        forca_tinta: a.forca_tinta,
        destaque: a.destaque,
        desfoque: a.desfoque && a.forca_desfoque > 0.01,
        forca_desfoque: if a.desfoque { a.forca_desfoque.clamp(0.0, 1.0) } else { 0.0 },
    }
}

fn escolhido(m: &Monitor, modo: Monitores, lista: &[String]) -> bool {
    match modo {
        Monitores::Todos => true,
        Monitores::Principal => m.principal,
        Monitores::Escolhidos => lista.iter().any(|n| n.eq_ignore_ascii_case(&m.nome)),
    }
}

const DIAS: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];

impl App {
    // ------------------------------------------------------------ montagem

    fn aplicar_config_global(&mut self) {
        self.estilo = estilo(&self.cfg);
        if self.cfg.ocultar_barra_windows {
            appbar::esconder_barra_windows();
        } else if appbar::barra_windows_escondida() {
            appbar::restaurar_barra_windows();
        }
        mouse_hider::configurar(self.cfg.mouse_hider.ativo, self.cfg.mouse_hider.segundos);
        self.efeitos.configurar(if self.cfg.aparencia.animacoes { self.cfg.dock.efeito_janelas } else { config::EfeitoJanela::Nenhum });
        unsafe { UnregisterHotKey(self.principal as HWND, HOTKEY_MOUSE) };
        if self.cfg.mouse_hider.ativo
            && let Some((mods, vk)) = mouse_hider::atalho::interpretar(&self.cfg.mouse_hider.atalho)
        {
            unsafe { RegisterHotKey(self.principal as HWND, HOTKEY_MOUSE, mods, vk) };
        }
    }

    fn desmontar(&mut self) {
        self.popup = None;
        for b in self.barras.drain(..) {
            if b.appbar {
                appbar::remover(b.sup.hwnd);
            }
        }
        for d in self.docks.drain(..) {
            if d.appbar {
                appbar::remover(d.sup.hwnd);
            }
        }
    }

    pub fn construir(&mut self) {
        self.desmontar();
        let monitores = win::monitores();
        if self.cfg.barra.ativa {
            for m in monitores.iter().filter(|m| escolhido(m, self.cfg.barra.monitores, &self.cfg.barra.monitores_escolhidos)) {
                let mut b = Barra::nova(m.clone());
                b.status_vistos = self.status_vistos.clone();
                if self.cfg.barra.comportamento == Comportamento::Fixa {
                    appbar::registrar(b.sup.hwnd, self.msg_appbar);
                    appbar::posicionar(b.sup.hwnd, appbar::ABE_TOP, m.rect, b.altura(&self.cfg.barra));
                    b.appbar = true;
                }
                self.barras.push(b);
            }
        }
        if self.cfg.dock.ativa {
            for m in monitores.iter().filter(|m| escolhido(m, self.cfg.dock.monitores, &self.cfg.dock.monitores_escolhidos)) {
                let mut d = Dock::nova(m.clone(), self.cfg.dock.lado);
                if self.cfg.dock.comportamento == Comportamento::Fixa {
                    let lado = match self.cfg.dock.lado {
                        Lado::Inferior => appbar::ABE_BOTTOM,
                        Lado::Esquerda => appbar::ABE_LEFT,
                        Lado::Direita => appbar::ABE_RIGHT,
                    };
                    appbar::registrar(d.sup.hwnd, self.msg_appbar);
                    appbar::posicionar(d.sup.hwnd, lado, m.rect, d.reserva(&self.cfg.dock));
                    d.appbar = true;
                } else if self.cfg.dock.comportamento == Comportamento::AutoOcultar && !self.previa_ativa(true) {
                    d.oculta = 1.0;
                    d.quer_oculta = true;
                }
                self.docks.push(d);
            }
        }
        if self.cfg.barra.comportamento == Comportamento::AutoOcultar && !self.previa_ativa(false) {
            for b in &mut self.barras {
                b.oculta = 1.0;
                b.quer_oculta = true;
            }
        }
        self.atualizar_itens_dock();
        self.redesenhar_tudo();
    }

    fn recarregar(&mut self) {
        let novo = Config::carregar();
        self.cfg_mod = config::modificado();
        // So aparencia/tamanho mudou (slider sendo arrastado nas Preferencias): redesenha as
        // janelas que ja existem, sem recriar nada (nada pisca e a dock da previa continua la).
        let estrutura = |c: &Config| {
            (
                c.barra.ativa,
                c.barra.monitores,
                c.barra.monitores_escolhidos.clone(),
                c.barra.comportamento,
                c.dock.ativa,
                c.dock.monitores,
                c.dock.monitores_escolhidos.clone(),
                c.dock.lado,
                c.dock.comportamento,
            )
        };
        let leve = estrutura(&novo) == estrutura(&self.cfg);
        if novo.fixados != self.cfg.fixados {
            self.icones.borrow_mut().limpar();
        }
        self.cfg = novo;
        self.aplicar_config_global();
        self.atualizar_dados(true);
        if leve {
            self.reposicionar_appbars();
            self.atualizar_itens_dock();
            self.redesenhar_tudo();
        } else {
            self.construir();
        }
    }

    /// Fixa: pede de novo o espaco (altura da barra ou tamanho da dock podem ter mudado).
    fn reposicionar_appbars(&mut self) {
        for b in &self.barras {
            if b.appbar {
                appbar::posicionar(b.sup.hwnd, appbar::ABE_TOP, b.mon.rect, b.altura(&self.cfg.barra));
            }
        }
        for d in &self.docks {
            if d.appbar {
                let lado = match d.lado {
                    Lado::Inferior => appbar::ABE_BOTTOM,
                    Lado::Esquerda => appbar::ABE_LEFT,
                    Lado::Direita => appbar::ABE_RIGHT,
                };
                appbar::posicionar(d.sup.hwnd, lado, d.mon.rect, d.reserva(&self.cfg.dock));
            }
        }
    }

    /// As Preferencias pediram para mostrar a dock (true) ou a barra (false) agora?
    fn previa_ativa(&self, dock: bool) -> bool {
        let ate = if dock { self.previa_dock_ate } else { self.previa_barra_ate };
        ate.is_some_and(|t| Instant::now() < t)
    }

    pub fn salvar(&mut self) {
        self.cfg.salvar();
        self.cfg_mod = config::modificado();
    }

    // ------------------------------------------------------------ dados

    fn atualizar_foco(&mut self) {
        let fg = janelas::foco();
        if fg == 0 {
            return;
        }
        let pid = janelas::pid(fg as HWND);
        if pid == std::process::id() {
            return; // nossas janelas (popup) nao mudam o alvo
        }
        let classe = janelas::classe(fg as HWND);
        if (classe == "Shell_TrayWnd" && !win::bandeja::e_nossa(fg as HWND)) || classe.starts_with("Windows.UI.Core") || classe == "XamlExplorerHostIslandWindow" {
            return;
        }
        self.alvo = fg;
        self.alvo_exe = janelas::exe_da_janela(fg as HWND);
        let desktop = matches!(classe.as_str(), "Progman" | "WorkerW");
        self.menu_nativo = if self.cfg.barra.menus_nativos && !desktop { janelas::menu(fg).map(|(_, v)| v) } else { None };
        let nome = if desktop || self.alvo_exe.is_empty() {
            "Explorer".to_string()
        } else if let Some(a) = win::apps::aumid(janelas::pid_real(fg as HWND)) {
            let c = win::apps::caminho_app(&a);
            let exe = self.alvo_exe.clone();
            self.nomes.entry(c.clone()).or_insert_with(|| win::apps::nome_shell(&c).unwrap_or_else(|| win::nome_do_exe(&exe))).clone()
        } else {
            let exe = self.alvo_exe.clone();
            self.nomes.entry(exe.clone()).or_insert_with(|| win::nome_do_exe(&exe)).clone()
        };
        self.dados.app_nome = if nome == "Windows Explorer" { "Explorer".into() } else { nome };
        self.dados.menus = match &self.menu_nativo {
            Some(m) => m.iter().map(|(t, _)| t.clone()).collect(),
            None => ["Arquivo", "Editar", "Visualizar", "Janela", "Ajuda"].iter().map(|s| crate::i18n::tr(s).to_string()).collect(),
        };
        for b in &mut self.barras {
            b.sujo = true;
        }
        for d in &mut self.docks {
            d.sujo = true;
        }
    }

    fn atualizar_dados(&mut self, tudo: bool) {
        let t = win::hora_local();
        let b = &self.cfg.barra;
        let mut r = String::new();
        if b.relogio_dia_semana {
            r += crate::i18n::tr(DIAS[t.wDayOfWeek as usize % 7]);
            r += " ";
        }
        if b.relogio_data {
            r += &crate::i18n::data_curta(t.wDay, t.wMonth);
        }
        let (h, ampm) = if b.relogio_24h { (t.wHour, "") } else { ((t.wHour + 11) % 12 + 1, if t.wHour < 12 { " AM" } else { " PM" }) };
        r += &if b.relogio_segundos { format!("{h:02}:{:02}:{:02}{ampm}", t.wMinute, t.wSecond) } else { format!("{h:02}:{:02}{ampm}", t.wMinute) };
        let mut mudou = r != self.dados.relogio;
        self.dados.relogio = r;

        let vol = audio::volume().unwrap_or((0.0, true));
        mudou |= (vol.0 - self.dados.volume.0).abs() > 0.001 || vol.1 != self.dados.volume.1;
        self.dados.volume = vol;
        let tec = sistema::layout_atual().sigla;
        mudou |= tec != self.dados.teclado;
        self.dados.teclado = tec;
        self.dados.mouse_hider = mouse_hider::ativo();
        let bt = assinc::retrato().bluetooth;
        mudou |= bt != self.dados.bluetooth;
        self.dados.bluetooth = bt;
        if tudo || self.tique % 10 == 0 {
            self.dados.rede = sistema::rede();
            self.dados.teclados = sistema::layouts().len();
            self.dados.bateria = sistema::bateria();
            let cheia = sistema::lixeira_cheia();
            if cheia != self.lixeira_cheia {
                self.lixeira_cheia = cheia;
                self.atualizar_itens_dock();
            }
            mudou = true;
        }
        if mudou {
            for b in &mut self.barras {
                b.sujo = true;
            }
        }
    }

    fn atualizar_janelas(&mut self) {
        self.janelas = janelas::listar();
    }

    /// Monta a lista de itens de cada dock (fixados + abertos), mantendo a animacao.
    fn atualizar_itens_dock(&mut self) {
        // App empacotado fixado: o exe guardado traz a versao no caminho (WindowsApps\
        // Claude_18...\claude.exe); quando o app atualiza, a janela aberta deixava de casar
        // com o fixado e aparecia um segundo icone. Pelo AUMID, o exe guardado acompanha.
        let mut curou = false;
        for f in &mut self.cfg.fixados {
            if let Some(a) = f.caminho.strip_prefix("shell:AppsFolder\\")
                && let Some(j) = self.janelas.iter().find(|j| j.aumid.as_deref() == Some(a) && !j.exe.is_empty())
                && f.exe != j.exe
            {
                log(&format!("fixado {} agora em {}", f.nome, j.exe));
                f.exe = j.exe.clone();
                curou = true;
            }
        }
        if curou {
            self.salvar();
        }
        let cfg = &self.cfg;
        let fixados_exe: Vec<String> = cfg.fixados.iter().map(|f| f.exe.to_lowercase()).collect();
        for d in &mut self.docks {
            let mut v: Vec<ItemDock> = Vec::new();
            let novo = |tipo: Tipo, nome: String, icone: String| ItemDock { tipo, nome, icone, janelas: Vec::new(), ativo: false, escala: 1.0, pulo: 0.0 };
            if cfg.dock.mostrar_iniciar {
                v.push(novo(Tipo::Iniciar, crate::i18n::tr("Iniciar").into(), String::new()));
            }
            let das_janelas = |exe: &str| -> Vec<isize> {
                self.janelas
                    .iter()
                    .filter(|j| j.exe == exe && (!cfg.dock.apenas_janelas_do_monitor || j.monitor == d.mon.hmon))
                    .map(|j| j.hwnd)
                    .collect()
            };
            for (i, f) in cfg.fixados.iter().enumerate() {
                if f.separador {
                    v.push(novo(Tipo::Separador(Some(i)), String::new(), String::new()));
                    continue;
                }
                let mut it = novo(Tipo::App { caminho: f.caminho.clone(), exe: f.exe.to_lowercase(), fixado: Some(i) }, f.nome.clone(), f.caminho.clone());
                it.janelas = das_janelas(&f.exe.to_lowercase());
                v.push(it);
            }
            // Abertos nao fixados entram logo depois, sem separador automatico (separador so o
            // que o usuario poe pelo menu da propria dock).
            if cfg.dock.mostrar_abertos {
                for j in &self.janelas {
                    if j.exe.is_empty() || fixados_exe.contains(&j.exe) {
                        continue;
                    }
                    if cfg.dock.apenas_janelas_do_monitor && j.monitor != d.mon.hmon {
                        continue;
                    }
                    if let Some(it) = v.iter_mut().find(|it| matches!(&it.tipo, Tipo::App { exe, fixado: None, .. } if *exe == j.exe)) {
                        it.janelas.push(j.hwnd);
                        continue;
                    }
                    // App empacotado: nome e icone do shell (AppsFolder); senao, do proprio exe.
                    let (caminho, nome) = match &j.aumid {
                        Some(a) => {
                            let c = win::apps::caminho_app(a);
                            let n = self.nomes.entry(c.clone()).or_insert_with(|| win::apps::nome_shell(&c).unwrap_or_else(|| win::nome_do_exe(&j.exe))).clone();
                            (c, n)
                        }
                        None => (j.exe.clone(), self.nomes.entry(j.exe.clone()).or_insert_with(|| win::nome_do_exe(&j.exe)).clone()),
                    };
                    let mut it = novo(Tipo::App { caminho: caminho.clone(), exe: j.exe.clone(), fixado: None }, nome, caminho);
                    if j.aumid.is_none() && !std::path::Path::new(&j.exe).exists() {
                        it.icone = format!("hwnd:{}", j.hwnd);
                    }
                    it.janelas.push(j.hwnd);
                    v.push(it);
                }
            }
            if cfg.dock.mostrar_lixeira {
                let chave = if self.lixeira_cheia { "::{645FF040-5081-101B-9F08-00AA002F954E}#cheia" } else { "::{645FF040-5081-101B-9F08-00AA002F954E}" };
                v.push(novo(Tipo::Lixeira, crate::i18n::tr("Lixeira").into(), chave.into()));
            }            // Mantem escala/pulo dos itens que continuam.
            let mudou = v.len() != d.itens.len()
                || v.iter().zip(&d.itens).any(|(a, b)| a.chave() != b.chave() || a.janelas != b.janelas || a.icone != b.icone || a.nome != b.nome);
            if mudou {
                for it in &mut v {
                    if let Some(velho) = d.itens.iter().find(|o| o.chave() == it.chave() && o.tipo == it.tipo) {
                        it.escala = velho.escala;
                        it.pulo = velho.pulo;
                    }
                }
                if d.arrasto.is_none() {
                    d.itens = v;
                    d.hover = None;
                    d.sujo = true;
                }
            }
        }
    }

    // ------------------------------------------------------------ desenho

    fn redesenhar_tudo(&mut self) {
        for b in &mut self.barras {
            b.sujo = true;
        }
        for d in &mut self.docks {
            d.sujo = true;
        }
        self.pintar();
    }

    fn pintar(&mut self) {
        let aberto_barra = match &self.popup {
            Some(p) => match &p.dono {
                Dono::Barra(i, k) => Some((*i, k.clone())),
                _ => None,
            },
            None => None,
        };
        // Popup ou previa aberta sobre um item: sem o rotulo do nome por cima dela.
        let aberto_dock = match &self.popup {
            Some(Popup { dono: Dono::Dock(d, i), .. }) => Some((*d, *i)),
            _ => self.previa.as_ref().map(|v| (v.dock, v.item)),
        };
        for (i, b) in self.barras.iter_mut().enumerate() {
            if b.sujo && b.oculta < 1.0 {
                let aberto = aberto_barra.as_ref().filter(|(bi, _)| *bi == i).and_then(|(_, k)| b.partes.iter().find(|(_, p)| p.chave() == *k).map(|(_, p)| p.clone()));
                b.desenhar(&self.dados, &self.cfg.barra, &self.estilo, aberto.as_ref());
                b.sup.mostrar(false);
                self.status_vistos = b.status_vistos.clone();
            }
        }
        let cache = &self.icones;
        let f = |k: &str, l: u32| carregar_icone(cache, k, l);
        for (i, d) in self.docks.iter_mut().enumerate() {
            if d.sujo && d.oculta < 1.0 {
                let aberto = aberto_dock.filter(|(di, _)| *di == i).map(|(_, it)| it);
                d.desenhar(&self.cfg.dock, &self.estilo, &f, aberto, &self.alvo_exe);
                d.sup.mostrar(false);
            }
        }
    }

    fn desenhar_popup(&mut self) {
        let cache = &self.icones;
        let f = |k: &str, l: u32| carregar_icone(cache, k, l);
        if let Some(p) = &mut self.popup {
            p.desenhar(&self.estilo, &f);
            if let Some(s) = &mut p.sub {
                s.desenhar(&self.estilo, &f);
            }
        }
    }

    // ------------------------------------------------------------ timers

    fn segundo(&mut self) {
        self.tique += 1;
        if config::modificado() != self.cfg_mod {
            log("config mudou no disco, recarregando");
            self.recarregar();
            return;
        }
        self.atualizar_janelas();
        self.atualizar_itens_dock();
        self.atualizar_dados(false);
        // Atualizacao automatica: 30 s depois de abrir e a cada 6 h (so na copia instalada).
        if self.cfg.atualizar_automaticamente && (self.tique == 60 || self.tique % (6 * 3600 * 2) == 0) && crate::atualizacao::instalado() {
            crate::atualizacao::verificar_em_fundo(true, self.cfg.participar_rc);
        }
        if self.cfg.ocultar_barra_windows && self.tique % 4 == 0 {
            appbar::esconder_barra_windows();
        }
        // A cada 10 s: le a pasta dos fixados do Windows, que quase nunca muda.
        if self.cfg.seguir_fixados_windows && self.tique % 20 == 2 {
            self.sincronizar_fixados_windows();
        }
        // Tela cheia por monitor.
        self.tela_cheia.clear();
        let fg = janelas::foco();
        for m in win::monitores() {
            if janelas::tela_cheia(fg, &m.rect) {
                self.tela_cheia.insert(m.hmon);
            }
        }
        if self.popup.is_none() && self.tique % 4 == 0 {
            for b in &self.barras {
                b.sup.ao_topo();
            }
            for d in &self.docks {
                d.sup.ao_topo();
            }
        }
        if self.estilo.escuro != estilo(&self.cfg).escuro {
            self.estilo = estilo(&self.cfg);
            self.redesenhar_tudo();
        }
        self.pintar();
    }

    /// Algo se mexendo? Entao o laco roda no ritmo do monitor; senao, dorme.
    fn animando(&self) -> bool {
        self.barras.iter().any(|b| (b.oculta - if b.quer_oculta { 1.0 } else { 0.0 }).abs() > 0.001 || b.mudanca.is_some() || !b.surgindo.is_empty() || b.animando())
            || self.docks.iter().any(|d| {
                (d.oculta - if d.quer_oculta { 1.0 } else { 0.0 }).abs() > 0.001
                    || d.mudanca.is_some()
                    || d.arrasto.is_some()
                    || d.mexendo
            })
            || self.popup.as_ref().is_some_and(|p| p.anim < 1.0 || p.arrastando.is_some() || p.rolando || p.animando() || p.sub.as_ref().is_some_and(|s| s.rolando))
            || self.previa.is_some()
            || self.previa_pend.is_some()
            || self.cal_pend.is_some()
            || self.cal_hover
            || self.efeitos.animando()
    }

    /// Calendario no hover do relogio: 300 ms parado abre (sem tirar o foco do app); sair do
    /// relogio e do calendario por 250 ms fecha. Clicar nele o "fixa" (vira um popup comum).
    fn cuidar_calendario(&mut self, p: POINT) {
        if self.popup.is_none() {
            self.cal_hover = false;
            self.cal_saida = None;
            let sobre = self.barras.iter().position(|b| b.hover == Some(Parte::Relogio) && b.oculta < 0.5);
            match (sobre, self.cal_pend) {
                (Some(i), Some((j, t))) if i == j => {
                    if t.elapsed().as_millis() >= 300 {
                        self.cal_pend = None;
                        let t = win::hora_local();
                        self.cal = (t.wYear as i32, t.wMonth as u32);
                        self.cal_hover = true;
                        self.abrir_menu_barra(i, Parte::Relogio);
                    }
                }
                (Some(i), _) => self.cal_pend = Some((i, Instant::now())),
                (None, _) => self.cal_pend = None,
            }
            return;
        }
        self.cal_pend = None;
        if !self.cal_hover {
            return;
        }
        let Some(Popup { dono: Dono::Barra(i, _), sup, .. }) = &self.popup else { return };
        let no_popup = p.x >= sup.x && p.x < sup.x + sup.w && p.y >= sup.y - 8 && p.y < sup.y + sup.h;
        let no_relogio = self.barras.get(*i).and_then(|b| b.ret_parte(&Parte::Relogio).map(|r| (b, r))).is_some_and(|(b, r)| {
            let (x, y) = ((p.x - b.sup.x) as f32, (p.y - b.sup.y) as f32);
            x >= r.left() && x < r.right() && y >= r.top() - 8.0 && y < r.bottom() + 16.0
        });
        if no_popup || no_relogio {
            self.cal_saida = None;
        } else if self.cal_saida.get_or_insert_with(Instant::now).elapsed().as_millis() >= 250 {
            self.fechar_popup();
        }
    }

    /// Mostra/esconde as miniaturas: 400 ms parado num app aberto abre; sair do icone e da
    /// previa por 250 ms fecha. Com uma previa aberta, passar para outro app troca na hora.
    fn cuidar_previa(&mut self, p: POINT) {
        if self.popup.is_some() {
            self.previa = None;
            self.previa_pend = None;
            return;
        }
        let alvo = self.docks.iter().enumerate().find_map(|(di, d)| {
            let i = d.hover?;
            let it = d.itens.get(i)?;
            (d.arrasto.is_none() && !it.janelas.is_empty() && d.lado == Lado::Inferior).then_some((di, i))
        });
        let aberta = self.previa.as_ref().map(|v| (v.dock, v.item));
        match alvo {
            Some(a) if Some(a) == aberta => {
                self.previa_pend = None;
                self.previa_saida = None;
            }
            Some((di, i)) => {
                let desde = match self.previa_pend {
                    Some((d0, i0, t)) if (d0, i0) == (di, i) => t,
                    _ => {
                        self.previa_pend = Some((di, i, Instant::now()));
                        Instant::now()
                    }
                };
                let espera = if aberta.is_some() { 60 } else { 400 };
                if desde.elapsed().as_millis() >= espera {
                    self.previa_pend = None;
                    self.abrir_previa(di, i);
                    self.docks[di].sujo = true;
                }
            }
            None => {
                self.previa_pend = None;
                if let Some(v) = &self.previa {
                    if v.contem(p) {
                        self.previa_saida = None;
                    } else if self.previa_saida.get_or_insert_with(Instant::now).elapsed().as_millis() >= 250 {
                        self.previa = None;
                        self.previa_saida = None;
                    }
                }
            }
        }
    }

    fn abrir_previa(&mut self, di: usize, i: usize) {
        let d = &self.docks[di];
        let Some(it) = d.itens.get(i) else { return };
        let Some(&(u, tam)) = d.geo.get(i) else { return };
        // shortcut: so dock embaixo; nas laterais a previa precisaria abrir para o lado.
        let centro = (d.sup.x + (u + tam / 2.0) as i32, d.sup.y + (d.espessura - d.painel.1) as i32);
        let r = d.mon.rect;
        let mut v = previa::Previa::nova(di, i, &it.janelas, centro, d.mon.escala, (r.left + 8, r.right - 8), self.cfg.dock.titulos_previa);
        v.desenhar(&self.estilo);
        self.previa = Some(v);
    }

    /// Um quadro: auto-ocultar, lupa, animacoes (por tempo real, nao por quadro). So redesenha o que mudou.
    fn quadro(&mut self) {
        let agora = Instant::now();
        let dt = agora.duration_since(self.ultimo_quadro).as_secs_f32().clamp(0.0, 0.1);
        if self.animando() {
            self.medidor.0 += 1;
        }
        if self.medidor.1.elapsed().as_secs_f32() >= 5.0 {
            let (n, t0, custo) = self.medidor;
            if n > 30 {
                log(&format!("animacao: {:.0} fps, desenho medio {:.2} ms/quadro", n as f32 / t0.elapsed().as_secs_f32(), custo / n as f32));
            }
            self.medidor = (0, Instant::now(), 0.0);
        }
        self.ultimo_quadro = agora;
        self.efeitos.passo(&self.docks);
        let p = win::cursor();
        let animar = self.cfg.aparencia.animacoes;
        let passo = if animar { dt / 0.22 } else { 1.0 };
        let dono_popup = self.popup.as_ref().map(|p| p.dono.clone());

        // ---- barras
        let cfgb = self.cfg.barra.clone();
        let (forca_barra, forca_dock) = (self.previa_ativa(false), self.previa_ativa(true));
        for (i, b) in self.barras.iter_mut().enumerate() {
            let m = b.mon.rect;
            let alt = b.altura(&cfgb);
            let na_borda = p.x >= m.left && p.x < m.right && p.y >= m.top && p.y <= m.top + 1;
            let sobre = p.x >= m.left && p.x < m.right && p.y >= m.top && p.y < m.top + alt + (4.0 * b.mon.escala) as i32;
            let popup_meu = matches!(&dono_popup, Some(Dono::Barra(bi, _)) if *bi == i);
            let cheia = cfgb.ocultar_tela_cheia && self.tela_cheia.contains(&b.mon.hmon);
            let ocultar = !forca_barra
                && (cheia || (cfgb.comportamento == Comportamento::AutoOcultar && !popup_meu && !(sobre && b.oculta < 0.5) && !na_borda));
            atualizar_ocultacao(&mut b.quer_oculta, &mut b.mudanca, ocultar, agora, if forca_barra { 0 } else { cfgb.atraso_mostrar_ms as u128 }, cfgb.atraso_ocultar_ms as u128);
            b.animado = animar;
            if !b.surgindo.is_empty() || b.animando() {
                b.sujo = true;
            }
            let alvo = if b.quer_oculta { 1.0 } else { 0.0 };
            if (b.oculta - alvo).abs() > 0.001 {
                b.oculta = if b.oculta < alvo { (b.oculta + passo).min(alvo) } else { (b.oculta - passo).max(alvo) };
                b.sujo = true;
                if b.oculta >= 1.0 {
                    b.sup.esconder();
                }
            }
        }

        // ---- docks
        let cfgd = self.cfg.dock.clone();
        for (i, d) in self.docks.iter_mut().enumerate() {
            let m = d.mon.rect;
            let s = d.mon.escala;
            let na_borda = match d.lado {
                Lado::Inferior => p.y >= m.bottom - 1 && p.y < m.bottom && p.x >= m.left && p.x < m.right,
                Lado::Esquerda => p.x >= m.left && p.x <= m.left && p.y >= m.top && p.y < m.bottom,
                Lado::Direita => p.x >= m.right - 1 && p.x < m.right && p.y >= m.top && p.y < m.bottom,
            };
            let lx = (p.x - d.sup.x) as f32;
            let ly = (p.y - d.sup.y) as f32;
            let sobre = d.sup.visivel && d.oculta < 0.5 && d.dentro_do_painel(lx, ly);
            let popup_meu = matches!(&dono_popup, Some(Dono::Dock(di, _)) if *di == i);
            let cheia = cfgd.ocultar_tela_cheia && self.tela_cheia.contains(&d.mon.hmon);
            let ocultar = !forca_dock
                && (cheia || (cfgd.comportamento == Comportamento::AutoOcultar && !popup_meu && d.arrasto.is_none() && !sobre && !na_borda));
            let atraso_mostrar = if forca_dock { 0 } else { cfgd.atraso_mostrar_ms as u128 };
            atualizar_ocultacao(&mut d.quer_oculta, &mut d.mudanca, ocultar, agora, atraso_mostrar, cfgd.atraso_ocultar_ms as u128);
            let alvo = if d.quer_oculta { 1.0 } else { 0.0 };
            if (d.oculta - alvo).abs() > 0.001 {
                d.oculta = if d.oculta < alvo { (d.oculta + passo).min(alvo) } else { (d.oculta - passo).max(alvo) };
                d.sujo = true;
                if d.oculta >= 1.0 {
                    d.sup.esconder();
                    d.mouse = None;
                    d.hover = None;
                }
            }
            // O mouse pode sair sem WM_MOUSELEAVE (janela escondida); garante a lupa voltando.
            if d.mouse.is_some() && !d.sup.visivel {
                d.mouse = None;
            }
            d.mexendo = d.passo(&cfgd, animar, dt);
            if d.mexendo {
                d.sujo = true;
            }
            let _ = s;
        }

        // ---- popup
        let itens_mexendo = self.popup.as_mut().is_some_and(|pp| pp.passo(dt));
        if let Some(pp) = &mut self.popup
            && pp.anim < 1.0
        {
            pp.anim = (pp.anim + if animar { dt / 0.35 } else { 1.0 }).min(1.0);
            self.desenhar_popup();
        } else if itens_mexendo {
            self.desenhar_popup();
        } else if self.popup.as_ref().is_some_and(|p| p.rolando || p.sub.as_ref().is_some_and(|s| s.rolando)) {
            self.desenhar_popup();
        }
        self.cuidar_previa(p);
        self.cuidar_calendario(p);
        let t_desenho = Instant::now();
        self.pintar();
        self.medidor.2 += t_desenho.elapsed().as_secs_f32() * 1000.0;
    }

    // ------------------------------------------------------------ mensagens

    fn mensagem(&mut self, hwnd: isize, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if hwnd == self.principal {
            return self.mensagem_principal(msg, w, l);
        }
        if let Some(i) = self.barras.iter().position(|b| b.sup.hwnd == hwnd) {
            return self.mensagem_barra(i, msg, w, l);
        }
        if let Some(i) = self.docks.iter().position(|d| d.sup.hwnd == hwnd) {
            return self.mensagem_dock(i, msg, w, l);
        }
        if self.previa.as_ref().is_some_and(|v| v.sup.hwnd == hwnd) {
            return self.mensagem_previa(msg, l);
        }
        if let Some(p) = &self.popup
            && p.hwnds().contains(&hwnd)
        {
            let sub = p.sup.hwnd != hwnd;
            return self.mensagem_popup(sub, msg, w, l);
        }
        None
    }

    fn mensagem_principal(&mut self, msg: u32, w: WPARAM, _l: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_TIMER => {
                match w {
                    T_SEGUNDO => self.segundo(),
                    T_RECONSTRUIR => {
                        unsafe { KillTimer(self.principal as HWND, T_RECONSTRUIR) };
                        self.construir();
                    }
                    _ => {}
                }
                Some(0)
            }
            WM_ACORDAR => {
                if self.popup.is_some() {
                    self.atualizar_popup_aberto();
                }
                Some(0)
            }
            WM_FOCO => {
                self.atualizar_foco();
                self.atualizar_janelas();
                self.atualizar_itens_dock();
                self.pintar();
                Some(0)
            }
            WM_HOTKEY => {
                mouse_hider::esconder_agora();
                Some(0)
            }
            WM_CLOSE => {
                unsafe { PostQuitMessage(0) };
                Some(0)
            }
            WM_DISPLAYCHANGE => {
                unsafe { SetTimer(self.principal as HWND, T_RECONSTRUIR, 800, None) };
                Some(0)
            }
            WM_SETTINGCHANGE => {
                self.estilo = estilo(&self.cfg);
                self.redesenhar_tudo();
                None
            }
            WM_ENDSESSION if w != 0 => {
                self.desmontar();
                appbar::restaurar_barra_windows();
                mouse_hider::cursor::restaurar();
                Some(0)
            }
            m if m == self.msg_recarregar => {
                self.recarregar();
                Some(0)
            }
            m if m == self.msg_preferencias => {
                enfileirar(Cmd::Preferencias);
                Some(0)
            }
            m if m == self.msg_previa => {
                let ate = Some(Instant::now() + std::time::Duration::from_millis(2500));
                if w == 1 {
                    self.previa_dock_ate = ate;
                } else {
                    self.previa_barra_ate = ate;
                }
                Some(0)
            }
            _ => None,
        }
    }

    fn rastrear_saida(hwnd: isize) {
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd as HWND, dwHoverTime: 0 };
        unsafe { TrackMouseEvent(&mut t) };
    }

    fn mensagem_barra(&mut self, i: usize, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if msg == self.msg_appbar {
            if w as u32 == 1 {
                // ABN_POSCHANGED: outra appbar mexeu; pede de novo o nosso pedaco.
                let b = &self.barras[i];
                appbar::posicionar(b.sup.hwnd, appbar::ABE_TOP, b.mon.rect, b.altura(&self.cfg.barra));
            }
            return Some(0);
        }
        match msg {
            WM_MOUSEMOVE => {
                let b = &mut self.barras[i];
                let parte = b.parte_em(lo(l) as f32, hi(l) as f32);
                if parte != b.hover {
                    b.hover = parte.clone();
                    b.sujo = true;
                    Self::rastrear_saida(b.sup.hwnd);
                    // Com um menu da barra aberto, passar por outro item troca o menu (como no macOS).
                    // Vale para todos, relogio incluido (o calendario abre como os outros menus).
                    if let (Some(p), Some(Popup { dono: Dono::Barra(bi, k), .. })) = (&parte, &self.popup)
                        && *bi == i
                        && *k != p.chave()
                        && !matches!(p, Parte::Busca)
                    {
                        let p = p.clone();
                        if p == Parte::Relogio {
                            let t = win::hora_local();
                            self.cal = (t.wYear as i32, t.wMonth as u32);
                        }
                        self.clicar_barra(i, p);
                    }
                }
                Some(0)
            }
            WM_MOUSELEAVE => {
                let b = &mut self.barras[i];
                b.hover = None;
                b.sujo = true;
                Some(0)
            }
            WM_LBUTTONDOWN => {
                if let Some(p) = self.barras[i].parte_em(lo(l) as f32, hi(l) as f32) {
                    self.clicar_barra(i, p);
                }
                Some(0)
            }
            WM_RBUTTONUP => {
                // Clique direito em qualquer lugar da barra: o menu do Taskbar Z.
                self.abrir_menu_barra(i, Parte::App);
                Some(0)
            }
            WM_MOUSEWHEEL => {
                let b = &self.barras[i];
                let (x, y) = ((lo(l) - b.sup.x) as f32, (hi(l) - b.sup.y) as f32);
                if b.parte_em(x, y) == Some(Parte::Volume) {
                    let delta = ((w >> 16) & 0xFFFF) as i16 as f32 / 120.0;
                    let (v, _) = audio::volume().unwrap_or((0.0, false));
                    audio::definir_volume(v + delta * 0.02);
                    self.atualizar_dados(false);
                    self.pintar();
                }
                Some(0)
            }
            WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as isize),
            _ => None,
        }
    }

    fn clicar_barra(&mut self, i: usize, p: Parte) {
        // Clique no botao cujo menu acabou de fechar (o fechamento veio do proprio clique).
        if self.popup.is_none() && self.fechado_em.1 == format!("b{i}{}", p.chave()) && self.fechado_em.0.elapsed().as_millis() < 250 {
            return;
        }
        if let Some(Popup { dono: Dono::Barra(bi, k), sup, .. }) = &self.popup
            && *bi == i
            && *k == p.chave()
        {
            if self.cal_hover {
                self.cal_hover = false;
                unsafe { SetForegroundWindow(sup.hwnd as HWND) };
                return;
            }
            if self.aberto_em.elapsed().as_millis() > 350 {
                self.fechar_popup();
            }
            return;
        }
        self.cal_hover = false;
        match p {
            Parte::Busca => {
                self.fechar_popup();
                enfileirar(Cmd::Busca);
            }
            Parte::Menu(n) if self.menu_nativo.is_some() => {
                self.fechar_popup();
                let b = &self.barras[i];
                if let (Some(r), Some(m)) = (b.ret_parte(&p), &self.menu_nativo)
                    && let Some((_, sub)) = m.get(n)
                {
                    enfileirar(Cmd::MenuNativo(self.alvo, *sub, b.sup.x + r.left() as i32, b.sup.y + r.bottom() as i32 + 4));
                }
            }
            p => self.abrir_menu_barra(i, p),
        }
    }

    fn mensagem_dock(&mut self, i: usize, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if msg == self.msg_appbar {
            if w as u32 == 1 {
                let d = &self.docks[i];
                let lado = match d.lado {
                    Lado::Inferior => appbar::ABE_BOTTOM,
                    Lado::Esquerda => appbar::ABE_LEFT,
                    Lado::Direita => appbar::ABE_RIGHT,
                };
                appbar::posicionar(d.sup.hwnd, lado, d.mon.rect, d.reserva(&self.cfg.dock));
            }
            return Some(0);
        }
        let (x, y) = (lo(l) as f32, hi(l) as f32);
        match msg {
            WM_MOUSEMOVE => {
                let travado = self.cfg.dock.travar_icones;
                let d = &mut self.docks[i];
                let (u, v) = d.local_para_uv(x, y);
                if let Some(mut a) = d.arrasto.take() {
                    if !a.ativo && ((lo(l) - a.x0).abs() > 6 || (hi(l) - a.y0).abs() > 6) && !travado {
                        a.ativo = true;
                    }
                    if a.ativo {
                        a.u = u;
                        a.v = v - d.mon.escala * 24.0;
                        a.remover = v > d.espessura + 30.0 * d.mon.escala || v < -40.0 || x < -40.0 || x > d.sup.w as f32 + 40.0;
                        // Reordena ao vivo dentro da faixa de fixados (so itens fixados se movem).
                        let fixado = |it: &ItemDock| it.fixado().is_some();
                        if d.itens.get(a.idx).is_some_and(fixado) {
                            let alvo = d.indice_insercao(u);
                            let idx = a.idx;
                            let primeiro = d.itens.iter().position(fixado).unwrap_or(0);
                            let ultimo = d.itens.iter().rposition(fixado).unwrap_or(0);
                            let alvo = alvo.clamp(primeiro, ultimo + 1);
                            let destino = if alvo > idx { alvo - 1 } else { alvo };
                            if destino != idx && !a.remover {
                                let it = d.itens.remove(idx);
                                d.itens.insert(destino, it);
                                a.idx = destino;
                            }
                        }
                        d.arrasto = Some(a);
                        d.sujo = true;
                        return Some(0);
                    }
                    d.arrasto = Some(a);
                }
                d.mouse = Some((u, v));
                let h = d.item_em(x, y);
                if h != d.hover {
                    d.hover = h;
                }
                d.sujo = true;
                Self::rastrear_saida(d.sup.hwnd);
                Some(0)
            }
            WM_MOUSELEAVE => {
                let d = &mut self.docks[i];
                if d.arrasto.is_none() {
                    d.mouse = None;
                    d.hover = None;
                    d.sujo = true;
                }
                Some(0)
            }
            WM_LBUTTONDOWN => {
                let d = &mut self.docks[i];
                if let Some(it) = d.item_em(x, y) {
                    unsafe { SetCapture(d.sup.hwnd as HWND) };
                    let (u, v) = d.local_para_uv(x, y);
                    d.arrasto = Some(Arrasto { idx: it, x0: lo(l), y0: hi(l), ativo: false, u, v, remover: false });
                    let _ = matches!(&d.itens[it].tipo, Tipo::App { fixado: Some(_), .. });
                }
                Some(0)
            }
            WM_LBUTTONUP => {
                unsafe { ReleaseCapture() };
                let Some(a) = self.docks[i].arrasto.take() else { return Some(0) };
                if a.ativo {
                    self.soltar_arrasto(i, a);
                } else {
                    self.clicar_dock(i, a.idx);
                }
                self.docks[i].sujo = true;
                Some(0)
            }
            WM_RBUTTONUP => {
                let d = &self.docks[i];
                let item = d.item_em(x, y);
                self.abrir_menu_dock(i, item);
                Some(0)
            }
            WM_MBUTTONUP => {
                if let Some(it) = self.docks[i].item_em(x, y)
                    && let Tipo::App { caminho, .. } = &self.docks[i].itens[it].tipo
                {
                    enfileirar(Cmd::Abrir(caminho.clone()));
                    self.docks[i].itens[it].pulo = 1.0;
                }
                Some(0)
            }
            WM_DROPFILES => {
                self.soltar_arquivos(i, w as HDROP);
                Some(0)
            }
            WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as isize),
            _ => None,
        }
    }

    fn mensagem_previa(&mut self, msg: u32, l: LPARAM) -> Option<LRESULT> {
        let v = self.previa.as_mut()?;
        let (x, y) = (lo(l) as f32, hi(l) as f32);
        let caixa = v.caixa_em(x, y);
        let no_x = caixa.is_some_and(|c| v.no_x(c, x, y));
        match msg {
            WM_MOUSEMOVE => {
                if caixa != v.hover || no_x != v.hover_x {
                    v.hover = caixa;
                    v.hover_x = no_x;
                    v.desenhar(&self.estilo);
                }
                Some(0)
            }
            WM_LBUTTONUP | WM_MBUTTONUP => {
                if let Some(j) = caixa.and_then(|c| v.janela(c)) {
                    // X ou botao do meio = fechar aquela janela (como na barra do Windows); esquerdo = ativar.
                    enfileirar(if msg == WM_MBUTTONUP || no_x { Cmd::Fechar(j) } else { Cmd::Ativar(j) });
                    self.previa = None;
                }
                Some(0)
            }
            WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as isize),
            _ => None,
        }
    }

    fn clicar_dock(&mut self, i: usize, idx: usize) {
        self.previa = None;
        self.fechar_popup();
        let Some(it) = self.docks[i].itens.get(idx).cloned() else { return };
        match &it.tipo {
            Tipo::Iniciar => enfileirar(Cmd::Iniciar),
            Tipo::Lixeira => enfileirar(Cmd::Abrir("shell:RecycleBinFolder".into())),
            Tipo::Separador(_) => {}
            Tipo::App { caminho, exe, .. } => {
                if it.janelas.is_empty() {
                    enfileirar(Cmd::Abrir(caminho.clone()));
                    self.docks[i].itens[idx].pulo = 1.0;
                    let d = &self.docks[i];
                    self.efeitos.lancou(exe, d.rect_icone(idx), d.lado, d.sup.hwnd, d.mon.rect);
                    return;
                }
                let fg = janelas::foco();
                if let Some(pos) = it.janelas.iter().position(|&h| h == fg) {
                    if it.janelas.len() > 1 {
                        // Varias janelas: cicla.
                        enfileirar(Cmd::Ativar(it.janelas[(pos + 1) % it.janelas.len()]));
                    } else if self.cfg.dock.clique_minimiza {
                        enfileirar(Cmd::Minimizar(fg));
                    }
                } else {
                    // Traz todas as minimizadas? So a primeira (a mais recente na ordem Z).
                    let _ = exe;
                    if !self.efeitos.restaurar(it.janelas[0], &self.docks, i, idx) {
                        enfileirar(Cmd::Ativar(it.janelas[0]));
                    }
                }
            }
        }
    }

    fn soltar_arrasto(&mut self, i: usize, a: Arrasto) {
        let d = &self.docks[i];
        let Some(it) = d.itens.get(a.idx).cloned() else { return };
        if let Some(fi) = it.fixado() {
            if a.remover {
                if fi < self.cfg.fixados.len() {
                    self.cfg.fixados.remove(fi);
                }
            } else {
                // A ordem atual da dock vira a ordem dos fixados (apps e separadores).
                let ordem: Vec<usize> = d.itens.iter().filter_map(|it| it.fixado()).collect();
                let mut nova: Vec<config::Fixado> = ordem.iter().filter_map(|&k| self.cfg.fixados.get(k).cloned()).collect();
                for (k, f) in self.cfg.fixados.iter().enumerate() {
                    if !ordem.contains(&k) {
                        nova.push(f.clone());
                    }
                }
                self.cfg.fixados = nova;
            }
            self.salvar();
        } else if let Tipo::App { fixado: None, caminho, .. } = &it.tipo
            && !a.remover
        {
            // App aberto arrastado para a faixa de fixados: fixa.
            let c = caminho.clone();
            self.fixar(&c, None);
        }
        for d in &mut self.docks {
            d.itens.clear();
        }
        self.atualizar_itens_dock();
    }

    fn soltar_arquivos(&mut self, i: usize, h: HDROP) {
        let mut pt = POINT { x: 0, y: 0 };
        unsafe { DragQueryPoint(h, &mut pt) };
        let n = unsafe { DragQueryFileW(h, u32::MAX, null_mut(), 0) };
        let d = &self.docks[i];
        let (u, _) = d.local_para_uv(pt.x as f32, pt.y as f32);
        let idx_dock = d.indice_insercao(u);
        // Converte a posicao na dock para posicao na lista de fixados.
        let antes = d.itens[..idx_dock.min(d.itens.len())].iter().filter(|it| it.fixado().is_some()).count();
        let mut pos = antes;
        for k in 0..n {
            let mut buf = [0u16; 1024];
            unsafe { DragQueryFileW(h, k, buf.as_mut_ptr(), buf.len() as u32) };
            let caminho = win::de_wide(&buf);
            if !caminho.is_empty() {
                self.fixar(&caminho, Some(pos));
                pos += 1;
            }
        }
        unsafe { DragFinish(h) };
    }

    /// Espelha na dock o "Fixar na barra de tarefas" do Windows: o que entrou la desde a ultima
    /// olhada e fixado aqui, o que saiu e desafixado. Na primeira vez, importa tudo o que ja
    /// estava fixado. Fixar ou remover direto na dock nao mexe na barra do Windows.
    fn sincronizar_fixados_windows(&mut self) {
        let Some(agora) = win::apps::fixados_do_windows() else { return };
        let antes = self.cfg.fixados_windows.clone();
        if antes.as_ref() == Some(&agora) {
            // Duplicata do Explorador deixada pela versao anterior desta sincronizacao.
            let dup = self.cfg.fixados.iter().any(|f| f.caminho.to_lowercase().ends_with("\\user pinned\\taskbar\\file explorer.lnk"))
                && self.cfg.fixados.iter().any(|f| f.exe.to_lowercase().ends_with("\\explorer.exe"));
            if dup {
                self.cfg.fixados.retain(|f| !f.caminho.to_lowercase().ends_with("\\user pinned\\taskbar\\file explorer.lnk"));
                self.salvar();
                for d in &mut self.docks {
                    d.itens.clear();
                }
                self.atualizar_itens_dock();
            }
            return;
        }
        let iguais = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        let novos: Vec<String> = agora.iter().filter(|c| !antes.as_ref().is_some_and(|v| v.iter().any(|x| iguais(x, c)))).cloned().collect();
        let saidos: Vec<String> = antes.as_ref().map(|v| v.iter().filter(|c| !agora.iter().any(|x| iguais(x, c))).cloned().collect()).unwrap_or_default();
        self.cfg.fixados_windows = Some(agora);
        // O "File Explorer" fixado no Windows e um atalho para um item do shell, sem exe: e o
        // mesmo Explorador que a dock ja tem (explorer.exe). Nao duplica.
        let e_explorador = |c: &str| {
            let l = c.to_lowercase();
            l.ends_with(".lnk") && icones::alvo_do_atalho(c).is_none() && ["file explorer", "explorador de arquivos", "explorador de archivos"].iter().any(|n| l.ends_with(&format!("\\{n}.lnk")))
        };
        let tem_explorer = self.cfg.fixados.iter().any(|f| f.exe.to_lowercase().ends_with("\\explorer.exe"));
        if tem_explorer {
            self.cfg.fixados.retain(|f| !e_explorador(&f.caminho));
        }
        for c in &saidos {
            self.cfg.fixados.retain(|f| !iguais(&f.caminho, c));
            log(&format!("desafixado no Windows, tirado da dock: {c}"));
        }
        for c in &novos {
            // So o que ainda existe (atalho apagado = nada a fixar).
            if e_explorador(c) && tem_explorer {
                continue;
            }
            if c.starts_with("shell:AppsFolder\\") || std::path::Path::new(c).exists() {
                self.fixar(c, None);
                log(&format!("fixado no Windows, posto na dock: {c}"));
            }
        }
        self.salvar();
        for d in &mut self.docks {
            d.itens.clear();
        }
        self.atualizar_itens_dock();
    }

    /// Fixa um caminho (exe, lnk, pasta, documento) na posicao dada.
    pub fn fixar(&mut self, caminho: &str, pos: Option<usize>) {
        let baixo = caminho.to_lowercase();
        // App empacotado: o caminho e shell:AppsFolder\AUMID; o exe para casar com a janela vem dela.
        if let Some(aumid) = caminho.strip_prefix("shell:AppsFolder\\") {
            let exe = self.janelas.iter().find(|j| j.aumid.as_deref() == Some(aumid)).map(|j| j.exe.clone()).unwrap_or_default();
            if self.cfg.fixados.iter().any(|f| f.caminho.eq_ignore_ascii_case(caminho)) {
                return;
            }
            let nome = win::apps::nome_shell(caminho).unwrap_or_else(|| aumid.to_string());
            let pos = pos.unwrap_or(self.cfg.fixados.len()).min(self.cfg.fixados.len());
            self.cfg.fixados.insert(pos, config::Fixado { caminho: caminho.to_string(), nome, exe, separador: false });
            self.salvar();
            self.atualizar_itens_dock();
            return;
        }
        let exe = if baixo.ends_with(".lnk") { icones::alvo_do_atalho(caminho).unwrap_or_else(|| caminho.to_string()) } else { caminho.to_string() };
        let exe_l = exe.to_lowercase();
        if self.cfg.fixados.iter().any(|f| f.exe.eq_ignore_ascii_case(&exe_l) || f.caminho.eq_ignore_ascii_case(caminho)) {
            return;
        }
        let nome = if baixo.ends_with(".lnk") {
            std::path::Path::new(caminho).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
        } else if baixo.ends_with(".exe") {
            win::nome_do_exe(caminho)
        } else {
            std::path::Path::new(caminho).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| caminho.into())
        };
        let f = config::Fixado { caminho: caminho.to_string(), nome, exe: exe_l, separador: false };
        let pos = pos.unwrap_or(self.cfg.fixados.len()).min(self.cfg.fixados.len());
        self.cfg.fixados.insert(pos, f);
        self.salvar();
        for d in &mut self.docks {
            d.itens.clear();
        }
        self.atualizar_itens_dock();
        log(&format!("fixado na dock: {caminho}"));
    }

    fn mensagem_popup(&mut self, sub: bool, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let (x, y) = (lo(l) as f32, hi(l) as f32);
        match msg {
            WM_MOUSEMOVE => {
                let p = self.popup.as_mut()?;
                if let Some(id) = p.arrastando.clone() {
                    let trilho = p.hits.iter().find_map(|h| match &h.alvo {
                        Alvo::Slider(i, r) if *i == id => Some(*r),
                        _ => None,
                    });
                    if let Some(t) = trilho {
                        self.mover_slider(&id, popup::valor_slider(t, x));
                    }
                    return Some(0);
                }
                let alvo = if sub { p.sub.as_deref_mut()? } else { &mut *p };
                let h = alvo.acertar(x, y);
                if h != alvo.hover {
                    alvo.hover = h;
                    Self::rastrear_saida(alvo.sup.hwnd);
                    // Passou num submenu: abre; passou noutro item do menu principal: fecha o sub.
                    if !sub {
                        let hit = h.and_then(|i| p.hits.get(i).cloned());
                        match hit {
                            Some(popup::Hit { alvo: Alvo::Sub(itens), r }) => {
                                if p.sub_de != h {
                                    let s = p.escala;
                                    let ax = p.sup.x + r.right() as i32 - (2.0 * s) as i32;
                                    let ay = p.sup.y + r.top() as i32 - (6.0 * s) as i32;
                                    let mut sp = Popup::novo(itens, 250.0, s, Dono::Nenhum, (ax, ay, false), p.limites, true);
                                    sp.anim = 1.0;
                                    sp.animado = p.animado;
                                    p.sub = Some(Box::new(sp));
                                    p.sub_de = h;
                                }
                            }
                            _ => {
                                if h.is_some() && !p.sub_fixo {
                                    p.sub = None;
                                    p.sub_de = None;
                                }
                            }
                        }
                    }
                    self.desenhar_popup();
                    if let Some(s) = self.popup.as_mut().and_then(|p| p.sub.as_mut()) {
                        s.sup.mostrar(false);
                    }
                }
                Some(0)
            }
            WM_MOUSELEAVE => {
                let p = self.popup.as_mut()?;
                let alvo = if sub { p.sub.as_deref_mut()? } else { &mut *p };
                if alvo.hover.is_some() && alvo.arrastando.is_none() {
                    // Mantem o item do submenu aberto destacado.
                    if sub || p.sub.is_none() {
                        let alvo = if sub { p.sub.as_deref_mut()? } else { &mut *p };
                        alvo.hover = None;
                        self.desenhar_popup();
                    }
                }
                Some(0)
            }
            WM_LBUTTONDOWN => {
                // Mexeu no calendario do hover: ele fica (vira um popup comum, com foco).
                self.cal_hover = false;
                let p = self.popup.as_mut()?;
                let alvo = if sub { p.sub.as_deref_mut()? } else { &mut *p };
                if let Some(i) = alvo.acertar(x, y)
                    && let Alvo::Slider(id, t) = alvo.hits[i].alvo.clone()
                {
                    p.arrastando = Some(id.clone());
                    unsafe { SetCapture(p.sup.hwnd as HWND) };
                    self.mover_slider(&id, popup::valor_slider(t, x));
                }
                Some(0)
            }
            WM_RBUTTONUP if !sub => {
                // Clique direito num app da bandeja: menu proprio do app (o menu nativo do icone
                // de bandeja so o dono do icone pode abrir).
                let p = self.popup.as_ref()?;
                let Some(i) = p.acertar(x, y) else { return Some(0) };
                // Icone de verdade (host da bandeja): o menu nativo do proprio app.
                if let Alvo::Cmd(Cmd::Bandeja(h, u, _)) = p.hits[i].alvo {
                    self.fechar_popup();
                    enfileirar(Cmd::Bandeja(h, u, true));
                    return Some(0);
                }
                let (Alvo::Cmd(Cmd::Abrir(abrir)), Dono::Barra(_, k)) = (&p.hits[i].alvo, &p.dono) else { return Some(0) };
                if k != &Parte::Bandeja.chave() {
                    return Some(0);
                }
                let itens = self.menu_app_bandeja(abrir);
                let (s, lim) = (p.escala, p.limites);
                let c = win::cursor();
                let mut sp = Popup::novo(itens, 232.0, s, Dono::Nenhum, (c.x + 4, c.y - 8, false), lim, true);
                sp.anim = 1.0;
                sp.animado = p.animado;
                let p = self.popup.as_mut()?;
                p.sub = Some(Box::new(sp));
                p.sub_de = Some(i);
                p.sub_fixo = true;
                self.desenhar_popup();
                if let Some(s) = self.popup.as_mut().and_then(|p| p.sub.as_mut()) {
                    s.sup.mostrar(false);
                }
                Some(0)
            }
            WM_LBUTTONUP => {
                let p = self.popup.as_mut()?;
                if p.arrastando.take().is_some() {
                    unsafe { ReleaseCapture() };
                    return Some(0);
                }
                let alvo = if sub { p.sub.as_deref()? } else { &*p };
                if let Some(i) = alvo.acertar(x, y)
                    && let Alvo::Cmd(c) = alvo.hits[i].alvo.clone()
                {
                    // Controles que mudam estado e mantem o painel aberto (como no macOS).
                    let fica = matches!(c, Cmd::Wifi | Cmd::ConectarWifi(_) | Cmd::Rede | Cmd::Bluetooth | Cmd::Mudo | Cmd::Microfone | Cmd::Midia(_) | Cmd::MouseHider | Cmd::Saida(_) | Cmd::Plano(..) | Cmd::ModoEscuro | Cmd::Calendario(_));
                    if !fica {
                        self.fechar_popup();
                    }
                    enfileirar(c);
                    if fica {
                        unsafe { PostMessageW(self.principal as HWND, WM_ACORDAR, 0, 0) };
                    }
                }
                Some(0)
            }
            WM_ACTIVATE => {
                if (w & 0xFFFF) as u32 == WA_INACTIVE {
                    let novo = l;
                    let nossos = self.popup.as_ref().map(|p| p.hwnds()).unwrap_or_default();
                    if !nossos.contains(&novo) {
                        self.fechar_popup();
                    }
                }
                Some(0)
            }
            WM_KEYDOWN if w as u16 == VK_ESCAPE => {
                self.fechar_popup();
                Some(0)
            }
            WM_MOUSEACTIVATE if sub => Some(MA_NOACTIVATE as isize),
            _ => None,
        }
    }

    fn mover_slider(&mut self, id: &SliderId, v: f32) {
        match id {
            SliderId::Volume => audio::definir_volume(v),
            SliderId::Brilho(m) => assinc::pedir(assinc::Pedido::DefinirBrilho(*m, (v * 100.0).round() as u32)),
        }
        // Atualiza o valor no item para o desenho acompanhar o mouse.
        fn trocar(itens: &mut [Item], id: &SliderId, v: f32) {
            for it in itens {
                match it {
                    Item::Slider { id: i, valor, .. } if i == id => *valor = v,
                    Item::Bloco(f) | Item::Linha(f) => trocar(f, id, v),
                    _ => {}
                }
            }
        }
        if let Some(p) = &mut self.popup {
            trocar(&mut p.itens, id, v);
        }
        self.desenhar_popup();
        if *id == SliderId::Volume {
            self.atualizar_dados(false);
            self.pintar();
        }
    }

    pub fn abrir_popup(&mut self, itens: Vec<Item>, largura: f32, dono: Dono, ancora: (i32, i32, bool), mon: &Monitor) {
        // O antigo so morre depois que o novo esta ativo: se o foco sair do processo no meio,
        // o Windows nao deixa o novo popup ativar e ele fecharia sozinho.
        let velho = self.popup.take();
        let r = mon.rect;
        let limites = (r.left + 6, r.top + 4, r.right - 6, r.bottom - 6);
        let mut p = Popup::novo(itens, largura, mon.escala, dono, ancora, limites, false);
        if !self.cfg.aparencia.animacoes {
            p.anim = 1.0;
            p.animado = false;
        }
        self.popup = Some(p);
        self.aberto_em = Instant::now();
        self.desenhar_popup();
        let ativar = !self.cal_hover;
        if let Some(p) = &mut self.popup {
            p.sup.mostrar(ativar);
        }
        drop(velho);
        for b in &mut self.barras {
            b.sujo = true;
        }
        for d in &mut self.docks {
            d.sujo = true;
        }
        self.pintar();
    }

    pub fn fechar_popup(&mut self) {
        if let Some(p) = self.popup.take() {
            let chave = match &p.dono {
                Dono::Barra(i, k) => format!("b{i}{k}"),
                Dono::Dock(d, i) => format!("d{d}:{i}"),
                Dono::Nenhum => String::new(),
            };
            self.fechado_em = (Instant::now(), chave);
            self.cal_hover = false;
            self.cal_saida = None;
            drop(p);
            for b in &mut self.barras {
                b.sujo = true;
            }
            for d in &mut self.docks {
                d.sujo = true;
            }
        }
    }

    // ------------------------------------------------------------ comandos com estado

    fn executar(&mut self, c: Cmd) {
        match c {
            Cmd::BarraWindows(mostrar) => {
                self.cfg.ocultar_barra_windows = !mostrar;
                self.salvar();
                self.aplicar_config_global();
            }
            Cmd::ReiniciarShell => {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("--reiniciar").arg(std::process::id().to_string()).spawn();
                }
                unsafe { PostQuitMessage(0) };
            }
            Cmd::Sair => {
                if VEIO_DO_SERVICO.load(std::sync::atomic::Ordering::SeqCst) || crate::servico::instalado() {
                    let _ = std::fs::create_dir_all(config::pasta_comum());
                    let _ = std::fs::write(arquivo_saida_intencional(), b"1");
                }
                unsafe { PostQuitMessage(0) };
            }
            Cmd::FecharApp(exe) => {
                for j in self.janelas.iter().filter(|j| j.exe == exe) {
                    janelas::fechar(j.hwnd);
                }
            }
            Cmd::Saida(id) => {
                audio::definir_saida(&id);
                self.atualizar_popup_aberto();
            }
            Cmd::Mudo => {
                audio::alternar_mudo();
                self.atualizar_dados(false);
                self.atualizar_popup_aberto();
            }
            Cmd::Microfone => {
                audio::alternar_microfone();
                self.atualizar_popup_aberto();
            }
            Cmd::Plano(a, b, c2, d) => {
                let g = GUID { data1: a, data2: b, data3: c2, data4: d };
                sistema::definir_plano(&g);
                self.atualizar_popup_aberto();
            }
            Cmd::Projecao(t) => sistema::definir_projecao(t),
            Cmd::ModoEscuro => {
                sistema::definir_modo_escuro(!win::sistema_escuro());
                self.estilo = estilo(&self.cfg);
                self.redesenhar_tudo();
                self.atualizar_popup_aberto();
            }
            Cmd::Layout(hkl) => {
                sistema::definir_layout(self.alvo, hkl);
                self.atualizar_dados(false);
            }
            Cmd::MouseHider => {
                self.cfg.mouse_hider.ativo = !self.cfg.mouse_hider.ativo;
                self.salvar();
                self.aplicar_config_global();
                self.atualizar_dados(false);
                self.atualizar_popup_aberto();
            }
            Cmd::Fixar(c) => self.fixar(&c, None),
            Cmd::Desafixar(exe) => {
                self.cfg.fixados.retain(|f| !f.exe.eq_ignore_ascii_case(&exe));
                self.salvar();
                self.atualizar_itens_dock();
            }
            Cmd::Calendario(d) => {
                let t = win::hora_local();
                self.cal = if d == 0 || self.cal.0 == 0 {
                    (t.wYear as i32, t.wMonth as u32)
                } else {
                    let m = self.cal.0 * 12 + self.cal.1 as i32 - 1 + d;
                    (m.div_euclid(12), (m.rem_euclid(12) + 1) as u32)
                };
                self.atualizar_popup_aberto();
            }
            Cmd::AdicionarSeparador(pos) => {
                let pos = pos.min(self.cfg.fixados.len());
                self.cfg.fixados.insert(pos, config::Fixado { caminho: String::new(), nome: "Separador".into(), exe: String::new(), separador: true });
                self.salvar();
                self.atualizar_itens_dock();
            }
            Cmd::RemoverFixado(i) => {
                if i < self.cfg.fixados.len() {
                    self.cfg.fixados.remove(i);
                    self.salvar();
                    self.atualizar_itens_dock();
                }
            }
            Cmd::TravarIcones => {
                self.cfg.dock.travar_icones = !self.cfg.dock.travar_icones;
                self.salvar();
            }
            outro => log(&format!("comando sem tratamento: {outro:?}")),
        }
        self.pintar();
    }
}

fn atualizar_ocultacao(quer: &mut bool, mudanca: &mut Option<Instant>, ocultar: bool, agora: Instant, atraso_mostrar: u128, atraso_ocultar: u128) {
    if ocultar == *quer {
        *mudanca = None;
        return;
    }
    let desde = *mudanca.get_or_insert(agora);
    let atraso = if ocultar { atraso_ocultar } else { atraso_mostrar };
    if agora.duration_since(desde).as_millis() >= atraso {
        *quer = ocultar;
        *mudanca = None;
    }
}

/// Icones de apps: a imagem original (256 px do shell) e as reducoes por tamanho exato.
#[derive(Default)]
pub struct CacheIcones {
    fonte: HashMap<String, Option<Rc<Pixmap>>>,
    tamanhos: HashMap<(String, u32), Option<Rc<Pixmap>>>,
}

impl CacheIcones {
    pub fn limpar(&mut self) {
        self.fonte.clear();
        self.tamanhos.clear();
    }
}

fn carregar_icone(cache: &RefCell<CacheIcones>, chave: &str, lado: u32) -> Option<Rc<Pixmap>> {
    if chave.is_empty() || lado == 0 {
        return None;
    }
    let k = (chave.to_string(), lado);
    if let Some(v) = cache.borrow().tamanhos.get(&k) {
        return v.clone();
    }
    let fonte = {
        let ja = cache.borrow().fonte.get(chave).cloned();
        match ja {
            Some(f) => f,
            None => {
                let img = if let Some(k) = chave.strip_prefix("bandeja:") {
                    win::ler_binario(windows_sys::Win32::System::Registry::HKEY_CURRENT_USER, k, "IconSnapshot").and_then(|png| Pixmap::decode_png(&png).ok())
                } else if let Some(h) = chave.strip_prefix("hicon:") {
                    icones::icone_hicon(h.split('#').next().unwrap_or("").parse().unwrap_or(0), 256)
                } else if let Some(h) = chave.strip_prefix("hwnd:") {
                    icones::icone_hicon(janelas::icone_da_janela(h.parse().unwrap_or(0)), 256)
                } else {
                    let caminho = chave.split('#').next().unwrap_or(chave);
                    icones::icone_arquivo(caminho, 256)
                }
                .map(Rc::new);
                cache.borrow_mut().fonte.insert(chave.to_string(), img.clone());
                img
            }
        }
    };
    let img = fonte.and_then(|f| crate::gfx::reduzir(&f, lado)).map(Rc::new);
    let mut c = cache.borrow_mut();
    if c.tamanhos.len() > 1500 {
        c.tamanhos.clear();
    }
    c.tamanhos.insert(k, img.clone());
    img
}