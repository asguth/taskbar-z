//! Taskbar Z: troca a barra de tarefas do Windows por uma barra de menus no topo e uma dock,
//! em vidro estilo Liquid Glass, pensada para multi-monitor.
//!
//!   TaskbarZ.exe                     o shell (barra + dock)
//!   TaskbarZ.exe --config            janela de Preferencias
//!   TaskbarZ.exe --servico           roda como servico do Windows (chamado pelo SCM)
//!   TaskbarZ.exe --instalar-servico  instala o servico (administrador)
//!   TaskbarZ.exe --remover-servico   remove o servico (administrador)
//!   TaskbarZ.exe --desinstalar       remove a copia instalada (chamado por Aplicativos instalados)
//!   TaskbarZ.exe --restaurar         devolve a barra do Windows e o cursor (emergencia)
//!   TaskbarZ.exe --makeicon [ico]    gera assets/TaskbarZ.ico a partir do logo em codigo

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod atualizacao;
mod config;
mod gfx;
mod i18n;
mod icones;
mod logo;
mod mouse_hider;
mod preferencias;
mod servico;
mod shell;
mod win;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let tem = |a: &str| args.iter().any(|x| x == a);

    if let Some(i) = args.iter().position(|a| a == "--makeicon") {
        let destino = args.get(i + 1).map_or("assets/TaskbarZ.ico", String::as_str);
        if let Some(p) = std::path::Path::new(destino).parent() {
            let _ = std::fs::create_dir_all(p);
        }
        std::fs::write(destino, logo::ico()).expect("gravar o .ico");
        let png = std::path::Path::new(destino).with_extension("png");
        let _ = std::fs::write(png, logo::png(512));
        return;
    }

    // Idioma da interface antes de qualquer janela ou aviso (o servico roda como SYSTEM: fica de fora).
    if !tem("--servico") {
        let _ = config::Config::carregar();
    }

    let codigo = if tem("--servico") {
        servico::rodar()
    } else if tem("--instalar-servico") {
        resultado(servico::instalar(), i18n::tr("Serviço do Taskbar Z instalado e iniciado."))
    } else if tem("--remover-servico") {
        resultado(servico::remover(), i18n::tr("Serviço do Taskbar Z removido."))
    } else if tem("--config") {
        // Reaberta depois de atualizar: espera a janela antiga liberar a trava de janela unica.
        if let Some(i) = args.iter().position(|a| a == "--reiniciar")
            && let Some(pid) = args.get(i + 1).and_then(|p| p.parse::<u32>().ok())
        {
            esperar_sair(pid);
        }
        preferencias::rodar()
    } else if tem("--sair") {
        // Fecha o shell que estiver rodando, pelo caminho normal (restaura tudo). Com o servico
        // instalado, avisa para ele nao reabrir ate o proximo logon.
        if servico::instalado() {
            let _ = std::fs::create_dir_all(config::pasta_comum());
            let _ = std::fs::write(shell::arquivo_saida_intencional(), b"1");
        }
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            let h = FindWindowW(win::wide(shell::CLASSE_PRINCIPAL).as_ptr(), std::ptr::null());
            if !h.is_null() {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
        }
        0
    } else if tem("--desinstalar") {
        desinstalar()
    } else if tem("--antes-de-desinstalar") {
        // Limpeza sem apagar arquivos (para um desinstalador externo chamar antes de apagar).
        limpar_antes_de_desinstalar();
        0
    } else if tem("--restaurar") {
        win::appbar::restaurar_barra_windows();
        mouse_hider::cursor::restaurar();
        win::appbar::reparar_barra_vazia();
        0
    } else if let Some(i) = args.iter().position(|a| a == "--reparar-barra") {
        // Chamado pelo shell ao sair: espera ele fechar e, se a barra do Windows voltou vazia,
        // reinicia o Explorer.
        if let Some(pid) = args.get(i + 1).and_then(|p| p.parse::<u32>().ok()) {
            esperar_sair(pid);
        }
        win::appbar::reparar_barra_vazia();
        0
    } else {
        // "Abrir com o Windows" so checa se o valor existe: uma build de dev que ligou a opcao
        // deixava o logon abrindo o exe antigo. A copia instalada retoma o valor para si.
        if atualizacao::instalado() && win::sistema::autostart() {
            win::sistema::definir_autostart(true);
        }
        if let Some(i) = args.iter().position(|a| a == "--reiniciar")
            && let Some(pid) = args.get(i + 1).and_then(|p| p.parse::<u32>().ok())
        {
            esperar_sair(pid);
        }
        if tem("--do-servico") {
            shell::VEIO_DO_SERVICO.store(true, std::sync::atomic::Ordering::SeqCst);
            ambiente_do_usuario();
        }
        shell::rodar()
    };
    std::process::exit(codigo);
}

