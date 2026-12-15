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
    /// Tamanho do instalador em bytes (para a barra de progresso; 0 = desconhecido).
    pub tamanho: u64,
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

/// Instalador de uma release do JSON da API do GitHub.
fn release_de(j: &serde_json::Value) -> Option<Release> {
    let tag = j["tag_name"].as_str()?;
    let (instalador, tamanho) = j["assets"].as_array()?.iter().find_map(|x| {
        let nome = x["name"].as_str()?.to_lowercase();
        (nome.starts_with("taskbarz-setup") && nome.ends_with(".exe")).then(|| x["browser_download_url"].as_str().map(|u| (u.to_string(), x["size"].as_u64().unwrap_or(0))))?
    })?;
    Some(Release { versao: tag.trim_start_matches('v').to_string(), instalador, tamanho })
}

/// A release marcada como "latest" no GitHub.
pub fn ultima() -> Result<Release, String> {
    let corpo = curl(&[&format!("https://api.github.com/repos/{REPO}/releases/latest")])?;
    let j: serde_json::Value = serde_json::from_slice(&corpo).map_err(|e| format!("resposta invalida: {e}"))?;
    j["tag_name"].as_str().ok_or("release sem tag")?;
    release_de(&j).ok_or_else(|| "release sem instalador".into())
}

/// A mais nova entre as releases publicadas, pre-releases (RC) incluidas.
pub fn ultima_com_rc() -> Result<Release, String> {
    let corpo = curl(&[&format!("https://api.github.com/repos/{REPO}/releases?per_page=30")])?;
    let j: serde_json::Value = serde_json::from_slice(&corpo).map_err(|e| format!("resposta invalida: {e}"))?;
    let lista = j.as_array().ok_or("resposta invalida")?;
    lista
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter_map(release_de)
        .reduce(|a, b| if mais_nova(&b.versao, &a.versao) { b } else { a })
        .ok_or_else(|| "nenhuma release com instalador".into())
}

/// "1.2.3-beta.rc.2" -> ([1,2,3], "beta", Some(2)). O pedaco "rc" (rc.2, rc2) marca uma versao
/// de teste da que vem antes dele: 0.2.6-beta.rc.1 < 0.2.6-beta.rc.2 < 0.2.6-beta.
fn partes(v: &str) -> (Vec<u64>, Vec<String>, Option<u64>) {
    let v = v.trim().trim_start_matches('v');
    let (num, pre) = v.split_once('-').unwrap_or((v, ""));
    let numeros = num.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let ids: Vec<String> = pre.split(['.', '-']).filter(|x| !x.is_empty()).map(|x| x.to_lowercase()).collect();
    match ids.iter().position(|x| x.starts_with("rc")) {
        Some(i) => {
            let resto = ids[i].trim_start_matches("rc");
            let n = if resto.is_empty() { ids.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(0) } else { resto.parse().unwrap_or(0) };
            (numeros, ids[..i].to_vec(), Some(n))
        }
        None => (numeros, ids, None),
    }
}

/// Sufixos sem RC: sem sufixo vence com sufixo; senao pedaco a pedaco, numeros como numeros
/// ("beta.10" > "beta.9") e o mais comprido vence.
fn comparar_sufixo(x: &[String], y: &[String]) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    match (x.is_empty(), y.is_empty()) {
        (true, true) => return Equal,
        (true, false) => return Greater,
        (false, true) => return Less,
        _ => {}
    }
    for (p, q) in x.iter().zip(y) {
        let o = match (p.parse::<u64>(), q.parse::<u64>()) {
            (Ok(m), Ok(n)) => m.cmp(&n),
            (Ok(_), Err(_)) => Less,
            (Err(_), Ok(_)) => Greater,
            _ => p.cmp(q),
        };
        if o != Equal {
            return o;
        }
    }
    x.len().cmp(&y.len())
}

