//! Instalador do Taskbar Z, por usuario (sem administrador):
//!
//!   TaskbarZ-Setup.exe               pergunta e instala/atualiza
//!   TaskbarZ-Setup.exe --silencioso  atualizacao automatica: sem perguntas
//!
//! Copia o TaskbarZ.exe para %LocalAppData%\Programs\TaskbarZ, cria o atalho no Menu Iniciar,
//! a entrada em "Aplicativos instalados" e abre o Taskbar Z. Na instalacao nova, oferece abrir a
//! pagina do Arke (explorador de arquivos recomendado).
//! Se uma versao estiver aberta, fecha antes (a barra do Windows volta e some de novo).

#![windows_subsystem = "windows"]

use std::path::{Path, PathBuf};
use std::time::Duration;

use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const EXE: &[u8] = include_bytes!(env!("PACOTE_EXE"));
const VERSAO: &str = env!("CARGO_PKG_VERSION");
const CLASSE_PRINCIPAL: &str = "TaskbarZ.Principal";
const DESINSTALAR: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\TaskbarZ";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const ARKE: &str = "https://github.com/Koimsurai/Arke";

fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

fn mensagem(texto: &str, estilo: u32) -> i32 {
    let (t, m) = (wide("Taskbar Z"), wide(texto));
    unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), estilo | MB_SETFOREGROUND | MB_TOPMOST) }
}

fn pasta() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Programs").join("TaskbarZ")
}

fn main() {
    let silencioso = std::env::args().any(|a| a == "--silencioso");
    let destino = pasta();
    let exe = destino.join("TaskbarZ.exe");
    let atualizando = exe.exists();
    if !silencioso {
        let txt = if atualizando {
            format!("Atualizar o Taskbar Z para a versão {VERSAO}?\n\nO Taskbar Z fecha e abre de novo sozinho.")
        } else {
            format!("Instalar o Taskbar Z {VERSAO}?\n\nEle troca a barra de tarefas do Windows por uma barra de menus e uma dock. Para voltar a barra do Windows a qualquer momento: botão direito na barra → Sair do Taskbar Z.")
        };
        if mensagem(&txt, MB_OKCANCEL | MB_ICONQUESTION) != IDOK {
            return;
        }
    }
    match instalar(&destino, atualizando) {
        Ok(()) => {
            abrir(&exe);
            // So agora o servico pode voltar a vigiar: antes, ele abriria o exe dele no
            // intervalo entre o shell antigo sair e o novo subir (duas versoes juntas).
            esperar_shell();
            liberar_servico();
            if !silencioso {
                if atualizando {
                    mensagem(&format!("Taskbar Z atualizado para {VERSAO}."), MB_OK | MB_ICONINFORMATION);
                } else {
                    let txt = "Taskbar Z instalado. Ele abre com o Windows; dá para mudar em Preferências → Geral.\n\nQuer também um Explorador de Arquivos moderno? Recomendamos o Arke, de código aberto. Abrir a página dele?";
                    if mensagem(txt, MB_YESNO | MB_ICONINFORMATION) == IDYES {
                        abrir_pagina(ARKE);
                    }
                }
            }
        }
        Err(e) => {
            // Mesmo no modo silencioso: o usuario precisa saber que ficou sem atualizar.
            mensagem(&format!("Não foi possível instalar o Taskbar Z:\n{e}"), MB_OK | MB_ICONERROR);
            // O shell antigo foi fechado: abre de novo o que estiver la.
            if exe.exists() {
                abrir(&exe);
                esperar_shell();
            }
            liberar_servico();
            // A atualizacao automatica le o codigo para nao dizer "instalado".
            std::process::exit(1);
        }
    }
}

fn instalar(destino: &Path, atualizando: bool) -> Result<(), String> {
    std::fs::create_dir_all(destino).map_err(|e| format!("criar {}: {e}", destino.display()))?;
    if atualizando {
        fechar_shell(&destino.join("TaskbarZ.exe"));
    }
    limpar_antigos(destino);
    gravar(&destino.join("TaskbarZ.exe"), EXE)?;
    limpar_tema_explorer(destino);
    let exe = destino.join("TaskbarZ.exe");
    atalho(&exe);
    registrar(destino, &exe);
    if !atualizando {
        // Instalacao nova: abre com o Windows.
        gravar_texto(RUN, "TaskbarZ", &format!("\"{}\"", exe.display()));
    }
    Ok(())
}

/// Grava ao lado e troca pelo antigo no fim: disco cheio ou falha no meio nao deixa um exe pela
/// metade. Em uso (o servico roda o mesmo exe), o antigo e renomeado antes.
fn gravar(caminho: &Path, dados: &[u8]) -> Result<(), String> {
    let novo = caminho.with_extension("new");
    let erro = |e: std::io::Error| {
        let _ = std::fs::remove_file(&novo);
        format!("gravar {}: {e}", caminho.display())
    };
    std::fs::write(&novo, dados).map_err(erro)?;
    if std::fs::rename(&novo, caminho).is_ok() {
        return Ok(());
    }
    let velho = caminho.with_extension(format!("old-{}", std::process::id()));
    std::fs::rename(caminho, &velho).map_err(erro)?;
    std::fs::rename(&novo, caminho).map_err(|e| {
        let _ = std::fs::rename(&velho, caminho);
        erro(e)
    })
}

