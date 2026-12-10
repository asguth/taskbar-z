//! Atualizacao automatica pelas releases do GitHub: le a ultima release, compara com a versao
//! deste exe e, se for mais nova, baixa o instalador (TaskbarZ-Setup-*.exe) e roda em modo
//! silencioso. O instalador fecha o Taskbar Z, troca os arquivos e abre a versao nova.
//!
//! O download usa o curl.exe que vem no Windows 10/11 (sem pilha HTTP propria no exe).

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::log;

pub const REPO: &str = "asguth/taskbar-z";
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
const SEM_JANELA: u32 = 0x0800_0000; // CREATE_NO_WINDOW

#[derive(Clone, Debug)]
pub struct Release {
    pub versao: String,
    pub instalador: String,
}

/// Pasta da instalacao por usuario (a mesma que o instalador usa).
pub fn pasta_instalacao() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Programs").join("TaskbarZ")
}

/// Este exe e o instalado (e nao um build de desenvolvimento em target\...)?
pub fn instalado() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let norm = |p: PathBuf| p.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string();
    exe.parent().map(|p| norm(p.to_path_buf())) == Some(norm(pasta_instalacao()))
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let sistema = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\System32\\curl.exe";
    let saida = std::process::Command::new(sistema)
        .args(["-sSfL", "--max-time", "120", "-H", "User-Agent: TaskbarZ-atualizador", "-H", "Accept: application/vnd.github+json"])
        .args(args)
        .creation_flags(SEM_JANELA)
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !saida.status.success() {
        return Err(String::from_utf8_lossy(&saida.stderr).trim().to_string());
    }
    Ok(saida.stdout)
}

/// A release marcada como "latest" no GitHub.
pub fn ultima() -> Result<Release, String> {
    let corpo = curl(&[&format!("https://api.github.com/repos/{REPO}/releases/latest")])?;
    let j: serde_json::Value = serde_json::from_slice(&corpo).map_err(|e| format!("resposta invalida: {e}"))?;
    let tag = j["tag_name"].as_str().ok_or("release sem tag")?;
    let instalador = j["assets"]
        .as_array()
        .and_then(|a| {
            a.iter().find_map(|x| {
                let nome = x["name"].as_str()?.to_lowercase();
                (nome.starts_with("taskbarz-setup") && nome.ends_with(".exe")).then(|| x["browser_download_url"].as_str().map(str::to_string))?
            })
        })
        .ok_or("release sem instalador")?;
    Ok(Release { versao: tag.trim_start_matches('v').to_string(), instalador })
}

/// "1.2.3-beta.2" -> ([1,2,3], Some("beta.2")).
fn partes(v: &str) -> (Vec<u64>, Option<String>) {
    let v = v.trim().trim_start_matches('v');
    let (num, pre) = match v.split_once('-') {
        Some((n, p)) => (n, Some(p.to_string())),
        None => (v, None),
    };
    (num.split('.').map(|x| x.parse().unwrap_or(0)).collect(), pre)
}

