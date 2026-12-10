//! TAP (componente de diagnostico XAML) que o Taskbar Z carrega dentro do Explorador de
//! Arquivos pela API oficial InitializeXamlDiagnosticsEx, o mesmo caminho que o Windhawk usa.
//! Ele assiste a arvore visual de cada janela e aplica o tema Liquid Glass do Taskbar Z:
//! faixa de comandos, barra de navegacao, Inicio, Galeria e painel de detalhes
//! transparentes, aba escolhida em vidro escuro, e o acrilico do Windows estendido pela janela.
//!
//! COM "na mao" (sem macros): a classe TAP (IObjectWithSite) e o callback da arvore
//! (IVisualTreeServiceCallback2), com vtables estaticas.

#![allow(non_snake_case, clippy::missing_safety_doc)]

mod pintura;

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{BOOL, BSTR, GUID, HRESULT, PCWSTR};

/// CLSID da classe TAP (o Taskbar Z passa o mesmo para InitializeXamlDiagnosticsEx).
pub const CLSID_TAP: GUID = GUID::from_u128(0x6a1d5c3e_7b2f_4e8a_9c41_2d7e5f3a8b90);

const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const IID_ICLASSFACTORY: GUID = GUID::from_u128(0x00000001_0000_0000_c000_000000000046);
const IID_IOBJECTWITHSITE: GUID = GUID::from_u128(0xfc4801a3_2ba9_11cf_a229_00aa003d7352);
const IID_IXAMLDIAGNOSTICS: GUID = GUID::from_u128(0x18c9e2b6_3f43_4116_9f2b_ff935d7770d2);
const IID_IVISUALTREESERVICE2: GUID = GUID::from_u128(0x130f5136_ec43_4f61_89c7_9801a36d2e95);
const IID_IVTSCALLBACK: GUID = GUID::from_u128(0xaa7a8931_80e4_4fec_8f3b_553f87b4966e);
const IID_IVTSCALLBACK2: GUID = GUID::from_u128(0xbad9eb88_ae77_4397_b948_5fa2db0a19ea);

const S_OK: HRESULT = 0;
const S_FALSE: HRESULT = 1;

// ------------------------------------------------------------------ log

fn log(txt: &str) {
    use std::io::Write;
    let Some(base) = std::env::var_os("LOCALAPPDATA") else { return };
    let pasta = std::path::PathBuf::from(base).join("TaskbarZ");
    let _ = std::fs::create_dir_all(&pasta);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(pasta.join("explorer-tap.log")) {
        let _ = writeln!(f, "[{}] {txt}", unsafe { GetCurrentThreadId() });
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe fn texto_bstr(b: BSTR) -> String {
    if b.is_null() {
        return String::new();
    }
    let n = unsafe { SysStringLen(b) } as usize;
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(b, n) })
}

#[link(name = "oleaut32")]
unsafe extern "system" {
    fn SysAllocString(psz: PCWSTR) -> BSTR;
    fn SysFreeString(b: BSTR);
    fn SysStringLen(b: BSTR) -> u32;
}

// ------------------------------------------------------------------ interfaces usadas

#[repr(C)]
struct IUnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

/// IVisualTreeService2 (xamlom.h), na ordem da vtable.
#[repr(C)]
struct VtsVtbl {
    base: IUnknownVtbl,
    advise: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    unadvise: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    get_enums: usize,
    create_instance: unsafe extern "system" fn(*mut c_void, BSTR, BSTR, *mut u64) -> HRESULT,
    get_property_values_chain: unsafe extern "system" fn(*mut c_void, u64, *mut u32, *mut *mut PropertyChainSource, *mut u32, *mut *mut PropertyChainValue) -> HRESULT,
    set_property: unsafe extern "system" fn(*mut c_void, u64, u64, u32) -> HRESULT,
    clear_property: usize,
    get_collection_count: usize,
    get_collection_elements: usize,
    add_child: usize,
    remove_child: usize,
    clear_children: usize,
    get_property_index: unsafe extern "system" fn(*mut c_void, u64, PCWSTR, *mut u32) -> HRESULT,
}

unsafe fn vtbl<T>(p: *mut c_void) -> &'static T {
    unsafe { &**(p as *const *const T) }
}

unsafe fn qi(p: *mut c_void, iid: &GUID) -> *mut c_void {
    let mut out = std::ptr::null_mut();
    unsafe { (vtbl::<IUnknownVtbl>(p).query_interface)(p, iid, &mut out) };
    out
}

#[repr(C)]
struct PropertyChainSource {
    handle: u64,
    target_type: BSTR,
    name: BSTR,
    source: i32,
    src: SourceInfo,
}

#[repr(C)]
struct PropertyChainValue {
    index: u32,
    tipo: BSTR,
    declaring_type: BSTR,
    value_type: BSTR,
    item_type: BSTR,
    value: BSTR,
    overridden: i32,
    metadata_bits: i64,
    property_name: BSTR,
    property_chain_index: u32,
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(p: *const c_void);
}