/// Restos de atualizacoes anteriores (exes renomeados que ja nao estao em uso).
fn limpar_antigos(destino: &Path) {
    if let Ok(d) = std::fs::read_dir(destino) {
        for e in d.flatten() {
            if e.file_name().to_string_lossy().contains(".old-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Restos do tema do Explorer (removido): a DLL ao lado do exe e as copias que o Explorer
/// carregava. As que ainda estao em uso falham ao apagar e ficam ate o Explorer reiniciar.
fn limpar_tema_explorer(destino: &Path) {
    let _ = std::fs::remove_file(destino.join("taskbarz_explorer.dll"));
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let _ = std::fs::remove_dir_all(PathBuf::from(local).join("TaskbarZ").join("tap"));
    }
}

fn abrir_pagina(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let (op, u) = (wide("open"), wide(url));
    unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// Pede para o shell aberto sair (ele devolve a barra do Windows) e espera ate 8 s.
fn fechar_shell(exe: &Path) {
    let classe = wide(CLASSE_PRINCIPAL);
    let aberto = || !unsafe { FindWindowW(classe.as_ptr(), std::ptr::null()) }.is_null();
    if !aberto() {
        return;
    }
    // --sair tambem avisa o servico para nao reabrir antes da hora.
    let _ = std::process::Command::new(exe).arg("--sair").status();
    for _ in 0..80 {
        if !aberto() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(300));
}

/// Espera o shell novo criar a janela principal (ate 10 s).
fn esperar_shell() {
    let classe = wide(CLASSE_PRINCIPAL);
    for _ in 0..100 {
        if !unsafe { FindWindowW(classe.as_ptr(), std::ptr::null()) }.is_null() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Tira o aviso de "saida intencional" que o --sair deixa para o servico.
fn liberar_servico() {
    let mut sessao = 0u32;
    unsafe { windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId(windows_sys::Win32::System::Threading::GetCurrentProcessId(), &mut sessao) };
    let comum = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| "C:\\ProgramData".into()).join("TaskbarZ");
    let _ = std::fs::remove_file(comum.join(format!("quit-{sessao}.flag")));
}

fn abrir(exe: &Path) {
    let _ = std::process::Command::new(exe).current_dir(exe.parent().unwrap_or(Path::new("."))).spawn();
}

fn gravar_texto(caminho: &str, nome: &str, valor: &str) {
    gravar_valor(caminho, nome, REG_SZ, &wide(valor).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>());
}

fn gravar_dword(caminho: &str, nome: &str, v: u32) {
    gravar_valor(caminho, nome, REG_DWORD, &v.to_le_bytes());
}

fn gravar_valor(caminho: &str, nome: &str, tipo: REG_VALUE_TYPE, dados: &[u8]) {
    let (c, n) = (wide(caminho), wide(nome));
    unsafe {
        let mut k: HKEY = std::ptr::null_mut();
        if RegCreateKeyExW(HKEY_CURRENT_USER, c.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut k, std::ptr::null_mut()) == 0 {
            RegSetValueExW(k, n.as_ptr(), 0, tipo, dados.as_ptr(), dados.len() as u32);
            RegCloseKey(k);
        }
    }
}

/// Entrada em Configuracoes → Aplicativos → Aplicativos instalados.
fn registrar(destino: &Path, exe: &Path) {
    let e = exe.display();
    gravar_texto(DESINSTALAR, "DisplayName", "Taskbar Z");
    gravar_texto(DESINSTALAR, "DisplayVersion", VERSAO);
    gravar_texto(DESINSTALAR, "Publisher", "Taskbar Z");
    gravar_texto(DESINSTALAR, "DisplayIcon", &format!("{e},0"));
    gravar_texto(DESINSTALAR, "InstallLocation", &destino.display().to_string());
    gravar_texto(DESINSTALAR, "UninstallString", &format!("\"{e}\" --desinstalar"));
    gravar_texto(DESINSTALAR, "URLInfoAbout", "https://github.com/asguth/taskbar-z");
    gravar_dword(DESINSTALAR, "NoModify", 1);
    gravar_dword(DESINSTALAR, "NoRepair", 1);
    gravar_dword(DESINSTALAR, "EstimatedSize", (EXE.len() / 1024) as u32);
}

/// Atalho "Taskbar Z" no Menu Iniciar.
fn atalho(exe: &Path) {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    use windows::core::{HSTRING, Interface};
    let Some(menu) = std::env::var_os("APPDATA") else { return };
    let lnk = PathBuf::from(menu).join("Microsoft\\Windows\\Start Menu\\Programs\\Taskbar Z.lnk");
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return };
        let _ = link.SetPath(&HSTRING::from(exe.as_os_str()));
        if let Some(p) = exe.parent() {
            let _ = link.SetWorkingDirectory(&HSTRING::from(p.as_os_str()));
        }
        let _ = link.SetDescription(&HSTRING::from("Barra de menus e dock em Liquid Glass"));
        if let Ok(arquivo) = link.cast::<IPersistFile>() {
            let _ = arquivo.Save(&HSTRING::from(lnk.as_os_str()), true);
        }
    }
}
