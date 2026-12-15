//! Animacoes de janela no estilo do macOS, sempre com a imagem real da janela:
//! - minimizar: Genio (a janela escoa para o icone da dock) ou Escala;
//! - restaurar pela dock: o mesmo efeito ao contrario, saindo do icone;
//! - abrir um app pela dock: a primeira janela dele sai do icone.
//!
//! O Windows nao deixa esconder a janela de outro app (DWMWA_CLOAK so vale para as proprias),
//! entao so anima o que ja saiu da tela (minimizada), o que ainda nao voltou (restaurar pela
//! dock) e a janela nova de um app aberto pela dock, que fica transparente (WS_EX_LAYERED) e
//! coberta pelo fundo de antes do clique ate a animacao acabar. Maximizar e fechar ficam como
//! o Windows faz, instantaneos.
//!
//! A imagem: uma linha de fundo tira um retrato (PrintWindow) da janela em foco pouco depois
//! de ela ganhar o foco, a cada 2 s e logo depois de voltar pela dock, porque quando o aviso de
//! "minimizou" chega ela ja sumiu. Sem retrato, nao anima (melhor que uma imagem vazia). O
//! desenho e na GPU (ver gpu.rs): resolucao real, ~0,2 ms por quadro em qualquer tamanho.
//!
//! Ligado, a animacao do proprio Windows (SPI_SETANIMATION) fica desligada so nesta sessao,
//! sem gravar no perfil: volta ao desligar, ao sair do Taskbar Z ou no proximo logon.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::dock::{Dock, Tipo as TipoItem};
use super::gpu::{Cena, Vertice};
use super::{Cmd, enfileirar};
use crate::config::{EfeitoJanela, Lado};
use crate::win::janelas;

/// x, y, largura, altura (pixels de tela).
type R = [f32; 4];

/// Retrato de garantia da janela em foco (Win+Baixo, minimizar pelo teclado). Os outros sao
/// tirados quando ha chance real de minimizar: foco mudou, mouse na barra de titulo ou na dock.
const INTERVALO_RETRATO: Duration = Duration::from_secs(10);
/// Retrato da mesma janela no maximo uma vez por segundo (PrintWindow ~20 ms numa grande).
const RETRATO_MINIMO: Duration = Duration::from_secs(1);
/// Espera a janela que ganhou foco (ou voltou) se desenhar antes do retrato.
const ESPERA_RETRATO: Duration = Duration::from_millis(250);
/// Alem dos das janelas minimizadas (que precisam deles para voltar), so os mais recentes:
/// um retrato de janela grande ocupa ~10 MB.
const MAX_RETRATOS_ABERTAS: usize = 3;

// ---------------------------------------------------------------- retrato da janela

/// Imagem de uma janela (so a moldura visivel, cantos arredondados), BGRA pre-multiplicado.
pub struct Retrato {
    px: Vec<u32>,
    w: u32,
    h: u32,
    /// Onde a moldura visivel estava na tela quando foi tirado.
    r: R,
    quando: Instant,
}

fn ret(r: RECT) -> R {
    [r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32]
}

/// PrintWindow da janela inteira, recortado na moldura visivel. Roda na linha de fundo.
fn retratar(h: isize) -> Option<Retrato> {
    let w = h as HWND;
    unsafe {
        if IsWindowVisible(w) == 0 || IsIconic(w) != 0 {
            return None;
        }
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(w, &mut r);
        let mut v = r;
        DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut v).cast(), size_of::<RECT>() as u32);
        let (lw, lh) = (r.right - r.left, r.bottom - r.top);
        if lw < 64 || lh < 48 || lw > 8192 || lh > 8192 {
            return None;
        }
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: lw, biHeight: -lh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let dc = CreateCompatibleDC(null_mut());
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() {
            DeleteDC(dc);
            return None;
        }
        let velho = SelectObject(dc, bmp);
        // PW_RENDERFULLCONTENT: pega do DWM (funciona com Chrome/Edge/Brave, DirectX, UWP).
        let ok = PrintWindow(w, dc, 2) != 0;
        let todos = std::slice::from_raw_parts(bits as *const u32, (lw * lh) as usize);
        let (ox, oy) = ((v.left - r.left).max(0) as usize, (v.top - r.top).max(0) as usize);
        let (vw, vh) = (((v.right - v.left) as usize).min(lw as usize - ox), ((v.bottom - v.top) as usize).min(lh as usize - oy));
        let mut px = Vec::with_capacity(vw * vh);
        for y in 0..vh {
            let linha = &todos[(oy + y) * lw as usize + ox..][..vw];
            px.extend(linha.iter().map(|&c| c | 0xFF00_0000));
        }
        SelectObject(dc, velho);
        DeleteObject(bmp);
        DeleteDC(dc);
        if !ok || vw < 32 || vh < 32 || px.iter().step_by(97).all(|&c| c & 0x00FF_FFFF == 0) {
            return None; // falhou ou veio tudo preto
        }
        let raio = 8.0 * GetDpiForWindow(w).max(96) as f32 / 96.0;
        arredondar(&mut px, vw, vh, if IsZoomed(w) != 0 { 0.0 } else { raio });
        Some(Retrato { px, w: vw as u32, h: vh as u32, r: ret(v), quando: Instant::now() })
    }
}

