//! Janelas de aplicativo (as que a barra do Windows mostraria), foco, ativar e minimizar.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::*;
use windows_sys::core::BOOL;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{de_wide, exe_do_pid};

#[derive(Clone, Debug)]
pub struct Janela {
    pub hwnd: isize,
    pub titulo: String,
    /// Caminho do exe em minusculas.
    pub exe: String,
    pub minimizada: bool,
    pub monitor: isize,
    /// AppUserModelID quando e app empacotado (Store/MSIX).
    pub aumid: Option<String>,
}

fn h(x: isize) -> HWND {
    x as HWND
}

pub fn classe(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn titulo(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn camuflada(hwnd: HWND) -> bool {
    let mut v = 0u32;
    unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut v).cast(), 4) == 0 && v != 0 }
}

pub fn pid(hwnd: HWND) -> u32 {
    let mut p = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut p) };
    p
}

/// Exe dono da janela. Apps UWP vivem dentro do ApplicationFrameHost: o exe real e o da
/// CoreWindow filha.
pub fn exe_da_janela(hwnd: HWND) -> String {
    exe_do_pid(pid_real(hwnd)).unwrap_or_default().to_lowercase()
}

/// Pid do processo dono de verdade (para UWP, o da CoreWindow filha, nao o do ApplicationFrameHost).
pub fn pid_real(hwnd: HWND) -> u32 {
    let p = pid(hwnd);
    let exe = exe_do_pid(p).unwrap_or_default();
    if exe.to_lowercase().ends_with("applicationframehost.exe") {
        unsafe extern "system" fn cb(filha: HWND, l: LPARAM) -> BOOL {
            if classe(filha) == "Windows.UI.Core.CoreWindow" {
                unsafe { *(l as *mut HWND) = filha };
                return 0;
            }
            1
        }
        let mut achada: HWND = null_mut();
        unsafe { EnumChildWindows(hwnd, Some(cb), (&raw mut achada) as LPARAM) };
        if !achada.is_null() {
            return pid(achada);
        }
    }
    p
}

/// A regra classica do "aparece na barra de tarefas".
pub fn de_app(hwnd: HWND) -> bool {
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return false;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let dono = GetWindow(hwnd, GW_OWNER);
        if ex & WS_EX_APPWINDOW == 0 && (!dono.is_null() || ex & WS_EX_TOOLWINDOW != 0) {
            return false;
        }
        if ex & WS_EX_NOACTIVATE != 0 && ex & WS_EX_APPWINDOW == 0 {
            return false;
        }
    }
    if camuflada(hwnd) || titulo(hwnd).is_empty() {
        return false;
    }
    !matches!(classe(hwnd).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "TaskbarZ.Superficie")
}

thread_local! {
    /// exe e AUMID de cada janela (nao mudam enquanto ela existe): a lista roda a cada 500 ms
    /// e abrir o processo de cada janela toda vez era o grosso do custo. (janela -> pid, exe, aumid)
    static DONOS: std::cell::RefCell<std::collections::HashMap<isize, (u32, String, Option<String>)>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

pub fn listar() -> Vec<Janela> {
    unsafe extern "system" fn cb(hwnd: HWND, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l as *mut Vec<Janela>) };
        if de_app(hwnd) {
            let p = pid(hwnd);
            let (exe, aumid) = DONOS.with(|d| {
                if let Some((pc, exe, aumid)) = d.borrow().get(&(hwnd as isize))
                    && *pc == p
                {
                    return (exe.clone(), aumid.clone());
                }
                let pr = pid_real(hwnd);
                let exe = exe_do_pid(pr).unwrap_or_default().to_lowercase();
                let aumid = super::apps::aumid(pr);
                // App da Store ainda carregando: o dono de verdade aparece depois; nao guarda.
                if !exe.ends_with("applicationframehost.exe") {
                    d.borrow_mut().insert(hwnd as isize, (p, exe.clone(), aumid.clone()));
                }
                (exe, aumid)
            });
            v.push(Janela {
                hwnd: hwnd as isize,
                titulo: titulo(hwnd),
                exe,
                aumid,
                minimizada: unsafe { IsIconic(hwnd) } != 0,
                monitor: unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) } as isize,
            });
        }
        1
    }
    let mut v: Vec<Janela> = Vec::new();
    unsafe { EnumWindows(Some(cb), (&raw mut v) as LPARAM) };
    DONOS.with(|d| d.borrow_mut().retain(|h, _| v.iter().any(|j| j.hwnd == *h)));
    let meu = std::process::id();
    v.retain(|j| pid(h(j.hwnd)) != meu);
    v
}

pub fn foco() -> isize {
    unsafe { GetForegroundWindow() as isize }
}

