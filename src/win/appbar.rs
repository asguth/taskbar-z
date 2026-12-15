//! AppBar (o modo "fixa": reserva espaco e janelas maximizadas param antes da barra) e o
//! esconder/restaurar da barra de tarefas original do Windows.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::*;
use windows_sys::core::BOOL;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::config::{log, pasta};

pub const ABE_LEFT: u32 = 0;
pub const ABE_TOP: u32 = 1;
pub const ABE_RIGHT: u32 = 2;
pub const ABE_BOTTOM: u32 = 3;

fn dados(hwnd: isize) -> APPBARDATA {
    let mut d: APPBARDATA = unsafe { std::mem::zeroed() };
    d.cbSize = size_of::<APPBARDATA>() as u32;
    d.hWnd = hwnd as HWND;
    d
}

pub fn registrar(hwnd: isize, msg: u32) {
    let mut d = dados(hwnd);
    d.uCallbackMessage = msg;
    unsafe { SHAppBarMessage(ABM_NEW, &mut d) };
}

pub fn remover(hwnd: isize) {
    if let Ok(mut v) = NOSSAS.lock() {
        v.retain(|x| x.0 != hwnd);
    }
    let mut d = dados(hwnd);
    unsafe { SHAppBarMessage(ABM_REMOVE, &mut d) };
}

/// Pede `espessura` pixels na borda `lado` do monitor `mon`. Devolve o retangulo concedido
/// (outras appbars podem empurrar a nossa).
pub fn posicionar(hwnd: isize, lado: u32, mon: RECT, espessura: i32) -> RECT {
    let mut d = dados(hwnd);
    d.uEdge = lado;
    d.rc = mon;
    match lado {
        ABE_TOP => d.rc.bottom = mon.top + espessura,
        ABE_BOTTOM => d.rc.top = mon.bottom - espessura,
        ABE_LEFT => d.rc.right = mon.left + espessura,
        _ => d.rc.left = mon.right - espessura,
    }
    unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut d) };
    match lado {
        ABE_TOP => d.rc.bottom = d.rc.top + espessura,
        ABE_BOTTOM => d.rc.top = d.rc.bottom - espessura,
        ABE_LEFT => d.rc.right = d.rc.left + espessura,
        _ => d.rc.left = d.rc.right - espessura,
    }
    unsafe { SHAppBarMessage(ABM_SETPOS, &mut d) };
    if let Ok(mut v) = NOSSAS.lock() {
        v.retain(|x| x.0 != hwnd);
        v.push((hwnd, mon, lado));
    }
    d.rc
}

pub fn ativada(hwnd: isize) {
    let mut d = dados(hwnd);
    unsafe { SHAppBarMessage(ABM_ACTIVATE, &mut d) };
}

// ---------------------------------------------------------------- barra do Windows

fn barras_windows() -> Vec<HWND> {
    unsafe extern "system" fn cb(hwnd: HWND, l: LPARAM) -> BOOL {
        let c = super::janelas::classe(hwnd);
        if (c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd") && !super::bandeja::e_nossa(hwnd) {
            unsafe { (*(l as *mut Vec<HWND>)).push(hwnd) };
        }
        1
    }
    let mut v: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(cb), (&raw mut v) as LPARAM) };
    v
}

fn sentinela() -> std::path::PathBuf {
    pasta().join("taskbar-hidden.flag")
}

/// Esconde a barra do Windows em todos os monitores. Liga o auto-ocultar dela para liberar
/// a area de trabalho e guarda o estado anterior numa sentinela (restaurado ate depois de crash).
pub fn esconder_barra_windows() {
    let principal = super::bandeja::barra_explorer();
    if principal.is_null() {
        return;
    }
    let mut d = dados(principal as isize);
    let atual = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) } as u32;
    if !sentinela().exists() {
        let _ = std::fs::create_dir_all(pasta());
        let _ = std::fs::write(sentinela(), atual.to_string());
        log(&format!("barra do Windows escondida (estado anterior {atual})"));
    }
    // Confere sempre (e nao so na primeira vez): o Explorer reiniciando, outra instancia
    // restaurando ou o proprio usuario podem desligar o auto-ocultar com a sentinela ainda
    // la. Sem ele, a barra escondida continua reservando o espaco dela e as janelas
    // maximizadas param antes do fim da tela.
    if atual & ABS_AUTOHIDE == 0 {
        let mut d = dados(principal as isize);
        d.lParam = (atual | ABS_AUTOHIDE) as LPARAM;
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
        log("auto-ocultar da barra do Windows religado (liberando a area de trabalho)");
    }
    for b in barras_windows() {
        sumir(b);
    }
    liberar_area_de_trabalho();
}