/// Indice de uma propriedade pela cadeia de valores do elemento (o que o inspetor do Visual
/// Studio usa). Libera tudo que a chamada devolveu.
unsafe fn indice_pela_cadeia(vts: *mut c_void, alvo: u64, nome: &str) -> Option<u32> {
    let v = unsafe { vtbl::<VtsVtbl>(vts) };
    let (mut ns, mut nv) = (0u32, 0u32);
    let (mut fontes, mut valores): (*mut PropertyChainSource, *mut PropertyChainValue) = (std::ptr::null_mut(), std::ptr::null_mut());
    let hr = unsafe { (v.get_property_values_chain)(vts, alvo, &mut ns, &mut fontes, &mut nv, &mut valores) };
    if hr < 0 {
        log(&format!("cadeia de propriedades falhou ({hr:#x})"));
        return None;
    }
    let mut achado = None;
    unsafe {
        for i in 0..nv as usize {
            let pv = &*valores.add(i);
            if achado.is_none() && texto_bstr(pv.property_name) == nome {
                achado = Some(pv.index);
            }
            for b in [pv.tipo, pv.declaring_type, pv.value_type, pv.item_type, pv.value, pv.property_name] {
                if !b.is_null() {
                    SysFreeString(b);
                }
            }
        }
        for i in 0..ns as usize {
            let f = &*fontes.add(i);
            for b in [f.target_type, f.name, f.src.file_name, f.src.hash] {
                if !b.is_null() {
                    SysFreeString(b);
                }
            }
        }
        CoTaskMemFree(valores.cast());
        CoTaskMemFree(fontes.cast());
    }
    achado
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ParentChildRelation {
    parent: u64,
    child: u64,
    child_index: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SourceInfo {
    file_name: BSTR,
    line: u32,
    column: u32,
    char_position: u32,
    hash: BSTR,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VisualElement {
    handle: u64,
    src: SourceInfo,
    tipo: BSTR,
    nome: BSTR,
    num_children: u32,
}

// ------------------------------------------------------------------ tema

/// Valor de um estilo: tipo XAML (sem o namespace raiz) e o texto do valor.
struct Estilo {
    propriedade: &'static str,
    tipo: &'static str,
    valor: &'static str,
    /// De onde vem a DependencyProperty: (classe WinRT, IID das estaticas, posicao do getter).
    dp: (&'static str, u128, usize),
}

const PANEL_BG: (&str, u128, usize) = ("Microsoft.UI.Xaml.Controls.Panel", 0x76a9caa7_a5d4_5061_a325_17c76f66de51, 0);
const GRID_BORDA: (&str, u128, usize) = ("Microsoft.UI.Xaml.Controls.Grid", 0xef9cf81d_a431_50f4_abf5_3023fe447704, 1);
const GRID_ESPESSURA: (&str, u128, usize) = ("Microsoft.UI.Xaml.Controls.Grid", 0xef9cf81d_a431_50f4_abf5_3023fe447704, 2);
const CONTROL_BG: (&str, u128, usize) = ("Microsoft.UI.Xaml.Controls.Control", 0xc3ae388d_aa36_5e10_acac_98415f47bcc7, 17);
const SHAPE_FILL: (&str, u128, usize) = ("Microsoft.UI.Xaml.Shapes.Shape", 0xea407c43_8a09_587a_958a_4dd17d217ce1, 0);

const TRANSPARENTE: Estilo = Estilo { propriedade: "Background", tipo: "Media.SolidColorBrush", valor: "#00000000", dp: PANEL_BG };
const LINHA_EMBAIXO: Estilo = Estilo { propriedade: "BorderThickness", tipo: "Thickness", valor: "0,0,0,1", dp: GRID_ESPESSURA };
const COR_LINHA: Estilo = Estilo { propriedade: "BorderBrush", tipo: "Media.SolidColorBrush", valor: "#40A0A0A0", dp: GRID_BORDA };

/// Regras do tema Liquid Glass do Explorer.
/// (tipo do elemento, nome, tipo do pai ou "", estilos). Tipos sem namespace: o final do nome.
const REGRAS: &[(&str, &str, &str, &[Estilo])] = &[
    ("Grid", "", "FileExplorerExtensions.CommandBarControl_Wave1", &[TRANSPARENTE, LINHA_EMBAIXO, COR_LINHA]),
    ("Grid", "CommandBarControlRootGrid", "", &[TRANSPARENTE, LINHA_EMBAIXO, COR_LINHA]),
    ("CommandBar", "FileExplorerCommandBar", "", &[Estilo { dp: CONTROL_BG, ..TRANSPARENTE }]),
    ("Grid", "NavigationBarControlGrid", "", &[TRANSPARENTE]),
    ("Path", "SelectedBackgroundPath", "", &[Estilo { propriedade: "Fill", tipo: "Media.SolidColorBrush", valor: "#40404040", dp: SHAPE_FILL }]),
    ("Grid", "HomeViewRootGrid", "", &[TRANSPARENTE]),
    ("Grid", "", "FileExplorerExtensions.GalleryViewControl", &[TRANSPARENTE]),
    ("Grid", "GalleryRootGrid", "", &[TRANSPARENTE]),
    ("Grid", "DetailsViewControlRootGrid", "", &[TRANSPARENTE]),
    ("Grid", "", "StackPanel#DetailsViewThumbnail", &[TRANSPARENTE]),
    ("ToolTip", "", "", &[Estilo { propriedade: "Background", tipo: "Media.SolidColorBrush", valor: "#B3121212", dp: CONTROL_BG }]),
];

#[link(name = "runtimeobject")]
unsafe extern "system" {
    fn RoGetActivationFactory(classe: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT;
    fn WindowsCreateString(s: PCWSTR, n: u32, out: *mut *mut c_void) -> HRESULT;
    fn WindowsDeleteString(s: *mut c_void) -> HRESULT;
}

unsafe fn soltar(p: *mut c_void) {
    if !p.is_null() {
        unsafe { (vtbl::<IUnknownVtbl>(p).release)(p) };
    }
}

/// Entrada `i` da vtable (0 = QueryInterface).
unsafe fn metodo(p: *mut c_void, i: usize) -> usize {
    unsafe { *(*(p as *const *const usize)).add(i) }
}

/// A DependencyProperty pelo getter das estaticas da classe (ex. Panel.BackgroundProperty).
unsafe fn dependency_property(dp: (&str, u128, usize)) -> Result<*mut c_void, String> {
    let nome: Vec<u16> = dp.0.encode_utf16().collect();
    let mut hs = std::ptr::null_mut();
    unsafe { WindowsCreateString(nome.as_ptr(), nome.len() as u32, &mut hs) };
    let mut estaticas = std::ptr::null_mut();
    let hr = unsafe { RoGetActivationFactory(hs, &GUID::from_u128(dp.1), &mut estaticas) };
    unsafe { WindowsDeleteString(hs) };
    if hr < 0 || estaticas.is_null() {
        return Err(format!("fabrica {} ({hr:#x})", dp.0));
    }
    type Get = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
    let get: Get = unsafe { std::mem::transmute(metodo(estaticas, 6 + dp.2)) };
    let mut prop = std::ptr::null_mut();
    let hr = unsafe { get(estaticas, &mut prop) };
    unsafe { soltar(estaticas) };
    if hr < 0 || prop.is_null() {
        return Err(format!("propriedade de {} ({hr:#x})", dp.0));
    }
    Ok(prop)
}

/// IXamlDiagnostics::GetIInspectableFromHandle.
unsafe fn objeto(diag: *mut c_void, h: u64) -> Result<*mut c_void, String> {
    type F = unsafe extern "system" fn(*mut c_void, u64, *mut *mut c_void) -> HRESULT;
    let f: F = unsafe { std::mem::transmute(metodo(diag, 3 + 3)) };
    let mut o = std::ptr::null_mut();
    let hr = unsafe { f(diag, h, &mut o) };
    if hr < 0 || o.is_null() { Err(format!("objeto {h:#x} ({hr:#x})")) } else { Ok(o) }
}

const IID_IDEPENDENCYOBJECT: GUID = GUID::from_u128(0xe7beaee7_160e_50f7_8789_d63463f979fa);

fn tipo_curto(t: &str) -> &str {
    // "Microsoft.UI.Xaml.Controls.Grid" -> "Grid"; tipos do proprio Explorer mantem o namespace dele.
    for raiz in ["Microsoft.UI.Xaml.Controls.", "Microsoft.UI.Xaml.Shapes.", "Windows.UI.Xaml.Controls.", "Windows.UI.Xaml.Shapes."] {
        if let Some(r) = t.strip_prefix(raiz) {
            return r;
        }
    }
    t
}

/// O bloco "explorer" do config.json do Taskbar Z (o mesmo `ExplorerTema` das Preferencias).
#[derive(Clone, Copy)]
pub(crate) struct Opcoes {
    pub ativo: bool,
    /// Material do DWM (2 Mica, 3 acrilico, 4 Mica Alt).
    pub fundo: u32,
    pub escuro: bool,
    pub barras_transparentes: bool,
    pub vidro_sem_foco: bool,
    pub pilula_lateral: bool,
    pub cabecalho_vidro: bool,
    pub divisoria_oculta: bool,
    /// Forca das pilulas de selecao (100 = padrao).
    pub intensidade: u32,
    /// Material personalizado: cor misturada ao vidro e quanto dela entra (0..100).
    pub personalizado: bool,
    pub cor: [u8; 3],
    pub opacidade: u32,
}

impl Opcoes {
    /// Cor de fundo das areas XAML: transparente, ou a matiz do material personalizado.
    pub fn fundo_xaml(&self) -> String {
        if self.personalizado && self.opacidade > 0 {
            let a = (self.opacidade.min(100) * 255 / 100) as u8;
            format!("#{a:02X}{:02X}{:02X}{:02X}", self.cor[0], self.cor[1], self.cor[2])
        } else {
            "#00000000".into()
        }
    }
}

/// Lido no maximo a cada 2 s.
pub(crate) fn tema() -> Opcoes {
    static CACHE: Mutex<Option<(std::time::Instant, Opcoes)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((t, v)) = *c
        && t.elapsed() < std::time::Duration::from_secs(2)
    {
        return v;
    }
    let bloco = std::env::var_os("APPDATA")
        .and_then(|a| std::fs::read_to_string(std::path::PathBuf::from(a).join("TaskbarZ").join("config.json")).ok())
        .and_then(|t| {
            let compacto: String = t.chars().filter(|c| !c.is_whitespace()).collect();
            let i = compacto.find("\"explorer\":{")?;
            compacto[i..].split('}').next().map(str::to_string)
        })
        .unwrap_or_default();
    let flag = |nome: &str, padrao: bool| {
        if bloco.contains(&format!("\"{nome}\":true")) {
            true
        } else if bloco.contains(&format!("\"{nome}\":false")) {
            false
        } else {
            padrao
        }
    };
    let numero = |nome: &str, padrao: u32| {
        let chave = format!("\"{nome}\":");
        bloco.find(&chave).and_then(|i| bloco[i + chave.len()..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(padrao)
    };
    let fundo = if bloco.contains("\"MicaAlt\"") { 4 } else if bloco.contains("\"Mica\"") { 2 } else { 3 };
    let cor = {
        let chave = "\"material_cor\":[";
        bloco
            .find(chave)
            .and_then(|i| {
                let v: Vec<u8> = bloco[i + chave.len()..].split(']').next()?.split(',').filter_map(|n| n.parse().ok()).collect();
                (v.len() == 3).then(|| [v[0], v[1], v[2]])
            })
            .unwrap_or([32, 32, 40])
    };
    // Tema so vale com o Taskbar Z aberto: fechou (ou caiu), o Explorer volta ao padrao.
    let shell_vivo = unsafe { !FindWindowW(wide("TaskbarZ.Principal").as_ptr(), std::ptr::null()).is_null() };
    let v = Opcoes {
        ativo: flag("ativo", false) && shell_vivo,
        fundo,
        escuro: flag("escuro", true),
        barras_transparentes: flag("barras_transparentes", true),
        vidro_sem_foco: flag("vidro_sem_foco", true),
        pilula_lateral: flag("pilula_lateral", true),
        cabecalho_vidro: flag("cabecalho_vidro", true),
        divisoria_oculta: flag("divisoria_oculta", true),
        intensidade: numero("intensidade_selecao", 100).clamp(25, 300),
        personalizado: bloco.contains("\"Personalizado\""),
        cor,
        opacidade: numero("material_opacidade", 35).min(100),
    };
    *c = Some((std::time::Instant::now(), v));
    v
}

fn tema_ativo() -> bool {
    tema().ativo
}

// ------------------------------------------------------------------ callback da arvore

#[repr(C)]
struct CallbackVtbl {
    base: IUnknownVtbl,
    on_visual_tree_change: unsafe extern "system" fn(*mut c_void, ParentChildRelation, VisualElement, i32) -> HRESULT,
    on_element_state_changed: unsafe extern "system" fn(*mut c_void, u64, i32, PCWSTR) -> HRESULT,
}

#[repr(C)]
struct Callback {
    vtbl: *const CallbackVtbl,
    refs: AtomicU32,
    vts: usize,
    diag: usize,
    /// Thread em que o site chegou (log).
    thread: u32,
    /// "Microsoft.UI.Xaml" (WinUI 3) ou "Windows.UI.Xaml" (XAML do sistema).
    raiz: Mutex<Option<String>>,
    /// handle -> "Tipo#Nome", para as regras que olham o pai.
    elementos: Mutex<HashMap<u64, String>>,
    /// Cache de valores criados (tipo+valor -> handle).
    valores: Mutex<HashMap<String, u64>>,
    contados: AtomicU32,
}

static CALLBACK_VTBL: CallbackVtbl = CallbackVtbl {
    base: IUnknownVtbl { query_interface: cb_qi, add_ref: cb_add_ref, release: cb_release },
    on_visual_tree_change: cb_mudou,
    on_element_state_changed: cb_estado,
};

unsafe extern "system" fn cb_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let iid = unsafe { &*iid };
    if guid_igual(iid, &IID_IUNKNOWN) || guid_igual(iid, &IID_IVTSCALLBACK) || guid_igual(iid, &IID_IVTSCALLBACK2) {
        unsafe {
            *out = this;
            cb_add_ref(this);
        }
        return S_OK;
    }
    unsafe { *out = std::ptr::null_mut() };
    E_NOINTERFACE
}

unsafe extern "system" fn cb_add_ref(this: *mut c_void) -> u32 {
    unsafe { (*(this as *const Callback)).refs.fetch_add(1, Ordering::SeqCst) + 1 }
}

unsafe extern "system" fn cb_release(this: *mut c_void) -> u32 {
    let n = unsafe { (*(this as *const Callback)).refs.fetch_sub(1, Ordering::SeqCst) - 1 };
    if n == 0 {
        drop(unsafe { Box::from_raw(this as *mut Callback) });
    }
    n
}

unsafe extern "system" fn cb_estado(_: *mut c_void, _: u64, _: i32, _: PCWSTR) -> HRESULT {
    S_OK
}

unsafe extern "system" fn cb_mudou(this: *mut c_void, rel: ParentChildRelation, el: VisualElement, mutacao: i32) -> HRESULT {
    let cb = unsafe { &*(this as *const Callback) };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { cb.mudou(rel, el, mutacao) }));
    if r.is_err() {
        log("panico no callback (ignorado)");
    }
    S_OK
}

impl Callback {
    unsafe fn mudou(&self, rel: ParentChildRelation, el: VisualElement, mutacao: i32) {
        if mutacao != 0 {
            if let Ok(mut m) = self.elementos.lock() {
                m.remove(&el.handle);
            }
            return;
        }
        if !tema_ativo() {
            return;
        }
        let barras = tema().barras_transparentes;
        let tipo = unsafe { texto_bstr(el.tipo) };
        let nome = unsafe { texto_bstr(el.nome) };
        {
            let mut raiz = self.raiz.lock().unwrap();
            if raiz.is_none() {
                for r in ["Microsoft.UI.Xaml", "Windows.UI.Xaml"] {
                    if tipo.starts_with(r) {
                        *raiz = Some(r.to_string());
                        log(&format!("arvore XAML: {r}"));
                        estender_vidro();
                        break;
                    }
                }
            }
        }
        let curto = tipo_curto(&tipo).to_string();
        let chave = if nome.is_empty() { curto.clone() } else { format!("{curto}#{nome}") };
        let pai = self.elementos.lock().ok().and_then(|m| m.get(&rel.parent).cloned()).unwrap_or_default();
        if let Ok(mut m) = self.elementos.lock() {
            m.insert(el.handle, chave);
        }
        for (t, n, p, estilos) in REGRAS {
            if *t != curto || (!n.is_empty() && *n != nome) {
                continue;
            }
            if !barras {
                continue;
            }
            if !p.is_empty() {
                // "Tipo" casa com o tipo do pai; "Tipo#Nome" casa exato.
                let casa = if p.contains('#') { pai == *p } else { pai == *p || pai.starts_with(&format!("{p}#")) };
                if !casa {
                    continue;
                }
            }
            // Aplica logo depois, ja com o elemento montado (no meio do aviso de "adicionado" o
            // servico ainda nao acha as propriedades dele).
            // O objeto e pego ja no aviso (o handle pode nao valer depois); o timer so aplica.
            let obj = match unsafe { objeto(self.diag as *mut c_void, el.handle) } {
                Ok(o) => o,
                Err(x) => {
                    log(&format!("cb {:x} (thread do site {}) sem o objeto: {x}", self as *const Callback as usize, self.thread));
                    continue;
                }
            };
            PENDENTES.with(|p| p.borrow_mut().push((self as *const Callback as usize, obj as usize, *estilos as *const [Estilo] as *const Estilo as usize, estilos.len())));
            unsafe { SetTimer(std::ptr::null_mut(), 0, 60, Some(aplicar_pendentes)) };
            if *t == "CommandBar" || *n == "NavigationBarControlGrid" {
                // A janela pode ter refeito a moldura: estende o vidro de novo.
                estender_vidro();
            }
        }
    }

    /// IDependencyObject::SetValue(dp, valor) no objeto de verdade. O valor sai de um elemento
    /// temporario lido pelo XamlReader com o atributo (ex. <Grid Background="#00000000"/>), entao
    /// o proprio XAML converte o texto: cor, pincel, espessura.
    unsafe fn aplicar(&self, obj: *mut c_void, e: &Estilo) {
        let r = unsafe { self.definir(obj, e) };
        match r {
            Ok(()) => {}
            Err(x) => log(&format!("falha em {}: {x}", e.propriedade)),
        }
    }

    unsafe fn definir(&self, obj: *mut c_void, e: &Estilo) -> Result<(), String> {
        let dobj = unsafe { qi(obj, &IID_IDEPENDENCYOBJECT) };
        if dobj.is_null() {
            return Err("nao e DependencyObject".into());
        }
        let r = (|| unsafe {
            let dp = dependency_property(e.dp)?;
            let v = match valor_xaml(e, dp) {
                Ok(v) => v,
                Err(x) => {
                    soltar(dp);
                    return Err(x);
                }
            };
            type Set = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT;
            let set: Set = std::mem::transmute(metodo(dobj, 6 + 1));
            let hr = set(dobj, dp, v);
            soltar(dp);
            soltar(v);
            if hr < 0 { Err(format!("SetValue ({hr:#x})")) } else { Ok(()) }
        })();
        unsafe { soltar(dobj) };
        r
    }
}

const IID_IXAMLREADERSTATICS: GUID = GUID::from_u128(0x82a4cd9e_435e_5aeb_8c4f_300cece45cae);

/// Valor ja convertido pelo XAML: carrega um elemento temporario com o atributo e le de volta.
unsafe fn valor_xaml(e: &Estilo, dp: *mut c_void) -> Result<*mut c_void, String> {
    let dono = match e.dp.0 {
        "Microsoft.UI.Xaml.Controls.Control" => "ContentControl",
        "Microsoft.UI.Xaml.Shapes.Shape" => "Rectangle",
        _ => "Grid",
    };
    // Fundo "transparente" das barras vira a matiz do material personalizado, se houver.
    let valor = if e.valor == "#00000000" { tema().fundo_xaml() } else { e.valor.to_string() };
    let xaml = format!("<{dono} xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" {}=\"{}\"/>", e.propriedade, valor);
    unsafe {
        let nome: Vec<u16> = "Microsoft.UI.Xaml.Markup.XamlReader".encode_utf16().collect();
        let mut hs = std::ptr::null_mut();
        WindowsCreateString(nome.as_ptr(), nome.len() as u32, &mut hs);
        let mut leitor = std::ptr::null_mut();
        let hr = RoGetActivationFactory(hs, &IID_IXAMLREADERSTATICS, &mut leitor);
        WindowsDeleteString(hs);
        if hr < 0 || leitor.is_null() {
            return Err(format!("XamlReader ({hr:#x})"));
        }
        let texto: Vec<u16> = xaml.encode_utf16().collect();
        let mut ht = std::ptr::null_mut();
        WindowsCreateString(texto.as_ptr(), texto.len() as u32, &mut ht);
        type Load = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
        let load: Load = std::mem::transmute(metodo(leitor, 6));
        let mut temp = std::ptr::null_mut();
        let hr = load(leitor, ht, &mut temp);
        WindowsDeleteString(ht);
        soltar(leitor);
        if hr < 0 || temp.is_null() {
            return Err(format!("XamlReader.Load ({hr:#x}) {xaml}"));
        }
        let dtemp = qi(temp, &IID_IDEPENDENCYOBJECT);
        soltar(temp);
        if dtemp.is_null() {
            return Err("temporario sem DependencyObject".into());
        }
        type Get = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
        let get: Get = std::mem::transmute(metodo(dtemp, 6));
        let mut v = std::ptr::null_mut();
        let hr = get(dtemp, dp, &mut v);
        soltar(dtemp);
        if hr < 0 || v.is_null() { Err(format!("GetValue ({hr:#x})")) } else { Ok(v) }
    }
}

/// Acrilico do Windows na janela inteira do Explorer desta thread (a faixa XAML transparente
/// mostra o vidro que fica atras).
fn estender_vidro() {
    unsafe extern "system" fn cb(h: HWND, _: LPARAM) -> BOOL {
        let mut buf = [0u16; 64];
        let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), 64) } as usize;
        if String::from_utf16_lossy(&buf[..n]) == "CabinetWClass" {
            unsafe {
                if *pintura::DIAGNOSTICO && GetPropW(h, wide("TaskbarZ.Listado").as_ptr()).is_null() {
                    SetPropW(h, wide("TaskbarZ.Listado").as_ptr(), 1 as HANDLE);
                    listar_filhas(h);
                }
                vidro_na_janela(h);
                pintura::instalar();
                // O Explorer refaz a moldura ao ativar e redimensionar: volta a estender depois.
                windows_sys::Win32::UI::Shell::SetWindowSubclass(h, Some(sub_vidro), 0x7A42, 0);
            }
        }
        1
    }
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(cb), 0) };
}