/// Fecha o shell (ele devolve a barra do Windows), restaura cursor, tira o servico e a
/// inicializacao com o Windows. Nao apaga arquivos.
fn limpar_antes_de_desinstalar() {
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let h = FindWindowW(win::wide(shell::CLASSE_PRINCIPAL).as_ptr(), std::ptr::null());
        if !h.is_null() {
            PostMessageW(h, WM_CLOSE, 0, 0);
            for _ in 0..50 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if FindWindowW(win::wide(shell::CLASSE_PRINCIPAL).as_ptr(), std::ptr::null()).is_null() {
                    break;
                }
            }
        }
    }
    win::appbar::restaurar_barra_windows();
    mouse_hider::cursor::restaurar();
    if servico::instalado()
        && let Ok(exe) = std::env::current_exe()
    {
        win::abrir_admin(&exe.to_string_lossy(), "--remover-servico");
    }
    if win::sistema::autostart() {
        win::sistema::definir_autostart(false);
    }
}

/// Desinstalacao (entrada em Aplicativos instalados, gravada pelo instalador antigo).
fn desinstalar() -> i32 {
    if !win::sistema::confirmar(i18n::tr("Desinstalar o Taskbar Z"), i18n::tr("Remover o Taskbar Z deste computador? A barra do Windows volta ao normal.")) {
        return 1;
    }
    // Fecha o shell (restaura a barra do Windows).
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let h = FindWindowW(win::wide(shell::CLASSE_PRINCIPAL).as_ptr(), std::ptr::null());
        if !h.is_null() {
            PostMessageW(h, WM_CLOSE, 0, 0);
            for _ in 0..50 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if FindWindowW(win::wide(shell::CLASSE_PRINCIPAL).as_ptr(), std::ptr::null()).is_null() {
                    break;
                }
            }
        }
    }
    win::appbar::restaurar_barra_windows();
    if servico::instalado() {
        if let Ok(exe) = std::env::current_exe() {
            win::abrir_admin(&exe.to_string_lossy(), "--remover-servico");
        }
    }
    if win::sistema::autostart() {
        win::sistema::definir_autostart(false);
    }
    win::sistema::remover_registro_desinstalacao();
    if let Some(menu) = std::env::var_os("APPDATA") {
        let _ = std::fs::remove_file(std::path::PathBuf::from(menu).join("Microsoft\\Windows\\Start Menu\\Programs\\Taskbar Z.lnk"));
    }
    // A pasta (com este exe) some depois que o processo termina.
    let pasta = atualizacao::pasta_instalacao();
    let cmd = format!("/c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", pasta.display());
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("cmd.exe").raw_arg(cmd).creation_flags(0x0800_0000).current_dir(std::env::temp_dir()).spawn();
    0
}

fn resultado(r: Result<(), String>, ok: &str) -> i32 {
    let (titulo, texto, codigo) = match r {
        Ok(()) => ("Taskbar Z", ok.to_string(), 0),
        Err(e) => ("Taskbar Z", i18n::trf("Não deu certo: {}", &[&e]), 1),
    };
    win::sistema::confirmar(titulo, &texto);
    preferencias::avisar_shell();
    codigo
}

/// Aberto pelo servico, o processo pode herdar o ambiente do SYSTEM (APPDATA do perfil do
/// sistema): config no lugar errado e apps abertos pela dock com ambiente errado. Refaz o
/// ambiente a partir do token do proprio processo (que ja e o do usuario).
fn ambiente_do_usuario() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::TOKEN_QUERY;
    use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | 0x0002 | 0x0004, &mut token) == 0 {
            return;
        }
        let mut bloco = std::ptr::null_mut();
        if CreateEnvironmentBlock(&mut bloco, token, 0) != 0 && !bloco.is_null() {
            let mut p = bloco as *const u16;
            loop {
                let mut n = 0;
                while *p.add(n) != 0 {
                    n += 1;
                }
                if n == 0 {
                    break;
                }
                let par = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
                if let Some((k, v)) = par.split_once('=')
                    && !k.is_empty()
                {
                    std::env::set_var(k, v);
                }
                p = p.add(n + 1);
            }
            DestroyEnvironmentBlock(bloco);
        }
        CloseHandle(token);
    }
}

/// "Reiniciar o Taskbar Z": a nova instancia espera a antiga liberar o mutex.
fn esperar_sair(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};
    const SYNCHRONIZE: u32 = 0x0010_0000;
    unsafe {
        let h = OpenProcess(SYNCHRONIZE, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, 5000);
            CloseHandle(h);
        }
    }
}
