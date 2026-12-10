//! Estado e acoes do sistema para os menus da barra: energia, rede, projecao, tema, teclado,
//! icones da bandeja, lixeira, desligar e autostart.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Devices::Display::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::core::GUID;
use windows_sys::Win32::Globalization::*;
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC, NL_NETWORK_CONNECTIVITY_HINT, NetworkConnectivityLevelHintLocalAccess, NetworkConnectivityLevelHintNone, SOCKADDR_IN};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Power::*;
use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
use windows_sys::Win32::System::Shutdown::{EWX_LOGOFF, ExitWindowsEx, LockWorkStation};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::*;

// ---------------------------------------------------------------- energia

#[derive(Clone)]
pub struct Plano {
    pub guid: GUID,
    pub nome: String,
    pub ativo: bool,
}

pub fn planos_energia() -> Vec<Plano> {
    let mut ativo_ptr: *mut GUID = null_mut();
    let ativo = unsafe {
        if PowerGetActiveScheme(null_mut(), &mut ativo_ptr) == 0 && !ativo_ptr.is_null() {
            let g = *ativo_ptr;
            LocalFree(ativo_ptr.cast());
            Some(g)
        } else {
            None
        }
    };
    let mut v = Vec::new();
    for i in 0.. {
        let mut g: GUID = unsafe { std::mem::zeroed() };
        let mut tam = size_of::<GUID>() as u32;
        if unsafe { PowerEnumerate(null_mut(), null(), null(), ACCESS_SCHEME, i, (&raw mut g).cast(), &mut tam) } != 0 {
            break;
        }
        let mut buf = [0u16; 256];
        let mut n = (buf.len() * 2) as u32;
        unsafe { PowerReadFriendlyName(null_mut(), &g, null(), null(), buf.as_mut_ptr().cast(), &mut n) };
        let mesmo = ativo.is_some_and(|a| a.data1 == g.data1 && a.data2 == g.data2 && a.data3 == g.data3 && a.data4 == g.data4);
        v.push(Plano { guid: g, nome: de_wide(&buf), ativo: mesmo });
    }
    v
}

pub fn definir_plano(g: &GUID) {
    unsafe { PowerSetActiveScheme(null_mut(), g) };
}

/// (tem bateria, na tomada, porcentagem)
pub fn bateria() -> (bool, bool, u8) {
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    unsafe { GetSystemPowerStatus(&mut s) };
    (s.BatteryFlag & 128 == 0 && s.BatteryFlag != 255, s.ACLineStatus == 1, s.BatteryLifePercent.min(100))
}

pub fn dormir() {
    unsafe { SetSuspendState(false, false, false) };
}

pub fn bloquear() {
    unsafe { LockWorkStation() };
}

pub fn sair_da_conta() {
    unsafe { ExitWindowsEx(EWX_LOGOFF, 0) };
}

pub fn confirmar(titulo: &str, texto: &str) -> bool {
    let (t, m) = (wide(titulo), wide(texto));
    unsafe { MessageBoxW(null_mut(), m.as_ptr(), t.as_ptr(), MB_OKCANCEL | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND) == IDOK }
}

pub fn reiniciar() {
    if confirmar(crate::i18n::tr("Reiniciar"), crate::i18n::tr("Reiniciar o computador agora?")) {
        abrir_com("shutdown.exe", "/r /t 0");
    }
}

pub fn desligar() {
    if confirmar(crate::i18n::tr("Desligar"), crate::i18n::tr("Desligar o computador agora?")) {
        abrir_com("shutdown.exe", "/s /t 0");
    }
}

// ---------------------------------------------------------------- rede

#[derive(Clone, Debug, Default)]
pub struct Rede {
    pub conectada: bool,
    /// Adaptador ligado mas sem acesso a internet (cabo do modem fora, Wi-Fi sem rota...).
    pub sem_internet: bool,
    pub wifi: bool,
    pub nome: String,
    pub ip: String,
}