/// `a` e mais nova que `b`?
pub fn mais_nova(a: &str, b: &str) -> bool {
    let (na, sa, ra) = partes(a);
    let (nb, sb, rb) = partes(b);
    for i in 0..na.len().max(nb.len()) {
        let (x, y) = (na.get(i).copied().unwrap_or(0), nb.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    match comparar_sufixo(&sa, &sb) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (ra, rb) {
            (None, Some(_)) => true,
            (Some(x), Some(y)) => x > y,
            _ => false,
        },
    }
}

/// Esta versao e de teste (RC)?
pub fn e_rc(v: &str) -> bool {
    partes(v).2.is_some()
}

/// A release mais nova que esta, se houver. Com `rc`, as versoes de teste tambem contam.
pub fn verificar(rc: bool) -> Result<Option<Release>, String> {
    let r = if rc { ultima_com_rc()? } else { ultima()? };
    Ok(mais_nova(&r.versao, VERSAO).then_some(r))
}

/// Baixa o instalador (atualizando o progresso em ESTADO) e o roda em modo silencioso. O
/// instalador fecha o shell e abre a versao nova; aqui so se espera ele terminar, e o estado
/// vira Instalado (as Preferencias entao se reabrem pela versao nova).
pub fn instalar(r: &Release) -> Result<(), String> {
    let destino = std::env::temp_dir().join(format!("TaskbarZ-Setup-{}.exe", r.versao));
    let _ = std::fs::remove_file(&destino);
    let sistema = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\System32\\curl.exe";
    let mut filho = std::process::Command::new(sistema)
        .args(["-sSfL", "--max-time", "600", "-H", "User-Agent: TaskbarZ-atualizador", "-o"])
        .arg(&destino)
        .arg(&r.instalador)
        .creation_flags(SEM_JANELA)
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl: {e}"))?;
    let status = loop {
        let recebido = std::fs::metadata(&destino).map(|m| m.len()).unwrap_or(0);
        definir(Estado::Baixando { versao: r.versao.clone(), recebido, total: r.tamanho });
        match filho.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(150)),
            Err(e) => return Err(format!("curl: {e}")),
        }
    };
    if !status.success() {
        let mut erro = String::new();
        if let Some(mut e) = filho.stderr.take() {
            use std::io::Read;
            let _ = e.read_to_string(&mut erro);
        }
        return Err(if erro.trim().is_empty() { "download falhou".into() } else { erro.trim().to_string() });
    }
    let baixado = std::fs::metadata(&destino).map(|m| m.len()).unwrap_or(0);
    if baixado < 100 * 1024 || (r.tamanho > 0 && baixado != r.tamanho) {
        return Err("download incompleto".into());
    }
    log(&format!("atualizacao: instalando {} ({})", r.versao, destino.display()));
    definir(Estado::Instalando(r.versao.clone()));
    let mut setup = std::process::Command::new(&destino).arg("--silencioso").spawn().map_err(|e| format!("abrir o instalador: {e}"))?;
    let _ = setup.wait();
    definir(Estado::Instalado(r.versao.clone()));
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
    /// Baixando o instalador: bytes recebidos de `total` (0 = tamanho desconhecido).
    Baixando { versao: String, recebido: u64, total: u64 },
    /// Instalador rodando (ele fecha e reabre o Taskbar Z).
    Instalando(String),
    /// O instalador terminou: a versao nova ja esta na pasta de instalacao.
    Instalado(String),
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
pub fn verificar_em_fundo(instalar_se_houver: bool, rc: bool) {
    if OCUPADO.swap(true, Ordering::SeqCst) {
        return;
    }
    definir(Estado::Verificando);
    std::thread::spawn(move || {
        let r = verificar(rc);
        match r {
            Ok(None) => definir(Estado::EmDia),
            Ok(Some(rel)) if instalar_se_houver => {
                definir(Estado::Baixando { versao: rel.versao.clone(), recebido: 0, total: rel.tamanho });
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
    definir(Estado::Baixando { versao: rel.versao.clone(), recebido: 0, total: rel.tamanho });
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
        // Versoes de teste (RC) vem antes da versao que testam.
        assert!(mais_nova("0.2.6-beta.rc.1", "0.2.5-beta"));
        assert!(mais_nova("0.2.6-beta.rc.2", "0.2.6-beta.rc.1"));
        assert!(mais_nova("0.2.6-beta.rc.10", "0.2.6-beta.rc.9"));
        assert!(mais_nova("0.2.6-beta", "0.2.6-beta.rc.2"));
        assert!(!mais_nova("0.2.6-beta.rc.2", "0.2.6-beta"));
        assert!(mais_nova("0.2.7-beta.rc.1", "0.2.6-beta"));
        assert!(mais_nova("1.0.0", "1.0.0-rc.3"));
        assert!(mais_nova("0.2.6-beta-rc2", "0.2.6-beta.rc.1"));
        assert!(super::e_rc("0.2.6-beta.rc.1") && !super::e_rc("0.2.6-beta"));
    }
}
