//! Host da area de notificacao, como RetroBar/Cairo: uma janela "Shell_TrayWnd" nossa, acima da
//! do Explorer, recebe os Shell_NotifyIcon dos apps (WM_COPYDATA) e repassa tudo ao Explorer.
//! Assim temos o icone ao vivo, a dica e a mensagem de callback de cada icone, e o clique no
//! menu manda ao app exatamente o que a barra do Windows mandaria.

use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug)]
pub struct Icone {
    pub hwnd: isize,
    pub uid: u32,
    guid: Option<[u8; 16]>,
    callback: u32,
    versao: u32,
    /// Copia nossa do HICON do app.
    pub hicon: isize,
    pub dica: String,
    pub pid: u32,
    oculto: bool,
    /// Muda a cada troca de icone (chave do cache de imagens).
    pub serie: u64,
}

#[repr(C)]
struct COPYDATASTRUCT {
    dwData: usize,
    cbData: u32,
    lpData: *const core::ffi::c_void,
}

static ICONES: Mutex<Vec<Icone>> = Mutex::new(Vec::new());
static JANELA: AtomicIsize = AtomicIsize::new(0);
static SERIE: AtomicU64 = AtomicU64::new(1);

const CLASSE: &str = "Shell_TrayWnd";
const TIMER_TOPO: usize = 1;

/// Sobe o host numa thread propria (o repasse ao Explorer e sincrono e pode demorar).
pub fn iniciar() {
    if JANELA.load(Ordering::Relaxed) != 0 {
        return;
    }
    let _ = std::thread::Builder::new().name("bandeja".into()).spawn(|| unsafe { laco() });
}

/// Host no ar (senao o menu usa a lista do registro).
pub fn ativo() -> bool {
    JANELA.load(Ordering::Relaxed) != 0
}

/// A Shell_TrayWnd do Explorer (pula a nossa).
pub fn barra_explorer() -> HWND {
    let nossa = JANELA.load(Ordering::Relaxed) as HWND;
    let classe = super::wide(CLASSE);
    let mut h: HWND = std::ptr::null_mut();
    loop {
        h = unsafe { FindWindowExW(std::ptr::null_mut(), h, classe.as_ptr(), std::ptr::null()) };
        if h.is_null() || h != nossa {
            return h;
        }
    }
}

/// Janela do proprio host (para os filtros de "barra do Windows" a ignorarem).
pub fn e_nossa(hwnd: HWND) -> bool {
    !hwnd.is_null() && hwnd as isize == JANELA.load(Ordering::Relaxed)
}

/// Icones visiveis de outros processos, na ordem em que entraram.
pub fn icones() -> Vec<Icone> {
    let eu = std::process::id();
    let mut v = ICONES.lock().unwrap();
    v.retain(|i| {
        let vivo = unsafe { IsWindow(i.hwnd as HWND) } != 0;
        if !vivo && i.hicon != 0 {
            unsafe { DestroyIcon(i.hicon as HICON) };
        }
        vivo
    });
    // Som, rede, energia... do Explorer ja sao icones da barra; o resto que ele registra
    // (Bluetooth, remover hardware, Windows Update) aparece como na barra do Windows.
    let mut explorer = 0u32;
    unsafe { GetWindowThreadProcessId(barra_explorer(), &mut explorer) };
    // Sem callback o clique nao chega ao app (os do Explorer ficam: ele trata o clique por conta propria).
    v.iter().filter(|i| !i.oculto && i.pid != eu && (i.callback != 0 || i.pid == explorer) && !(i.pid == explorer && i.guid.is_some_and(|g| e_do_sistema(&g)))).cloned().collect()
}

/// GUIDs 7820AE7x-23E3-4229-82C1-E41CB67D5B9C: icones de sistema do Explorer (som, rede,
/// energia, microfone...). Bytes como no NOTIFYICONDATA (Data1..3 little-endian).
fn e_do_sistema(g: &[u8; 16]) -> bool {
    const RESTO: [u8; 15] = [0xAE, 0x20, 0x78, 0xE3, 0x23, 0x29, 0x42, 0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C];
    g[0] & 0xF0 == 0x70 && g[1..] == RESTO
}