/// Diagnostico: a hierarquia de janelas filhas no log (uma vez por janela).
unsafe fn listar_filhas(topo: HWND) {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let topo = l as HWND;
        let mut buf = [0u16; 128];
        let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), 128) } as usize;
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetWindowRect(h, &mut r) };
        let mut d = 0;
        let mut p = h;
        while p != topo && !p.is_null() {
            p = unsafe { GetParent(p) };
            d += 1;
        }
        let vis = unsafe { IsWindowVisible(h) } != 0;
        let ex = unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32;
        log(&format!("{}{} {}{},{} {}x{} ex={ex:#x}", "  ".repeat(d), String::from_utf16_lossy(&buf[..n]), if vis { "" } else { "(oculta) " }, r.left, r.top, r.right - r.left, r.bottom - r.top));
        1
    }
    unsafe { EnumChildWindows(topo, Some(cb), topo as LPARAM) };
}

unsafe fn vidro_na_janela(h: HWND) {
    if !tema_ativo() {
        return;
    }
    unsafe {
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        DwmExtendFrameIntoClientArea(h, &m);
        let o = tema();
        let (fundo, escuro_u) = (o.fundo, o.escuro as u32);
        DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const escuro_u).cast(), 4);
        DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE as u32, (&raw const fundo).cast(), 4);
        cobrir_divisoria(h);
    }
}

