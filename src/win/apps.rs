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

/// O que esta fixado na barra de tarefas do Windows ("Fixar na barra de tarefas" do Iniciar e
/// dos atalhos), na ordem de la. Vem do valor binario Taskband\Favorites: um byte de versao e,
/// para cada item, o tamanho (u32) e a lista de IDs do shell (ITEMIDLIST). Cada item vira o
/// caminho que a dock usa: shell:AppsFolder\<AUMID> para apps da Store, o .lnk para o resto.
pub fn fixados_do_windows() -> Option<Vec<String>> {
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{SHCreateItemFromIDList, SIGDN_DESKTOPABSOLUTEPARSING};
    const APPS: &str = "::{4234D49B-0245-4DF3-B780-3893943456E1}\\";
    let blob = super::ler_binario(
        windows_sys::Win32::System::Registry::HKEY_CURRENT_USER,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband",
        "Favorites",
    )?;
    let mut v = Vec::new();
    let mut pos = 1usize;
    while pos + 4 <= blob.len() {
        let tam = u32::from_le_bytes([blob[pos], blob[pos + 1], blob[pos + 2], blob[pos + 3]]) as usize;
        // Lista valida: cabe no blob e termina com o 0x0000 do fim do ITEMIDLIST.
        if tam < 4 || pos + 4 + tam > blob.len() || blob[pos + 4 + tam - 2] != 0 || blob[pos + 4 + tam - 1] != 0 {
            pos += 1; // separador entre itens (varia entre versoes do Windows)
            continue;
        }
        let lista: Vec<u8> = blob[pos + 4..pos + 4 + tam].to_vec();
        pos += 4 + tam;
        let nome = unsafe {
            let Ok(item) = SHCreateItemFromIDList::<IShellItem>(lista.as_ptr() as *const ITEMIDLIST) else { continue };
            let Ok(p) = item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) else { continue };
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const c_void));
            s
        };
        if nome.is_empty() {
            continue;
        }
        let caminho = if nome.len() > APPS.len() && nome[..APPS.len()].eq_ignore_ascii_case(APPS) { caminho_app(&nome[APPS.len()..]) } else { nome };
        if !v.contains(&caminho) {
            v.push(caminho);
        }
    }
    Some(v)
}
