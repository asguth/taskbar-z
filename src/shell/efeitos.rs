//! Animacoes de janela no estilo do macOS, sempre com a imagem real da janela:
//! - minimizar: Genio (a janela escoa para o icone da dock) ou Escala;
//! - restaurar pela dock: o mesmo efeito ao contrario, saindo do icone;
//! - fechar: a janela encolhe um pouco e some.
//!
//! O Windows nao deixa esconder a janela de outro app, entao so anima o que ja saiu da tela
//! (minimizada, fechada) ou o que ainda nao voltou (restaurar pela dock). Nada de fantasma por
//! cima de janela aberta: abrir e maximizar ficam instantaneos.
//!
//! A imagem: uma linha de fundo tira um retrato (PrintWindow) da janela em foco ao trocar de
//! foco e a cada 2 s, porque quando o aviso de "minimizou" chega ela ja sumiu. O desenho e em
//! software, na resolucao real do monitor: cada linha da janela com a propria largura e bordas
//! suavizadas (sem tiras), com mipmaps para encolher sem serrilhar, em varios nucleos, e o
//! laco do shell entrega um quadro por atualizacao do monitor. Sem retrato, cai para uma
//! miniatura do DWM encolhendo (Escala).
//!
//! Ligado, a animacao do proprio Windows (SPI_SETANIMATION) fica desligada so nesta sessao,
//! sem gravar no perfil: volta ao desligar, ao sair do Taskbar Z ou no proximo logon.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::dock::{Dock, Tipo as TipoItem};
use super::{Cmd, enfileirar};
use crate::config::{EfeitoJanela, Lado};
use crate::win::{janelas, wide};

/// x, y, largura, altura (pixels de tela).
type R = [f32; 4];

const CLASSE: &str = "TaskbarZ.Efeito";
/// Retrato mais velho que isso nao serve (a janela pode ter mudado demais).
const VALIDADE_RETRATO: Duration = Duration::from_secs(6);
const INTERVALO_RETRATO: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo {
    Minimizar,
    Restaurar,
    Fechar,
}

// ---------------------------------------------------------------- retrato da janela

struct Nivel {
    w: usize,
    h: usize,
    /// BGRA pre-multiplicado (o formato do UpdateLayeredWindow).
    px: Vec<u32>,
}

/// Imagem de uma janela (so a moldura visivel, cantos arredondados) em niveis de mipmap.
pub struct Retrato {
    niveis: Vec<Nivel>,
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
        // PW_RENDERFULLCONTENT: pega do DWM (funciona com Chrome, DirectX, UWP).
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
        Some(Retrato { niveis: mipmaps(Nivel { w: vw, h: vh, px }), r: ret(v), quando: Instant::now() })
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
#[inline]
fn escalar_cor(c: u32, a: u32) -> u32 {
    let rb = ((c & 0x00FF_00FF) * a >> 8) & 0x00FF_00FF;
    let ag = (((c >> 8) & 0x00FF_00FF) * a) & 0xFF00_FF00;
    rb | ag
}

/// Media 2x2 ate o lado menor ficar abaixo de 32 px.
fn mipmaps(base: Nivel) -> Vec<Nivel> {
    let mut v = vec![base];
    loop {
        let a = v.last().unwrap();
        if a.w < 32 || a.h < 32 {
            break;
        }
        let (w, h) = (a.w / 2, a.h / 2);
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let i = 2 * y * a.w + 2 * x;
                let q = [a.px[i], a.px[i + 1], a.px[i + a.w], a.px[i + a.w + 1]];
                let canal = |s: u32| (q.iter().map(|c| (c >> s) & 0xFF).sum::<u32>() + 2) / 4;
                px.push(canal(0) | canal(8) << 8 | canal(16) << 16 | canal(24) << 24);
            }
        }
        v.push(Nivel { w, h, px });
    }
    v
}