pub fn rede() -> Rede {
    let mut tam: u32 = 32 * 1024;
    let mut buf = vec![0u8; tam as usize];
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut r = unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, null(), buf.as_mut_ptr().cast(), &mut tam) };
    if r == ERROR_BUFFER_OVERFLOW {
        buf = vec![0u8; tam as usize];
        r = unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, null(), buf.as_mut_ptr().cast(), &mut tam) };
    }
    if r != 0 {
        return Rede::default();
    }
    let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !p.is_null() {
        let a = unsafe { &*p };
        // Conectada de verdade = operando e com gateway (descarta VPN parada, Hyper-V, loopback).
        if a.OperStatus == 1 && a.IfType != 24 && !a.FirstGatewayAddress.is_null() {
            let nome = unsafe { super::de_wide(std::slice::from_raw_parts(a.FriendlyName, 256)) };
            let mut ip = String::new();
            let mut u = a.FirstUnicastAddress;
            while !u.is_null() {
                let ua = unsafe { &*u };
                let sa = ua.Address.lpSockaddr;
                if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                    let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                    let b = unsafe { sin.sin_addr.S_un.S_un_b };
                    ip = format!("{}.{}.{}.{}", b.s_b1, b.s_b2, b.s_b3, b.s_b4);
                    break;
                }
                u = ua.Next;
            }
            return Rede { conectada: true, sem_internet: !tem_internet(), wifi: a.IfType == 71, nome, ip };
        }
        p = a.Next;
    }
    Rede::default()
}

fn arquivo_rede_desligada() -> std::path::PathBuf {
    crate::config::pasta().join("rede-desligada.txt")
}

/// A rede foi desligada pelo Taskbar Z (e ainda nao religada)?
pub fn rede_desligada() -> bool {
    arquivo_rede_desligada().exists()
}

/// Desliga (ou religa) os adaptadores de rede conectados, como o botao do adaptador em
/// Configuracoes. Desligar um adaptador pede administrador (UAC). Os nomes desligados ficam
/// guardados para o religar devolver exatamente os mesmos.
pub fn alternar_rede() {
    let arq = arquivo_rede_desligada();
    if let Ok(t) = std::fs::read_to_string(&arq) {
        let nomes: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let cmd = nomes.iter().map(|n| format!("netsh interface set interface name=\"{n}\" admin=enabled")).collect::<Vec<_>>().join(" & ");
        if !cmd.is_empty() && super::abrir_admin_oculto("cmd.exe", &format!("/c {cmd}")) {
            let _ = std::fs::remove_file(&arq);
        }
        return;
    }
    let nomes = adaptadores_conectados();
    if nomes.is_empty() {
        return;
    }
    let cmd = nomes.iter().map(|n| format!("netsh interface set interface name=\"{n}\" admin=disabled")).collect::<Vec<_>>().join(" & ");
    if super::abrir_admin_oculto("cmd.exe", &format!("/c {cmd}")) {
        let _ = std::fs::create_dir_all(crate::config::pasta());
        let _ = std::fs::write(&arq, nomes.join("\r\n"));
    }
}

/// Nomes (FriendlyName) dos adaptadores fisicos/Wi-Fi com gateway, os que levam a internet.
fn adaptadores_conectados() -> Vec<String> {
    let mut tam: u32 = 32 * 1024;
    let mut buf = vec![0u8; tam as usize];
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut r = unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, null(), buf.as_mut_ptr().cast(), &mut tam) };
    if r == ERROR_BUFFER_OVERFLOW {
        buf = vec![0u8; tam as usize];
        r = unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, null(), buf.as_mut_ptr().cast(), &mut tam) };
    }
    let mut v = Vec::new();
    if r != 0 {
        return v;
    }
    let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !p.is_null() {
        let a = unsafe { &*p };
        if a.OperStatus == 1 && a.IfType != 24 && !a.FirstGatewayAddress.is_null() {
            v.push(unsafe { super::de_wide(std::slice::from_raw_parts(a.FriendlyName, 256)) });
        }
        p = a.Next;
    }
    v
}

