//! Animacoes de janela no estilo do macOS: abrir (a janela sai do icone da dock), minimizar
//! (Genio ou Escala para dentro do icone), restaurar pela dock (o Genio ao contrario),
//! maximizar/voltar ao tamanho e fechar.
//!
//! O Windows nao deixa esconder a janela de outro app, entao:
//! - minimizar e restaurar pela dock mostram a imagem real da janela: miniaturas do DWM (que
//!   continuam valendo com a janela minimizada), fatiadas em tiras para dobrar como o Genio;
//! - abrir, fechar e maximizar desenham um "fantasma" de vidro por cima da janela.
//!
//! Ligado, a animacao do proprio Windows (SPI_SETANIMATION) fica desligada so nesta sessao,
//! sem gravar no perfil: volta ao desligar, ao sair do Taskbar Z ou no proximo logon.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ptr::{null, null_mut};
use std::sync::Once;
use std::time::Instant;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, CreateSolidBrush, DeleteObject, FillRect, HDC, SetWindowRgn, UpdateWindow};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::dock::{Dock, Tipo as TipoItem};
use super::{Cmd, enfileirar};
use crate::config::{EfeitoJanela, Lado};
use crate::gfx::Estilo;
use crate::win::{janelas, wide};

/// x, y, largura, altura (pixels de tela).
type R = [f32; 4];

const CLASSE: &str = "TaskbarZ.Efeito";
/// Magenta: a cor que a janela das miniaturas deixa transparente.
const CHAVE: u32 = 0x00FF_00FF;
/// Cada tira e uma miniatura que o DWM compoe a cada quadro: medido num monitor de 60 Hz,
/// 24 segura 58-62 fps, 32 oscila (41-52) e 48 cai para 35.
const TIRAS: usize = 24;
const CLASSE_FANTASMA: &str = "TaskbarZ.Fantasma";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo {
    Abrir,
    Fechar,
    Minimizar,
    Restaurar,
    Maximizar,
}

#[derive(Clone, Copy)]
struct Estado {
    /// GetWindowRect (com a borda invisivel: e o tamanho da miniatura do DWM).
    r: R,
    /// Moldura visivel (DWMWA_EXTENDED_FRAME_BOUNDS): onde o fantasma de vidro encaixa.
    v: R,
    max: bool,
    min: bool,
}

enum Camada {
    /// Janela transparente (color key) onde o DWM desenha as tiras da janela real.
    Miniaturas { hwnd: isize, x: f32, y: f32, tiras: Vec<isize>, fonte: (f32, f32) },
    /// Fantasma: janela nativa de cor lisa, cantos por regiao e opacidade do DWM. So
    /// mover/redimensionar por quadro (nada redesenhado em software): ~0 ms.
    Vidro(isize),
}

impl Drop for Camada {
    fn drop(&mut self) {
        match self {
            Camada::Miniaturas { hwnd, tiras, .. } => unsafe {
                for &t in tiras.iter() {
                    DwmUnregisterThumbnail(t);
                }
                DestroyWindow(*hwnd as HWND);
            },
            Camada::Vidro(h) => unsafe {
                DestroyWindow(*h as HWND);
            },
        }
    }
}

struct Anim {
    tipo: Tipo,
    hwnd: isize,
    de: R,
    para: R,
    lado: Lado,
    genio: bool,
    inicio: Instant,
    dur: f32,
    camada: Camada,
    /// Restaurar pela dock: a janela volta de verdade so no fim.
    ativar_no_fim: bool,
    ativada: bool,
    /// Quadros desenhados e tempo gasto desenhando (para o log de fps).
    quadros: u32,
    custo: f32,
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
    estados: HashMap<isize, Estado>,
    ganchos: Vec<HWINEVENTHOOK>,
    /// Valor da animacao do Windows antes de desligarmos (None = nao mexemos).
    anim_windows: Option<i32>,
    /// Janelas que nos mesmos estamos restaurando (o MINIMIZEEND delas nao anima de novo).
    nossas: HashMap<isize, Instant>,
    /// Tema atual (cor do fantasma).
    escuro: bool,
}

