//! Tema Liquid Glass proprio do Taskbar Z para o Explorador de Arquivos: fundo de acrilico
//! (ou Mica) atras da janela inteira, modo escuro, cantos redondos e borda fina de vidro. Tudo pelo DWM, de fora
//! do Explorer (sem injetar nada nele): quando o tema e desligado ou o Taskbar Z sai, cada
//! janela volta ao padrao.

use std::collections::HashSet;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::BOOL;

use crate::config::{EfeitoExplorer, ExplorerTema};

const COR_PADRAO: u32 = 0xFFFF_FFFF; // DWMWA_COLOR_DEFAULT

fn definir(h: HWND, atributo: DWMWINDOWATTRIBUTE, valor: u32) {
    unsafe { DwmSetWindowAttribute(h, atributo as u32, (&raw const valor).cast(), 4) };
}

/// Janelas do Explorador de Arquivos abertas agora.
fn janelas() -> Vec<HWND> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        if unsafe { IsWindowVisible(h) } != 0 && super::janelas::classe(h) == "CabinetWClass" {
            unsafe { (*(l as *mut Vec<HWND>)).push(h) };
        }
        1
    }
    let mut v: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(cb), (&raw mut v) as LPARAM) };
    v
}

fn aplicar(h: HWND, t: &ExplorerTema) {
    definir(h, DWMWA_USE_IMMERSIVE_DARK_MODE, t.escuro as u32);
    let fundo = match t.efeito {
        EfeitoExplorer::Mica => 2,
        EfeitoExplorer::Acrilico | EfeitoExplorer::Personalizado => 3,
        EfeitoExplorer::MicaAlt => 4,
    };
    definir(h, DWMWA_SYSTEMBACKDROP_TYPE, fundo);
    definir(h, DWMWA_WINDOW_CORNER_PREFERENCE, if t.cantos_redondos { 2 } else { 3 });
    // Aro de vidro: cinza claro no escuro, quase branco no claro (o DWM nao aceita alfa aqui).
    let borda = if !t.borda_vidro {
        COR_PADRAO
    } else if t.efeito == EfeitoExplorer::Personalizado {
        // Aro na cor do material, clareado (COLORREF = 0x00BBGGRR).
        let [r, g, b] = t.material_cor.map(|c| (c as u32 + (255 - c as u32) * 2 / 5).min(255));
        (b << 16) | (g << 8) | r
    } else if t.escuro {
        0x0058_5858
    } else {
        0x00E8_E8E8
    };
    definir(h, DWMWA_BORDER_COLOR, borda);
}

fn reverter(h: HWND) {
    // Tudo como o Windows deixa: modo de cor do sistema, material automatico, canto e borda padrao.
    definir(h, DWMWA_USE_IMMERSIVE_DARK_MODE, super::sistema_escuro() as u32);
    definir(h, DWMWA_SYSTEMBACKDROP_TYPE, 0);
    definir(h, DWMWA_WINDOW_CORNER_PREFERENCE, 0);
    definir(h, DWMWA_BORDER_COLOR, COR_PADRAO);
}

/// Mantem o tema nas janelas do Explorer. `feitas` lembra quem ja recebeu os atributos do DWM
/// do tema atual (refeitos quando a config muda); `injetadas`, quem ja tem a DLL ligada. A DLL
/// le a config sozinha e liga/desliga o tema por conta propria, entao cada janela e ligada uma
/// vez so: reconectar a cada mudanca abria outra sessao de diagnostico e derrubava o tema
/// (o Explorer so aguenta uma).
#[derive(Default)]
pub struct TemaExplorer {
    feitas: HashSet<isize>,
    injetadas: HashSet<isize>,
    atual: Option<ExplorerTema>,
}

impl TemaExplorer {
    pub fn atualizar(&mut self, t: &ExplorerTema) {
        if !t.ativo {
            self.desligar();
            return;
        }
        if self.atual.as_ref() != Some(t) {
            self.feitas.clear();
            self.atual = Some(t.clone());
        }
        let abertas = janelas();
        self.feitas.retain(|h| abertas.contains(&(*h as HWND)));
        self.injetadas.retain(|h| abertas.contains(&(*h as HWND)));
        let mut novas = Vec::new();
        for h in abertas {
            if self.feitas.insert(h as isize) {
                aplicar(h, t);
            }
            if self.injetadas.insert(h as isize) {
                let mut pid = 0u32;
                unsafe { GetWindowThreadProcessId(h, &mut pid) };
                if pid != 0 && !novas.contains(&pid) {
                    novas.push(pid);
                }
            }
        }
        for pid in novas {
            injetar(pid);
        }
    }