/// O que o proprio Windows acha da conectividade (o mesmo do icone da bandeja dele).
fn tem_internet() -> bool {
    let mut h: NL_NETWORK_CONNECTIVITY_HINT = unsafe { std::mem::zeroed() };
    if unsafe { GetNetworkConnectivityHint(&mut h) } != 0 {
        return true;
    }
    !matches!(h.ConnectivityLevel, NetworkConnectivityLevelHintNone | NetworkConnectivityLevelHintLocalAccess)
}

// ---------------------------------------------------------------- projecao e tema

pub const PROJ_INTERNO: u32 = 1;
pub const PROJ_DUPLICAR: u32 = 2;
pub const PROJ_ESTENDER: u32 = 4;
pub const PROJ_EXTERNO: u32 = 8;

pub fn projecao_atual() -> u32 {
    let (mut np, mut nm) = (0u32, 0u32);
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_DATABASE_CURRENT, &mut np, &mut nm) != 0 {
            return 0;
        }
        let mut caminhos = vec![std::mem::zeroed::<DISPLAYCONFIG_PATH_INFO>(); np as usize];
        let mut modos = vec![std::mem::zeroed::<DISPLAYCONFIG_MODE_INFO>(); nm as usize];
        let mut topo: DISPLAYCONFIG_TOPOLOGY_ID = 0;
        if QueryDisplayConfig(QDC_DATABASE_CURRENT, &mut np, caminhos.as_mut_ptr(), &mut nm, modos.as_mut_ptr(), &mut topo) != 0 {
            return 0;
        }
        topo as u32
    }
}

pub fn definir_projecao(t: u32) {
    unsafe { SetDisplayConfig(0, null(), 0, null(), SDC_APPLY | t) };
}

pub fn definir_modo_escuro(escuro: bool) {
    let v = if escuro { 0 } else { 1 };
    gravar_dword(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme", v);
    gravar_dword(HKEY_CURRENT_USER, PERSONALIZE, "SystemUsesLightTheme", v);
    let tema = wide("ImmersiveColorSet");
    let mut r = 0usize;
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, tema.as_ptr() as LPARAM, SMTO_ABORTIFHUNG, 200, &mut r) };
}

// ---------------------------------------------------------------- teclado

#[derive(Clone, Debug)]
pub struct Layout {
    pub hkl: isize,
    /// "PT", "US"...
    pub sigla: String,
    pub nome: String,
}

fn info_local(lcid: u32, tipo: u32) -> String {
    let mut buf = [0u16; 128];
    unsafe { GetLocaleInfoW(lcid, tipo, buf.as_mut_ptr(), buf.len() as i32) };
    de_wide(&buf)
}

fn layout_de(hkl: isize) -> Layout {
    let lang = (hkl as usize & 0xFFFF) as u32;
    let pais = info_local(lang, LOCALE_SISO3166CTRYNAME);
    let idioma = info_local(lang, LOCALE_SISO639LANGNAME).to_uppercase();
    // Como o macOS: a sigla do pais quando o idioma e ambiguo (EN-US -> US, PT-BR -> BR).
    let sigla = if pais.is_empty() { idioma } else { pais };
    Layout { hkl, sigla, nome: info_local(lang, LOCALE_SLOCALIZEDDISPLAYNAME) }
}

pub fn layouts() -> Vec<Layout> {
    let n = unsafe { GetKeyboardLayoutList(0, null_mut()) };
    let mut v = vec![null_mut(); n.max(0) as usize];
    unsafe { GetKeyboardLayoutList(n, v.as_mut_ptr()) };
    v.into_iter().map(|h| layout_de(h as isize)).collect()
}

pub fn layout_atual() -> Layout {
    let fg = unsafe { GetForegroundWindow() };
    let tid = unsafe { GetWindowThreadProcessId(fg, null_mut()) };
    layout_de(unsafe { GetKeyboardLayout(tid) } as isize)
}