// ------------------------------------------------------------------ divisoria da lateral

const PROP_VAO: &str = "TaskbarZ.Vao";

fn classe(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), 64) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// O vao de ~4 px entre a lateral e a lista e o fundo do quadro DirectUI, que fica escuro e
/// opaco sobre o vidro. A lista (o CtrlNotifySink com o SHELLDLL_DefView) e esticada para a
/// esquerda ate encostar na lateral; o mouse nessa faixa continua indo para a divisoria (que
/// redimensiona a lateral).
unsafe fn cobrir_divisoria(topo: HWND) {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let achados = unsafe { &mut *(l as *mut (HWND, HWND)) };
        if classe(h) == "CtrlNotifySink" {
            let filho = unsafe { GetWindow(h, GW_CHILD) };
            match classe(filho).as_str() {
                "NamespaceTreeControl" => achados.0 = h,
                "SHELLDLL_DefView" => achados.1 = h,
                _ => {}
            }
        }
        1
    }
    let mut achados: (HWND, HWND) = (std::ptr::null_mut(), std::ptr::null_mut());
    unsafe { EnumChildWindows(topo, Some(cb), (&raw mut achados) as LPARAM) };
    let (arvore, lista) = achados;
    if !arvore.is_null() {
        unsafe { vidro_na_arvore(arvore) };
    }
    if arvore.is_null() || lista.is_null() {
        return;
    }
    unsafe {
        windows_sys::Win32::UI::Shell::SetWindowSubclass(lista, Some(sub_lista), 0x7A43, arvore as usize);
        // Os filhos da lista deixam o mouse da faixa esticada passar para a divisoria.
        unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
            unsafe { windows_sys::Win32::UI::Shell::SetWindowSubclass(h, Some(sub_faixa), 0x7A44, l as usize) };
            1
        }
        SetWindowSubclass_faixa(lista);
        EnumChildWindows(lista, Some(cada), lista as LPARAM);
        // Forca um reposicionamento para o ajuste valer ja.
        let pai = GetParent(lista);
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(lista, &mut r);
        let mut p = [POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom }];
        windows_sys::Win32::Graphics::Gdi::MapWindowPoints(std::ptr::null_mut(), pai, p.as_mut_ptr(), 2);
        SetWindowPos(lista, std::ptr::null_mut(), p[0].x, p[0].y, p[1].x - p[0].x, p[1].y - p[0].y, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

// ------------------------------------------------------------------ rolagem da lateral

/// A barra de rolagem da arvore (a faixa preta ao lado dos alfinetes) vira vidro: o trilho
/// some e fica so um fio translucido no lugar do polegar. A arvore tambem ganha 8 px de folga
/// na direita, para os alfinetes nao encostarem na borda.
unsafe fn vidro_na_arvore(caixa: HWND) {
    unsafe extern "system" fn cb(h: HWND, _: LPARAM) -> BOOL {
        if classe(h) == "SysTreeView32" {
            unsafe {
                if windows_sys::Win32::UI::Shell::SetWindowSubclass(h, Some(sub_arvore), 0x7A45, 0) != 0
                    && GetPropW(h, wide("TaskbarZ.Folga").as_ptr()).is_null()
                {
                    SetPropW(h, wide("TaskbarZ.Folga").as_ptr(), 1 as HANDLE);
                    // Recalcula a area nao-cliente (a folga entra no WM_NCCALCSIZE).
                    SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
                }
            }
        }
        1
    }
    unsafe { EnumChildWindows(caixa, Some(cb), 0) };
}

fn folga_arvore(h: HWND) -> i32 {
    // GetDeviceCaps(LOGPIXELSX) da janela: o DPI do monitor dela (Explorer e per-monitor v2).
    let dc = unsafe { windows_sys::Win32::Graphics::Gdi::GetDC(h) };
    let dpi = unsafe { windows_sys::Win32::Graphics::Gdi::GetDeviceCaps(dc, 88) }.max(96);
    unsafe { windows_sys::Win32::Graphics::Gdi::ReleaseDC(h, dc) };
    8 * dpi / 96
}

unsafe extern "system" fn sub_arvore(h: HWND, msg: u32, w: WPARAM, l: LPARAM, id: usize, _: usize) -> LRESULT {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    if msg == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(h, Some(sub_arvore), id) };
        return unsafe { DefSubclassProc(h, msg, w, l) };
    }
    let r = unsafe { DefSubclassProc(h, msg, w, l) };
    if !tema_ativo() {
        return r;
    }
    match msg {
        WM_NCCALCSIZE if w != 0 => unsafe {
            let p = &mut *(l as *mut NCCALCSIZE_PARAMS);
            p.rgrc[0].right -= folga_arvore(h);
        },
        WM_NCPAINT | WM_PAINT | WM_VSCROLL | WM_MOUSEWHEEL | WM_NCMOUSEMOVE | WM_NCMOUSELEAVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_TIMER | WM_SIZE | 0x02A3
        | WM_KEYDOWN => unsafe { pintar_rolagem(h) },
        _ => {}
    }
    r
}