    pub fn desligar(&mut self) {
        if self.atual.take().is_some() {
            for h in janelas() {
                reverter(h);
            }
        }
        // `injetadas` fica: a DLL continua nas janelas e religa sozinha quando o tema voltar.
        self.feitas.clear();
    }
}

impl Drop for TemaExplorer {
    fn drop(&mut self) {
        self.desligar();
    }
}

// ---------------------------------------------------------------- tema por dentro (XAML)

/// CLSID do TAP em explorer-tap/src/lib.rs.
const CLSID_TAP: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x6a1d5c3e_7b2f_4e8a_9c41_2d7e5f3a8b90);

/// Carrega a DLL do tema (taskbarz_explorer.dll) dentro do Explorer pela API de diagnostico
/// XAML do proprio Windows: ela deixa transparentes a faixa de comandos, a barra de navegacao,
/// Inicio, Galeria e detalhes. Cada janela nova do Explorer abre uma conexao nova; tenta logo
/// e de novo depois, quando o XAML da janela ja subiu.
pub fn injetar(pid: u32) {
    std::thread::spawn(move || {
        for espera in [300u64, 1500, 4000] {
            std::thread::sleep(std::time::Duration::from_millis(espera));
            let _g = TRAVA.lock();
            if let Err(e) = injetar_agora(pid) {
                crate::config::log(&format!("tema do Explorer: {e}"));
                return;
            }
        }
    });
}

static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());

type Ixde = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, windows_sys::core::GUID, *const u16) -> i32;

fn injetar_agora(pid: u32) -> Result<(), String> {
    use super::wide;
    let nova = copia_da_dll()?;
    // Uma versao so da DLL por Explorer: duas versoes no mesmo processo se atrapalham. Se ja
    // ha uma (de antes de atualizar o Taskbar Z), as janelas novas continuam ligadas a ela
    // (senao abririam sem tema); a nova entra quando o Explorer reiniciar.
    let nome = nova.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let dll = match modulos(pid).into_iter().find(|m| m.contains("taskbarz_explorer-") && !m.ends_with(&nome)) {
        Some(antiga) => {
            static AVISADO: std::sync::Once = std::sync::Once::new();
            AVISADO.call_once(|| crate::config::log(&format!("tema do Explorer: usando a versao ja carregada ({antiga}) ate o Explorer reiniciar")));
            std::path::PathBuf::from(antiga)
        }
        None => nova,
    };
    let dll_w = wide(&dll);
    let vazio = wide("");
    let mut ligadas = 0;
    // O WinUI 3 das janelas do Explorer so aceita conexao de dentro do processo. Entao a DLL
    // entra pelo XAML do sistema (o da barra do Windows, sem mexer nele: "carregador") e, de
    // dentro, liga o WinUI 3 de cada janela.
    let dados = wide("carregador");
    for (modulo, prefixo) in [("windows.ui.xaml.dll", "VisualDiagConnection")] {
        let Some(f) = funcao_ixde(pid, modulo) else { continue };
        for i in 1..=32 {
            let nome = wide(&format!("{prefixo}{i}"));
            let hr = unsafe { f(nome.as_ptr(), pid, vazio.as_ptr(), dll_w.as_ptr(), CLSID_TAP, dados.as_ptr()) };
            if hr >= 0 {
                ligadas += 1;
            } else if hr != 0x8007_0490u32 as i32 {
                crate::config::log(&format!("tema do Explorer: {prefixo}{i} falhou {hr:#x}"));
            }
        }
    }
    if ligadas > 0 {
        crate::config::log(&format!("tema do Explorer: {ligadas} conexao(oes) XAML no pid {pid}"));
    }
    Ok(())
}

/// Caminhos (minusculos) dos modulos carregados no processo.
fn modulos(pid: u32) -> Vec<String> {
    use windows_sys::Win32::System::ProcessStatus::*;
    use windows_sys::Win32::System::Threading::*;
    let mut v = Vec::new();
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        if p.is_null() {
            return v;
        }
        let mut mods = vec![std::ptr::null_mut(); 1024];
        let mut usados = 0u32;
        if K32EnumProcessModulesEx(p, mods.as_mut_ptr(), (mods.len() * size_of::<usize>()) as u32, &mut usados, LIST_MODULES_64BIT) != 0 {
            for &m in mods.iter().take(usados as usize / size_of::<usize>()) {
                let mut buf = [0u16; 1024];
                let n = K32GetModuleFileNameExW(p, m, buf.as_mut_ptr(), buf.len() as u32) as usize;
                v.push(String::from_utf16_lossy(&buf[..n]).to_lowercase());
            }
        }
        CloseHandle(p);
    }
    v
}

