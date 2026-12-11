//! Chamadas soltas do Win32: texto largo, monitores, registro, processos, teclas e acoes.

pub mod appbar;
pub mod apps;
pub mod assinc;
pub mod audio;
pub mod bandeja;
pub mod explorer;
pub mod icones;
pub mod janelas;
pub mod sistema;

use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::core::BOOL;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::config::log;

pub fn wide(texto: impl AsRef<OsStr>) -> Vec<u16> {
    texto.as_ref().encode_wide().chain(Some(0)).collect()
}

pub fn de_wide(buf: &[u16]) -> String {
    let fim = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..fim])
}

// ---------------------------------------------------------------- abrir coisas

fn shell(verbo: &str, alvo: &str, args: &str) -> bool {
    let (v, a, p) = (wide(verbo), wide(alvo), wide(args));
    let r = unsafe { ShellExecuteW(null_mut(), v.as_ptr(), a.as_ptr(), if args.is_empty() { null() } else { p.as_ptr() }, null(), SW_SHOWNORMAL) };
    let ok = (r as isize) > 32;
    if !ok {
        log(&format!("falha ao abrir {alvo} {args} (codigo {})", r as isize));
    }
    ok
}

/// Abre um arquivo, programa, pasta ou URI (ms-settings:, shell:...).
pub fn abrir(alvo: &str) -> bool {
    shell("open", alvo, "")
}

pub fn abrir_com(alvo: &str, args: &str) -> bool {
    shell("open", alvo, args)
}

pub fn abrir_admin(alvo: &str, args: &str) -> bool {
    shell("runas", alvo, args)
}

/// Como administrador e sem janela (netsh e afins): so aparece o pedido do UAC.
pub fn abrir_admin_oculto(alvo: &str, args: &str) -> bool {
    let (v, a, p) = (wide("runas"), wide(alvo), wide(args));
    let r = unsafe { ShellExecuteW(null_mut(), v.as_ptr(), a.as_ptr(), p.as_ptr(), null(), SW_HIDE) };
    let ok = (r as isize) > 32;
    if !ok {
        log(&format!("falha ao abrir (admin) {alvo} {args} (codigo {})", r as isize));
    }
    ok
}

/// Explorer com o arquivo selecionado.
pub fn mostrar_na_pasta(caminho: &str) {
    abrir_com("explorer.exe", &format!("/select,\"{caminho}\""));
}

/// Aperta uma combinacao (todas as teclas descem em ordem e sobem ao contrario).
pub fn teclas(vks: &[u16]) {
    let mut entradas: Vec<INPUT> = Vec::new();
    let mk = |vk: u16, solta: bool| {
        let mut i: INPUT = unsafe { std::mem::zeroed() };
        i.r#type = INPUT_KEYBOARD;
        i.Anonymous.ki = KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if solta { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 };
        i
    };
    for &vk in vks {
        entradas.push(mk(vk, false));
    }
    for &vk in vks.iter().rev() {
        entradas.push(mk(vk, true));
    }
    unsafe { SendInput(entradas.len() as u32, entradas.as_ptr(), size_of::<INPUT>() as i32) };
}

// ---------------------------------------------------------------- monitores

#[derive(Clone)]
pub struct Monitor {
    pub hmon: isize,
    pub rect: RECT,
    pub trabalho: RECT,
    pub nome: String,
    pub principal: bool,
    pub escala: f32,
}

pub fn monitores() -> Vec<Monitor> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l as *mut Vec<Monitor>) };
        let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(h, (&raw mut info).cast()) } != 0 {
            let (mut dx, mut dy) = (96u32, 96u32);
            unsafe { GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
            v.push(Monitor {
                hmon: h as isize,
                rect: info.monitorInfo.rcMonitor,
                trabalho: info.monitorInfo.rcWork,
                nome: de_wide(&info.szDevice),
                principal: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                escala: dx as f32 / 96.0,
            });
        }
        1
    }
    let mut v: Vec<Monitor> = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(cb), (&raw mut v) as LPARAM) };
    v.sort_by_key(|m| (!m.principal, m.rect.left, m.rect.top));
    v
}

/// Nome legivel do monitor ("DELL E1913"), via EnumDisplayDevices do adaptador -> monitor.
pub fn nome_amigavel_monitor(dispositivo: &str) -> String {
    if let Some(n) = nome_edid(dispositivo) {
        return n;
    }
    let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
    dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
    let d = wide(dispositivo);
    if unsafe { EnumDisplayDevicesW(d.as_ptr(), 0, &mut dd, 0) } != 0 {
        let s = de_wide(&dd.DeviceString);
        if !s.is_empty() && s != "Generic PnP Monitor" && s != "Monitor PnP genérico" {
            return s;
        }
    }
    dispositivo.trim_start_matches("\\\\.\\").to_string()
}