/// Pinta por cima da area nao-cliente da direita (folga + barra de rolagem): preto (= vidro,
/// alfa 0) e um fio arredondado translucido onde esta o polegar.
unsafe fn pintar_rolagem(h: HWND) {
    unsafe {
        let mut rj = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(h, &mut rj);
        GetClientRect(h, &mut rc);
        let mut p = [POINT { x: rc.left, y: rc.top }, POINT { x: rc.right, y: rc.bottom }];
        windows_sys::Win32::Graphics::Gdi::MapWindowPoints(h, std::ptr::null_mut(), p.as_mut_ptr(), 2);
        // Coordenadas da janela (origem no canto dela).
        let faixa = RECT { left: p[1].x - rj.left, top: 0, right: rj.right - rj.left, bottom: rj.bottom - rj.top };
        if faixa.right - faixa.left <= 0 {
            return;
        }
        let dc = windows_sys::Win32::Graphics::Gdi::GetWindowDC(h);
        if dc.is_null() {
            return;
        }
        let preto = windows_sys::Win32::Graphics::Gdi::GetStockObject(windows_sys::Win32::Graphics::Gdi::BLACK_BRUSH);
        let ok = windows_sys::Win32::Graphics::Gdi::FillRect(dc, &faixa, preto);
        // Mesma matiz da lateral (material personalizado), senao a folga vira um fio mais claro.
        pintura::matiz(dc, &faixa);
        if *pintura::DIAGNOSTICO {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            if N.fetch_add(1, Ordering::SeqCst) < 20 {
                log(&format!("rolagem: faixa {},{}-{},{} ok={ok} janela {}x{}", faixa.left, faixa.top, faixa.right, faixa.bottom, rj.right - rj.left, rj.bottom - rj.top));
            }
        }
        let mut sbi: SCROLLBARINFO = std::mem::zeroed();
        sbi.cbSize = size_of::<SCROLLBARINFO>() as u32;
        // OBJID_VSCROLL = -5; STATE_SYSTEM_INVISIBLE = 0x8000.
        if GetWindowLongW(h, GWL_STYLE) as u32 & WS_VSCROLL != 0
            && GetScrollBarInfo(h, -5i32, &mut sbi) != 0
            && sbi.rgstate[0] & 0x8000 == 0
            && sbi.xyThumbBottom > sbi.xyThumbTop
        {
            let k = folga_arvore(h) as f32 / 8.0;
            let larg = (3.0 * k).round() as i32;
            let cx = (sbi.rcScrollBar.left + sbi.rcScrollBar.right) / 2 - rj.left;
            let y0 = sbi.rcScrollBar.top - rj.top + sbi.xyThumbTop + (2.0 * k) as i32;
            let y1 = sbi.rcScrollBar.top - rj.top + sbi.xyThumbBottom - (2.0 * k) as i32;
            pintura::forma(dc, cx - larg / 2, y0, larg, (y1 - y0).max(larg), larg as f32 / 2.0, pintura::BRANCO, 90, 0, None);
        }
        windows_sys::Win32::Graphics::Gdi::ReleaseDC(h, dc);
    }
}