/// Clique no icone como a barra do Windows faz: botao desce, sobe e, na versao 4,
/// NIN_SELECT (esquerdo) ou WM_CONTEXTMENU (direito).
pub fn clicar(hwnd: isize, uid: u32, direito: bool) {
    let Some(i) = ICONES.lock().unwrap().iter().find(|i| i.hwnd == hwnd && i.uid == uid).cloned() else { return };
    let mut c = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut c);
        AllowSetForegroundWindow(i.pid);
    }
    let h = i.hwnd as HWND;
    let mandar = |m: u32| {
        let (w, l) = if i.versao >= 4 {
            (((c.x as u16 as u32) | ((c.y as u16 as u32) << 16)) as WPARAM, ((m & 0xFFFF) | ((i.uid & 0xFFFF) << 16)) as LPARAM)
        } else {
            (i.uid as WPARAM, m as LPARAM)
        };
        unsafe { SendNotifyMessageW(h, i.callback, w, l) };
    };
    if direito {
        mandar(WM_RBUTTONDOWN);
        mandar(WM_RBUTTONUP);
        if i.versao >= 4 {
            mandar(WM_CONTEXTMENU);
        }
    } else {
        mandar(WM_LBUTTONDOWN);
        mandar(WM_LBUTTONUP);
        if i.versao >= 4 {
            mandar(WM_USER); // NIN_SELECT
        }
    }
}

unsafe fn laco() {
    let classe = super::wide(CLASSE);
    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: hinst,
        lpszClassName: classe.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassExW(&wc) };
    let h = unsafe {
        CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, classe.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), hinst, std::ptr::null())
    };
    if h.is_null() {
        return;
    }
    JANELA.store(h as isize, Ordering::Relaxed);
    unsafe {
        // Shell elevado: apps comuns ainda precisam conseguir mandar WM_COPYDATA.
        ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, std::ptr::null_mut());
        subir(h);
        SetTimer(h, TIMER_TOPO, 500, None);
        // Igual ao Explorer reiniciando: os apps registram os icones de novo, agora conosco.
        let m = RegisterWindowMessageW(super::wide("TaskbarCreated").as_ptr());
        SendNotifyMessageW(HWND_BROADCAST, m, 0, 0);
    }
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Fica acima da Shell_TrayWnd do Explorer (FindWindow devolve a primeira na ordem Z) e com o
/// mesmo retangulo dela (apps leem a posicao da barra por ela).
unsafe fn subir(h: HWND) {
    let classe = super::wide(CLASSE);
    let primeira = unsafe { FindWindowW(classe.as_ptr(), std::ptr::null()) };
    let ex = barra_explorer();
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if !ex.is_null() {
        unsafe { GetWindowRect(ex, &mut r) };
    }
    let mut a = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(h, &mut a) };
    let mesmo = a.left == r.left && a.top == r.top && a.right == r.right && a.bottom == r.bottom;
    if primeira != h || !mesmo {
        unsafe { SetWindowPos(h, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE) };
    }
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if w == TIMER_TOPO => {
            unsafe { subir(h) };
            0
        }
        WM_COPYDATA => {
            let cds = unsafe { &*(l as *const COPYDATASTRUCT) };
            if cds.dwData == 1 && !cds.lpData.is_null() {
                let dados = unsafe { std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize) };
                let ok = notificacao(dados);
                repassar(w, l);
                return ok as LRESULT;
            }
            // Appbar (0), Shell_NotifyIconGetRect (3) e o resto: quem responde e o Explorer.
            repassar(w, l)
        }
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

fn repassar(w: WPARAM, l: LPARAM) -> LRESULT {
    let ex = barra_explorer();
    if ex.is_null() {
        return 0;
    }
    let mut r: usize = 0;
    unsafe { SendMessageTimeoutW(ex, WM_COPYDATA, w, l, SMTO_ABORTIFHUNG, 5000, &mut r) };
    r as LRESULT
}

fn u32_em(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn texto_em(d: &[u8], o: usize, max: usize) -> String {
    let Some(b) = d.get(o..o + max * 2) else { return String::new() };
    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&u)
}