/// Nome do monitor gravado no EDID ("LG ULTRAWIDE"), casando o \\.\DISPLAYn da fonte com o alvo.
fn nome_edid(dispositivo: &str) -> Option<String> {
    use windows_sys::Win32::Devices::Display::*;
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != 0 {
            return None;
        }
        let mut caminhos = vec![std::mem::zeroed::<DISPLAYCONFIG_PATH_INFO>(); np as usize];
        let mut modos = vec![std::mem::zeroed::<DISPLAYCONFIG_MODE_INFO>(); nm as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, caminhos.as_mut_ptr(), &mut nm, modos.as_mut_ptr(), null_mut()) != 0 {
            return None;
        }
        for c in &caminhos[..np as usize] {
            let mut fonte: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
            fonte.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            fonte.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            fonte.header.adapterId = c.sourceInfo.adapterId;
            fonte.header.id = c.sourceInfo.id;
            if DisplayConfigGetDeviceInfo(&mut fonte.header) != 0 || !de_wide(&fonte.viewGdiDeviceName).eq_ignore_ascii_case(dispositivo) {
                continue;
            }
            let mut alvo: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
            alvo.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            alvo.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            alvo.header.adapterId = c.targetInfo.adapterId;
            alvo.header.id = c.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut alvo.header) == 0 {
                let n = de_wide(&alvo.monitorFriendlyDeviceName);
                if !n.is_empty() {
                    return Some(n);
                }
            }
        }
    }
    None
}

pub fn cursor() -> POINT {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    p
}

pub fn dentro(r: &RECT, p: POINT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}

// ---------------------------------------------------------------- processos

pub fn exe_do_pid(pid: u32) -> Option<String> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n) };
    unsafe { CloseHandle(h) };
    (ok != 0).then(|| String::from_utf16_lossy(&buf[..n as usize]))
}

/// "Descricao do arquivo" do exe (ex. "Google Chrome"); cai no nome do arquivo.
pub fn nome_do_exe(caminho: &str) -> String {
    info_versao(caminho, "FileDescription").unwrap_or_else(|| nome_do_arquivo(caminho))
}

/// "Nome do produto" ("MSI Afterburner", "Wallpaper Engine"), melhor que a descricao em apps
/// antigos; ignora o generico do Windows.
pub fn nome_do_produto(caminho: &str) -> String {
    info_versao(caminho, "ProductName")
        .filter(|p| !p.contains("Operating System") && !p.contains("Sistema Operacional"))
        .unwrap_or_else(|| nome_do_exe(caminho))
}