#[allow(non_snake_case)]
unsafe fn SetWindowSubclass_faixa(lista: HWND) {
    unsafe { windows_sys::Win32::UI::Shell::SetWindowSubclass(lista, Some(sub_faixa), 0x7A44, lista as usize) };
}

/// Na faixa que cobre o vao, o hit-test devolve HTTRANSPARENT: o clique e o arrasto chegam a
/// divisoria do quadro, que redimensiona a lateral.
unsafe extern "system" fn sub_faixa(h: HWND, msg: u32, w: WPARAM, l: LPARAM, id: usize, lista: usize) -> LRESULT {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    if msg == WM_NCHITTEST {
        let nome = wide(PROP_VAO);
        let vao = unsafe { GetPropW(lista as HWND, nome.as_ptr()) } as isize as i32;
        if vao > 0 {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            unsafe { GetWindowRect(lista as HWND, &mut r) };
            let x = (l & 0xFFFF) as i16 as i32;
            if x < r.left + vao {
                return HTTRANSPARENT as LRESULT;
            }
        }
    }
    if msg == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(h, Some(sub_faixa), id) };
    }
    unsafe { DefSubclassProc(h, msg, w, l) }
}

/// Lado direito da lateral, em coordenadas do pai da lista.
unsafe fn borda_da_lateral(arvore: HWND, pai: HWND) -> i32 {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(arvore, &mut r) };
    let mut p = [POINT { x: r.right, y: r.top }];
    unsafe { windows_sys::Win32::Graphics::Gdi::MapWindowPoints(std::ptr::null_mut(), pai, p.as_mut_ptr(), 1) };
    p[0].x
}

unsafe extern "system" fn sub_lista(h: HWND, msg: u32, w: WPARAM, l: LPARAM, id: usize, arvore: usize) -> LRESULT {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    match msg {
        WM_WINDOWPOSCHANGING if tema_ativo() && tema().divisoria_oculta => {
            let wp = unsafe { &mut *(l as *mut WINDOWPOS) };
            if wp.flags & SWP_NOMOVE == 0 && wp.flags & SWP_NOSIZE == 0 {
                let arvore = arvore as HWND;
                if unsafe { IsWindowVisible(arvore) } != 0 {
                    let borda = unsafe { borda_da_lateral(arvore, GetParent(h)) };
                    let vao = wp.x - borda;
                    if vao > 0 && vao <= 16 {
                        wp.x -= vao;
                        wp.cx += vao;
                        let nome = wide(PROP_VAO);
                        unsafe { SetPropW(h, nome.as_ptr(), vao as isize as HANDLE) };
                    }
                }
            }
        }
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(h, Some(sub_lista), id);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(h, msg, w, l) }
}

/// SetWindowCompositionAttribute (WCA_ACCENT_POLICY). 4 = acrilico, 0 = desligado; cor ABGR.
unsafe fn accent(h: HWND, estado: u32, cor: u32) {
    #[repr(C)]
    struct Accent {
        estado: u32,
        flags: u32,
        cor: u32,
        animacao: u32,
    }
    #[repr(C)]
    struct Dados {
        atributo: u32,
        dados: *mut c_void,
        tamanho: usize,
    }
    type Swca = unsafe extern "system" fn(HWND, *mut Dados) -> BOOL;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    unsafe {
        let user = GetModuleHandleW(wide("user32.dll").as_ptr());
        let Some(f) = GetProcAddress(user, c"SetWindowCompositionAttribute".as_ptr().cast()) else { return };
        let f: Swca = std::mem::transmute(f);
        let mut a = Accent { estado, flags: 2, cor, animacao: 0 };
        let mut d = Dados { atributo: 19, dados: (&raw mut a).cast(), tamanho: size_of::<Accent>() };
        f(h, &mut d);
    }
}

unsafe extern "system" fn sub_vidro(h: HWND, msg: u32, w: WPARAM, l: LPARAM, id: usize, _: usize) -> LRESULT {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    // Com o tema, a moldura fica sempre "ativa": o material do Windows nao vira cinza solido
    // quando o Explorer perde o foco.
    let w = if msg == WM_NCACTIVATE && tema_ativo() && tema().vidro_sem_foco { 1 } else { w };
    let r = unsafe { DefSubclassProc(h, msg, w, l) };
    match msg {
        WM_ACTIVATE | WM_NCACTIVATE | WM_SIZE | WM_DPICHANGED | WM_THEMECHANGED | WM_DWMCOMPOSITIONCHANGED | WM_SETTINGCHANGE => unsafe { vidro_na_janela(h) },
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(h, Some(sub_vidro), id);
        },
        _ => {}
    }
    r
}

// ------------------------------------------------------------------ TAP (IObjectWithSite)

#[repr(C)]
struct TapVtbl {
    base: IUnknownVtbl,
    set_site: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    get_site: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct Tap {
    vtbl: *const TapVtbl,
    refs: AtomicU32,
}

static TAP_VTBL: TapVtbl = TapVtbl {
    base: IUnknownVtbl { query_interface: tap_qi, add_ref: tap_add_ref, release: tap_release },
    set_site: tap_set_site,
    get_site: tap_get_site,
};

unsafe extern "system" fn tap_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let iid = unsafe { &*iid };
    if guid_igual(iid, &IID_IUNKNOWN) || guid_igual(iid, &IID_IOBJECTWITHSITE) {
        unsafe {
            *out = this;
            tap_add_ref(this);
        }
        return S_OK;
    }
    unsafe { *out = std::ptr::null_mut() };
    E_NOINTERFACE
}

unsafe extern "system" fn tap_add_ref(this: *mut c_void) -> u32 {
    unsafe { (*(this as *const Tap)).refs.fetch_add(1, Ordering::SeqCst) + 1 }
}

unsafe extern "system" fn tap_release(this: *mut c_void) -> u32 {
    let n = unsafe { (*(this as *const Tap)).refs.fetch_sub(1, Ordering::SeqCst) - 1 };
    if n == 0 {
        drop(unsafe { Box::from_raw(this as *mut Tap) });
    }
    n
}

unsafe extern "system" fn tap_get_site(_: *mut c_void, _: *const GUID, out: *mut *mut c_void) -> HRESULT {
    unsafe { *out = std::ptr::null_mut() };
    E_FAIL
}

