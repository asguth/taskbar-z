//! Ajustes de pintura dentro do Explorer, por patch da tabela de imports (IAT, inclusive a de
//! imports atrasados) dos modulos que desenham a lateral e o quadro: comctl32 (TreeView),
//! ExplorerFrame, dui70 e duser. Nada de detour: so trocamos o ponteiro que aquele modulo usa.
//!
//! - Selecao e hover da arvore da lateral: no lugar do retangulo do tema, uma pilula
//!   translucida arredondada pintada direto no bitmap (alfa premultiplicado).
//! - Diagnostico da divisoria escura entre a lateral e a lista (FillRect/PatBlt estreitos).

use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::core::{BOOL, HRESULT, PCSTR, PCWSTR};

use crate::log;

type HTHEME = isize;

// ------------------------------------------------------------------ patch da IAT

/// Troca, no modulo `modulo`, o import `funcao` (de qualquer DLL) por `novo`. Vale para a
/// tabela comum e para a de imports atrasados. Devolve quantas entradas trocou.
unsafe fn trocar_import(modulo: HMODULE, funcao: &str, novo: usize) -> usize {
    if modulo.is_null() {
        return 0;
    }
    let base = modulo as usize;
    let rd32 = |rva: usize| unsafe { std::ptr::read_unaligned((base + rva) as *const u32) } as usize;
    let nt = rd32(0x3C);
    let opt = nt + 24;
    // PE32+: DataDirectory comeca em +112. [1] = imports, [13] = imports atrasados.
    let dir = |i: usize| (rd32(opt + 112 + i * 8), rd32(opt + 112 + i * 8 + 4));
    let nome_em = |rva: usize| unsafe { std::ffi::CStr::from_ptr((base + rva) as *const i8) }.to_bytes().to_vec();
    let mut trocas = 0;
    // Tambem pelo endereco ja ligado: alguns modulos (dui70) importam o uxtheme por ordinal.
    let alvo = ["uxtheme.dll", "user32.dll", "gdi32.dll", "gdiplus.dll"].iter().map(|d| original(d, funcao)).find(|&a| a != 0).unwrap_or(usize::MAX);
    let mut tentar = |int_rva: usize, iat_rva: usize| {
        let mut i = 0;
        loop {
            let nome_thunk = unsafe { std::ptr::read_unaligned((base + int_rva + i * 8) as *const u64) };
            if nome_thunk == 0 {
                break;
            }
            let slot = (base + iat_rva + i * 8) as *mut usize;
            let ligado = unsafe { std::ptr::read_volatile(slot) } == alvo;
            if ligado || (nome_thunk & (1 << 63) == 0 && nome_em(nome_thunk as usize + 2) == funcao.as_bytes()) {
                let mut antigo = 0u32;
                unsafe {
                    if VirtualProtect(slot.cast(), 8, PAGE_READWRITE, &mut antigo) != 0 {
                        std::ptr::write_volatile(slot, novo);
                        VirtualProtect(slot.cast(), 8, antigo, &mut antigo);
                        trocas += 1;
                    }
                }
            }
            i += 1;
        }
    };
    let (imp, tam) = dir(1);
    if imp != 0 && tam != 0 {
        let mut d = imp;
        while rd32(d + 12) != 0 {
            let (int, iat) = (rd32(d), rd32(d + 16));
            tentar(if int != 0 { int } else { iat }, iat);
            d += 20;
        }
    }
    let (atr, tam) = dir(13);
    if atr != 0 && tam != 0 {
        let mut d = atr;
        while rd32(d + 4) != 0 {
            let (iat, int) = (rd32(d + 12), rd32(d + 16));
            if int != 0 {
                tentar(int, iat);
            }
            d += 32;
        }
    }
    trocas
}

fn modulo(nome: &str) -> HMODULE {
    let w: Vec<u16> = nome.encode_utf16().chain(Some(0)).collect();
    unsafe { GetModuleHandleW(w.as_ptr()) }
}