/// InitializeXamlDiagnosticsEx do mesmo XAML que o Explorer carregou (o caminho vem dos
/// modulos do processo dele).
fn funcao_ixde(pid: u32, modulo: &str) -> Option<Ixde> {
    use windows_sys::Win32::System::LibraryLoader::*;
    use windows_sys::Win32::System::ProcessStatus::*;
    use windows_sys::Win32::System::Threading::*;
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        if p.is_null() {
            return None;
        }
        let mut mods = vec![std::ptr::null_mut(); 1024];
        let mut usados = 0u32;
        let ok = K32EnumProcessModulesEx(p, mods.as_mut_ptr(), (mods.len() * size_of::<usize>()) as u32, &mut usados, LIST_MODULES_64BIT);
        let mut caminho = None;
        if ok != 0 {
            for &m in mods.iter().take(usados as usize / size_of::<usize>()) {
                let mut buf = [0u16; 1024];
                let n = K32GetModuleFileNameExW(p, m, buf.as_mut_ptr(), buf.len() as u32) as usize;
                let c = String::from_utf16_lossy(&buf[..n]);
                let baixo = c.to_lowercase();
                if baixo.ends_with(&format!("\\{modulo}")) {
                    // Ha dois Microsoft.UI.Xaml.dll no Explorer: o dos controles WinUI 2 e o do
                    // WinUI 3 (Windows App Runtime), que e o que tem a arvore da janela.
                    let winui3 = baixo.contains("windowsappruntime");
                    if caminho.is_none() || winui3 {
                        caminho = Some(c);
                    }
                    if winui3 {
                        break;
                    }
                }
            }
        }
        CloseHandle(p);
        let caminho = caminho?;
        let h = LoadLibraryExW(super::wide(&caminho).as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH);
        if h.is_null() {
            crate::config::log(&format!("tema do Explorer: nao carregou {caminho}"));
            return None;
        }
        let f = GetProcAddress(h, c"InitializeXamlDiagnosticsEx".as_ptr().cast())?;
        Some(std::mem::transmute::<_, Ixde>(f))
    }
}

/// Algum Explorer aberto ainda esta com uma versao anterior da DLL do tema (o Taskbar Z foi
/// atualizado e o Explorer nao reiniciou)? As correcoes novas so entram depois de reiniciar.
pub fn versao_antiga_carregada() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let Ok(meta) = std::fs::metadata(exe.with_file_name("taskbarz_explorer.dll")) else { return false };
    let carimbo = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let atual = format!("taskbarz_explorer-{carimbo}-{}.dll", meta.len());
    let mut pids: Vec<u32> = Vec::new();
    let barra = unsafe { FindWindowW(super::wide("Shell_TrayWnd").as_ptr(), std::ptr::null()) };
    for h in janelas().into_iter().chain((!barra.is_null()).then_some(barra)) {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        if pid != 0 && !pids.contains(&pid) {
            pids.push(pid);
        }
    }
    pids.into_iter().any(|p| modulos(p).iter().any(|m| m.contains("taskbarz_explorer-") && !m.ends_with(&atual)))
}

/// Reinicia o Explorer (barra do Windows e janelas de pastas) para ele carregar a DLL nova.
pub fn reiniciar_explorer() {
    use std::os::windows::process::CommandExt;
    const SEM_JANELA: u32 = 0x0800_0000;
    let _ = std::process::Command::new("taskkill.exe").args(["/f", "/im", "explorer.exe"]).creation_flags(SEM_JANELA).status();
    std::thread::sleep(std::time::Duration::from_millis(800));
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let _ = std::process::Command::new(format!("{windir}\\explorer.exe")).spawn();
}

/// Copia a DLL para %LocalAppData%\TaskbarZ\tap com nome por versao: a que o Explorer ja
/// carregou fica presa ate ele fechar, e um build novo nao briga com ela.
fn copia_da_dll() -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let origem = exe.with_file_name("taskbarz_explorer.dll");
    let meta = std::fs::metadata(&origem).map_err(|_| format!("{} nao encontrada", origem.display()))?;
    let carimbo = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let pasta = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("sem LOCALAPPDATA")?).join("TaskbarZ").join("tap");
    let _ = std::fs::create_dir_all(&pasta);
    let destino = pasta.join(format!("taskbarz_explorer-{carimbo}-{}.dll", meta.len()));
    if !destino.exists() {
        std::fs::copy(&origem, &destino).map_err(|e| e.to_string())?;
        // Copias de versoes anteriores: apaga as que nenhum Explorer esta usando (as em uso
        // falham ao apagar e ficam para a proxima).
        if let Ok(d) = std::fs::read_dir(&pasta) {
            for e in d.flatten() {
                if e.path() != destino && e.file_name().to_string_lossy().starts_with("taskbarz_explorer-") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
    Ok(destino)
}