/// `a` e mais nova que `b`? Semver simplificado: numeros, e sem sufixo vence com sufixo.
pub fn mais_nova(a: &str, b: &str) -> bool {
    let (na, pa) = partes(a);
    let (nb, pb) = partes(b);
    for i in 0..na.len().max(nb.len()) {
        let (x, y) = (na.get(i).copied().unwrap_or(0), nb.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    match (pa, pb) {
        (None, Some(_)) => true,
        (Some(_), None) | (None, None) => false,
        (Some(x), Some(y)) => {
            // Compara pedaco a pedaco: numeros como numeros ("beta.10" > "beta.9").
            let (xs, ys): (Vec<&str>, Vec<&str>) = (x.split('.').collect(), y.split('.').collect());
            for i in 0..xs.len().max(ys.len()) {
                match (xs.get(i), ys.get(i)) {
                    (Some(p), Some(q)) if p != q => {
                        return match (p.parse::<u64>(), q.parse::<u64>()) {
                            (Ok(m), Ok(n)) => m > n,
                            _ => p > q,
                        };
                    }
                    (Some(_), None) => return true,
                    (None, Some(_)) => return false,
                    _ => {}
                }
            }
            false
        }
    }
}

/// A release mais nova que esta, se houver.
pub fn verificar() -> Result<Option<Release>, String> {
    let r = ultima()?;
    Ok(mais_nova(&r.versao, VERSAO).then_some(r))
}

/// Baixa o instalador e o roda em modo silencioso (ele fecha este processo).
pub fn instalar(r: &Release) -> Result<(), String> {
    let destino = std::env::temp_dir().join(format!("TaskbarZ-Setup-{}.exe", r.versao));
    let destino_txt = destino.to_string_lossy().to_string();
    curl(&["-o", &destino_txt, &r.instalador])?;
    if std::fs::metadata(&destino).map(|m| m.len()).unwrap_or(0) < 100 * 1024 {
        return Err("download incompleto".into());
    }
    log(&format!("atualizacao: instalando {} ({})", r.versao, destino.display()));
    // Instalador Inno Setup: sem janelas, sem perguntas, sem reiniciar.
    std::process::Command::new(&destino)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"])
        .spawn()
        .map_err(|e| format!("abrir o instalador: {e}"))?;
    Ok(())
}

// ---------------------------------------------------------------- em segundo plano

static OCUPADO: AtomicBool = AtomicBool::new(false);

/// Situacao mostrada nas Preferencias.
#[derive(Clone, Debug, PartialEq)]
pub enum Estado {
    Parado,
    Verificando,
    EmDia,
    Disponivel(Release),
    Baixando(String),
    Erro(String),
}

impl PartialEq for Release {
    fn eq(&self, o: &Self) -> bool {
        self.versao == o.versao
    }
}

pub static ESTADO: Mutex<Estado> = Mutex::new(Estado::Parado);

fn definir(e: Estado) {
    *ESTADO.lock().unwrap() = e;
}

pub fn estado() -> Estado {
    ESTADO.lock().unwrap().clone()
}

/// Verifica numa thread; com `instalar_se_houver`, ja baixa e instala.
pub fn verificar_em_fundo(instalar_se_houver: bool) {
    if OCUPADO.swap(true, Ordering::SeqCst) {
        return;
    }
    definir(Estado::Verificando);
    std::thread::spawn(move || {
        let r = verificar();
        match r {
            Ok(None) => definir(Estado::EmDia),
            Ok(Some(rel)) if instalar_se_houver => {
                definir(Estado::Baixando(rel.versao.clone()));
                if let Err(e) = instalar(&rel) {
                    log(&format!("atualizacao: {e}"));
                    definir(Estado::Erro(e));
                }
            }
            Ok(Some(rel)) => {
                log(&format!("atualizacao: {} disponivel", rel.versao));
                definir(Estado::Disponivel(rel));
            }
            Err(e) => {
                log(&format!("atualizacao: {e}"));
                definir(Estado::Erro(e));
            }
        }
        OCUPADO.store(false, Ordering::SeqCst);
    });
}

/// Baixa e instala a release ja encontrada.
pub fn instalar_em_fundo(rel: Release) {
    if OCUPADO.swap(true, Ordering::SeqCst) {
        return;
    }
    definir(Estado::Baixando(rel.versao.clone()));
    std::thread::spawn(move || {
        if let Err(e) = instalar(&rel) {
            log(&format!("atualizacao: {e}"));
            definir(Estado::Erro(e));
        }
        OCUPADO.store(false, Ordering::SeqCst);
    });
}

#[cfg(test)]
mod testes {
    use super::mais_nova;

    #[test]
    fn versoes() {
        assert!(mais_nova("0.1.0", "0.1.0-beta"));
        assert!(mais_nova("0.1.1-beta", "0.1.0"));
        assert!(mais_nova("0.1.0-beta.2", "0.1.0-beta"));
        assert!(mais_nova("0.1.0-beta.10", "0.1.0-beta.9"));
        assert!(mais_nova("0.1.0-rc", "0.1.0-beta"));
        assert!(!mais_nova("0.1.0-beta", "0.1.0-beta"));
        assert!(!mais_nova("0.0.9", "0.1.0-beta"));
        assert!(mais_nova("v1.0.0", "0.9.9"));
    }
}
