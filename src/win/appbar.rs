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
        if c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd" {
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
    let principal = unsafe { FindWindowW(super::wide("Shell_TrayWnd").as_ptr(), std::ptr::null()) };
    if principal.is_null() {
        return;
    }
    if !sentinela().exists() {
        let mut d = dados(principal as isize);
        let anterior = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) } as u32;
        let _ = std::fs::create_dir_all(pasta());
        let _ = std::fs::write(sentinela(), anterior.to_string());
        let mut d = dados(principal as isize);
        d.lParam = ABS_AUTOHIDE as LPARAM;
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
        log(&format!("barra do Windows escondida (estado anterior {anterior})"));
    }
    for b in barras_windows() {
        sumir(b);
    }
}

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
    if c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd" {
        sumir(hwnd);
    }
}

pub fn restaurar_barra_windows() {
    let principal = unsafe { FindWindowW(super::wide("Shell_TrayWnd").as_ptr(), std::ptr::null()) };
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
}

pub fn barra_windows_escondida() -> bool {
    sentinela().exists()
}
