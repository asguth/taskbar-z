//! Mouse Hider embutido (portado de github.com/asguth/mouse-hider, MIT).
//! Esconde o cursor do sistema depois de alguns segundos sem uso e o traz de volta no
//! primeiro movimento. Mesmo motor do app original: laco de 50 ms com GetLastInputInfo,
//! SetSystemCursor transparente e sentinela em disco para restaurar depois de um crash.

pub mod atalho;
pub mod cursor;
pub mod ocioso;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

use crate::config::{log, pasta};
use ocioso::Acao;

static ATIVO: AtomicBool = AtomicBool::new(false);
static SEGUNDOS: AtomicU32 = AtomicU32::new(5);
static INICIADO: AtomicBool = AtomicBool::new(false);
/// Marca (em ticks) do esconder pelo atalho; None = nao ha esconder manual valendo.
static MANUAL: Mutex<Option<u32>> = Mutex::new(None);

fn manual() -> std::sync::MutexGuard<'static, Option<u32>> {
    MANUAL.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn ticks() -> u32 {
    unsafe { GetTickCount() }
}

pub fn ocioso_ms() -> u32 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return 0;
    }
    ocioso::desde(ticks(), info.dwTime)
}

/// Aplica a config (chamado na abertura e a cada recarga). Inicia a thread na primeira vez.
pub fn configurar(ativo: bool, segundos: u32) {
    ATIVO.store(ativo, Ordering::SeqCst);
    SEGUNDOS.store(segundos.clamp(1, 3600), Ordering::SeqCst);
    if !ativo {
        cancelar_manual();
        cursor::restaurar();
    }
    if !INICIADO.swap(true, Ordering::SeqCst) {
        cursor::restaurar_se_ficou_escondido();
        let t = std::thread::Builder::new()
            .name("mouse-hider".into())
            .spawn(|| loop {
                tique();
                std::thread::park_timeout(espera());
            })
            .expect("thread do mouse hider");
        let _ = LINHA.set(t.thread().clone());
    } else if let Some(t) = LINHA.get() {
        t.unpark();
    }
}

static LINHA: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();

/// Quanto dormir ate o proximo tique: escondido, 50 ms (volta no primeiro movimento); visivel,
/// so ate a hora de esconder (no maximo 1 s), em vez de olhar 20 vezes por segundo.
fn espera() -> Duration {
    if !ATIVO.load(Ordering::SeqCst) {
        return Duration::from_secs(3600); // ligar acorda a linha (configurar)
    }
    if cursor::escondido() || manual().is_some() {
        return Duration::from_millis(50);
    }
    let falta = (SEGUNDOS.load(Ordering::SeqCst) * 1000).saturating_sub(ocioso_ms());
    Duration::from_millis(falta.clamp(50, 1000) as u64)
}

pub fn ativo() -> bool {
    ATIVO.load(Ordering::SeqCst)
}

fn tique() {
    let agora = ticks();
    let ocioso_ms = ocioso_ms();
    let pausado = !ATIVO.load(Ordering::SeqCst);
    let limite = SEGUNDOS.load(Ordering::SeqCst);
    let manual_ativo = {
        let mut marca = manual();
        if marca.is_some_and(|m| ocioso::manual_expirou(agora, ocioso_ms, m)) {
            *marca = None;
        }
        marca.is_some()
    };
    match ocioso::decidir(pausado, manual_ativo, ocioso_ms, limite) {
        Acao::Esconder => cursor::esconder(),
        Acao::Mostrar if cursor::escondido() => cursor::restaurar(),
        Acao::Mostrar => {}
    }
}

/// Atalho global: esconde na hora, sem esperar a contagem.
pub fn esconder_agora() {
    if !ativo() {
        return;
    }
    *manual() = Some(ticks());
    cursor::esconder();
    // Acorda a linha: escondido, ela precisa olhar o mouse a cada 50 ms.
    if let Some(t) = LINHA.get() {
        t.unpark();
    }
    log("cursor escondido pelo atalho");
}

pub fn cancelar_manual() {
    *manual() = None;
}

// --- sentinela de crash: existe enquanto o cursor esta escondido ---

fn caminho_sentinela() -> std::path::PathBuf {
    pasta().join("cursor-hidden.flag")
}

pub fn sentinela_existe() -> bool {
    caminho_sentinela().exists()
}

pub fn definir_sentinela(ligada: bool) {
    let r = if ligada {
        std::fs::create_dir_all(pasta()).and_then(|_| std::fs::write(caminho_sentinela(), b"1"))
    } else if sentinela_existe() {
        std::fs::remove_file(caminho_sentinela())
    } else {
        Ok(())
    };
    if let Err(e) = r {
        log(&format!("falha na sentinela do cursor: {e}"));
    }
}