/// Se, mesmo assim, algum monitor ficou com a faixa da barra do Windows reservada (Explorer
/// nao recalculou), devolve aquela borda inteira para as janelas. So mexe na borda onde a
/// barra do Windows mora e so quando nenhuma appbar nossa esta naquela borda.
fn liberar_area_de_trabalho() {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    for b in barras_windows() {
        unsafe {
            let mut rb: RECT = std::mem::zeroed();
            if GetWindowRect(b, &mut rb) == 0 {
                continue;
            }
            let hmon = MonitorFromWindow(b, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) == 0 {
                continue;
            }
            let (m, mut w) = (mi.rcMonitor, mi.rcWork);
            let largura = rb.right - rb.left;
            let altura = rb.bottom - rb.top;
            // A barra ocupa a largura (ou altura) toda do monitor: a borda dela e a que encosta.
            let lado = if largura >= altura {
                if (rb.top + rb.bottom) / 2 > (m.top + m.bottom) / 2 { ABE_BOTTOM } else { ABE_TOP }
            } else if (rb.left + rb.right) / 2 > (m.left + m.right) / 2 {
                ABE_RIGHT
            } else {
                ABE_LEFT
            };
            let mudou = match lado {
                ABE_BOTTOM if w.bottom < m.bottom && nossa_appbar_em(m, ABE_BOTTOM).is_none() => {
                    w.bottom = m.bottom;
                    true
                }
                ABE_LEFT if w.left > m.left && nossa_appbar_em(m, ABE_LEFT).is_none() => {
                    w.left = m.left;
                    true
                }
                ABE_RIGHT if w.right < m.right && nossa_appbar_em(m, ABE_RIGHT).is_none() => {
                    w.right = m.right;
                    true
                }
                _ => false,
            };
            if mudou {
                SystemParametersInfoW(SPI_SETWORKAREA, 0, (&raw mut w).cast(), SPIF_SENDCHANGE);
                log(&format!("area de trabalho liberada na borda {lado} ({},{} {}x{})", w.left, w.top, w.right - w.left, w.bottom - w.top));
            }
        }
    }
}

/// Alguma janela nossa registrada como appbar naquela borda do monitor?
fn nossa_appbar_em(m: RECT, lado: u32) -> Option<()> {
    let nossas = NOSSAS.lock().ok()?;
    nossas.iter().any(|&(_, mm, l)| l == lado && mm.left == m.left && mm.top == m.top && mm.right == m.right && mm.bottom == m.bottom).then_some(())
}

/// Bordas (monitor, lado) onde a barra ou a dock do Taskbar Z reservam espaco.
static NOSSAS: std::sync::Mutex<Vec<(isize, RECT, u32)>> = std::sync::Mutex::new(Vec::new());

/// Esconde e deixa a barra totalmente transparente: quando o Explorer a mostra de novo por um
/// instante (troca de tela, Explorer reiniciando), ela pinta sem tema, com cara de Windows 98.
/// Transparente, esse quadro nao aparece.
fn sumir(b: HWND) {
    unsafe {
        let ex = GetWindowLongW(b, GWL_EXSTYLE) as u32;
        if ex & WS_EX_LAYERED == 0 {
            SetWindowLongW(b, GWL_EXSTYLE, (ex | WS_EX_LAYERED) as i32);
        }
        SetLayeredWindowAttributes(b, 0, 0, LWA_ALPHA);
        if IsWindowVisible(b) != 0 {
            ShowWindow(b, SW_HIDE);
        }
    }
}

/// Chamado pelo gancho de EVENT_OBJECT_SHOW: se for a barra do Windows, some na hora.
pub fn barra_windows_apareceu(hwnd: HWND) {
    if !barra_windows_escondida() {
        return;
    }
    let c = super::janelas::classe(hwnd);
    if (c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd") && !super::bandeja::e_nossa(hwnd) {
        sumir(hwnd);
    }
}