/// Cantos arredondados do Windows 11, com borda suave.
fn arredondar(px: &mut [u32], w: usize, h: usize, raio: f32) {
    if raio < 1.0 {
        return;
    }
    let n = raio.ceil() as usize;
    for y in 0..n.min(h) {
        for x in 0..n.min(w) {
            let (dx, dy) = (raio - x as f32 - 0.5, raio - y as f32 - 0.5);
            let cob = (raio - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            if cob >= 1.0 {
                continue;
            }
            for (cx, cy) in [(x, y), (w - 1 - x, y), (x, h - 1 - y), (w - 1 - x, h - 1 - y)] {
                let p = &mut px[cy * w + cx];
                *p = escalar_cor(*p, (cob * 256.0) as u32);
            }
        }
    }
}

/// Multiplica os 4 canais (pre-multiplicados) por a/256.
fn escalar_cor(c: u32, a: u32) -> u32 {
    let rb = ((c & 0x00FF_00FF) * a >> 8) & 0x00FF_00FF;
    let ag = (((c >> 8) & 0x00FF_00FF) * a) & 0xFF00_FF00;
    rb | ag
}

/// Linha de fundo que tira os retratos (PrintWindow leva ~20 ms numa janela grande).
struct Fotografo {
    pedir: Sender<isize>,
    prontos: Receiver<(isize, Retrato)>,
}

impl Fotografo {
    fn novo() -> Fotografo {
        let (pedir, pedidos) = channel::<isize>();
        let (entregar, prontos) = channel();
        std::thread::spawn(move || {
            while let Ok(h) = pedidos.recv() {
                // Pedidos acumulados: cada janela uma vez, na ordem.
                let mut fila = vec![h];
                while let Ok(prox) = pedidos.try_recv() {
                    if !fila.contains(&prox) {
                        fila.push(prox);
                    }
                }
                for h in fila {
                    if let Some(r) = retratar(h)
                        && entregar.send((h, r)).is_err()
                    {
                        return;
                    }
                }
            }
        });
        Fotografo { pedir, prontos }
    }
}

// ---------------------------------------------------------------- forma do efeito

/// Eixos do efeito: a corre ao longo da dock, b vai em direcao a ela.
fn para_ab(r: R, lado: Lado) -> [f32; 4] {
    match lado {
        Lado::Inferior => [r[0], r[0] + r[2], r[1], r[1] + r[3]],
        Lado::Direita => [r[1], r[1] + r[3], r[0], r[0] + r[2]],
        Lado::Esquerda => [r[1], r[1] + r[3], -(r[0] + r[2]), -r[0]],
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Cubica entra-e-sai.
pub fn suave(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

/// A forma num instante: faixa [b0, b1] e, para cada b, o trecho [a0, a1] da janela.
pub struct Forma {
    pub b0: f32,
    pub b1: f32,
    w: [f32; 4],
    i: [f32; 4],
    funil: f32,
    longe: f32,
    genio: bool,
}

impl Forma {
    /// Genio (ou Escala) de `de` (janela) ate `para` (icone). `t` 0 = janela, 1 = no icone.
    pub fn nova(de: R, para: R, lado: Lado, t: f32, genio: bool) -> Forma {
        let (w, i) = (para_ab(de, lado), para_ab(para, lado));
        if !genio {
            let k = suave(t);
            let r = [lerp(w[0], i[0], k), lerp(w[1], i[1], k), lerp(w[2], i[2], k), lerp(w[3], i[3], k)];
            return Forma { b0: r[2], b1: r[3], w: r, i: r, funil: 0.0, longe: 0.0, genio };
        }
        // A borda perto da dock vai na frente; a de longe sai depois, ja pelo funil.
        let perto = suave(t / 0.7);
        let longe = suave((t - 0.3) / 0.7);
        Forma { b0: lerp(w[2], i[2], longe), b1: lerp(w[3], i[3], perto), w, i, funil: suave(t / 0.45), longe, genio }
    }

    /// Trecho [a0, a1] na posicao b.
    pub fn trecho(&self, b: f32) -> (f32, f32) {
        if !self.genio {
            return (self.w[0], self.w[1]);
        }
        let fundo = (self.i[2] + self.i[3]) / 2.0 - self.w[2];
        let d = if fundo.abs() < 1.0 { 1.0 } else { ((b - self.w[2]) / fundo).clamp(0.0, 1.0) };
        let g = (self.funil * d * d * (3.0 - 2.0 * d)).max(self.longe);
        (lerp(self.w[0], self.i[0], g), lerp(self.w[1], self.i[1], g))
    }
}

/// Malha (tira de triangulos) da forma em pixels de tela, 1 px maior de cada lado para a GPU
/// suavizar a borda.
fn malha(f: &Forma, lado: Lado, alfa: f32) -> Vec<Vertice> {
    let comp = f.b1 - f.b0;
    if comp < 0.5 {
        return Vec::new();
    }
    let linhas = ((comp / 3.0) as usize).clamp(8, 250);
    let mut v = Vec::with_capacity(2 * (linhas + 3));
    let bs = std::iter::once(f.b0 - 1.0).chain((0..=linhas).map(|k| f.b0 + comp * k as f32 / linhas as f32)).chain(std::iter::once(f.b1 + 1.0));
    for b in bs {
        let vb = (b - f.b0) / comp;
        let s = vb.clamp(0.0, 1.0);
        let (a0, a1) = f.trecho(b.clamp(f.b0, f.b1));
        let e = 1.0 / (a1 - a0).max(0.5);
        for (a, u) in [(a0 - 1.0, -e), (a1 + 1.0, 1.0 + e)] {
            let uc = u.clamp(0.0, 1.0);
            let (pos, uv) = match lado {
                Lado::Inferior => ([a, b], [uc, s]),
                Lado::Direita => ([b, a], [s, uc]),
                Lado::Esquerda => ([-b, a], [1.0 - s, uc]),
            };
            v.push(Vertice { pos, uv, borda: [u, vb], alfa });
        }
    }
    v
}

// ---------------------------------------------------------------- animacoes

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo {
    Minimizar,
    Restaurar,
    /// App aberto pela dock: sai do icone (a janela fica transparente ate o fim).
    Abrir,
}

/// Janelas que deixamos transparentes para animar a abertura (devolvidas no fim, ao sair e
/// num crash: ver `devolver_todas`). (janela, se fomos nos que pusemos WS_EX_LAYERED).
static ESCONDIDAS: std::sync::Mutex<Vec<(isize, bool, Instant)>> = std::sync::Mutex::new(Vec::new());

/// Deixa a janela 100% transparente. false = nao da (ela ja usa transparencia propria).
fn esconder(h: isize) -> bool {
    unsafe {
        let ex = GetWindowLongPtrW(h as HWND, GWL_EXSTYLE) as u32;
        if ex & WS_EX_LAYERED != 0 {
            return false;
        }
        // Marca antes: mudar o estilo espera o app responder (no comeco ele demora).
        if let Ok(mut v) = ESCONDIDAS.lock() {
            v.push((h, true, Instant::now()));
        }
        SetWindowLongPtrW(h as HWND, GWL_EXSTYLE, (ex | WS_EX_LAYERED) as isize);
        SetLayeredWindowAttributes(h as HWND, 0, 0, LWA_ALPHA);
    }
    true
}

/// Devolve a janela como estava (e tira a cobertura, se houver).
fn mostrar(h: isize) {
    descobrir(h);
    let Ok(mut v) = ESCONDIDAS.lock() else { return };
    let Some(i) = v.iter().position(|e| e.0 == h) else { return };
    let (_, pusemos, _) = v.remove(i);
    unsafe {
        SetLayeredWindowAttributes(h as HWND, 0, 255, LWA_ALPHA);
        if pusemos {
            let ex = GetWindowLongPtrW(h as HWND, GWL_EXSTYLE) as u32;
            SetWindowLongPtrW(h as HWND, GWL_EXSTYLE, (ex & !WS_EX_LAYERED) as isize);
        }
    }
}

/// Saida ou crash do shell: nenhuma janela fica invisivel.
pub fn devolver_todas() {
    let lista: Vec<isize> = ESCONDIDAS.lock().map(|v| v.iter().map(|e| e.0).collect()).unwrap_or_default();
    for h in lista {
        mostrar(h);
    }
}

struct Anim {
    tipo: Tipo,
    hwnd: isize,
    /// Janela e icone.
    de: R,
    para: R,
    lado: Lado,
    genio: bool,
    inicio: Instant,
    dur: f32,
    cena: Cena,
    ativada: bool,
    quadros: u32,
    custo: f32,
}

impl Anim {
    fn desenhar(&mut self, t: f32) {
        // Restaurar e abrir = minimizar de tras para frente.
        let p = if self.tipo == Tipo::Minimizar { t } else { 1.0 - t };
        // Some no fim, ja dentro do icone.
        let alfa = 1.0 - ((p - 0.85) / 0.15).clamp(0.0, 1.0) * 0.6;
        let m = malha(&Forma::nova(self.de, self.para, self.lado, p, self.genio), self.lado, alfa);
        self.cena.desenhar(&m);
    }
}

thread_local! {
    static EVENTOS: RefCell<Vec<(u32, isize)>> = const { RefCell::new(Vec::new()) };
}

/// Ate quando uma janela nova pode ser a do app aberto pela dock.
static ABERTURA_ATE: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

fn abertura(ate: Option<Instant>) {
    if let Ok(mut a) = ABERTURA_ATE.lock() {
        if a.is_none() && ate.is_none() {
            return;
        }
        *a = ate;
    }
    if ate.is_none()
        && let Ok(mut f) = FUNDO.lock()
    {
        *f = None;
    }
}

unsafe extern "system" fn gancho(_: HWINEVENTHOOK, ev: u32, hwnd: HWND, obj: i32, filho: i32, _: u32, _: u32) {
    if obj == OBJID_WINDOW && filho == CHILDID_SELF as i32 && !hwnd.is_null() {
        EVENTOS.with(|e| e.borrow_mut().push((ev, hwnd as isize)));
    }
}

/// Na linha "vigia": janela nova logo depois de abrir um app pela dock some ja no aviso, antes
/// do proximo quadro do DWM. A linha so faz isso, sempre livre (o laco do shell espera o
/// monitor durante animacoes e deixava a janela piscar 1 quadro). Se nao for a do app,
/// `eventos` devolve logo em seguida.
unsafe extern "system" fn gancho_vigia(_: HWINEVENTHOOK, _: u32, hwnd: HWND, obj: i32, filho: i32, _: u32, _: u32) {
    if obj == OBJID_WINDOW
        && filho == CHILDID_SELF as i32
        && !hwnd.is_null()
        && ABERTURA_ATE.lock().is_ok_and(|a| a.is_some_and(|t| Instant::now() < t))
        && janela_principal(hwnd as isize)
    {
        // Primeiro a cobertura (instantanea, e nossa); depois o pedido ao app (pode demorar).
        cobrir(hwnd as isize);
        esconder(hwnd as isize);
    }
}

/// A tela do monitor da dock no instante do clique: cobre a janela nova enquanto o app nao
/// responde ao pedido de ficar transparente (o Windows espera o app, e no comeco ele demora;
/// a cobertura e nossa e aparece na hora).
struct Fundo {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    px: Vec<u32>,
    dock: isize,
}

static FUNDO: std::sync::Mutex<Option<Fundo>> = std::sync::Mutex::new(None);
/// (janela do app, cobertura) — as coberturas sao da linha vigia.
static COBERTAS: std::sync::Mutex<Vec<(isize, isize)>> = std::sync::Mutex::new(Vec::new());
static VIGIA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const WM_DESCOBRIR: u32 = WM_APP + 0x31;

fn fotografar_tela(m: RECT, dock: isize) -> Option<Fundo> {
    let (w, h) = (m.right - m.left, m.bottom - m.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let tela = GetDC(null_mut());
        let dc = CreateCompatibleDC(tela);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut fundo = None;
        if !bmp.is_null() {
            let velho = SelectObject(dc, bmp);
            if BitBlt(dc, 0, 0, w, h, tela, m.left, m.top, SRCCOPY | CAPTUREBLT) != 0 {
                let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).iter().map(|c| c | 0xFF00_0000).collect();
                fundo = Some(Fundo { x: m.left, y: m.top, w, h, px, dock });
            }
            SelectObject(dc, velho);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        ReleaseDC(null_mut(), tela);
        fundo
    }
}

/// Na linha vigia: poe por cima da janela `h` o pedaco da tela de antes do clique.
fn cobrir(h: isize) {
    let Ok(guarda) = FUNDO.lock() else { return };
    let Some(f) = guarda.as_ref() else { return };
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(h as HWND, &mut r) };
    let (x0, y0) = (r.left.max(f.x), r.top.max(f.y));
    let (x1, y1) = (r.right.min(f.x + f.w), r.bottom.min(f.y + f.h));
    let (w, hh) = (x1 - x0, y1 - y0);
    if w <= 0 || hh <= 0 {
        return;
    }
    static CLASSE: std::sync::Once = std::sync::Once::new();
    CLASSE.call_once(|| unsafe {
        let nome = crate::win::wide("TaskbarZ.Cobertura");
        let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()), lpszClassName: nome.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    });
    unsafe {
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let jan = CreateWindowExW(ex, crate::win::wide("TaskbarZ.Cobertura").as_ptr(), std::ptr::null(), WS_POPUP, x0, y0, w, hh, null_mut(), null_mut(), windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()), std::ptr::null());
        if jan.is_null() {
            return;
        }
        let dc = CreateCompatibleDC(null_mut());
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bmp.is_null() {
            let velho = SelectObject(dc, bmp);
            let destino = std::slice::from_raw_parts_mut(bits as *mut u32, (w * hh) as usize);
            for y in 0..hh {
                let o = ((y0 - f.y + y) * f.w + (x0 - f.x)) as usize;
                destino[(y * w) as usize..((y + 1) * w) as usize].copy_from_slice(&f.px[o..o + w as usize]);
            }
            let pos = POINT { x: x0, y: y0 };
            let tam = SIZE { cx: w, cy: hh };
            let origem = POINT { x: 0, y: 0 };
            let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(jan, null_mut(), &pos, &tam, dc, &origem, 0, &mistura, ULW_ALPHA);
            SelectObject(dc, velho);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        // Logo abaixo da dock (a animacao vem por cima, criada depois).
        let depois = if f.dock != 0 { f.dock as HWND } else { HWND_TOPMOST };
        SetWindowPos(jan, depois, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        if let Ok(mut c) = COBERTAS.lock() {
            c.push((h, jan as isize));
        }
    }
}

/// Tira a cobertura da janela `h` (de qualquer linha: quem destroi e a vigia, dona dela).
fn descobrir(h: isize) {
    if COBERTAS.lock().is_ok_and(|c| c.iter().any(|e| e.0 == h)) {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(VIGIA.load(std::sync::atomic::Ordering::SeqCst), WM_DESCOBRIR, h as usize, 0) };
    }
}

/// Sobe a linha vigia uma vez (ela vive enquanto o shell viver).
fn iniciar_vigia() {
    static UMA: std::sync::Once = std::sync::Once::new();
    UMA.call_once(|| {
        std::thread::spawn(|| unsafe {
            VIGIA.store(windows_sys::Win32::System::Threading::GetCurrentThreadId(), std::sync::atomic::Ordering::SeqCst);
            SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, null_mut(), Some(gancho_vigia), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.hwnd.is_null() && msg.message == WM_DESCOBRIR {
                    let alvo = msg.wParam as isize;
                    let tirar: Vec<isize> = COBERTAS
                        .lock()
                        .map(|mut c| {
                            let (sai, fica): (Vec<_>, Vec<_>) = c.drain(..).partition(|e| e.0 == alvo);
                            *c = fica;
                            sai.into_iter().map(|e| e.1).collect()
                        })
                        .unwrap_or_default();
                    for j in tirar {
                        DestroyWindow(j as HWND);
                    }
                    continue;
                }
                DispatchMessageW(&msg);
            }
        });
    });
}

pub struct Efeitos {
    modo: EfeitoJanela,
    anims: Vec<Anim>,
    ganchos: Vec<HWINEVENTHOOK>,
    /// Valor da animacao do Windows antes de desligarmos (None = nao mexemos).
    anim_windows: Option<i32>,
    fotografo: Option<Fotografo>,
    retratos: HashMap<isize, Arc<Retrato>>,
    /// Janela em foco e desde quando (ou desde o ultimo retrato dela).
    foco: (isize, Instant),
    /// Retrato pedido para depois: (janela, a partir de quando).
    pedido: Option<(isize, Instant)>,
    /// Apps abertos pela dock ha pouco: (exe em minusculas, icone, lado, dock, quando, hora do
    /// clique em FILETIME para comparar com a criacao do processo).
    lancados: Vec<(String, R, Lado, isize, Instant, u64)>,
    /// Janelas novas escondidas esperando o retrato: (janela, icone, lado, dock, desde, ultimo pedido).
    abrindo: Vec<(isize, R, Lado, isize, Instant, Option<Instant>)>,
}

impl Drop for Efeitos {
    fn drop(&mut self) {
        self.configurar(EfeitoJanela::Nenhum);
    }
}

/// Liga/desliga a animacao propria do Windows so nesta sessao (sem SPIF_UPDATEINIFILE).
fn animacao_windows(valor: Option<i32>) -> i32 {
    let mut ai = ANIMATIONINFO { cbSize: size_of::<ANIMATIONINFO>() as u32, iMinAnimate: 0 };
    unsafe {
        SystemParametersInfoW(SPI_GETANIMATION, ai.cbSize, (&raw mut ai).cast(), 0);
        let antes = ai.iMinAnimate;
        if let Some(v) = valor {
            ai.iMinAnimate = v;
            SystemParametersInfoW(SPI_SETANIMATION, ai.cbSize, (&raw mut ai).cast(), SPIF_SENDCHANGE);
        }
        antes
    }
}

/// Icone da dock do app da janela (prefere a dock do monitor da janela) e a dock dele. Sem
/// icone, o meio da dock do monitor.
fn icone_de(docks: &[Dock], h: isize, janela: R) -> Option<(R, Lado, isize)> {
    let exe = janelas::exe_da_janela(h as HWND).to_lowercase();
    let (cx, cy) = ((janela[0] + janela[2] / 2.0) as i32, (janela[1] + janela[3] / 2.0) as i32);
    let no_monitor = |d: &Dock| cx >= d.mon.rect.left && cx < d.mon.rect.right && cy >= d.mon.rect.top && cy < d.mon.rect.bottom;
    let mut achado = None;
    for d in docks {
        for (i, it) in d.itens.iter().enumerate() {
            let do_app = it.janelas.contains(&h) || matches!(&it.tipo, TipoItem::App { exe: e, .. } if !exe.is_empty() && e.to_lowercase() == exe);
            if do_app && let Some(r) = d.rect_icone(i) {
                if no_monitor(d) {
                    return Some((r, d.lado, d.sup.hwnd));
                }
                achado.get_or_insert((r, d.lado, d.sup.hwnd));
            }
        }
    }
    achado.or_else(|| {
        let d = docks.iter().find(|d| no_monitor(d))?;
        let m = d.mon.rect;
        let (mx, my) = ((m.left + m.right) as f32 / 2.0, (m.top + m.bottom) as f32 / 2.0);
        let r = match d.lado {
            Lado::Inferior => [mx - 24.0, m.bottom as f32 - 64.0, 48.0, 48.0],
            Lado::Esquerda => [m.left as f32 + 16.0, my - 24.0, 48.0, 48.0],
            Lado::Direita => [m.right as f32 - 64.0, my - 24.0, 48.0, 48.0],
        };
        Some((r, d.lado, d.sup.hwnd))
    })
}

/// O mouse esta onde se minimiza: na faixa da barra de titulo da janela `fg` ou numa dock.
fn perto_de_minimizar(fg: isize, docks: &[Dock]) -> bool {
    let mut p = POINT { x: 0, y: 0 };
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe {
        if fg == 0 || GetCursorPos(&mut p) == 0 || GetWindowRect(fg as HWND, &mut r) == 0 {
            return false;
        }
    }
    let faixa = (48 * unsafe { GetDpiForWindow(fg as HWND) }.max(96) / 96) as i32;
    let na_barra = p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.top + faixa;
    na_barra || docks.iter().any(|d| d.mouse.is_some())
}

/// Janela principal que acabou de aparecer. Sem exigir titulo: o Chromium (Brave, Chrome,
/// Edge) mostra a janela antes de dar nome a ela.
fn janela_principal(h: isize) -> bool {
    let w = h as HWND;
    unsafe {
        if IsWindowVisible(w) == 0 || IsIconic(w) != 0 || !GetWindow(w, GW_OWNER).is_null() {
            return false;
        }
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 && ex & WS_EX_APPWINDOW == 0 {
            return false;
        }
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(w, &mut r);
        r.right - r.left >= 200 && r.bottom - r.top >= 150
    }
}

fn agora_filetime() -> u64 {
    let mut f = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    unsafe { windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime(&mut f) };
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}

/// Quando o processo foi criado (FILETIME, unidades de 100 ns).
fn processo_criado_em(pid: u32) -> Option<u64> {
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let z = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut c, mut e, mut k, mut u) = (z(), z(), z(), z());
        let ok = GetProcessTimes(p, &mut c, &mut e, &mut k, &mut u) != 0;
        CloseHandle(p);
        ok.then(|| (c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64)
    }
}

