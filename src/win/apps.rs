//! Apps empacotados (Microsoft Store/MSIX: WhatsApp, Terminal, Calculadora...). O exe deles mora
//! em WindowsApps, sem icone nem descricao uteis; o certo e usar o AppUserModelID e pedir nome e
//! icone ao shell pelo caminho `shell:AppsFolder\<AUMID>`.

use std::ffi::c_void;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
use windows::core::PCWSTR;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

use super::wide;

/// AUMID do processo, se ele for um app empacotado.
pub fn aumid(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut n = buf.len() as u32;
        let r = GetApplicationUserModelId(h, &mut n, buf.as_mut_ptr());
        CloseHandle(h);
        (r == 0 && n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
    }
}

/// Caminho que o ShellExecute abre e que da o icone do app empacotado.
pub fn caminho_app(aumid: &str) -> String {
    format!("shell:AppsFolder\\{aumid}")
}

/// Nome que o Iniciar mostra ("WhatsApp", "Terminal").
pub fn nome_shell(caminho: &str) -> Option<String> {
    let w = wide(caminho);
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None).ok()?;
        let p = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s.filter(|s| !s.is_empty())
    }
}