pub fn definir_layout(alvo: isize, hkl: isize) {
    unsafe { PostMessageW(alvo as HWND, WM_INPUTLANGCHANGEREQUEST, 0, hkl) };
}

// ---------------------------------------------------------------- bandeja

#[derive(Clone, Debug)]
pub struct ItemBandeja {
    pub nome: String,
    /// Caminho do exe (para encerrar e abrir o local).
    pub exe: String,
    /// O que abrir ao clicar (exe ou shell:AppsFolder\AUMID).
    pub abrir: String,
    /// Chave de icone (mesmo formato de `abrir`).
    pub icone: String,
}
/// Processos rodando agora: nome do arquivo (minusculo) -> pid.
pub fn processos() -> std::collections::HashMap<String, u32> {
    let mut s = std::collections::HashMap::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return s;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                s.entry(de_wide(&e.szExeFile).to_lowercase()).or_insert(e.th32ProcessID);
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    s
}
/// Pastas conhecidas que o Windows grava como GUID no caminho do icone da bandeja.
fn expandir_pasta_conhecida(p: &str) -> String {
    let pf = std::env::var("ProgramW6432").or_else(|_| std::env::var("ProgramFiles")).unwrap_or_default();
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_default();
    let win = std::env::var("WINDIR").unwrap_or_default();
    for (guid, raiz) in [
        ("{6D809377-6AF0-444B-8957-A3773F02200E}", pf.clone()),
        ("{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}", pf86),
        ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", win.clone()),
        ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", format!("{win}\\System32")),
        ("{905E63B6-C1BF-494E-B29C-65B732D3D21A}", pf),
    ] {
        if let Some(resto) = p.strip_prefix(guid) {
            return format!("{raiz}{resto}");
        }
    }
    p.to_string()
}

/// Apps com icone na area de notificacao que estao rodando (registro do Windows 11).
/// Um item por app (o registro guarda uma entrada por versao do exe: 3x "NVIDIA Settings"),
/// sem processos do proprio Windows, e com nome/icone do shell para apps empacotados.
pub fn itens_bandeja() -> Vec<ItemBandeja> {
    let base = "Control Panel\\NotifyIconSettings";
    let rodando = processos();
    let win = std::env::var("WINDIR").unwrap_or_default().to_lowercase();
    let mut v: Vec<ItemBandeja> = Vec::new();
    let mut vistos: Vec<String> = Vec::new();
    for k in subchaves(HKEY_CURRENT_USER, base) {
        let chave = format!("{base}\\{k}");
        let Some(exe) = ler_texto(HKEY_CURRENT_USER, &chave, "ExecutablePath") else { continue };
        let exe = expandir_pasta_conhecida(&exe);
        let arquivo = std::path::Path::new(&exe).file_name().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default();
        let Some(&pid) = rodando.get(&arquivo) else { continue };
        let baixo = exe.to_lowercase();
        // Do Windows so fica a Seguranca do Windows (a mesma do print de referencia).
        if arquivo.is_empty() || arquivo.starts_with("taskbarz") || (baixo.starts_with(&win) && arquivo != "securityhealthsystray.exe") {
            continue;
        }
        if vistos.contains(&arquivo) {
            continue;
        }
        vistos.push(arquivo.clone());
        let (nome, abrir) = match super::apps::aumid(pid) {
            Some(a) => {
                let c = super::apps::caminho_app(&a);
                (super::apps::nome_shell(&c).unwrap_or_else(|| nome_do_exe(&exe)), c)
            }
            None => {
                let desc = nome_do_produto(&exe);
                let dica = ler_texto(HKEY_CURRENT_USER, &chave, "InitialTooltip").unwrap_or_default();
                let dica = dica.lines().next().unwrap_or("").trim().to_string();
                // A descricao do exe e estavel; a dica muda ("Steam - synchronizing").
                // A descricao do exe e estavel; a dica muda ("Steam - synchronizing"). So usa a dica
                // quando o exe nao tem descricao.
                let nome = if arquivo == "securityhealthsystray.exe" {
                    crate::i18n::tr("Segurança do Windows").to_string()
                } else if (desc.is_empty() || desc.to_lowercase().ends_with(".exe")) && !dica.is_empty() {
                    dica
                } else {
                    desc
                };
                (nome, exe.clone())
            }
        };
        if v.iter().any(|i| i.nome.eq_ignore_ascii_case(&nome)) {
            continue;
        }
        // O icone da bandeja (IconSnapshot, PNG que o Windows 11 guarda) e o que aparece na
        // barra; o do exe pode ser outro (MSI Afterburner: um ponto).
        let icone = if ler_binario(HKEY_CURRENT_USER, &chave, "IconSnapshot").is_some() { format!("bandeja:{chave}") } else { abrir.clone() };
        v.push(ItemBandeja { nome, exe: exe.clone(), icone, abrir });
    }
    v.sort_by_key(|i| i.nome.to_lowercase());
    v
}
/// Fecha os processos com este nome de exe. Sem orcar: WM_CLOSE em todas as janelas de
/// topo deles, ate as escondidas (o que o app faz ao pedir "Sair" pela bandeja costuma vir
/// daqui). Com orcar: TerminateProcess.
pub fn encerrar_processo(nome: &str, forcar: bool) {
    let alvo = nome.to_lowercase();
    let mut pids: Vec<u32> = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                if de_wide(&e.szExeFile).to_lowercase() == alvo {
                    pids.push(e.th32ProcessID);
                }
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    if forcar {
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
        for pid in pids {
            unsafe {
                let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if !h.is_null() {
                    TerminateProcess(h, 1);
                    CloseHandle(h);
                }
            }
        }
        return;
    }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> windows_sys::core::BOOL {
        let pids = unsafe { &*(l as *const Vec<u32>) };
        let mut p = 0u32;
        unsafe { GetWindowThreadProcessId(h, &mut p) };
        if pids.contains(&p) && unsafe { GetWindow(h, GW_OWNER) }.is_null() {
            unsafe { PostMessageW(h, WM_CLOSE, 0, 0) };
        }
        1
    }
    unsafe { EnumWindows(Some(cb), (&raw const pids) as LPARAM) };
}