fn original(dll: &str, funcao: &str) -> usize {
    let w: Vec<u16> = dll.encode_utf16().chain(Some(0)).collect();
    let nome: Vec<u8> = funcao.bytes().chain(Some(0)).collect();
    unsafe {
        let h = LoadLibraryW(w.as_ptr());
        GetProcAddress(h, nome.as_ptr() as PCSTR).map_or(0, |f| f as usize)
    }
}

static ORIG_DTB: AtomicUsize = AtomicUsize::new(0);
static ORIG_DTBEX: AtomicUsize = AtomicUsize::new(0);
static TODOS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn gancho_dtbex(tema: HTHEME, hdc: HDC, parte: i32, estado: i32, r: *const RECT, op: *const c_void) -> HRESULT {
    let f: unsafe extern "system" fn(HTHEME, HDC, i32, i32, *const RECT, *const c_void) -> HRESULT = unsafe { std::mem::transmute(ORIG_DTBEX.load(Ordering::SeqCst)) };
    if *DIAGNOSTICO && !r.is_null() && TODOS.fetch_add(1, Ordering::SeqCst) < 300 {
        let q = unsafe { &*r };
        log(&format!("DTBEx tema={} parte={parte} estado={estado} {},{} {}x{} janela={}", nome_tema(tema), q.left, q.top, q.right - q.left, q.bottom - q.top, classe_dc(hdc)));
    }
    // DTBGOPTS { dwSize, dwFlags, rcClip }: DTBG_CLIPRECT = 1.
    let clip = if op.is_null() {
        None
    } else {
        let o = op as *const u32;
        if unsafe { *o.add(1) } & 1 != 0 { Some(unsafe { &*(o.add(2) as *const RECT) }) } else { None }
    };
    if !r.is_null()
        && let Some(hr) = unsafe { trocar_desenho(tema, hdc, parte, estado, &*r, clip) }
    {
        return hr;
    }
    unsafe { f(tema, hdc, parte, estado, r, op) }
}

fn classe_dc(hdc: HDC) -> String {
    let j = unsafe { WindowFromDC(hdc) };
    if j.is_null() {
        return "-".into();
    }
    let mut buf = [0u16; 64];
    let n = (unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW(j, buf.as_mut_ptr(), 64) }) as usize;
    String::from_utf16_lossy(&buf[..n])
}
static ORIG_OTD: AtomicUsize = AtomicUsize::new(0);
static ORIG_OTD_DPI: AtomicUsize = AtomicUsize::new(0);
static ORIG_FILLRECT: AtomicUsize = AtomicUsize::new(0);
static ORIG_PATBLT: AtomicUsize = AtomicUsize::new(0);

/// HTHEMEs abertos para a TreeView (a classe vem no OpenThemeData).
static TEMAS_ARVORE: Mutex<Option<HashSet<isize>>> = Mutex::new(None);