thread_local! {
    static JA_LIGADO: Cell<bool> = const { Cell::new(false) };
    /// (callback, elemento, estilos, quantos) esperando o timer desta thread.
    static PENDENTES: std::cell::RefCell<Vec<(usize, usize, usize, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
}

unsafe extern "system" fn aplicar_pendentes(_: HWND, _: u32, id: usize, _: u32) {
    unsafe { KillTimer(std::ptr::null_mut(), id) };
    let lista = PENDENTES.with(|p| std::mem::take(&mut *p.borrow_mut()));
    for (cb, obj, estilos, n) in lista {
        let cb = unsafe { &*(cb as *const Callback) };
        let estilos = unsafe { std::slice::from_raw_parts(estilos as *const Estilo, n) };
        // O valor de antes de cada estilo, para devolver exatamente ele ao desligar.
        let originais: Vec<usize> = estilos.iter().map(|e| unsafe { valor_atual(obj as *mut c_void, e) } as usize).collect();
        for e in estilos {
            unsafe { cb.aplicar(obj as *mut c_void, e) };
        }
        // Guarda uma referencia fraca: da para desfazer (ClearValue) quando o Taskbar Z fechar
        // sem segurar o elemento vivo depois que a janela some.
        if let Some(fraca) = unsafe { referencia_fraca(obj as *mut c_void) } {
            APLICADOS.with(|a| a.borrow_mut().push((fraca, cb as *const Callback as usize, estilos.as_ptr() as usize, n, originais)));
        } else {
            for o in originais {
                unsafe { soltar(o as *mut c_void) };
            }
        }
        unsafe { soltar(obj as *mut c_void) };
    }
    // O Explorer refaz a moldura enquanto monta a janela: estende o vidro de novo no fim.
    estender_vidro();
    iniciar_vigia();
}

thread_local! {
    /// (IWeakReference, callback, estilos, n, valores originais) do que foi mudado nesta thread.
    static APLICADOS: std::cell::RefCell<Vec<(usize, usize, usize, usize, Vec<usize>)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Estado do tema da ultima checagem nesta thread (None = vigia ainda nao rodou).
    static ULTIMO: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

const IID_IWEAKREFERENCESOURCE: GUID = GUID::from_u128(0x00000038_0000_0000_c000_000000000046);

unsafe fn referencia_fraca(obj: *mut c_void) -> Option<usize> {
    let fonte = unsafe { qi(obj, &IID_IWEAKREFERENCESOURCE) };
    if fonte.is_null() {
        return None;
    }
    type Get = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
    let get: Get = unsafe { std::mem::transmute(metodo(fonte, 3)) };
    let mut fraca = std::ptr::null_mut();
    let hr = unsafe { get(fonte, &mut fraca) };
    unsafe { soltar(fonte) };
    (hr >= 0 && !fraca.is_null()).then_some(fraca as usize)
}

/// GetValue(dp) do elemento antes de mexer (com referencia; null se nao der).
unsafe fn valor_atual(obj: *mut c_void, e: &Estilo) -> *mut c_void {
    let dobj = unsafe { qi(obj, &IID_IDEPENDENCYOBJECT) };
    if dobj.is_null() {
        return std::ptr::null_mut();
    }
    let mut v = std::ptr::null_mut();
    if let Ok(dp) = unsafe { dependency_property(e.dp) } {
        type Get = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
        let get: Get = unsafe { std::mem::transmute(metodo(dobj, 6)) };
        unsafe {
            if get(dobj, dp, &mut v) < 0 {
                v = std::ptr::null_mut();
            }
            soltar(dp);
        }
    }
    unsafe { soltar(dobj) };
    v
}

/// IWeakReference::Resolve para IDependencyObject (null se o elemento ja morreu).
unsafe fn resolver(fraca: usize) -> *mut c_void {
    type Resolve = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
    let f: Resolve = unsafe { std::mem::transmute(metodo(fraca as *mut c_void, 3)) };
    let mut o = std::ptr::null_mut();
    let hr = unsafe { f(fraca as *mut c_void, &IID_IDEPENDENCYOBJECT, &mut o) };
    if hr < 0 { std::ptr::null_mut() } else { o }
}

/// Um timer por thread de janela do Explorer: a cada segundo ve se o tema continua valendo
/// (config ligada e Taskbar Z aberto). Mudou: desfaz ou refaz tudo nesta thread.
fn iniciar_vigia() {
    thread_local!(static LIGADO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if !LIGADO.with(|l| l.replace(true)) {
        ULTIMO.with(|u| u.set(Some(tema_ativo())));
        unsafe { SetTimer(std::ptr::null_mut(), 0, 1000, Some(vigiar)) };
    }
}

unsafe extern "system" fn vigiar(_: HWND, _: u32, _: usize, _: u32) {
    let ativo = tema_ativo();
    if ULTIMO.with(|u| u.replace(Some(ativo))) == Some(ativo) {
        return;
    }
    let r = std::panic::catch_unwind(|| unsafe { alternar_tema(ativo) });
    if r.is_err() {
        log("panico ao alternar o tema (ignorado)");
    }
}

/// Desliga: tira cada valor posto (ClearValue), o vidro estendido, o material, a folga da
/// lateral e repinta tudo com o tema original. Liga: aplica de novo.
unsafe fn alternar_tema(ativo: bool) {
    log(if ativo { "tema religado nesta thread" } else { "Taskbar Z fechado ou tema desligado: Explorer de volta ao padrao" });
    let lista = APLICADOS.with(|a| a.borrow().clone());
    let mut vivos = Vec::new();
    for (fraca, cb, estilos, n, originais) in lista {
        let obj = unsafe { resolver(fraca) };
        if obj.is_null() {
            unsafe { soltar(fraca as *mut c_void) };
            for o in originais {
                unsafe { soltar(o as *mut c_void) };
            }
            continue;
        }
        let estilos = unsafe { std::slice::from_raw_parts(estilos as *const Estilo, n) };
        for (i, e) in estilos.iter().enumerate() {
            if ativo {
                unsafe { (*(cb as *const Callback)).aplicar(obj, e) };
            } else if let Ok(dp) = unsafe { dependency_property(e.dp) } {
                // Devolve o valor que o Explorer tinha; sem ele, so tira o nosso.
                let original = originais.get(i).copied().unwrap_or(0) as *mut c_void;
                unsafe {
                    if original.is_null() {
                        type Clear = unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT;
                        let clear: Clear = std::mem::transmute(metodo(obj, 6 + 2));
                        clear(obj, dp);
                    } else {
                        type Set = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT;
                        let set: Set = std::mem::transmute(metodo(obj, 6 + 1));
                        set(obj, dp, original);
                    }
                    soltar(dp);
                }
            }
        }
        unsafe { soltar(obj) };
        vivos.push((fraca, cb, estilos.as_ptr() as usize, n, originais));
    }
    APLICADOS.with(|a| *a.borrow_mut() = vivos);
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        if classe(h) == "CabinetWClass" {
            unsafe {
                if l != 0 {
                    vidro_na_janela(h);
                    // Sem esperar a proxima troca de foco: moldura "ativa" ja (vidro sem foco).
                    if tema().vidro_sem_foco {
                        SendMessageW(h, WM_NCACTIVATE, 1, 0);
                    }
                } else {
                    // Moldura volta a refletir o foco de verdade.
                    SendMessageW(h, WM_NCACTIVATE, (GetForegroundWindow() == h) as WPARAM, 0);
                    let zero = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 0 };
                    DwmExtendFrameIntoClientArea(h, &zero);
                    let auto: u32 = 0;
                    DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE as u32, (&raw const auto).cast(), 4);
                }
                // Lateral recalcula a borda (sem a folga) e a lista volta ao lugar dela.
                unsafe extern "system" fn moldura(f: HWND, _: LPARAM) -> BOOL {
                    unsafe { SetWindowPos(f, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED) };
                    1
                }
                EnumChildWindows(h, Some(moldura), 0);
                let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetClientRect(h, &mut r);
                SendMessageW(h, WM_SIZE, 0, (((r.bottom & 0xFFFF) << 16) | (r.right & 0xFFFF)) as LPARAM);
                windows_sys::Win32::Graphics::Gdi::RedrawWindow(
                    h,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    windows_sys::Win32::Graphics::Gdi::RDW_INVALIDATE | windows_sys::Win32::Graphics::Gdi::RDW_ERASE | windows_sys::Win32::Graphics::Gdi::RDW_FRAME | windows_sys::Win32::Graphics::Gdi::RDW_ALLCHILDREN,
                );
            }
        }
        1
    }
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(cada), ativo as LPARAM) };
    // Temas reabertos pelos ganchos (que agora deixam passar o desenho original).
    pintura::recarregar_temas();
}

