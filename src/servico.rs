//! Modo servico: um servico do Windows (LocalSystem) que mantem o Taskbar Z rodando na sessao
//! do usuario logado. Servicos vivem na sessao 0 e nao desenham nada; entao o servico so vigia
//! e, se o shell nao estiver de pe, abre o exe na sessao do console com o token do usuario
//! (o mesmo nivel de um app comum, sem elevacao). Saida pelo menu "Sair" e respeitada ate o
//! proximo logon.

use std::ffi::OsString;
use std::ptr::{null, null_mut};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows_service::service::{
    ServiceAccess, ServiceControl, ServiceControlAccept, ServiceErrorControl, ServiceExitCode, ServiceInfo, ServiceStartType,
    ServiceState, ServiceStatus, ServiceType, SessionChangeReason,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_service::{define_windows_service, service_dispatcher};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{DuplicateTokenEx, SecurityIdentification, TOKEN_ALL_ACCESS, TokenPrimary};
use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows_sys::Win32::System::RemoteDesktop::{WTSGetActiveConsoleSessionId, WTSQueryUserToken};
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW, OpenMutexW, PROCESS_INFORMATION, STARTUPINFOW,
};

use crate::config::{log, pasta_comum};
use crate::win::wide;

pub const NOME: &str = "TaskbarZ";
const SYNCHRONIZE: u32 = 0x0010_0000;

define_windows_service!(ffi_principal, principal);

pub fn rodar() -> i32 {
    match service_dispatcher::start(NOME, ffi_principal) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("--servico so pode ser iniciado pelo Gerenciador de Servicos: {e}");
            1
        }
    }
}

fn principal(_args: Vec<OsString>) {
    if let Err(e) = executar() {
        log(&format!("servico falhou: {e}"));
    }
}

fn flag_saida(sessao: u32) -> std::path::PathBuf {
    pasta_comum().join(format!("quit-{sessao}.flag"))
}

fn executar() -> windows_service::Result<()> {
    let (tx, rx) = mpsc::channel::<()>();
    let tratador = move |ev| match ev {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = tx.send(());
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::SessionChange(p) => {
            if p.reason == SessionChangeReason::SessionLogon {
                let _ = std::fs::remove_file(flag_saida(p.notification.session_id));
            }
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    };
    let status = service_control_handler::register(NOME, tratador)?;
    let estado = |s: ServiceState, aceita: ServiceControlAccept| ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: s,
        controls_accepted: aceita,
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    };
    status.set_service_status(estado(ServiceState::Running, ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN | ServiceControlAccept::SESSION_CHANGE))?;
    let _ = std::fs::create_dir_all(pasta_comum());
    log("servico iniciado");

    let mut aberturas: Vec<Instant> = Vec::new();
    loop {
        if rx.recv_timeout(Duration::from_secs(3)).is_ok() {
            break;
        }
        aberturas.retain(|t| t.elapsed() < Duration::from_secs(120));
        // Caiu 5 vezes em 2 minutos: algo esta errado, para de insistir por um tempo.
        if aberturas.len() >= 5 {
            continue;
        }
        if garantir_shell() {
            aberturas.push(Instant::now());
        }
    }
    status.set_service_status(estado(ServiceState::Stopped, ServiceControlAccept::empty()))?;
    log("servico parado");
    Ok(())
}

/// true = precisou abrir o shell agora.
fn garantir_shell() -> bool {
    let sessao = unsafe { WTSGetActiveConsoleSessionId() };
    if sessao == u32::MAX || flag_saida(sessao).exists() {
        return false;
    }
    let nome = wide(format!("Global\\TaskbarZ.Shell.{sessao}"));
    let m = unsafe { OpenMutexW(SYNCHRONIZE, 0, nome.as_ptr()) };
    if !m.is_null() {
        unsafe { CloseHandle(m) };
        return false;
    }
    abrir_na_sessao(sessao)
}