/// Instala os ganchos uma vez por processo.
pub fn instalar() {
    static FEITO: std::sync::Once = std::sync::Once::new();
    FEITO.call_once(|| unsafe {
        ORIG_DTB.store(original("uxtheme.dll", "DrawThemeBackground"), Ordering::SeqCst);
        ORIG_DTBEX.store(original("uxtheme.dll", "DrawThemeBackgroundEx"), Ordering::SeqCst);
        ORIG_OTD.store(original("uxtheme.dll", "OpenThemeData"), Ordering::SeqCst);
        ORIG_OTD_DPI.store(original("uxtheme.dll", "OpenThemeDataForDpi"), Ordering::SeqCst);
        ORIG_FILLRECT.store(original("user32.dll", "FillRect"), Ordering::SeqCst);
        ORIG_PATBLT.store(original("gdi32.dll", "PatBlt"), Ordering::SeqCst);
        let mut n = 0;
        for h in modulos_do_tema() {
            n += trocar_import(h, "DrawThemeBackgroundEx", gancho_dtbex as usize);
            n += trocar_import(h, "DrawThemeBackground", gancho_dtb as usize)
                + trocar_import(h, "OpenThemeData", gancho_otd as usize)
                + trocar_import(h, "OpenThemeDataForDpi", gancho_otd_dpi as usize);
        }
        let mut m = 0;
        ORIG_ETO.store(original("gdi32.dll", "ExtTextOutW"), Ordering::SeqCst);
        ORIG_BITBLT.store(original("gdi32.dll", "BitBlt"), Ordering::SeqCst);
        ORIG_GDIP.store(original("gdiplus.dll", "GdipFillRectangleI"), Ordering::SeqCst);
        for nome in ["ExplorerFrame.dll", "dui70.dll", "duser.dll", "comctl32.dll", "shell32.dll", "windows.storage.dll"] {
            let h = modulo(nome);
            m += trocar_import(h, "ExtTextOutW", gancho_eto as usize);
            m += trocar_import(h, "BitBlt", gancho_bitblt as usize);
            m += trocar_import(h, "GdipFillRectangleI", gancho_gdip as usize);
            m += trocar_import(h, "FillRect", gancho_fillrect as usize);
            m += trocar_import(h, "PatBlt", gancho_patblt as usize);
        }
        if *DIAGNOSTICO {
            ORIG_GTC.store(original("uxtheme.dll", "GetThemeColor"), Ordering::SeqCst);
            ORIG_AB.store(original("gdi32.dll", "GdiAlphaBlend"), Ordering::SeqCst);
            ORIG_SB.store(original("gdi32.dll", "StretchBlt"), Ordering::SeqCst);
            let mut k = 0;
            for h in modulos_do_tema() {
                k += trocar_import(h, "GetThemeColor", diag_gtc as usize);
                k += trocar_import(h, "GdiAlphaBlend", diag_ab as usize);
                k += trocar_import(h, "AlphaBlend", diag_ab as usize);
                k += trocar_import(h, "StretchBlt", diag_sb as usize);
                k += trocar_import(h, "FillRect", gancho_fillrect as usize);
                k += trocar_import(h, "PatBlt", gancho_patblt as usize);
            }
            log(&format!("diagnostico: {k} imports extras"));
        }
        log(&format!("pintura: {n} imports de tema e {m} de GDI trocados"));
        // A arvore ja abriu o tema antes do gancho: pede para reabrir (passa pelo OpenThemeData).
        recarregar_tema_arvores();
        // O cabecalho e a divisoria abriram o tema antes do gancho: reabrem por ele.
        recarregar_todos();
    });
}

/// Modulos cujos imports de tema sao trocados: todos os do processo menos o proprio uxtheme,
/// os de base do sistema e esta DLL.
fn modulos_do_tema() -> Vec<HMODULE> {
    use windows_sys::Win32::System::ProcessStatus::K32EnumProcessModules;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    const FORA: &[&str] = &["uxtheme.dll", "user32.dll", "win32u.dll", "gdi32.dll", "gdi32full.dll", "ntdll.dll", "kernel32.dll", "kernelbase.dll", "combase.dll", "ucrtbase.dll", "msvcrt.dll", "rpcrt4.dll", "advapi32.dll", "sechost.dll"];
    let mut mods = vec![std::ptr::null_mut(); 2048];
    let mut usados = 0u32;
    unsafe { K32EnumProcessModules(GetCurrentProcess(), mods.as_mut_ptr(), (mods.len() * size_of::<usize>()) as u32, &mut usados) };
    let eu = modulo_proprio();
    mods.into_iter()
        .take(usados as usize / size_of::<usize>())
        .filter(|&m| {
            if m == eu {
                return false;
            }
            let mut buf = [0u16; 512];
            let n = unsafe { GetModuleFileNameW(m, buf.as_mut_ptr(), 512) } as usize;
            let nome = String::from_utf16_lossy(&buf[..n]).to_lowercase();
            let base = nome.rsplit('\\').next().unwrap_or("").to_string();
            !FORA.contains(&base.as_str()) && !base.starts_with("taskbarz_explorer")
        })
        .collect()
}

fn modulo_proprio() -> HMODULE {
    let mut eu = std::ptr::null_mut();
    unsafe {
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, modulo_proprio as *const u16, &mut eu);
    }
    eu
}

// ------------------------------------------------------------------ tema da arvore