/// IXamlDiagnostics::GetInitializationData (8a entrada da vtable, depois do IUnknown).
unsafe fn dados_iniciais(diag: *mut c_void) -> String {
    type F = unsafe extern "system" fn(*mut c_void, *mut BSTR) -> HRESULT;
    let tabela = unsafe { *(diag as *const *const usize) };
    let f: F = unsafe { std::mem::transmute(*tabela.add(3 + 7)) };
    let mut b: BSTR = std::ptr::null();
    if unsafe { f(diag, &mut b) } < 0 || b.is_null() {
        return String::new();
    }
    let t = unsafe { texto_bstr(b) };
    unsafe { SysFreeString(b) };
    t
}

unsafe extern "system" fn tap_set_site(_: *mut c_void, site: *mut c_void) -> HRESULT {
    if site.is_null() {
        return S_OK;
    }
    let diag = unsafe { qi(site, &IID_IXAMLDIAGNOSTICS) };
    if diag.is_null() {
        log("site sem IXamlDiagnostics");
        return S_OK;
    }
    let dados = unsafe { dados_iniciais(diag) };
    if dados == "carregador" {
        // Entrou pelo XAML do sistema (o da barra do Windows): nao mexe nele. Daqui de dentro
        // liga o WinUI 3 das janelas do Explorer, que so aceita conexao do proprio processo.
        unsafe { (vtbl::<IUnknownVtbl>(diag).release)(diag) };
        std::thread::spawn(ligar_winui3);
        return S_OK;
    }
    // Uma sessao so por processo: ela ja ve todas as janelas, e cada assinatura nova invalida
    // os handles das anteriores.
    if JA_LIGADO.with(|j| j.replace(true)) || SESSAO.swap(true, Ordering::SeqCst) {
        unsafe { (vtbl::<IUnknownVtbl>(diag).release)(diag) };
        return S_OK;
    }
    let vts = unsafe { qi(diag, &IID_IVISUALTREESERVICE2) };
    if vts.is_null() {
        log("sem IVisualTreeService2");
        return S_OK;
    }
    let cb = Box::into_raw(Box::new(Callback {
        vtbl: &CALLBACK_VTBL,
        refs: AtomicU32::new(1),
        vts: vts as usize,
        diag: diag as usize,
        thread: unsafe { GetCurrentThreadId() },
        raiz: Mutex::new(None),
        elementos: Mutex::new(HashMap::new()),
        valores: Mutex::new(HashMap::new()),
        contados: AtomicU32::new(0),
    })) as usize;
    log("TAP ligado, assistindo a arvore XAML");
    // AdviseVisualTreeChange na propria thread da UI trava: vai numa thread a parte.
    let vts_u = vts as usize;
    std::thread::spawn(move || unsafe {
        let vts = vts_u as *mut c_void;
        let hr = (vtbl::<VtsVtbl>(vts).advise)(vts, cb as *mut c_void);
        log(&format!("AdviseVisualTreeChange: {hr:#x}"));
    });
    S_OK
}

static SESSAO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

type Ixde = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;

/// Chama o InitializeXamlDiagnosticsEx do WinUI 3 deste processo para cada conexao de janela
/// do Explorer, carregando esta mesma DLL como TAP.
fn ligar_winui3() {
    use windows_sys::Win32::System::LibraryLoader::*;
    use windows_sys::Win32::System::ProcessStatus::*;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};
    static TRAVA: Mutex<()> = Mutex::new(());
    let _g = TRAVA.lock();
    if SESSAO.load(Ordering::SeqCst) {
        return;
    }
    unsafe {
        // No WinUI 3 a funcao mora no Microsoft.Internal.FrameworkUdk.dll do Windows App Runtime.
        let mut mods = vec![std::ptr::null_mut(); 1024];
        let mut usados = 0u32;
        K32EnumProcessModules(GetCurrentProcess(), mods.as_mut_ptr(), (mods.len() * size_of::<usize>()) as u32, &mut usados);
        let mut winui = std::ptr::null_mut();
        for &m in mods.iter().take(usados as usize / size_of::<usize>()) {
            let mut buf = [0u16; 1024];
            let n = GetModuleFileNameW(m, buf.as_mut_ptr(), buf.len() as u32) as usize;
            let c = String::from_utf16_lossy(&buf[..n]).to_lowercase();
            if c.ends_with("\\microsoft.internal.frameworkudk.dll") && c.contains("windowsappruntime") {
                winui = m;
                break;
            }
        }
        if winui.is_null() {
            log("WinUI 3 ainda nao carregado no Explorer");
            return;
        }
        let Some(f) = GetProcAddress(winui, c"InitializeXamlDiagnosticsEx".as_ptr().cast()) else {
            log("WinUI 3 sem InitializeXamlDiagnosticsEx");
            return;
        };
        let f: Ixde = std::mem::transmute(f);
        // Caminho desta DLL.
        let mut eu = std::ptr::null_mut();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            ligar_winui3 as *const u16,
            &mut eu,
        );
        let mut buf = [0u16; 1024];
        let n = GetModuleFileNameW(eu, buf.as_mut_ptr(), buf.len() as u32) as usize;
        let caminho: Vec<u16> = buf[..n].iter().copied().chain(Some(0)).collect();
        let vazio = wide("");
        let dados = wide("winui");
        let mut ligadas = 0;
        for i in 1..=64 {
            let nome = wide(&format!("WinUIVisualDiagConnection{i}"));
            let hr = f(nome.as_ptr(), GetCurrentProcessId(), vazio.as_ptr(), caminho.as_ptr(), CLSID_TAP, dados.as_ptr());
            if hr >= 0 {
                ligadas += 1;
                break;
            }
        }
        log(&format!("WinUI 3: {ligadas} conexao(oes)"));
    }
}

// ------------------------------------------------------------------ fabrica e exports

#[repr(C)]
struct FabricaVtbl {
    base: IUnknownVtbl,
    create_instance: unsafe extern "system" fn(*mut c_void, *mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    lock_server: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
}

#[repr(C)]
struct Fabrica {
    vtbl: *const FabricaVtbl,
}

unsafe impl Sync for Fabrica {}

static FABRICA_VTBL: FabricaVtbl = FabricaVtbl {
    base: IUnknownVtbl { query_interface: fab_qi, add_ref: fab_ref, release: fab_ref },
    create_instance: fab_criar,
    lock_server: fab_lock,
};
static FABRICA: Fabrica = Fabrica { vtbl: &FABRICA_VTBL };

unsafe extern "system" fn fab_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let iid = unsafe { &*iid };
    if guid_igual(iid, &IID_IUNKNOWN) || guid_igual(iid, &IID_ICLASSFACTORY) {
        unsafe { *out = this };
        return S_OK;
    }
    unsafe { *out = std::ptr::null_mut() };
    E_NOINTERFACE
}

unsafe extern "system" fn fab_ref(_: *mut c_void) -> u32 {
    1
}

unsafe extern "system" fn fab_lock(_: *mut c_void, _: BOOL) -> HRESULT {
    S_OK
}

unsafe extern "system" fn fab_criar(_: *mut c_void, fora: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if !fora.is_null() {
        return CLASS_E_NOAGGREGATION;
    }
    let t = Box::into_raw(Box::new(Tap { vtbl: &TAP_VTBL, refs: AtomicU32::new(1) })) as *mut c_void;
    let hr = unsafe { tap_qi(t, iid, out) };
    unsafe { tap_release(t) };
    hr
}

fn guid_igual(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if clsid.is_null() || out.is_null() || !guid_igual(unsafe { &*clsid }, &CLSID_TAP) {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    unsafe { fab_qi((&raw const FABRICA) as *mut c_void, iid, out) }
}

/// Fica carregada: o Explorer segura o callback enquanto a janela existir.
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}