/// Retangulo inteiro que cobre `a` e `b`, com folga.
fn area(a: R, b: R) -> [i32; 4] {
    let x0 = a[0].min(b[0]).floor() as i32 - 4;
    let y0 = a[1].min(b[1]).floor() as i32 - 4;
    let x1 = (a[0] + a[2]).max(b[0] + b[2]).ceil() as i32 + 4;
    let y1 = (a[1] + a[3]).max(b[1] + b[3]).ceil() as i32 + 4;
    [x0, y0, x1 - x0, y1 - y0]
}

impl Efeitos {
    pub fn novo() -> Efeitos {
        Efeitos { modo: EfeitoJanela::Nenhum, anims: Vec::new(), ganchos: Vec::new(), anim_windows: None, fotografo: None, retratos: HashMap::new(), foco: (0, Instant::now()), pedido: None, lancados: Vec::new(), abrindo: Vec::new() }
    }

    pub fn configurar(&mut self, modo: EfeitoJanela) {
        self.modo = modo;
        let ligar = modo != EfeitoJanela::Nenhum;
        if ligar == !self.ganchos.is_empty() {
            return;
        }
        if ligar {
            for (a, b) in [(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZESTART), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_DESTROY)] {
                let g = unsafe { SetWinEventHook(a, b, null_mut(), Some(gancho), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
                if !g.is_null() {
                    self.ganchos.push(g);
                }
            }
            let f = Fotografo::novo();
            // Retrato de todas as janelas abertas logo de cara: minimizar qualquer uma ja anima.
            for j in janelas::listar().iter().filter(|j| !j.minimizada) {
                let _ = f.pedir.send(j.hwnd);
            }
            self.fotografo = Some(f);
            let antes = animacao_windows(None);
            if antes != 0 {
                animacao_windows(Some(0));
                self.anim_windows = Some(antes);
            }
        } else {
            for g in self.ganchos.drain(..) {
                unsafe { UnhookWinEvent(g) };
            }
            self.anims.clear();
            self.retratos.clear();
            self.abrindo.clear();
            devolver_todas();
            self.fotografo = None; // a linha de fundo termina sozinha
            EVENTOS.with(|e| e.borrow_mut().clear());
            if let Some(v) = self.anim_windows.take() {
                animacao_windows(Some(v));
            }
        }
    }

    pub fn animando(&self) -> bool {
        !self.anims.is_empty()
    }

    /// Restaurar pela dock: o efeito ao contrario, saindo do icone, e so entao a janela volta.
    /// false = nao anima (o chamador restaura do jeito normal).
    pub fn restaurar(&mut self, h: isize, docks: &[Dock], dock: usize, item: usize) -> bool {
        if self.modo == EfeitoJanela::Nenhum || unsafe { IsIconic(h as HWND) } == 0 {
            return false;
        }
        let Some(d) = docks.get(dock) else { return false };
        let Some(ret) = self.retratos.get(&h).cloned() else {
            super::log("efeito Restaurar: sem retrato da janela (minimizada antes de o shell abrir), sem animacao");
            return false;
        };
        let Some(icone) = d.rect_icone(item) else { return false };
        let Some(cena) = Cena::nova(area(ret.r, icone), &ret.px, ret.w, ret.h, d.sup.hwnd) else { return false };
        self.iniciar(Tipo::Restaurar, h, ret.r, icone, d.lado, cena);
        true
    }

    /// O usuario abriu um app pela dock: a primeira janela dele vai sair do icone.
    pub fn lancou(&mut self, exe: &str, icone: Option<R>, lado: Lado, dock: isize, monitor: RECT) {
        if self.modo == EfeitoJanela::Nenhum {
            return;
        }
        if let Some(icone) = icone {
            self.lancados.push((exe.to_lowercase(), icone, lado, dock, Instant::now(), agora_filetime()));
            iniciar_vigia();
            if let Ok(mut f) = FUNDO.lock() {
                *f = fotografar_tela(monitor, dock);
            }
            abertura(Some(Instant::now() + Duration::from_secs(6)));
        }
    }

    /// Qual app aberto pela dock e o dono da janela nova `h`: mesmo exe, ou processo que nasceu
    /// depois do clique (atalho, lancador...), ou, por ultimo (app que ja rodava abrindo outra
    /// janela, como o Arke residente), a primeira janela nova ate 3 s depois do clique.
    fn casar(&self, h: isize) -> Option<usize> {
        if self.lancados.is_empty() || !janela_principal(h) {
            return None;
        }
        let exe = janelas::exe_da_janela(h as HWND).to_lowercase();
        let nasceu = processo_criado_em(janelas::pid(h as HWND));
        self.lancados
            .iter()
            .rposition(|l| (!l.0.is_empty() && l.0 == exe) || nasceu.is_some_and(|n| n + 5_000_000 >= l.5))
            .or_else(|| self.lancados.iter().rposition(|l| l.4.elapsed() < Duration::from_secs(3)))
    }

    fn agendar(&mut self, h: isize, espera: Duration) {
        self.pedido = Some((h, Instant::now() + espera));
    }

    /// Um quadro: le os avisos do Windows, pede retratos, comeca e desenha as animacoes.
    pub fn passo(&mut self, docks: &[Dock]) {
        if self.modo == EfeitoJanela::Nenhum {
            return;
        }
        if let Some(f) = &self.fotografo {
            let mut novos = Vec::new();
            while let Ok((h, r)) = f.prontos.try_recv() {
                novos.push(h);
                self.retratos.insert(h, Arc::new(r));
            }
            for h in novos {
                // Retrato da janela nova escondida: comeca a sair do icone.
                if let Some(i) = self.abrindo.iter().position(|a| a.0 == h) {
                    let (_, icone, lado, dock, ..) = self.abrindo.remove(i);
                    let ret = self.retratos[&h].clone();
                    match Cena::nova(area(ret.r, icone), &ret.px, ret.w, ret.h, dock) {
                        Some(cena) => self.iniciar(Tipo::Abrir, h, ret.r, icone, lado, cena),
                        None => mostrar(h),
                    }
                }
            }
        }
        self.eventos(docks);
        // Janelas que a vigia escondeu: a do app aberto pela dock espera o retrato; as outras
        // voltam na hora. (Decidido aqui, a cada quadro, para nao depender de quem recebe o
        // aviso primeiro, a vigia ou esta linha.)
        let novas: Vec<isize> = ESCONDIDAS.lock().map(|v| v.iter().map(|e| e.0).collect()).unwrap_or_default();
        for h in novas {
            if self.abrindo.iter().any(|a| a.0 == h) || self.anims.iter().any(|a| a.hwnd == h) {
                continue;
            }
            match self.casar(h) {
                Some(i) => {
                    let (_, icone, lado, dock, ..) = self.lancados.remove(i);
                    self.abrindo.push((h, icone, lado, dock, Instant::now(), None));
                }
                None => mostrar(h),
            }
        }
        if self.lancados.is_empty() {
            abertura(None);
        }
        // Rede de seguranca: nada fica transparente por nossa causa sem estar animando ou
        // esperando o retrato.
        let soltas: Vec<isize> = ESCONDIDAS
            .lock()
            .map(|v| v.iter().filter(|e| e.2.elapsed() >= Duration::from_millis(300)).map(|e| e.0).collect())
            .unwrap_or_default();
        for h in soltas {
            if !self.abrindo.iter().any(|a| a.0 == h) && !self.anims.iter().any(|a| a.hwnd == h) {
                mostrar(h);
            }
        }
        // Janela nova escondida: pede o retrato a partir de 150 ms (tempo de ela se desenhar);
        // se nao vier em 1,5 s, aparece sem animacao.
        self.lancados.retain(|l| l.4.elapsed() < Duration::from_secs(6));
        if self.lancados.is_empty() {
            abertura(None);
        }
        let mut i = 0;
        while i < self.abrindo.len() {
            let a = &mut self.abrindo[i];
            if a.4.elapsed() >= Duration::from_millis(1500) {
                let h = a.0;
                self.abrindo.remove(i);
                mostrar(h);
                super::log("efeito Abrir: sem retrato a tempo, janela aparece sem animacao");
                continue;
            }
            // Tenta a cada 200 ms: recem-aberta, ela pode ainda nao ter se desenhado.
            if a.4.elapsed() >= Duration::from_millis(150) && a.5.is_none_or(|p| p.elapsed() >= Duration::from_millis(200)) {
                a.5 = Some(Instant::now());
                if let Some(f) = &self.fotografo {
                    let _ = f.pedir.send(a.0);
                }
            }
            i += 1;
        }
        // Retrato da janela em foco: pouco depois de ganhar o foco e a cada 2 s.
        let fg = janelas::foco();
        if fg != self.foco.0 {
            // A que perdeu o foco ainda esta na tela: retrato dela agora.
            let antiga = self.foco.0;
            if antiga != 0
                && self.anims.is_empty()
                && unsafe { IsIconic(antiga as HWND) } == 0
                && janelas::de_app(antiga as HWND)
                && let Some(f) = &self.fotografo
            {
                let _ = f.pedir.send(antiga);
            }
            self.foco = (fg, Instant::now());
            self.agendar(fg, ESPERA_RETRATO);
        } else if self.foco.1.elapsed() >= INTERVALO_RETRATO || (self.foco.1.elapsed() >= RETRATO_MINIMO && perto_de_minimizar(fg, docks)) {
            self.foco.1 = Instant::now();
            self.agendar(fg, Duration::ZERO);
        }
        if let Some((h, quando)) = self.pedido
            && Instant::now() >= quando
            && self.anims.is_empty()
        {
            self.pedido = None;
            if h != 0
                && janelas::de_app(h as HWND)
                && let Some(f) = &self.fotografo
            {
                let _ = f.pedir.send(h);
            }
        }
        // Fica o ultimo retrato de cada janela minimizada e os das 3 abertas mais recentes.
        self.retratos.retain(|&h, _| unsafe { IsWindow(h as HWND) != 0 });
        loop {
            let abertas: Vec<(isize, Instant)> = self.retratos.iter().filter(|(h, _)| unsafe { IsIconic(**h as HWND) == 0 }).map(|(h, r)| (*h, r.quando)).collect();
            if abertas.len() <= MAX_RETRATOS_ABERTAS {
                break;
            }
            let Some(velho) = abertas.iter().min_by_key(|e| e.1).map(|e| e.0) else { break };
            self.retratos.remove(&velho);
        }

        let mut i = 0;
        while i < self.anims.len() {
            let a = &mut self.anims[i];
            let t = a.inicio.elapsed().as_secs_f32() / a.dur;
            if t >= 1.0 && a.tipo != Tipo::Minimizar && !a.ativada {
                // Fica um pouco mais por cima enquanto a janela de verdade volta (sem piscar).
                if a.tipo == Tipo::Abrir {
                    mostrar(a.hwnd);
                } else {
                    enfileirar(Cmd::Ativar(a.hwnd));
                }
                a.ativada = true;
                a.desenhar(1.0);
                let h = a.hwnd;
                self.foco = (h, Instant::now());
                self.agendar(h, Duration::from_millis(400));
                i += 1;
            } else if t >= 1.0 + if a.ativada { 0.12 } else { 0.0 } {
                let a = self.anims.remove(i);
                let total = a.inicio.elapsed().as_secs_f32();
                super::log(&format!("efeito {:?}: {:.0} fps, {:.2} ms/quadro", a.tipo, a.quadros as f32 / total, a.custo / a.quadros.max(1) as f32));
            } else {
                let t0 = Instant::now();
                a.desenhar(t.min(1.0));
                a.custo += t0.elapsed().as_secs_f32() * 1000.0;
                a.quadros += 1;
                i += 1;
            }
        }
    }

    fn eventos(&mut self, docks: &[Dock]) {
        let evs = EVENTOS.with(|v| std::mem::take(&mut *v.borrow_mut()));
        for (ev, h) in evs {
            match ev {
                EVENT_SYSTEM_MINIMIZESTART => {
                    // Sem retrato nao anima: melhor instantaneo que uma imagem vazia.
                    let Some(ret) = self.retratos.get(&h).cloned() else {
                        super::log("efeito Minimizar: sem retrato da janela, sem animacao");
                        continue;
                    };
                    let Some((icone, lado, dock)) = icone_de(docks, h, ret.r) else { continue };
                    if let Some(cena) = Cena::nova(area(ret.r, icone), &ret.px, ret.w, ret.h, dock) {
                        self.iniciar(Tipo::Minimizar, h, ret.r, icone, lado, cena);
                    }
                }
                EVENT_OBJECT_DESTROY => {
                    self.retratos.remove(&h);
                }
                _ => {}
            }
        }
    }

    fn iniciar(&mut self, tipo: Tipo, h: isize, de: R, para: R, lado: Lado, cena: Cena) {
        self.anims.retain(|a| a.hwnd != h);
        let genio = self.modo == EfeitoJanela::Genio;
        let dur = if genio { 0.5 } else { 0.32 };
        self.anims.push(Anim { tipo, hwnd: h, de, para, lado, genio, inicio: Instant::now(), dur, cena, ativada: false, quadros: 0, custo: 0.0 });
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn perto(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5
    }

    #[test]
    fn genio_comeca_na_janela_e_termina_no_icone() {
        let janela = [300.0, 100.0, 1200.0, 700.0];
        for (lado, icone) in [(Lado::Inferior, [900.0, 1000.0, 48.0, 48.0]), (Lado::Direita, [2400.0, 500.0, 48.0, 48.0]), (Lado::Esquerda, [10.0, 500.0, 48.0, 48.0])] {
            let (w, i) = (para_ab(janela, lado), para_ab(icone, lado));
            for genio in [true, false] {
                let f = Forma::nova(janela, icone, lado, 0.0, genio);
                assert!(perto((f.b0, f.b1), (w[2], w[3])) && perto(f.trecho((f.b0 + f.b1) / 2.0), (w[0], w[1])), "{lado:?} t=0");
                let f = Forma::nova(janela, icone, lado, 1.0, genio);
                assert!(perto((f.b0, f.b1), (i[2], i[3])) && perto(f.trecho((f.b0 + f.b1) / 2.0), (i[0], i[1])), "{lado:?} t=1");
            }
            // No meio do Genio, perto da dock ja esta mais estreito que longe dela.
            let f = Forma::nova(janela, icone, lado, 0.5, true);
            let larg = |b: f32| {
                let (a0, a1) = f.trecho(b);
                a1 - a0
            };
            assert!(larg(f.b1 - 1.0) < larg(f.b0 + 1.0), "{lado:?} funil");
        }
    }

    #[test]
    fn malha_cobre_a_janela_com_1px_de_folga() {
        let janela = [300.0, 100.0, 1200.0, 700.0];
        let m = malha(&Forma::nova(janela, janela, Lado::Inferior, 0.0, true), Lado::Inferior, 1.0);
        assert!(m.len() % 2 == 0 && m.len() <= 1024);
        let xs: Vec<f32> = m.iter().map(|v| v.pos[0]).collect();
        let ys: Vec<f32> = m.iter().map(|v| v.pos[1]).collect();
        assert_eq!(xs.iter().cloned().fold(f32::MAX, f32::min), 299.0);
        assert_eq!(xs.iter().cloned().fold(f32::MIN, f32::max), 1501.0);
        assert_eq!(ys.first(), Some(&99.0));
        assert_eq!(ys.last(), Some(&801.0));
        // A imagem vai de ponta a ponta: uv 0..1 nas duas direcoes.
        assert!(m.iter().all(|v| (0.0..=1.0).contains(&v.uv[0]) && (0.0..=1.0).contains(&v.uv[1])));
        // Dock na esquerda/direita: a imagem nao espelha (borda direita da janela = direita da imagem).
        for lado in [Lado::Esquerda, Lado::Direita] {
            let m = malha(&Forma::nova(janela, [10.0, 500.0, 48.0, 48.0], lado, 0.0, true), lado, 1.0);
            let direita = m.iter().max_by(|a, b| a.pos[0].total_cmp(&b.pos[0])).unwrap();
            let esquerda = m.iter().min_by(|a, b| a.pos[0].total_cmp(&b.pos[0])).unwrap();
            assert!(direita.uv[0] > 0.99 && esquerda.uv[0] < 0.01, "{lado:?}");
        }
    }

    #[test]
    fn cantos_e_cor() {
        assert_eq!(escalar_cor(0xFF20_4080, 256), 0xFF20_4080);
        assert_eq!(escalar_cor(0xFF20_4080, 128), 0x7F10_2040);
        let mut px = vec![0xFFFF_FFFF; 32 * 32];
        arredondar(&mut px, 32, 32, 8.0);
        assert!(px[0] >> 24 < 0x20 && px[16 * 32 + 16] == 0xFFFF_FFFF);
    }
}