fn e_arvore(classes: PCWSTR) -> bool {
    if classes.is_null() {
        return false;
    }
    let mut n = 0;
    while unsafe { *classes.add(n) } != 0 {
        n += 1;
    }
    let t = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(classes, n) }).to_lowercase();
    t.contains("treeview")
}

fn lembrar(h: HTHEME, classes: PCWSTR) {
    if h != 0 && !classes.is_null() {
        let mut n = 0;
        while unsafe { *classes.add(n) } != 0 {
            n += 1;
        }
        let nome = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(classes, n) });
        if *DIAGNOSTICO {
            log(&format!("OpenThemeData {h:#x} {nome}"));
        }
        TEMA_NOMES.lock().unwrap().get_or_insert_with(Default::default).insert(h, nome.to_lowercase());
    }
    if h != 0 && e_arvore(classes) {
        TEMAS_ARVORE.lock().unwrap().get_or_insert_with(HashSet::new).insert(h);
    }
}

unsafe extern "system" fn gancho_otd(hwnd: HWND, classes: PCWSTR) -> HTHEME {
    let f: unsafe extern "system" fn(HWND, PCWSTR) -> HTHEME = unsafe { std::mem::transmute(ORIG_OTD.load(Ordering::SeqCst)) };
    let h = unsafe { f(hwnd, classes) };
    lembrar(h, classes);
    h
}

unsafe extern "system" fn gancho_otd_dpi(hwnd: HWND, classes: PCWSTR, dpi: u32) -> HTHEME {
    let f: unsafe extern "system" fn(HWND, PCWSTR, u32) -> HTHEME = unsafe { std::mem::transmute(ORIG_OTD_DPI.load(Ordering::SeqCst)) };
    let h = unsafe { f(hwnd, classes, dpi) };
    lembrar(h, classes);
    h
}

const TVP_TREEITEM: i32 = 1;

unsafe extern "system" fn gancho_dtb(tema: HTHEME, hdc: HDC, parte: i32, estado: i32, r: *const RECT, clip: *const RECT) -> HRESULT {
    let f: unsafe extern "system" fn(HTHEME, HDC, i32, i32, *const RECT, *const RECT) -> HRESULT = unsafe { std::mem::transmute(ORIG_DTB.load(Ordering::SeqCst)) };
    if !r.is_null() && TODOS.fetch_add(1, Ordering::SeqCst) < 0 {
        let q = unsafe { &*r };
        log(&format!("DTB* tema={tema:#x} parte={parte} estado={estado} {}x{} janela={}", q.right - q.left, q.bottom - q.top, classe_dc(hdc)));
    }
    if !r.is_null() {
        let q = unsafe { &*r };
        let j = unsafe { WindowFromDC(hdc) };
        let mut buf = [0u16; 64];
        let n = if j.is_null() { 0 } else { (unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW(j, buf.as_mut_ptr(), 64) }) as usize };
        let classe = String::from_utf16_lossy(&buf[..n]);
        if *DIAGNOSTICO && classe != "SysTreeView32" && CONTADOR.fetch_add(1, Ordering::SeqCst) < 600 {
            log(&format!("DTB tema={} parte={parte} estado={estado} {},{} {}x{} janela={classe}", nome_tema(tema), q.left, q.top, q.right - q.left, q.bottom - q.top));
        }
    }
    // Tema aberto antes do gancho e DC de memoria: reconhece a TreeView pela seta (parte 2,
    // quadradinha) que ela desenha junto dos itens.
    if parte == 2 && !r.is_null() {
        let q = unsafe { &*r };
        let (w, h) = (q.right - q.left, q.bottom - q.top);
        if w == h && w <= 32 && classe_dc(hdc) == "-" && TEMAS_ARVORE.lock().unwrap().get_or_insert_with(HashSet::new).insert(tema) {
            // Itens ja pintados com o tema antigo (a selecao): repinta a lateral.
            repintar_arvores();
        }
    }
    let mut arvore = TEMAS_ARVORE.lock().unwrap().as_ref().is_some_and(|s| s.contains(&tema));
    if !arvore && parte == TVP_TREEITEM {
        // Tema aberto antes do gancho: reconhece pela janela do DC.
        let j = unsafe { WindowFromDC(hdc) };
        if !j.is_null() {
            let mut buf = [0u16; 64];
            let n = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW(j, buf.as_mut_ptr(), 64) } as usize;
            if String::from_utf16_lossy(&buf[..n]) == "SysTreeView32" {
                TEMAS_ARVORE.lock().unwrap().get_or_insert_with(HashSet::new).insert(tema);
                arvore = true;
            }
        }
    }
    let o = crate::tema();
    if arvore && parte == TVP_TREEITEM && !r.is_null() && o.ativo && o.pilula_lateral {
        // 2 hover, 3 selecionado, 4 desabilitado, 5 selecionado sem foco, 6 hover selecionado.
        let alfa = match estado {
            2 => Some(22u32),
            3 | 6 => Some(46),
            5 => Some(34),
            _ => None,
        };
        if let Some(a) = alfa
            && unsafe { pilula(hdc, &*r, if clip.is_null() { None } else { Some(&*clip) }, forca(a, o.intensidade)) }
        {
            return 0;
        }
    }
    if !r.is_null()
        && let Some(hr) = unsafe { trocar_desenho(tema, hdc, parte, estado, &*r, if clip.is_null() { None } else { Some(&*clip) }) }
    {
        return hr;
    }
    unsafe { f(tema, hdc, parte, estado, r, clip) }
}