/// Traz para frente. O Windows so deixa quem recebeu a ultima entrada roubar o foco: como o
/// clique foi na dock, normalmente da; se nao der, o truque do Alt destrava.
pub fn ativar(hwnd: isize) {
    let w = h(hwnd);
    unsafe {
        if IsIconic(w) != 0 {
            ShowWindow(w, SW_RESTORE);
        }
        if SetForegroundWindow(w) == 0 {
            keybd_event(VK_MENU as u8, 0, 0, 0);
            SetForegroundWindow(w);
            keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        BringWindowToTop(w);
    }
}

pub fn minimizar(hwnd: isize) {
    unsafe { ShowWindow(h(hwnd), SW_MINIMIZE) };
}

pub fn maximizar(hwnd: isize) {
    let w = h(hwnd);
    unsafe { ShowWindow(w, if IsZoomed(w) != 0 { SW_RESTORE } else { SW_MAXIMIZE }) };
}

pub fn fechar(hwnd: isize) {
    unsafe { PostMessageW(h(hwnd), WM_CLOSE, 0, 0) };
}

pub fn alternar_sempre_no_topo(hwnd: isize) {
    let w = h(hwnd);
    let topo = unsafe { GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 } & WS_EX_TOPMOST != 0;
    unsafe { SetWindowPos(w, if topo { HWND_NOTOPMOST } else { HWND_TOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE) };
}

pub fn sempre_no_topo(hwnd: isize) -> bool {
    unsafe { GetWindowLongPtrW(h(hwnd), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 }
}

/// Janela em tela cheia de verdade (jogo, video) ocupando o monitor inteiro.
pub fn tela_cheia(hwnd: isize, monitor: &RECT) -> bool {
    let w = h(hwnd);
    if w.is_null() {
        return false;
    }
    let c = classe(w);
    if matches!(c.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") || c.starts_with("TaskbarZ") {
        return false;
    }
    // Maximizada nao e tela cheia (navegador sem barra de titulo maximizado cobre o monitor
    // inteiro quando a barra do Windows esta escondida).
    if unsafe { IsZoomed(w) } != 0 {
        return false;
    }
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(w, &mut r) };
    let estilo = unsafe { GetWindowLongPtrW(w, GWL_STYLE) as u32 };
    r.left <= monitor.left && r.top <= monitor.top && r.right >= monitor.right && r.bottom >= monitor.bottom && estilo & WS_CAPTION != WS_CAPTION
}

/// Icone da propria janela (fallback quando o exe nao da icone).
pub fn icone_da_janela(hwnd: isize) -> isize {
    let w = h(hwnd);
    let mut r: usize = 0;
    unsafe {
        SendMessageTimeoutW(w, WM_GETICON, ICON_BIG as usize, 0, SMTO_ABORTIFHUNG, 50, &mut r);
        if r == 0 {
            r = GetClassLongPtrW(w, GCLP_HICON);
        }
        if r == 0 {
            SendMessageTimeoutW(w, WM_GETICON, ICON_SMALL2 as usize, 0, SMTO_ABORTIFHUNG, 50, &mut r);
        }
    }
    r as isize
}

/// Menu Win32 classico da janela (Bloco de Notas antigo, mmc...). Nulo na maioria dos apps modernos.
pub fn menu(hwnd: isize) -> Option<(isize, Vec<(String, isize)>)> {
    let m = unsafe { GetMenu(h(hwnd)) };
    if m.is_null() || unsafe { IsMenu(m) } == 0 {
        return None;
    }
    let n = unsafe { GetMenuItemCount(m) };
    let mut itens = Vec::new();
    for i in 0..n.max(0) {
        let mut buf = [0u16; 128];
        unsafe { GetMenuStringW(m, i as u32, buf.as_mut_ptr(), buf.len() as i32, MF_BYPOSITION) };
        let sub = unsafe { GetSubMenu(m, i) };
        let texto = de_wide(&buf).replace('&', "");
        if !texto.is_empty() && !sub.is_null() {
            itens.push((texto, sub as isize));
        }
    }
    (!itens.is_empty()).then_some((m as isize, itens))
}

/// Mostra um submenu nativo de outra janela e repassa o comando escolhido para ela.
pub fn abrir_menu_nativo(dono: isize, alvo: isize, sub: isize, x: i32, y: i32) {
    unsafe {
        SetForegroundWindow(h(dono));
        let cmd = TrackPopupMenuEx(sub as HMENU, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN | TPM_NONOTIFY, x, y, h(dono), null_mut());
        PostMessageW(h(dono), WM_NULL, 0, 0);
        if cmd != 0 {
            ativar(alvo);
            PostMessageW(h(alvo), WM_COMMAND, cmd as usize, 0);
        }
    }
}