/// TRAYNOTIFYDATAW: assinatura, NIM_*, NOTIFYICONDATAW com handles de 32 bits.
fn notificacao(d: &[u8]) -> bool {
    if u32_em(d, 0) != 0x3475_3423 {
        return false;
    }
    let nim = u32_em(d, 4);
    let n = 8;
    let tam = (u32_em(d, n) as usize).min(d.len().saturating_sub(n));
    let hwnd = u32_em(d, n + 4) as i32 as isize;
    let uid = u32_em(d, n + 8);
    let flags = u32_em(d, n + 12);
    let guid = (flags & 0x20 != 0 && tam >= 952)
        .then(|| d.get(n + 936..n + 952).map(|g| <[u8; 16]>::try_from(g).unwrap()))
        .flatten()
        .filter(|g| g.iter().any(|&b| b != 0));
    let mut v = ICONES.lock().unwrap();
    let pos = v.iter().position(|i| match (&guid, &i.guid) {
        (Some(a), Some(b)) => a == b,
        _ => i.hwnd == hwnd && i.uid == uid,
    });
    match nim {
        // NIM_ADD, NIM_MODIFY (modificar um que perdemos tambem cria: pega os que ja existiam)
        0 | 1 => {
            // NIM_MODIFY de um icone que nao conhecemos: "nao existe", como o Explorer recem
            // reiniciado responde. O app entao manda o NIM_ADD completo (com o callback).
            let desconhecido = nim == 1 && pos.is_none();
            // Sem janela valida nao da para criar nem clicar (modify so por GUID manda hwnd 0).
            if pos.is_none() && unsafe { IsWindow(hwnd as HWND) } == 0 {
                return nim == 0;
            }
            let i = match pos {
                Some(p) => &mut v[p],
                None => {
                    let mut pid = 0u32;
                    unsafe { GetWindowThreadProcessId(hwnd as HWND, &mut pid) };
                    v.push(Icone { hwnd, uid, guid, callback: 0, versao: 0, hicon: 0, dica: String::new(), pid, oculto: false, serie: 0 });
                    v.last_mut().unwrap()
                }
            };
            // A identidade (janela, uID, processo) so muda no NIM_ADD: um modify por GUID vem
            // com hwnd 0 ou de outra copia do mesmo app.
            if nim == 0 && hwnd != 0 {
                i.hwnd = hwnd;
                i.uid = uid;
                unsafe { GetWindowThreadProcessId(hwnd as HWND, &mut i.pid) };
            }
            if flags & 1 != 0 {
                i.callback = u32_em(d, n + 16);
            }
            if flags & 2 != 0 {
                let novo = u32_em(d, n + 20) as i32 as isize;
                let copia = if novo != 0 { (unsafe { CopyIcon(novo as HICON) }) as isize } else { 0 };
                if i.hicon != 0 {
                    unsafe { DestroyIcon(i.hicon as HICON) };
                }
                i.hicon = copia;
                i.serie = SERIE.fetch_add(1, Ordering::Relaxed);
            }
            if flags & 4 != 0 {
                let dica = texto_em(d, n + 24, 128);
                if !dica.is_empty() || nim == 1 {
                    i.dica = dica;
                }
            }
            if flags & 8 != 0 {
                let estado = u32_em(d, n + 280);
                let mascara = u32_em(d, n + 284);
                if mascara & 1 != 0 {
                    i.oculto = estado & 1 != 0;
                }
            }
            !desconhecido
        }
        // NIM_DELETE
        2 => {
            if let Some(p) = pos {
                let i = v.remove(p);
                if i.hicon != 0 {
                    unsafe { DestroyIcon(i.hicon as HICON) };
                }
            }
            true
        }
        // NIM_SETVERSION
        4 => {
            if let Some(p) = pos {
                v[p].versao = u32_em(d, n + 800);
            }
            true
        }
        _ => true,
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn guid_de_sistema() {
        // 7820AE73-23E3-4229-82C1-E41CB67D5B9C (volume)
        let vol = [0x73, 0xAE, 0x20, 0x78, 0xE3, 0x23, 0x29, 0x42, 0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C];
        assert!(super::e_do_sistema(&vol));
        let mut outro = vol;
        outro[15] = 0;
        assert!(!super::e_do_sistema(&outro));
    }
}