fn forca(a: u32, intensidade: u32) -> u8 {
    (a * intensidade / 100).min(200) as u8
}

/// Cabecalho das colunas (ItemsView::Header) e divisoria da lateral (PreviewPane parte 3):
/// no lugar do fundo opaco do tema escuro, nada (o vidro aparece), pilula no hover e um fio
/// translucido entre as colunas. `Some` = ja desenhado.
unsafe fn trocar_desenho(tema: HTHEME, hdc: HDC, parte: i32, estado: i32, r: &RECT, clip: Option<&RECT>) -> Option<HRESULT> {
    let o = crate::tema();
    if !o.ativo {
        return None;
    }
    let nome = TEMA_NOMES.lock().unwrap().as_ref().and_then(|m| m.get(&tema).cloned())?;
    if o.divisoria_oculta && nome.ends_with("previewpane") && parte == 3 {
        return Some(0);
    }
    if o.cabecalho_vidro && (nome.ends_with("itemsview::header") || nome == "header") {
        match parte {
            // Fundo da faixa inteira.
            0 => return Some(0),
            // Coluna: 1/4/7/10 normal, 2/5/8/11 hover, 3/6/9/12 pressionada.
            1 => {
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                if w > 2 && h > 2 {
                    unsafe { forma(hdc, r.right - 1, r.top + h / 4, 1, h / 2, 0.0, forca(28, 100), clip) };
                }
                let a = match (estado - 1) % 3 {
                    1 => Some(22),
                    2 => Some(40),
                    _ => None,
                };
                if let Some(a) = a {
                    unsafe { pilula(hdc, r, clip, forca(a, o.intensidade)) };
                }
                return Some(0);
            }
            // Botao de menu da coluna, parado: sem fundo.
            5 if estado == 1 => return Some(0),
            _ => {}
        }
    }
    None
}

/// Pilula branca translucida (alfa `a`) arredondada: rasterizada num DIB proprio com alfa
/// premultiplicado e composta com AlphaBlend (vale para DIB ou bitmap compativel).
unsafe fn pilula(hdc: HDC, r: &RECT, clip: Option<&RECT>, a: u8) -> bool {
    let alt = (r.bottom - r.top) as f32;
    // Recuo do Windows 11: 4 px dos lados e 2 em cima/embaixo, na escala do item (32 = 100%).
    let k = (alt / 32.0).max(0.75);
    let (x0, y0) = ((r.left as f32 + 4.0 * k).round() as i32, (r.top as f32 + 2.0 * k).round() as i32);
    let (x1, y1) = ((r.right as f32 - 4.0 * k).round() as i32, (r.bottom as f32 - 2.0 * k).round() as i32);
    let (w, h) = (x1 - x0, y1 - y0);
    if w <= 2 || h <= 2 {
        return false;
    }
    let raio = (h as f32 / 2.0).min(8.0 * k);
    unsafe { forma(hdc, x0, y0, w, h, raio, a, clip) }
}