fn info_versao(caminho: &str, campo: &str) -> Option<String> {
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let w = wide(caminho);
    let tam = unsafe { GetFileVersionInfoSizeW(w.as_ptr(), null_mut()) };
    if tam > 0 {
        let mut dados = vec![0u8; tam as usize];
        if unsafe { GetFileVersionInfoW(w.as_ptr(), 0, tam, dados.as_mut_ptr().cast()) } != 0 {
            // Primeira traducao disponivel.
            let mut ptr: *mut c_void = null_mut();
            let mut n = 0u32;
            let trans = wide("\\VarFileInfo\\Translation");
            if unsafe { VerQueryValueW(dados.as_ptr().cast(), trans.as_ptr(), &mut ptr, &mut n) } != 0 && n >= 4 {
                let (lang, cp) = unsafe { (*(ptr as *const u16), *(ptr as *const u16).add(1)) };
                let q = wide(format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\{campo}"));
                let mut p2: *mut c_void = null_mut();
                let mut n2 = 0u32;
                if unsafe { VerQueryValueW(dados.as_ptr().cast(), q.as_ptr(), &mut p2, &mut n2) } != 0 && n2 > 1 {
                    let s = unsafe { std::slice::from_raw_parts(p2 as *const u16, n2 as usize) };
                    let s = de_wide(s).trim().to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
    }
    None
}

fn nome_do_arquivo(caminho: &str) -> String {
    let base = std::path::Path::new(caminho).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut c = base.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(base)
}

// ---------------------------------------------------------------- registro (HKCU)

fn abrir_chave(raiz: HKEY, caminho: &str, acesso: u32, criar: bool) -> Option<HKEY> {
    let mut chave: HKEY = null_mut();
    let c = wide(caminho);
    let r = unsafe {
        if criar {
            RegCreateKeyExW(raiz, c.as_ptr(), 0, null(), 0, acesso, null(), &mut chave, null_mut())
        } else {
            RegOpenKeyExW(raiz, c.as_ptr(), 0, acesso, &mut chave)
        }
    };
    (r == 0).then_some(chave)
}

pub fn ler_dword(raiz: HKEY, caminho: &str, nome: &str) -> Option<u32> {
    let mut v = 0u32;
    let mut n = 4u32;
    let (c, nm) = (wide(caminho), wide(nome));
    let r = unsafe { RegGetValueW(raiz, c.as_ptr(), nm.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut v).cast(), &mut n) };
    (r == 0).then_some(v)
}

pub fn gravar_dword(raiz: HKEY, caminho: &str, nome: &str, v: u32) -> bool {
    let Some(k) = abrir_chave(raiz, caminho, KEY_SET_VALUE, true) else { return false };
    let nm = wide(nome);
    let r = unsafe { RegSetValueExW(k, nm.as_ptr(), 0, REG_DWORD, (&raw const v).cast(), 4) };
    unsafe { RegCloseKey(k) };
    r == 0
}

pub fn ler_texto(raiz: HKEY, caminho: &str, nome: &str) -> Option<String> {
    let mut buf = vec![0u16; 2048];
    let mut n = (buf.len() * 2) as u32;
    let (c, nm) = (wide(caminho), wide(nome));
    let r = unsafe {
        RegGetValueW(raiz, c.as_ptr(), if nome.is_empty() { null() } else { nm.as_ptr() }, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND, null_mut(), buf.as_mut_ptr().cast(), &mut n)
    };
    (r == 0).then(|| de_wide(&buf))
}

pub fn gravar_texto(raiz: HKEY, caminho: &str, nome: &str, v: Option<&str>) -> bool {
    let Some(k) = abrir_chave(raiz, caminho, KEY_SET_VALUE, true) else { return false };
    let nm = wide(nome);
    let r = match v {
        Some(v) => {
            let d = wide(v);
            unsafe { RegSetValueExW(k, nm.as_ptr(), 0, REG_SZ, d.as_ptr().cast(), (d.len() * 2) as u32) }
        }
        None => unsafe { RegDeleteValueW(k, nm.as_ptr()) },
    };
    unsafe { RegCloseKey(k) };
    r == 0
}

/// Valor binario (REG_BINARY) inteiro.
pub fn ler_binario(raiz: HKEY, caminho: &str, nome: &str) -> Option<Vec<u8>> {
    let (c, nm) = (wide(caminho), wide(nome));
    let mut n = 0u32;
    unsafe {
        if RegGetValueW(raiz, c.as_ptr(), nm.as_ptr(), RRF_RT_REG_BINARY, null_mut(), null_mut(), &mut n) != 0 || n == 0 {
            return None;
        }
        let mut v = vec![0u8; n as usize];
        (RegGetValueW(raiz, c.as_ptr(), nm.as_ptr(), RRF_RT_REG_BINARY, null_mut(), v.as_mut_ptr().cast(), &mut n) == 0).then_some(v)
    }
}

/// Nomes das subchaves.
pub fn subchaves(raiz: HKEY, caminho: &str) -> Vec<String> {
    let Some(k) = abrir_chave(raiz, caminho, KEY_READ, false) else { return Vec::new() };
    let mut v = Vec::new();
    for i in 0.. {
        let mut buf = [0u16; 256];
        let mut n = buf.len() as u32;
        let r = unsafe { RegEnumKeyExW(k, i, buf.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) };
        if r != 0 {
            break;
        }
        v.push(String::from_utf16_lossy(&buf[..n as usize]));
    }
    unsafe { RegCloseKey(k) };
    v
}

pub const PERSONALIZE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";

pub fn sistema_escuro() -> bool {
    ler_dword(HKEY_CURRENT_USER, PERSONALIZE, "SystemUsesLightTheme").is_some_and(|v| v == 0)
}

pub fn apps_escuros() -> bool {
    ler_dword(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme").is_some_and(|v| v == 0)
}

/// Liga o processo em DPI por monitor (v2): cada barra nitida no proprio monitor.
pub fn dpi_por_monitor() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub fn hora_local() -> windows_sys::Win32::Foundation::SYSTEMTIME {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    t
}