/// O exe que o shell instalado anotou para esta sessao; sem anotacao, o TaskbarZ.exe ao lado
/// do servico. Roda com o token do usuario (nao como SYSTEM): nao da mais direito a ninguem.
fn exe_do_shell(sessao: u32) -> Option<std::path::PathBuf> {
    let anotado = std::fs::read_to_string(pasta_comum().join(format!("shell-{sessao}.txt"))).ok().map(|s| std::path::PathBuf::from(s.trim()));
    if let Some(p) = anotado.filter(|p| p.is_file() && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("TaskbarZ.exe"))) {
        return Some(p);
    }
    // Pelo nome fixo: o instalador renomeia o exe em uso (TaskbarZ.exe.old-*) ao atualizar.
    std::env::current_exe().ok().map(|e| e.with_file_name("TaskbarZ.exe"))
}

fn abrir_na_sessao(sessao: u32) -> bool {
    let Some(exe) = exe_do_shell(sessao) else { return false };
    unsafe {
        let mut token: HANDLE = null_mut();
        if WTSQueryUserToken(sessao, &mut token) == 0 {
            return false; // ninguem logado (tela de login)
        }
        let mut primario: HANDLE = null_mut();
        let ok = DuplicateTokenEx(token, TOKEN_ALL_ACCESS, null(), SecurityIdentification, TokenPrimary, &mut primario);
        CloseHandle(token);
        if ok == 0 {
            return false;
        }
        let mut ambiente = null_mut();
        CreateEnvironmentBlock(&mut ambiente, primario, 0);
        let mut desktop = wide("winsta0\\default");
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = size_of::<STARTUPINFOW>() as u32;
        si.lpDesktop = desktop.as_mut_ptr();
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let mut linha = wide(format!("\"{}\" --do-servico", exe.display()));
        let app = wide(&exe);
        let criado = CreateProcessAsUserW(primario, app.as_ptr(), linha.as_mut_ptr(), null(), null(), 0, CREATE_UNICODE_ENVIRONMENT, ambiente, null(), &si, &mut pi);
        if !ambiente.is_null() {
            DestroyEnvironmentBlock(ambiente);
        }
        CloseHandle(primario);
        if criado != 0 {
            CloseHandle(pi.hThread);
            CloseHandle(pi.hProcess);
            log(&format!("servico abriu o shell na sessao {sessao}"));
            true
        } else {
            false
        }
    }
}

// ---------------------------------------------------------------- instalar / remover

pub fn instalar() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mgr = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE).map_err(|e| e.to_string())?;
    let info = ServiceInfo {
        name: NOME.into(),
        display_name: "Taskbar Z".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe,
        launch_arguments: vec!["--servico".into()],
        dependencies: vec![],
        account_name: None,
        account_password: None,
    };
    let svc = mgr.create_service(&info, ServiceAccess::CHANGE_CONFIG | ServiceAccess::START).map_err(|e| e.to_string())?;
    let _ = svc.set_description("Mantém a barra Taskbar Z rodando na sessão do usuário.");
    svc.start::<&str>(&[]).map_err(|e| e.to_string())?;
    log("servico instalado");
    Ok(())
}

pub fn remover() -> Result<(), String> {
    let mgr = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).map_err(|e| e.to_string())?;
    let svc = mgr.open_service(NOME, ServiceAccess::STOP | ServiceAccess::DELETE | ServiceAccess::QUERY_STATUS).map_err(|e| e.to_string())?;
    let _ = svc.stop();
    svc.delete().map_err(|e| e.to_string())?;
    log("servico removido");
    Ok(())
}

pub fn instalado() -> bool {
    estado().is_some()
}

/// "Rodando", "Parado"... ou None se nao instalado.
pub fn estado() -> Option<String> {
    let mgr = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).ok()?;
    let svc = mgr.open_service(NOME, ServiceAccess::QUERY_STATUS).ok()?;
    let s = svc.query_status().ok()?;
    Some(
        match s.current_state {
            ServiceState::Running => "Rodando",
            ServiceState::Stopped => "Parado",
            ServiceState::StartPending => "Iniciando",
            ServiceState::StopPending => "Parando",
            _ => "Pausado",
        }
        .into(),
    )
}