/// Bilinear em coordenadas de pixel do nivel.
#[inline]
fn amostrar(n: &Nivel, x: f32, y: f32) -> u32 {
    let x = (x - 0.5).clamp(0.0, (n.w - 1) as f32);
    let y = (y - 0.5).clamp(0.0, (n.h - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(n.w - 1), (y0 + 1).min(n.h - 1));
    let (fx, fy) = (((x - x0 as f32) * 256.0) as u32, ((y - y0 as f32) * 256.0) as u32);
    let mistura = |a: u32, b: u32, f: u32| -> u32 {
        let rb = (((a & 0x00FF_00FF) * (256 - f) + (b & 0x00FF_00FF) * f) >> 8) & 0x00FF_00FF;
        let ag = (((a >> 8) & 0x00FF_00FF) * (256 - f) + ((b >> 8) & 0x00FF_00FF) * f) & 0xFF00_FF00;
        rb | ag
    };
    let cima = mistura(n.px[y0 * n.w + x0], n.px[y0 * n.w + x1], fx);
    let baixo = mistura(n.px[y1 * n.w + x0], n.px[y1 * n.w + x1], fx);
    mistura(cima, baixo, fy)
}

/// Linha de fundo que tira os retratos (PrintWindow pode levar dezenas de ms).
struct Fotografo {
    pedir: Sender<isize>,
    prontos: Receiver<(isize, Retrato)>,
}

impl Fotografo {
    fn novo() -> Fotografo {
        let (pedir, pedidos) = channel::<isize>();
        let (entregar, prontos) = channel();
        std::thread::spawn(move || {
            while let Ok(mut h) = pedidos.recv() {
                // Varios pedidos acumulados: so o ultimo importa.
                while let Ok(prox) = pedidos.try_recv() {
                    h = prox;
                }
                if let Some(r) = retratar(h)
                    && entregar.send((h, r)).is_err()
                {
                    break;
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

// ---------------------------------------------------------------- janela de desenho

/// Janela layered do tamanho da area do efeito; cada quadro so manda o retangulo desenhado.
struct Tela {
    hwnd: isize,
    dc: HDC,
    bmp: HBITMAP,
    velho: HGDIOBJ,
    bits: *mut u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    /// Ultimo retangulo desenhado (local): e o que precisa ser limpo no proximo quadro.
    sujo: Option<[i32; 4]>,
    visivel: bool,
}

impl Drop for Tela {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.velho);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
            DestroyWindow(self.hwnd as HWND);
        }
    }
}

/// Ponteiro para escrever em pixels disjuntos de varias linhas de execucao.
#[derive(Clone, Copy)]
struct Bits(*mut u32);
unsafe impl Send for Bits {}
unsafe impl Sync for Bits {}

impl Tela {
    fn nova(area: [i32; 4], dock: isize) -> Option<Tela> {
        static UMA: Once = Once::new();
        UMA.call_once(|| unsafe {
            let nome = wide(CLASSE);
            let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: GetModuleHandleW(null()), lpszClassName: nome.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
        });
        let [x, y, w, h] = area;
        unsafe {
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
            let jan = CreateWindowExW(ex, wide(CLASSE).as_ptr(), null(), WS_POPUP, x, y, w, h, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            if jan.is_null() {
                return None;
            }
            // Logo abaixo da dock: a janela entra "atras" do icone, como no macOS.
            SetWindowPos(jan, if dock != 0 { dock as HWND } else { HWND_TOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
            let dc = CreateCompatibleDC(null_mut());
            let mut bits: *mut c_void = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                DestroyWindow(jan);
                return None;
            }
            let velho = SelectObject(dc, bmp);
            Some(Tela { hwnd: jan as isize, dc, bmp, velho, bits: bits.cast(), x, y, w, h, sujo: None, visivel: false })
        }
    }

    fn limpar(&mut self) {
        if let Some([x0, y0, x1, y1]) = self.sujo.take() {
            for y in y0..y1 {
                let linha = unsafe { std::slice::from_raw_parts_mut(self.bits.add((y * self.w + x0) as usize), (x1 - x0) as usize) };
                linha.fill(0);
            }
        }
    }

    /// Desenha o retrato com a forma `f` e opacidade `alfa` (0..1).
    fn desenhar(&mut self, ret: &Retrato, f: &Forma, lado: Lado, alfa: f32) {
        self.limpar();
        let vertical = lado != Lado::Inferior;
        // Linhas (em pixels de tela) perpendiculares a dock que a forma ocupa.
        let (l0, l1) = match lado {
            Lado::Esquerda => ((-f.b1).floor() as i32, (-f.b0).ceil() as i32),
            _ => (f.b0.floor() as i32, f.b1.ceil() as i32),
        };
        let (base, lim) = if vertical { (self.x, self.w) } else { (self.y, self.h) };
        let (l0, l1) = ((l0 - base).max(0), (l1 - base).min(lim));
        if l1 <= l0 || f.b1 - f.b0 < 0.5 {
            self.apresentar(None);
            return;
        }
        let base0 = &ret.niveis[0];
        let (comp_a, comp_b) = if vertical { (base0.h as f32, base0.w as f32) } else { (base0.w as f32, base0.h as f32) };
        let bits = Bits(self.bits);
        let (tw, th, tx, ty) = (self.w, self.h, self.x, self.y);
        let a256 = alfa.clamp(0.0, 1.0) * 256.0;
        // Uma faixa de linhas por nucleo (ate 8); cada uma devolve o retangulo que pintou.
        let nucleos = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8) as i32;
        let por = ((l1 - l0) + nucleos - 1) / nucleos;
        let caixas: Vec<Option<[i32; 4]>> = std::thread::scope(|s| {
            let tarefas: Vec<_> = (0..nucleos)
                .map(|k| {
                    let (i0, i1) = (l0 + k * por, (l0 + (k + 1) * por).min(l1));
                    s.spawn(move || {
                        let bits = bits;
                        let mut caixa: Option<[i32; 4]> = None;
                        for li in i0..i1 {
                            let centro = (li + base) as f32 + 0.5;
                            let b = if lado == Lado::Esquerda { -centro } else { centro };
                            // Cobertura da linha nas bordas de cima/baixo da forma.
                            let cob_b = ((b + 0.5).min(f.b1) - (b - 0.5).max(f.b0)).clamp(0.0, 1.0);
                            if cob_b <= 0.0 {
                                continue;
                            }
                            let s_ = ((b - f.b0) / (f.b1 - f.b0)).clamp(0.0, 1.0);
                            let (a0, a1) = f.trecho(b);
                            if a1 - a0 < 0.25 {
                                continue;
                            }
                            // Mipmap pelo quanto a janela encolheu nesta linha.
                            let k = ((a1 - a0) / comp_a).min((f.b1 - f.b0) / comp_b).max(1e-4);
                            let nivel = ((1.0 / k).log2().floor().max(0.0) as usize).min(ret.niveis.len() - 1);
                            let n = &ret.niveis[nivel];
                            let (fa, fb) = if vertical { (n.h as f32, n.w as f32) } else { (n.w as f32, n.h as f32) };
                            let fonte_b = match lado {
                                Lado::Esquerda => (1.0 - s_) * fb,
                                _ => s_ * fb,
                            };
                            let lim_a = if vertical { th } else { tw };
                            let base_a = if vertical { ty } else { tx };
                            let p0 = ((a0.floor() as i32) - base_a).max(0);
                            let p1 = ((a1.ceil() as i32) - base_a).min(lim_a);
                            for p in p0..p1 {
                                let pa = (p + base_a) as f32;
                                let cob = ((pa + 1.0).min(a1) - pa.max(a0)).clamp(0.0, 1.0) * cob_b;
                                if cob <= 0.0 {
                                    continue;
                                }
                                let u = ((pa + 0.5 - a0) / (a1 - a0)).clamp(0.0, 1.0) * fa;
                                let c = if vertical { amostrar(n, fonte_b, u) } else { amostrar(n, u, fonte_b) };
                                let c = escalar_cor(c, ((cob * a256) as u32).min(256));
                                let (x, y) = if vertical { (li, p) } else { (p, li) };
                                unsafe { *bits.0.add((y * tw + x) as usize) = c };
                                let cx = caixa.get_or_insert([x, y, x + 1, y + 1]);
                                cx[0] = cx[0].min(x);
                                cx[1] = cx[1].min(y);
                                cx[2] = cx[2].max(x + 1);
                                cx[3] = cx[3].max(y + 1);
                            }
                        }
                        caixa
                    })
                })
                .collect();
            tarefas.into_iter().map(|t| t.join().unwrap_or(None)).collect()
        });
        let caixa = caixas.into_iter().flatten().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        self.sujo = caixa;
        self.apresentar(caixa);
    }

    /// So muda a opacidade do que ja foi mandado (sem reenviar a imagem: quase de graca).
    fn esmaecer(&mut self, alfa: f32) {
        let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (alfa.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe { UpdateLayeredWindow(self.hwnd as HWND, null_mut(), null(), null(), null_mut(), null(), 0, &mistura, ULW_ALPHA) };
    }

    /// Manda so o retangulo desenhado para a tela (o resto da janela fica fora).
    fn apresentar(&mut self, caixa: Option<[i32; 4]>) {
        let Some([x0, y0, x1, y1]) = caixa else {
            if self.visivel {
                unsafe { ShowWindow(self.hwnd as HWND, SW_HIDE) };
                self.visivel = false;
            }
            return;
        };
        let pos = POINT { x: self.x + x0, y: self.y + y0 };
        let tam = SIZE { cx: x1 - x0, cy: y1 - y0 };
        let origem = POINT { x: x0, y: y0 };
        let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            UpdateLayeredWindow(self.hwnd as HWND, null_mut(), &pos, &tam, self.dc, &origem, 0, &mistura, ULW_ALPHA);
            if !self.visivel {
                ShowWindow(self.hwnd as HWND, SW_SHOWNOACTIVATE);
                self.visivel = true;
            }
        }
    }
}

// ---------------------------------------------------------------- miniatura (sem retrato)

/// Plano B sem retrato: uma miniatura do DWM encolhendo ate o icone (Escala).
struct Miniatura {
    hwnd: isize,
    thumb: isize,
    x: f32,
    y: f32,
}

impl Drop for Miniatura {
    fn drop(&mut self) {
        unsafe {
            DwmUnregisterThumbnail(self.thumb);
            DestroyWindow(self.hwnd as HWND);
        }
    }
}

/// Cor que a janela da miniatura deixa transparente.
const CHAVE: u32 = 0x00FF_00FF;

fn miniatura(h: isize, area: [i32; 4], dock: isize) -> Option<Miniatura> {
    static UMA: Once = Once::new();
    UMA.call_once(|| unsafe {
        let nome = wide("TaskbarZ.EfeitoMiniatura");
        let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: GetModuleHandleW(null()), lpszClassName: nome.as_ptr(), hbrBackground: CreateSolidBrush(CHAVE), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    });
    let [x, y, w, hh] = area;
    unsafe {
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let jan = CreateWindowExW(ex, wide("TaskbarZ.EfeitoMiniatura").as_ptr(), null(), WS_POPUP, x, y, w, hh, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        if jan.is_null() {
            return None;
        }
        SetLayeredWindowAttributes(jan, CHAVE, 0, LWA_COLORKEY);
        let mut t: isize = 0;
        if DwmRegisterThumbnail(jan, h as HWND, &mut t) != 0 {
            DestroyWindow(jan);
            return None;
        }
        SetWindowPos(jan, if dock != 0 { dock as HWND } else { HWND_TOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        UpdateWindow(jan);
        Some(Miniatura { hwnd: jan as isize, thumb: t, x: x as f32, y: y as f32 })
    }
}

// ---------------------------------------------------------------- animacoes

enum Camada {
    Retrato(Arc<Retrato>, Tela),
    Miniatura(Miniatura),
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
    camada: Camada,
    ativada: bool,
    quadros: u32,
    custo: f32,
}

impl Anim {
    fn desenhar(&mut self, t: f32) {
        // Restaurar = minimizar de tras para frente.
        let p = if self.tipo == Tipo::Restaurar { 1.0 - t } else { t };
        match &mut self.camada {
            Camada::Retrato(ret, tela) => match self.tipo {
                // Fechar: desenha uma vez e depois so esmaece (janela maximizada redesenhada
                // todo quadro custava 22 ms).
                Tipo::Fechar => {
                    if !tela.visivel {
                        tela.desenhar(ret, &Forma::nova(self.de, self.de, Lado::Inferior, 0.0, false), Lado::Inferior, 1.0);
                    }
                    tela.esmaecer(1.0 - suave(t));
                }
                _ => {
                    // Some no fim, ja dentro do icone.
                    let alfa = 1.0 - ((p - 0.85) / 0.15).clamp(0.0, 1.0) * 0.6;
                    tela.desenhar(ret, &Forma::nova(self.de, self.para, self.lado, p, self.genio), self.lado, alfa);
                }
            },
            Camada::Miniatura(m) => {
                let k = suave(p);
                let r: R = std::array::from_fn(|i| lerp(self.de[i], self.para[i], k));
                let destino = RECT { left: (r[0] - m.x) as i32, top: (r[1] - m.y) as i32, right: (r[0] + r[2] - m.x) as i32, bottom: (r[1] + r[3] - m.y) as i32 };
                let props = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                    rcDestination: destino,
                    rcSource: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                    opacity: (255.0 * (1.0 - ((p - 0.85) / 0.15).clamp(0.0, 1.0) * 0.6)) as u8,
                    fVisible: 1,
                    fSourceClientAreaOnly: 0,
                };
                unsafe { DwmUpdateThumbnailProperties(m.thumb, &props) };
            }
        }
    }
}

thread_local! {
    static EVENTOS: RefCell<Vec<(u32, isize)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn gancho(_: HWINEVENTHOOK, ev: u32, hwnd: HWND, obj: i32, filho: i32, _: u32, _: u32) {
    if obj == OBJID_WINDOW && filho == CHILDID_SELF as i32 && !hwnd.is_null() {
        EVENTOS.with(|e| e.borrow_mut().push((ev, hwnd as isize)));
    }
}

pub struct Efeitos {
    modo: EfeitoJanela,
    anims: Vec<Anim>,
    ganchos: Vec<HWINEVENTHOOK>,
    /// Valor da animacao do Windows antes de desligarmos (None = nao mexemos).
    anim_windows: Option<i32>,
    fotografo: Option<Fotografo>,
    retratos: HashMap<isize, Arc<Retrato>>,
    /// Janela em foco e quando pedimos o ultimo retrato dela.
    foco: (isize, Instant),
    /// Janelas que nos mesmos estamos restaurando.
    nossas: HashMap<isize, Instant>,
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

/// Retangulo inteiro que cobre `a` e `b`, com folga.
fn area(a: R, b: R) -> [i32; 4] {
    let x0 = a[0].min(b[0]).floor() as i32 - 4;
    let y0 = a[1].min(b[1]).floor() as i32 - 4;
    let x1 = (a[0] + a[2]).max(b[0] + b[2]).ceil() as i32 + 4;
    let y1 = (a[1] + a[3]).max(b[1] + b[3]).ceil() as i32 + 4;
    [x0, y0, x1 - x0, y1 - y0]
}

fn janela_rect(h: isize) -> Option<R> {
    let mut v = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let ok = unsafe { DwmGetWindowAttribute(h as HWND, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut v).cast(), size_of::<RECT>() as u32) } == 0;
    ok.then(|| ret(v))
}

impl Efeitos {
    pub fn novo() -> Efeitos {
        Efeitos { modo: EfeitoJanela::Nenhum, anims: Vec::new(), ganchos: Vec::new(), anim_windows: None, fotografo: None, retratos: HashMap::new(), foco: (0, Instant::now()), nossas: HashMap::new() }
    }

    pub fn configurar(&mut self, modo: EfeitoJanela) {
        self.modo = modo;
        let ligar = modo != EfeitoJanela::Nenhum;
        if ligar == !self.ganchos.is_empty() {
            return;
        }
        if ligar {
            for (a, b) in [(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_DESTROY)] {
                let g = unsafe { SetWinEventHook(a, b, null_mut(), Some(gancho), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
                if !g.is_null() {
                    self.ganchos.push(g);
                }
            }
            self.fotografo = Some(Fotografo::novo());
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
        let (Some(d), Some(ret)) = (docks.get(dock), self.retratos.get(&h).cloned()) else { return false };
        let Some(icone) = d.rect_icone(item) else { return false };
        let Some(tela) = Tela::nova(area(ret.r, icone), d.sup.hwnd) else { return false };
        self.nossas.insert(h, Instant::now());
        let de = ret.r;
        self.iniciar(Tipo::Restaurar, h, de, icone, d.lado, Camada::Retrato(ret, tela));
        true
    }

    /// Um quadro: le os avisos do Windows, pede retratos, comeca e desenha as animacoes.
    pub fn passo(&mut self, docks: &[Dock]) {
        if self.modo == EfeitoJanela::Nenhum {
            return;
        }
        if let Some(f) = &self.fotografo {
            while let Ok((h, r)) = f.prontos.try_recv() {
                self.retratos.insert(h, Arc::new(r));
            }
        }
        self.eventos(docks);
        // Retrato novo da janela em foco ao trocar de foco e a cada 2 s.
        let fg = janelas::foco();
        if fg != self.foco.0 || self.foco.1.elapsed() >= INTERVALO_RETRATO {
            self.foco = (fg, Instant::now());
            if fg != 0
                && self.anims.is_empty()
                && janelas::de_app(fg as HWND)
                && let Some(f) = &self.fotografo
            {
                let _ = f.pedir.send(fg);
            }
        }
        // Guarda os das minimizadas (para restaurar) e os recentes; o resto sai.
        self.retratos.retain(|&h, r| unsafe { IsWindow(h as HWND) != 0 && (IsIconic(h as HWND) != 0 || r.quando.elapsed() < VALIDADE_RETRATO) });
        self.nossas.retain(|_, t| t.elapsed().as_secs_f32() < 3.0);

        let mut i = 0;
        while i < self.anims.len() {
            let a = &mut self.anims[i];
            let t = a.inicio.elapsed().as_secs_f32() / a.dur;
            if t >= 1.0 && a.tipo == Tipo::Restaurar && !a.ativada {
                // Fica um pouco mais por cima enquanto a janela de verdade volta (sem piscar).
                enfileirar(Cmd::Ativar(a.hwnd));
                a.ativada = true;
                a.desenhar(1.0);
                i += 1;
            } else if t >= 1.0 + if a.ativada { 0.12 } else { 0.0 } {
                let a = self.anims.remove(i);
                let total = a.inicio.elapsed().as_secs_f32();
                super::log(&format!(
                    "efeito {:?} ({}): {:.0} fps, {:.2} ms/quadro",
                    a.tipo,
                    if matches!(a.camada, Camada::Retrato(..)) { "retrato" } else { "miniatura" },
                    a.quadros as f32 / total,
                    a.custo / a.quadros.max(1) as f32
                ));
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
                    let ret = self.retratos.get(&h).filter(|r| r.quando.elapsed() < VALIDADE_RETRATO).cloned();
                    let Some(janela) = ret.as_ref().map(|r| r.r).or_else(|| janela_rect(h)) else { continue };
                    let Some((icone, lado, dock)) = icone_de(docks, h, janela) else { continue };
                    let camada = ret.and_then(|ret| Tela::nova(area(janela, icone), dock).map(|t| Camada::Retrato(ret, t)));
                    // Sem retrato: a miniatura do DWM (que segue valendo minimizada) encolhendo.
                    let camada = camada.or_else(|| miniatura(h, area(janela, icone), dock).map(Camada::Miniatura));
                    if let Some(c) = camada {
                        self.iniciar(Tipo::Minimizar, h, janela, icone, lado, c);
                    }
                }
                EVENT_SYSTEM_MINIMIZEEND => {
                    self.nossas.remove(&h);
                }
                EVENT_OBJECT_DESTROY => {
                    // Fechou: o retrato encolhe um pouco e some. So janela que estava em foco
                    // ha pouco (janelas internas de navegador e afins nunca tem retrato).
                    let Some(ret) = self.retratos.remove(&h) else { continue };
                    if ret.quando.elapsed() >= VALIDADE_RETRATO || self.anims.iter().any(|a| a.hwnd == h) {
                        continue;
                    }
                    if let Some(tela) = Tela::nova(area(ret.r, ret.r), 0) {
                        let r = ret.r;
                        self.iniciar(Tipo::Fechar, h, r, r, Lado::Inferior, Camada::Retrato(ret, tela));
                    }
                }
                _ => {}
            }
        }
    }

    fn iniciar(&mut self, tipo: Tipo, h: isize, de: R, para: R, lado: Lado, camada: Camada) {
        self.anims.retain(|a| a.hwnd != h);
        let genio = self.modo == EfeitoJanela::Genio && matches!(camada, Camada::Retrato(..));
        let dur = match tipo {
            Tipo::Fechar => 0.2,
            _ if genio => 0.5,
            _ => 0.32,
        };
        self.anims.push(Anim { tipo, hwnd: h, de, para, lado, genio, inicio: Instant::now(), dur, camada, ativada: false, quadros: 0, custo: 0.0 });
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
    fn mipmap_e_amostra_mantem_a_cor() {
        let base = Nivel { w: 64, h: 64, px: vec![0xFF20_4080; 64 * 64] };
        let v = mipmaps(base);
        assert!(v.len() >= 2 && v.last().unwrap().w < 32);
        assert_eq!(amostrar(&v[1], 10.3, 7.8), 0xFF20_4080);
        assert_eq!(escalar_cor(0xFF20_4080, 256), 0xFF20_4080);
        assert_eq!(escalar_cor(0xFF20_4080, 128), 0x7F10_2040);
    }

    #[test]
    fn curvas_terminam_no_lugar() {
        assert!(suave(0.0).abs() < 1e-6 && (suave(1.0) - 1.0).abs() < 1e-6);
    }
}