/// Devolve a barra do Windows. true = ela estava escondida pelo Taskbar Z.
pub fn restaurar_barra_windows() -> bool {
    let principal = super::bandeja::barra_explorer();
    let estava = sentinela().exists();
    if let Ok(texto) = std::fs::read_to_string(sentinela()) {
        let anterior: u32 = texto.trim().parse().unwrap_or(ABS_ALWAYSONTOP);
        if !principal.is_null() {
            let mut d = dados(principal as isize);
            d.lParam = anterior as LPARAM;
            unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
        }
        let _ = std::fs::remove_file(sentinela());
        log("barra do Windows restaurada");
    }
    for b in barras_windows() {
        unsafe {
            let ex = GetWindowLongW(b, GWL_EXSTYLE) as u32;
            if ex & WS_EX_LAYERED != 0 {
                SetLayeredWindowAttributes(b, 0, 255, LWA_ALPHA);
                SetWindowLongW(b, GWL_EXSTYLE, (ex & !WS_EX_LAYERED) as i32);
            }
            ShowWindow(b, SW_SHOWNA);
        }
    }
    let _ = null_mut::<u8>();
    estava
}

/// A barra do Windows 11 esta sem o conteudo XAML: escondida por horas, o Explorer pode
/// descartar a parte XAML dela e, mostrada de novo, ela fica vazia (so a moldura). Sinal: sem
/// a janela filha "...ContentBridge"/"...SiteBridge" e com a area de notificacao de largura 0
/// (a barra classica do Windows 10/ExplorerPatcher tem a area de notificacao com largura).
pub fn barra_vazia() -> bool {
    let principal = super::bandeja::barra_explorer();
    if principal.is_null() {
        return false;
    }
    struct Achado {
        xaml: bool,
        bandeja: i32,
    }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let a = unsafe { &mut *(l as *mut Achado) };
        let c = super::janelas::classe(h);
        if c.contains("ContentBridge") || c.contains("SiteBridge") {
            a.xaml = true;
        } else if c == "TrayNotifyWnd" {
            let mut r: RECT = unsafe { std::mem::zeroed() };
            unsafe { GetWindowRect(h, &mut r) };
            a.bandeja = r.right - r.left;
        }
        1
    }
    let mut a = Achado { xaml: false, bandeja: -1 };
    unsafe { EnumChildWindows(principal, Some(cb), (&raw mut a) as LPARAM) };
    !a.xaml && a.bandeja == 0
}

/// Arquivo que diz "o Explorer foi reiniciado pelo Taskbar Z agora": o Explorer novo roda as
/// entradas de inicializacao do Windows e reabriria o Taskbar Z logo depois de o usuario sair.
pub fn marca_reinicio_explorer() -> std::path::PathBuf {
    pasta().join("explorer-reiniciado.flag")
}

/// Depois de devolver a barra: espera o Explorer redesenhar e, se ela ficou vazia, reinicia o
/// Explorer (a unica coisa que recria a barra XAML). Chamar so sem o Taskbar Z rodando: o
/// Shell_TrayWnd proprio da bandeja confundiria o Explorer novo.
pub fn reparar_barra_vazia() {
    for _ in 0..15 {
        if !barra_vazia() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let principal = super::bandeja::barra_explorer();
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(principal, &mut pid) };
    if pid == 0 {
        return;
    }
    log("barra do Windows voltou vazia (Explorer descartou o XAML): reiniciando o Explorer");
    let _ = std::fs::create_dir_all(pasta());
    let _ = std::fs::write(marca_reinicio_explorer(), b"1");
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !h.is_null() {
            TerminateProcess(h, 1);
            CloseHandle(h);
        }
    }
    // O Windows reabre o shell sozinho (AutoRestartShell); se nao reabrir em 5 s, abre.
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let nova = super::bandeja::barra_explorer();
        let mut p = 0u32;
        unsafe { GetWindowThreadProcessId(nova, &mut p) };
        if !nova.is_null() && p != pid {
            return;
        }
    }
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let _ = std::process::Command::new(format!("{windir}\\explorer.exe")).spawn();
}

pub fn barra_windows_escondida() -> bool {
    sentinela().exists()
}