impl Drop for Efeitos {
    fn drop(&mut self) {
        self.configurar(EfeitoJanela::Nenhum);
    }
}

fn ret(r: RECT) -> R {
    [r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32]
}

fn estado(h: isize) -> Option<Estado> {
    let w = h as HWND;
    unsafe {
        if IsWindow(w) == 0 {
            return None;
        }
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(w, &mut r);
        let mut v = r;
        DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut v).cast(), size_of::<RECT>() as u32);
        Some(Estado { r: ret(r), v: ret(v), max: IsZoomed(w) != 0, min: IsIconic(w) != 0 })
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_r(a: R, b: R, t: f32) -> R {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t), lerp(a[3], b[3], t)]
}

/// Cubica entra-e-sai.
fn suave(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

/// Desacelera no fim, com um leve passar do ponto (a mola do iOS).
fn mola(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    let c = 1.4;
    1.0 + (c + 1.0) * t * t * t + c * t * t
}

/// Encolhe `r` em volta do centro.
fn escalar(r: R, k: f32) -> R {
    let (w, h) = (r[2] * k, r[3] * k);
    [r[0] + (r[2] - w) / 2.0, r[1] + (r[3] - h) / 2.0, w, h]
}

/// O efeito Genio: a janela `de` escoa para dentro do icone `para` (a dock fica do `lado`).
/// Devolve as tiras: (inicio e fim da tira na janela original, de 0 a 1 a partir da borda
/// longe da dock, e o retangulo de destino na tela). `t` = 0 janela inteira, 1 dentro do icone.
fn genio(de: R, para: R, lado: Lado, t: f32, n: usize) -> Vec<(f32, f32, R)> {
    // Eixos (a ao longo da dock, b em direcao a dock).
    let ab = |r: R| -> [f32; 4] {
        match lado {
            Lado::Inferior => [r[0], r[0] + r[2], r[1], r[1] + r[3]],
            Lado::Direita => [r[1], r[1] + r[3], r[0], r[0] + r[2]],
            Lado::Esquerda => [r[1], r[1] + r[3], -(r[0] + r[2]), -r[0]],
        }
    };
    let volta = |a0: f32, a1: f32, b0: f32, b1: f32| -> R {
        match lado {
            Lado::Inferior => [a0, b0, a1 - a0, b1 - b0],
            Lado::Direita => [b0, a0, b1 - b0, a1 - a0],
            Lado::Esquerda => [-b1, a0, b1 - b0, a1 - a0],
        }
    };
    let w = ab(de);
    let i = ab(para);
    // A borda perto da dock vai na frente; a de longe sai depois, ja pelo funil.
    let perto = suave(t / 0.7);
    let longe = suave((t - 0.3) / 0.7);
    let b_longe = lerp(w[2], i[2], longe);
    let b_perto = lerp(w[3], i[3], perto);
    let funil = suave(t / 0.45);
    let centro_icone = (i[2] + i[3]) / 2.0;
    let fundo = centro_icone - w[2];
    let borda = |s: f32| lerp(b_longe, b_perto, s);
    (0..n)
        .map(|k| {
            let (s0, s1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
            let (y0, y1) = (borda(s0), borda(s1));
            let d = if fundo.abs() < 1.0 { 1.0 } else { (((y0 + y1) / 2.0 - w[2]) / fundo).clamp(0.0, 1.0) };
            let g = (funil * d * d * (3.0 - 2.0 * d)).max(longe);
            (s0, s1, volta(lerp(w[0], i[0], g), lerp(w[1], i[1], g), y0, y1))
        })
        .collect()
}

/// Fundo do fantasma: a cor (COLORREF) fica no GWLP_USERDATA.
unsafe extern "system" fn proc_fantasma(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_ERASEBKGND {
            let pincel = CreateSolidBrush(GetWindowLongPtrW(h, GWLP_USERDATA) as u32);
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(h, &mut r);
            FillRect(w as HDC, &r, pincel);
            DeleteObject(pincel);
            return 1;
        }
        DefWindowProcW(h, m, w, l)
    }
}

fn registrar_classe() {
    static UMA: Once = Once::new();
    UMA.call_once(|| unsafe {
        let nome = wide(CLASSE);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: nome.as_ptr(),
            hbrBackground: CreateSolidBrush(CHAVE),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let nome = wide(CLASSE_FANTASMA);
        let wc = WNDCLASSW { lpfnWndProc: Some(proc_fantasma), hInstance: GetModuleHandleW(null()), lpszClassName: nome.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    });
}

/// Janela do fantasma: nao recebe clique, nao rouba foco, fica por cima.
fn fantasma(escuro: bool) -> isize {
    registrar_classe();
    unsafe {
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let h = CreateWindowExW(ex, wide(CLASSE_FANTASMA).as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        // Fume do vidro (Glass Dock): escuro no tema escuro, claro no claro.
        let cor: u32 = if escuro { 0x0024_1E1E } else { 0x00F5_F0F0 };
        SetWindowLongPtrW(h, GWLP_USERDATA, cor as isize);
        SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
        h as isize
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

/// Icone da dock do app da janela (prefere a dock do monitor da janela) e a dock dele.
fn icone_de(docks: &[Dock], h: isize, janela: R) -> Option<(R, Lado, isize)> {
    let exe = janelas::exe_da_janela(h as HWND).to_lowercase();
    let (cx, cy) = ((janela[0] + janela[2] / 2.0) as i32, (janela[1] + janela[3] / 2.0) as i32);
    let mut achado = None;
    for d in docks {
        let mesmo_monitor = cx >= d.mon.rect.left && cx < d.mon.rect.right && cy >= d.mon.rect.top && cy < d.mon.rect.bottom;
        for (i, it) in d.itens.iter().enumerate() {
            let do_app = it.janelas.contains(&h) || matches!(&it.tipo, TipoItem::App { exe: e, .. } if !exe.is_empty() && e.to_lowercase() == exe);
            if do_app && let Some(r) = d.rect_icone(i) {
                if mesmo_monitor {
                    return Some((r, d.lado, d.sup.hwnd));
                }
                achado.get_or_insert((r, d.lado, d.sup.hwnd));
            }
        }
    }
    // App sem icone (ou dock ainda nao desenhada): o meio da dock do monitor da janela.
    achado.or_else(|| {
        let d = docks.iter().find(|d| cx >= d.mon.rect.left && cx < d.mon.rect.right && cy >= d.mon.rect.top && cy < d.mon.rect.bottom)?;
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

impl Efeitos {
    pub fn novo() -> Efeitos {
        Efeitos { modo: EfeitoJanela::Nenhum, anims: Vec::new(), estados: HashMap::new(), ganchos: Vec::new(), anim_windows: None, nossas: HashMap::new(), escuro: true }
    }

    pub fn configurar(&mut self, modo: EfeitoJanela) {
        self.modo = modo;
        let ligar = modo != EfeitoJanela::Nenhum;
        if ligar == !self.ganchos.is_empty() {
            return;
        }
        if ligar {
            for (a, b) in [
                (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
                (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
            ] {
                let g = unsafe { SetWinEventHook(a, b, null_mut(), Some(gancho), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
                if !g.is_null() {
                    self.ganchos.push(g);
                }
            }
            for j in janelas::listar() {
                if let Some(e) = estado(j.hwnd) {
                    self.estados.insert(j.hwnd, e);
                }
            }
            let antes = animacao_windows(None);
            if antes != 0 {
                animacao_windows(Some(0));
                self.anim_windows = Some(antes);
            }
        } else {
            for g in self.ganchos.drain(..) {
                unsafe { UnhookWinEvent(g) };
            }
            self.estados.clear();
            self.anims.clear();
            EVENTOS.with(|e| e.borrow_mut().clear());
            if let Some(v) = self.anim_windows.take() {
                animacao_windows(Some(v));
            }
        }
    }

    pub fn animando(&self) -> bool {
        !self.anims.is_empty()
    }

    /// Restaurar pela dock: o Genio ao contrario, saindo do icone, e so entao a janela volta.
    /// false = nao anima (o chamador restaura do jeito normal).
    pub fn restaurar(&mut self, h: isize, docks: &[Dock], dock: usize, item: usize) -> bool {
        if self.modo == EfeitoJanela::Nenhum || unsafe { IsIconic(h as HWND) } == 0 {
            return false;
        }
        let (Some(d), Some(est)) = (docks.get(dock), self.estados.get(&h).copied()) else { return false };
        let Some(icone) = d.rect_icone(item) else { return false };
        self.nossas.insert(h, Instant::now());
        self.iniciar(Tipo::Restaurar, h, est.r, icone, d.lado, d.sup.hwnd, None);
        if let Some(a) = self.anims.last_mut().filter(|a| a.hwnd == h && matches!(a.camada, Camada::Miniaturas { .. })) {
            a.ativar_no_fim = true;
            true
        } else {
            self.anims.retain(|a| a.hwnd != h);
            self.nossas.remove(&h);
            false
        }
    }

    /// Um quadro: le os eventos do Windows, comeca o que for preciso e desenha o que esta rodando.
    pub fn passo(&mut self, docks: &[Dock], abertas: &[janelas::Janela], e: &Estilo) {
        if self.modo == EfeitoJanela::Nenhum {
            return;
        }
        self.escuro = e.escuro;
        self.eventos(docks, e);
        // Janela que ganhou titulo depois de aparecer: passa a ser acompanhada (sem animar).
        for j in abertas {
            if !self.estados.contains_key(&j.hwnd)
                && let Some(est) = estado(j.hwnd)
            {
                self.estados.insert(j.hwnd, est);
            }
        }
        self.nossas.retain(|_, t| t.elapsed().as_secs_f32() < 3.0);

        let mut i = 0;
        while i < self.anims.len() {
            let a = &mut self.anims[i];
            let t = a.inicio.elapsed().as_secs_f32() / a.dur;
            if t >= 1.0 && a.ativar_no_fim && !a.ativada {
                // Fica um quadro a mais por cima enquanto a janela de verdade volta (sem piscar).
                enfileirar(Cmd::Ativar(a.hwnd));
                a.ativada = true;
                a.desenhar(1.0, e);
                i += 1;
            } else if t >= 1.0 + if a.ativada { 0.15 } else { 0.0 } {
                let a = self.anims.remove(i);
                let total = a.inicio.elapsed().as_secs_f32();
                super::log(&format!(
                    "efeito {:?} ({}): {:.0} fps, {:.2} ms/quadro",
                    a.tipo,
                    if matches!(a.camada, Camada::Miniaturas { .. }) { "miniaturas" } else { "vidro" },
                    a.quadros as f32 / total,
                    a.custo / a.quadros.max(1) as f32
                ));
            } else {
                let t0 = Instant::now();
                a.desenhar(t.min(1.0), e);
                a.custo += t0.elapsed().as_secs_f32() * 1000.0;
                a.quadros += 1;
                i += 1;
            }
        }
    }

    fn eventos(&mut self, docks: &[Dock], e: &Estilo) {
        let evs = EVENTOS.with(|v| std::mem::take(&mut *v.borrow_mut()));
        let mut movidas = HashSet::new();
        for (ev, h) in evs {
            match ev {
                EVENT_OBJECT_SHOW => {
                    if self.estados.contains_key(&h) || !janelas::de_app(h as HWND) {
                        continue;
                    }
                    let Some(est) = estado(h) else { continue };
                    self.estados.insert(h, est);
                    if est.min || est.v[2] < 120.0 || est.v[3] < 80.0 {
                        continue;
                    }
                    let (de, lado, dock) = match icone_de(docks, h, est.v) {
                        Some(x) => x,
                        None => (escalar(est.v, 0.6), Lado::Inferior, 0),
                    };
                    self.iniciar(Tipo::Abrir, h, de, est.v, lado, dock, Some(e));
                }
                EVENT_OBJECT_HIDE | EVENT_OBJECT_DESTROY => {
                    if ev == EVENT_OBJECT_HIDE && unsafe { IsIconic(h as HWND) } != 0 {
                        continue;
                    }
                    let Some(est) = self.estados.remove(&h) else { continue };
                    self.anims.retain(|a| a.hwnd != h);
                    if !est.min {
                        self.iniciar(Tipo::Fechar, h, est.v, escalar(est.v, 0.86), Lado::Inferior, 0, Some(e));
                    }
                }
                EVENT_SYSTEM_MINIMIZESTART => {
                    let Some(est) = self.estados.get_mut(&h) else { continue };
                    if est.min {
                        continue;
                    }
                    est.min = true;
                    let est = *est;
                    match icone_de(docks, h, est.v) {
                        Some((icone, lado, dock)) => self.iniciar(Tipo::Minimizar, h, est.r, icone, lado, dock, None),
                        // Sem icone na dock: encolhe para o centro de baixo do monitor.
                        None => {
                            let alvo = [est.r[0] + est.r[2] / 2.0 - 24.0, est.r[1] + est.r[3], 48.0, 48.0];
                            self.iniciar(Tipo::Minimizar, h, est.r, alvo, Lado::Inferior, 0, None)
                        }
                    }
                }
                EVENT_SYSTEM_MINIMIZEEND => {
                    let Some(est) = estado(h) else { continue };
                    let veio_da_dock = self.nossas.remove(&h).is_some();
                    let estava = self.estados.insert(h, est);
                    if veio_da_dock || estava.is_none() {
                        continue;
                    }
                    // Restaurado por fora (Alt+Tab, atalho): o vidro sai do icone ate a janela.
                    if let Some((icone, lado, dock)) = icone_de(docks, h, est.v) {
                        self.iniciar(Tipo::Restaurar, h, icone, est.v, lado, dock, Some(e));
                    }
                }
                EVENT_OBJECT_LOCATIONCHANGE => {
                    if !movidas.insert(h) {
                        continue;
                    }
                    let Some(antes) = self.estados.get(&h).copied() else { continue };
                    let Some(agora) = estado(h) else { continue };
                    if agora.min {
                        continue; // guarda o tamanho de antes de minimizar
                    }
                    self.estados.insert(h, agora);
                    if !antes.min && antes.max != agora.max && self.anims.iter().all(|a| a.hwnd != h) {
                        self.iniciar(Tipo::Maximizar, h, antes.v, agora.v, Lado::Inferior, 0, Some(e));
                    }
                }
                _ => {}
            }
        }
    }

    /// Comeca uma animacao. `vidro` = Some: fantasma de vidro; None: miniaturas da janela real
    /// (se o DWM nao der a miniatura, cai para o vidro).
    #[allow(clippy::too_many_arguments)]
    fn iniciar(&mut self, tipo: Tipo, h: isize, de: R, para: R, lado: Lado, dock: isize, vidro: Option<&Estilo>) {
        self.anims.retain(|a| a.hwnd != h);
        let genio = self.modo == EfeitoJanela::Genio;
        let camada = match vidro {
            Some(_) => None,
            None => miniaturas(h, de, para, if genio { TIRAS } else { 1 }, dock),
        };
        let camada = camada.unwrap_or_else(|| Camada::Vidro(fantasma(self.escuro)));
        let dur = match (tipo, genio, &camada) {
            (Tipo::Minimizar | Tipo::Restaurar, true, Camada::Miniaturas { .. }) => 0.5,
            (Tipo::Abrir, ..) => 0.34,
            (Tipo::Fechar, ..) => 0.22,
            _ => 0.3,
        };
        self.anims.push(Anim { tipo, hwnd: h, de, para, lado, genio, inicio: Instant::now(), dur, camada, ativar_no_fim: false, ativada: false, quadros: 0, custo: 0.0 });
    }
}

/// Janela transparente sobre `de` + `para`, com `n` miniaturas da janela `h`.
fn miniaturas(h: isize, de: R, para: R, n: usize, dock: isize) -> Option<Camada> {
    registrar_classe();
    let x0 = de[0].min(para[0]) - 8.0;
    let y0 = de[1].min(para[1]) - 8.0;
    let x1 = (de[0] + de[2]).max(para[0] + para[2]) + 8.0;
    let y1 = (de[1] + de[3]).max(para[1] + para[3]) + 8.0;
    unsafe {
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let jan = CreateWindowExW(ex, wide(CLASSE).as_ptr(), null(), WS_POPUP, x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        if jan.is_null() {
            return None;
        }
        SetLayeredWindowAttributes(jan, CHAVE, 0, LWA_COLORKEY);
        let mut tiras = Vec::with_capacity(n);
        for _ in 0..n {
            let mut t: isize = 0;
            if DwmRegisterThumbnail(jan, h as HWND, &mut t) != 0 {
                break;
            }
            tiras.push(t);
        }
        let mut tam = SIZE { cx: 0, cy: 0 };
        if let Some(&t) = tiras.first() {
            DwmQueryThumbnailSourceSize(t, &mut tam);
        }
        let camada = Camada::Miniaturas { hwnd: jan as isize, x: x0, y: y0, tiras, fonte: (tam.cx as f32, tam.cy as f32) };
        if let Camada::Miniaturas { tiras, .. } = &camada
            && (tiras.len() < n || tam.cx <= 0 || tam.cy <= 0)
        {
            return None; // o Drop desfaz a janela e as miniaturas
        }
        // Logo abaixo da dock: a janela entra "atras" do icone, como no macOS.
        let depois = if dock != 0 { dock as HWND } else { HWND_TOPMOST };
        SetWindowPos(jan, depois, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        UpdateWindow(jan);
        Some(camada)
    }
}

impl Anim {
    fn desenhar(&mut self, t: f32, e: &Estilo) {
        match &mut self.camada {
            Camada::Miniaturas { x, y, tiras, fonte, .. } => {
                // Restaurar = minimizar de tras para frente.
                let p = if self.tipo == Tipo::Restaurar { 1.0 - t } else { t };
                let (sw, sh) = *fonte;
                let opacidade = (255.0 * (1.0 - ((p - 0.88) / 0.12).clamp(0.0, 1.0) * 0.8)) as u8;
                let lista: Vec<(f32, f32, R)> = if self.genio {
                    genio(self.de, self.para, self.lado, p, tiras.len())
                } else {
                    let r = lerp_r(self.de, self.para, suave(p));
                    vec![(0.0, 1.0, r)]
                };
                for (&t, (s0, s1, r)) in tiras.iter().zip(lista) {
                    // A fatia na janela original (a partir da borda longe da dock).
                    let fonte_r = match self.lado {
                        _ if !self.genio => RECT { left: 0, top: 0, right: sw as i32, bottom: sh as i32 },
                        Lado::Inferior => RECT { left: 0, top: (s0 * sh).round() as i32, right: sw as i32, bottom: (s1 * sh).round() as i32 },
                        Lado::Direita => RECT { left: (s0 * sw).round() as i32, top: 0, right: (s1 * sw).round() as i32, bottom: sh as i32 },
                        Lado::Esquerda => RECT { left: ((1.0 - s1) * sw).round() as i32, top: 0, right: ((1.0 - s0) * sw).round() as i32, bottom: sh as i32 },
                    };
                    let destino = RECT {
                        left: (r[0] - *x).round() as i32,
                        top: (r[1] - *y).round() as i32,
                        right: (r[0] + r[2] - *x).round() as i32,
                        bottom: (r[1] + r[3] - *y).round() as i32,
                    };
                    let props = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                        rcDestination: destino,
                        rcSource: fonte_r,
                        opacity: opacidade,
                        fVisible: (destino.right > destino.left && destino.bottom > destino.top) as i32,
                        fSourceClientAreaOnly: 0,
                    };
                    unsafe { DwmUpdateThumbnailProperties(t, &props) };
                }
            }
            Camada::Vidro(jan) => {
                // Fantasma leve: vidro bem claro, so o aro e um veu, para nao escurecer a janela.
                let (r, alfa) = match self.tipo {
                    // Sai do icone com uma molinha e se desfaz antes de chegar.
                    Tipo::Abrir | Tipo::Restaurar => (lerp_r(self.de, self.para, mola(t)), 0.6 * (1.0 - suave((t - 0.25) / 0.55))),
                    // Fechar so esmaece (redimensionar uma janela do tamanho da tela custa ~12 ms).
                    Tipo::Fechar => (self.de, 0.5 * (1.0 - suave(t))),
                    Tipo::Maximizar => (lerp_r(self.de, self.para, mola(t)), 0.45 * (1.0 - suave((t - 0.15) / 0.6))),
                    // Minimizar sem miniatura: o vidro encolhe ate o icone.
                    Tipo::Minimizar => (lerp_r(self.de, self.para, suave(t)), 0.6 * (1.0 - suave((t - 0.5) / 0.5))),
                };
                let _ = e;
                let (w, h) = (r[2].max(8.0) as i32, r[3].max(8.0) as i32);
                let raio = 24.min(w / 2).min(h / 2);
                unsafe {
                    let j = *jan as HWND;
                    SetLayeredWindowAttributes(j, 0, (alfa.clamp(0.0, 1.0) * 255.0) as u8, LWA_ALPHA);
                    let mut atual = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                    GetWindowRect(j, &mut atual);
                    let mesmo = atual.right - atual.left == w && atual.bottom - atual.top == h;
                    SetWindowPos(j, HWND_TOPMOST, r[0] as i32, r[1] as i32, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | if mesmo { SWP_NOSIZE } else { 0 });
                    if !mesmo {
                        SetWindowRgn(j, CreateRoundRectRgn(0, 0, w + 1, h + 1, raio, raio), 1);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn uniao(v: &[(f32, f32, R)]) -> R {
        let x0 = v.iter().map(|t| t.2[0]).fold(f32::MAX, f32::min);
        let y0 = v.iter().map(|t| t.2[1]).fold(f32::MAX, f32::min);
        let x1 = v.iter().map(|t| t.2[0] + t.2[2]).fold(f32::MIN, f32::max);
        let y1 = v.iter().map(|t| t.2[1] + t.2[3]).fold(f32::MIN, f32::max);
        [x0, y0, x1 - x0, y1 - y0]
    }

    fn perto(a: R, b: R) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.5)
    }

    #[test]
    fn genio_comeca_na_janela_e_termina_no_icone() {
        let janela = [300.0, 100.0, 1200.0, 700.0];
        for (lado, icone) in [
            (Lado::Inferior, [900.0, 1000.0, 48.0, 48.0]),
            (Lado::Direita, [2400.0, 500.0, 48.0, 48.0]),
            (Lado::Esquerda, [10.0, 500.0, 48.0, 48.0]),
        ] {
            assert!(perto(uniao(&genio(janela, icone, lado, 0.0, TIRAS)), janela), "{lado:?} t=0");
            assert!(perto(uniao(&genio(janela, icone, lado, 1.0, TIRAS)), icone), "{lado:?} t=1");
            // No meio, as tiras perto da dock ja estao mais estreitas que as de longe.
            let meio = genio(janela, icone, lado, 0.5, TIRAS);
            let largura = |r: R| if lado == Lado::Inferior { r[2] } else { r[3] };
            assert!(largura(meio.last().unwrap().2) < largura(meio[0].2), "{lado:?} funil");
            // Tiras encostadas: sem buracos entre elas.
            for par in meio.windows(2) {
                assert_eq!(par[0].1, par[1].0);
            }
        }
    }

    #[test]
    fn curvas_terminam_no_lugar() {
        assert!((suave(0.0)).abs() < 1e-6 && (suave(1.0) - 1.0).abs() < 1e-6);
        assert!((mola(0.0)).abs() < 1e-6 && (mola(1.0) - 1.0).abs() < 1e-6);
    }
}