// ---------------------------------------------------------------- lixeira

pub fn lixeira_cheia() -> bool {
    let mut i: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
    i.cbSize = size_of::<SHQUERYRBINFO>() as u32;
    unsafe { SHQueryRecycleBinW(null(), &mut i) == 0 && i.i64NumItems > 0 }
}

pub fn esvaziar_lixeira() {
    unsafe { SHEmptyRecycleBinW(null_mut(), null(), 0) };
}

// ---------------------------------------------------------------- autostart

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn autostart() -> bool {
    ler_texto(HKEY_CURRENT_USER, RUN, "TaskbarZ").is_some()
}

pub fn definir_autostart(ligado: bool) {
    let cmd = std::env::current_exe().ok().map(|p| format!("\"{}\"", p.display()));
    gravar_texto(HKEY_CURRENT_USER, RUN, "TaskbarZ", cmd.as_deref().filter(|_| ligado));
}

pub fn painel_emoji() {
    teclas(&[VK_LWIN, VK_OEM_PERIOD]);
}

pub fn menu_iniciar() {
    teclas(&[VK_LWIN]);
}

pub fn busca() {
    teclas(&[VK_LWIN, b'S' as u16]);
}

pub fn central_notificacoes() {
    teclas(&[VK_LWIN, b'N' as u16]);
}

pub fn mostrar_desktop() {
    teclas(&[VK_LWIN, b'D' as u16]);
}

pub fn midia(tecla: u16) {
    teclas(&[tecla]);
}

/// Chave do instalador em "Aplicativos instalados" (HKCU).
pub const DESINSTALAR: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\TaskbarZ";

pub fn remover_registro_desinstalacao() {
    let k = wide(DESINSTALAR);
    unsafe { windows_sys::Win32::System::Registry::RegDeleteTreeW(HKEY_CURRENT_USER, k.as_ptr()) };
}