/// Retangulo branco translucido (alfa `a`, cantos de raio `raio`) composto com AlphaBlend.
unsafe fn forma(hdc: HDC, x0: i32, y0: i32, w: i32, h: i32, raio: f32, a: u8, clip: Option<&RECT>) -> bool {
    if w <= 0 || h <= 0 {
        return false;
    }
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(std::ptr::null_mut(), &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            return false;
        }
        let px = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        let af = a as f32 / 255.0;
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        for y in 0..h {
            for x in 0..w {
                let qx = (x as f32 + 0.5 - cx).abs() - (cx - raio);
                let qy = (y as f32 + 0.5 - cy).abs() - (cy - raio);
                let fora = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - raio;
                let cobre = if raio <= 0.0 { 1.0 } else { (0.5 - fora).clamp(0.0, 1.0) };
                let v = (cobre * af * 255.0).round() as u8;
                let i = ((y * w + x) * 4) as usize;
                px[i..i + 4].copy_from_slice(&[v, v, v, v]);
            }
        }
        let mem = CreateCompatibleDC(hdc);
        let velho = SelectObject(mem, dib);
        let salvo = SaveDC(hdc);
        if let Some(c) = clip {
            IntersectClipRect(hdc, c.left, c.top, c.right, c.bottom);
        }
        let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let ok = GdiAlphaBlend(hdc, x0, y0, w, h, mem, 0, 0, w, h, mistura) != 0;
        RestoreDC(hdc, salvo);
        SelectObject(mem, velho);
        DeleteDC(mem);
        DeleteObject(dib);
        static UMA: std::sync::Once = std::sync::Once::new();
        UMA.call_once(|| log(&format!("pilula: {}", if ok { "ok" } else { "AlphaBlend falhou" })));
        ok
    }
}

// ------------------------------------------------------------------ divisoria (diagnostico)

static CONTADOR: AtomicUsize = AtomicUsize::new(0);
/// Logs de quem desenha o que (para achar a origem de um pedaco escuro): liga criando o
/// arquivo %LocalAppData%\TaskbarZ\tap-diag antes de abrir o Explorer.
pub static DIAGNOSTICO: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    std::env::var_os("LOCALAPPDATA").is_some_and(|a| std::path::PathBuf::from(a).join("TaskbarZ").join("tap-diag").exists())
});
static TEMA_NOMES: Mutex<Option<std::collections::HashMap<isize, String>>> = Mutex::new(None);

fn nome_tema(h: HTHEME) -> String {
    TEMA_NOMES.lock().unwrap().as_ref().and_then(|m| m.get(&h).cloned()).unwrap_or_else(|| format!("{h:#x}"))
}

fn talvez_logar(o_que: &str, hdc: HDC, x: i32, y: i32, w: i32, h: i32, extra: &str) {
    if *DIAGNOSTICO && classe_dc(hdc) != "SysTreeView32" && CONTADOR.fetch_add(1, Ordering::SeqCst) < 600 {
        let janela = unsafe { WindowFromDC(hdc) };
        log(&format!("{o_que} {x},{y} {w}x{h} {extra} hwnd={janela:?}"));
    }
}

unsafe extern "system" fn gancho_fillrect(hdc: HDC, r: *const RECT, pincel: HBRUSH) -> i32 {
    let f: unsafe extern "system" fn(HDC, *const RECT, HBRUSH) -> i32 = unsafe { std::mem::transmute(ORIG_FILLRECT.load(Ordering::SeqCst)) };
    if !r.is_null() {
        let q = unsafe { &*r };
        let mut lb: LOGBRUSH = unsafe { std::mem::zeroed() };
        let cor = if (pincel as usize) < 64 {
            format!("sys{}", pincel as usize)
        } else if unsafe { GetObjectW(pincel, size_of::<LOGBRUSH>() as i32, (&raw mut lb).cast()) } != 0 {
            format!("{:06x}", lb.lbColor)
        } else {
            "?".into()
        };
        talvez_logar("FillRect", hdc, q.left, q.top, q.right - q.left, q.bottom - q.top, &cor);
    }
    unsafe { f(hdc, r, pincel) }
}

unsafe extern "system" fn gancho_patblt(hdc: HDC, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32 {
    let f: unsafe extern "system" fn(HDC, i32, i32, i32, i32, u32) -> i32 = unsafe { std::mem::transmute(ORIG_PATBLT.load(Ordering::SeqCst)) };
    talvez_logar("PatBlt", hdc, x, y, w, h, &format!("rop={rop:#x} cor={:06x}", unsafe { GetDCBrushColor(hdc) }));
    unsafe { f(hdc, x, y, w, h, rop) }
}

#[allow(dead_code)]
fn _usar(_: *const c_void) {}

static ORIG_ETO: AtomicUsize = AtomicUsize::new(0);
static ORIG_BITBLT: AtomicUsize = AtomicUsize::new(0);
static ORIG_GDIP: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn gancho_eto(hdc: HDC, x: i32, y: i32, op: u32, r: *const RECT, txt: PCWSTR, n: u32, dx: *const i32) -> BOOL {
    let f: unsafe extern "system" fn(HDC, i32, i32, u32, *const RECT, PCWSTR, u32, *const i32) -> BOOL = unsafe { std::mem::transmute(ORIG_ETO.load(Ordering::SeqCst)) };
    if op & ETO_OPAQUE != 0 && !r.is_null() {
        let q = unsafe { &*r };
        talvez_logar("ExtTextOut", hdc, q.left, q.top, q.right - q.left, q.bottom - q.top, &format!("cor={:06x}", unsafe { GetBkColor(hdc) }));
    }
    unsafe { f(hdc, x, y, op, r, txt, n, dx) }
}

unsafe extern "system" fn gancho_bitblt(hdc: HDC, x: i32, y: i32, w: i32, h: i32, src: HDC, sx: i32, sy: i32, rop: u32) -> BOOL {
    let f: unsafe extern "system" fn(HDC, i32, i32, i32, i32, HDC, i32, i32, u32) -> BOOL = unsafe { std::mem::transmute(ORIG_BITBLT.load(Ordering::SeqCst)) };
    talvez_logar("BitBlt", hdc, x, y, w, h, &format!("rop={rop:#x}"));
    unsafe { f(hdc, x, y, w, h, src, sx, sy, rop) }
}

unsafe extern "system" fn gancho_gdip(g: *mut c_void, b: *mut c_void, x: i32, y: i32, w: i32, h: i32) -> i32 {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void, i32, i32, i32, i32) -> i32 = unsafe { std::mem::transmute(ORIG_GDIP.load(Ordering::SeqCst)) };
    if *DIAGNOSTICO && w > 0 && w <= 8 && h >= 60 && CONTADOR.fetch_add(1, Ordering::SeqCst) < 60 {
        log(&format!("GdipFillRectangleI {x},{y} {w}x{h}"));
    }
    unsafe { f(g, b, x, y, w, h) }
}

fn recarregar_tema_arvores() {
    arvores_da_thread(|h| unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW(h, windows_sys::Win32::UI::WindowsAndMessaging::WM_THEMECHANGED, 0, 0);
        InvalidateRect(h, std::ptr::null(), 1);
    });
}

/// Todas as janelas filhas desta thread reabrem os temas (passando pelo gancho).
fn recarregar_todos() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumChildWindows, EnumThreadWindows, SendMessageW, WM_THEMECHANGED};
    unsafe extern "system" fn filho(h: HWND, _: LPARAM) -> BOOL {
        unsafe {
            SendMessageW(h, WM_THEMECHANGED, 0, 0);
            InvalidateRect(h, std::ptr::null(), 1);
        }
        1
    }
    unsafe extern "system" fn topo(h: HWND, l: LPARAM) -> BOOL {
        unsafe { EnumChildWindows(h, Some(filho), l) };
        1
    }
    unsafe { EnumThreadWindows(windows_sys::Win32::System::Threading::GetCurrentThreadId(), Some(topo), 0) };
}

/// Invalida as TreeViews das janelas desta thread.
fn repintar_arvores() {
    arvores_da_thread(|h| unsafe {
        InvalidateRect(h, std::ptr::null(), 1);
    });
}

fn arvores_da_thread(f: impl Fn(HWND)) {
    let mut v: Vec<HWND> = Vec::new();
    coletar_arvores(&mut v);
    for h in v {
        f(h);
    }
}

fn coletar_arvores(v: &mut Vec<HWND>) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumChildWindows, EnumThreadWindows, GetClassNameW};
    unsafe extern "system" fn filho(h: HWND, l: LPARAM) -> BOOL {
        let mut buf = [0u16; 64];
        let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), 64) } as usize;
        if String::from_utf16_lossy(&buf[..n]) == "SysTreeView32" {
            unsafe { (*(l as *mut Vec<HWND>)).push(h) };
        }
        1
    }
    unsafe extern "system" fn topo(h: HWND, l: LPARAM) -> BOOL {
        unsafe { EnumChildWindows(h, Some(filho), l) };
        1
    }
    unsafe { EnumThreadWindows(windows_sys::Win32::System::Threading::GetCurrentThreadId(), Some(topo), v as *mut Vec<HWND> as LPARAM) };
}

// ------------------------------------------------------------------ so diagnostico

static ORIG_GTC: AtomicUsize = AtomicUsize::new(0);
static ORIG_AB: AtomicUsize = AtomicUsize::new(0);
static ORIG_SB: AtomicUsize = AtomicUsize::new(0);
static N_DIAG: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn diag_gtc(tema: HTHEME, parte: i32, estado: i32, prop: i32, cor: *mut u32) -> HRESULT {
    let f: unsafe extern "system" fn(HTHEME, i32, i32, i32, *mut u32) -> HRESULT = unsafe { std::mem::transmute(ORIG_GTC.load(Ordering::SeqCst)) };
    let r = unsafe { f(tema, parte, estado, prop, cor) };
    if N_DIAG.fetch_add(1, Ordering::SeqCst) < 400 {
        log(&format!("GetThemeColor {} parte={parte} estado={estado} prop={prop} -> {:06x}", nome_tema(tema), if cor.is_null() { 0 } else { unsafe { *cor } }));
    }
    r
}

unsafe extern "system" fn diag_ab(d: HDC, x: i32, y: i32, w: i32, h: i32, s: HDC, sx: i32, sy: i32, sw: i32, sh: i32, b: BLENDFUNCTION) -> BOOL {
    let f: unsafe extern "system" fn(HDC, i32, i32, i32, i32, HDC, i32, i32, i32, i32, BLENDFUNCTION) -> BOOL = unsafe { std::mem::transmute(ORIG_AB.load(Ordering::SeqCst)) };
    if N_DIAG.fetch_add(1, Ordering::SeqCst) < 400 {
        log(&format!("AlphaBlend {x},{y} {w}x{h} de {sw}x{sh} janela={}", classe_dc(d)));
    }
    unsafe { f(d, x, y, w, h, s, sx, sy, sw, sh, b) }
}

unsafe extern "system" fn diag_sb(d: HDC, x: i32, y: i32, w: i32, h: i32, s: HDC, sx: i32, sy: i32, sw: i32, sh: i32, rop: u32) -> BOOL {
    let f: unsafe extern "system" fn(HDC, i32, i32, i32, i32, HDC, i32, i32, i32, i32, u32) -> BOOL = unsafe { std::mem::transmute(ORIG_SB.load(Ordering::SeqCst)) };
    if N_DIAG.fetch_add(1, Ordering::SeqCst) < 400 {
        log(&format!("StretchBlt {x},{y} {w}x{h} de {sw}x{sh} janela={}", classe_dc(d)));
    }
    unsafe { f(d, x, y, w, h, s, sx, sy, sw, sh, rop) }
}
