//! A barra de menus do topo: logo Z, app em foco, menus do app e, a direita, os icones de
//! status e o relogio. Uma por monitor.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use tiny_skia::{Color, Pixmap, PixmapPaint, Rect, Transform};

use super::Dados;
use super::superficie::Superficie;
use crate::config::{BarraMenus, EstiloBarra};
use crate::gfx::{self, Estilo, Fonte, ret};
use crate::icones;
use crate::win::Monitor;

#[derive(Clone, Debug, PartialEq)]
pub enum Parte {
    Logo,
    App,
    Menu(usize),
    Rede,
    Bluetooth,
    Monitor,
    Energia,
    Volume,
    Bandeja,
    Teclado,
    Busca,
    Central,
    Mouse,
    Relogio,
}

impl Parte {
    pub fn chave(&self) -> String {
        format!("{self:?}")
    }
}

pub struct Barra {
    pub sup: Superficie,
    pub mon: Monitor,
    pub partes: Vec<(Rect, Parte)>,
    pub hover: Option<Parte>,
    /// 0 = visivel, 1 = escondida (auto-ocultar/tela cheia).
    pub oculta: f32,
    pub quer_oculta: bool,
    pub mudanca: Option<Instant>,
    pub appbar: bool,
    pub sujo: bool,
    /// Icones de status do ultimo desenho (None = ainda nao desenhou: nada anima na abertura).
    pub status_vistos: Option<HashSet<String>>,
    /// Icones de status que acabaram de ser ligados, entrando com animacao.
    pub surgindo: Vec<(String, Instant)>,
    /// Estado das animacoes de cada icone (troca de estado, mouse por cima, menu aberto).
    anim: HashMap<String, AnimIcone>,
    ultimo_desenho: Instant,
    /// Animacoes ligadas (Aparencia > Animacoes).
    pub animado: bool,
}

/// O que um icone esta mostrando: (nome do icone, cheio).
type Visual = (&'static str, bool);

#[derive(Default)]
struct AnimIcone {
    atual: Option<Visual>,
    /// Icone de antes de a troca comecar (sai encolhendo enquanto o novo entra).
    antigo: Option<Visual>,
    troca: Option<Instant>,
    /// Texto mostrado (idioma do teclado): mudou = a etiqueta vira.
    texto: String,
    /// Mouse por cima e menu aberto, suavizados (0..1).
    sobre: f32,
    aberto: f32,
    /// Instantes que disparam efeitos de uma vez: abriu o menu, o mouse entrou, o valor mudou.
    abriu: Option<Instant>,
    entrou: Option<Instant>,
    mudou: Option<Instant>,
    /// Ultimo volume visto (para a "batida" ao rolar a roda).
    valor: f32,
}

/// Duracoes (s).
const TROCA: f32 = 0.45;
const IMPULSO: f32 = 0.9;

fn desde(t: Option<Instant>) -> f32 {
    t.map_or(f32::MAX, |t| t.elapsed().as_secs_f32())
}

/// Oscilacao amortecida: comeca em 0, balanca e para (para "balancar" um icone).
fn balanco(t: f32, duracao: f32, voltas: f32) -> f32 {
    if t >= duracao {
        return 0.0;
    }
    let f = t / duracao;
    (f * voltas * std::f32::consts::TAU).sin() * (1.0 - f) * (1.0 - f)
}

/// Como desenhar um icone neste quadro.
#[derive(Clone, Copy)]
struct Pose {
    dx: f32,
    dy: f32,
    graus: f32,
    sx: f32,
    sy: f32,
    alfa: f32,
}

impl Pose {
    const NORMAL: Pose = Pose { dx: 0.0, dy: 0.0, graus: 0.0, sx: 1.0, sy: 1.0, alfa: 1.0 };
    fn normal(&self) -> bool {
        self.dx.abs() < 0.05 && self.dy.abs() < 0.05 && self.graus.abs() < 0.05 && (self.sx - 1.0).abs() < 0.002 && (self.sy - 1.0).abs() < 0.002 && self.alfa > 0.999
    }
}

/// Duracao da entrada de um icone de status novo.
const SURGIR: f32 = 0.45;

impl Barra {
    pub fn nova(mon: Monitor) -> Barra {
        Barra { sup: Superficie::nova(false, false), mon, partes: Vec::new(), hover: None, oculta: 0.0, quer_oculta: false, mudanca: None, appbar: false, sujo: true, status_vistos: None, surgindo: Vec::new(), anim: HashMap::new(), ultimo_desenho: Instant::now(), animado: true }
    }

    /// Algum icone ainda animando (o laco precisa redesenhar)?
    pub fn animando(&self) -> bool {
        if !self.animado {
            return false;
        }
        self.anim.iter().any(|(k, a)| {
            let sobre = self.hover.as_ref().is_some_and(|h| h.chave() == *k);
            desde(a.troca) < TROCA
                || desde(a.abriu) < IMPULSO
                || desde(a.entrou) < IMPULSO
                || desde(a.mudou) < IMPULSO
                || (a.sobre - if sobre { 1.0 } else { 0.0 }).abs() > 0.001
                || (a.aberto > 0.001 && a.aberto < 0.999)
        })
    }

    pub fn escala(&self) -> f32 {
        self.mon.escala
    }

    /// Altura da faixa visivel em pixels fisicos.
    pub fn altura(&self, cfg: &BarraMenus) -> i32 {
        let extra = if cfg.estilo == EstiloBarra::Flutuante { 8.0 } else { 0.0 };
        ((cfg.altura as f32 + extra) * self.escala()).round() as i32
    }

    pub fn posicionar(&mut self, cfg: &BarraMenus) {
        let h = self.altura(cfg);
        let r = self.mon.rect;
        let w = r.right - r.left;
        let desl = (crate::shell::suavizar(self.oculta) * (h + 2) as f32) as i32;
        self.sup.mover(r.left, r.top - desl, w, h + (8.0 * self.escala()) as i32);
    }

    pub fn desenhar(&mut self, d: &Dados, cfg: &BarraMenus, e: &Estilo, aberto: Option<&Parte>) {
        self.posicionar(cfg);
        self.sup.limpar();
        let s = self.escala();
        let w = self.sup.w as f32;
        let flutuante = cfg.estilo == EstiloBarra::Flutuante;
        let alt = cfg.altura as f32 * s;
        let (fundo, raio) = if flutuante {
            (ret(8.0 * s, 8.0 * s, w - 16.0 * s, alt).unwrap(), 16.0 * s)
        } else {
            (ret(0.0, 0.0, w, alt).unwrap(), 0.0)
        };
        if flutuante {
            gfx::sombra(&mut self.sup.pix, fundo, raio, e, 1.0);
            gfx::vidro(&mut self.sup.pix, fundo, raio, e);
        } else {
            // Largura total: so o vidro, sem borda, sem fio, sem brilho.
            gfx::vidro_liso(&mut self.sup.pix, fundo, e);
        }
        let cy = fundo.top() + alt / 2.0;
        let fs = cfg.tamanho_fonte * s;
        let x0 = fundo.left() + 8.0 * s;
        let x1 = fundo.right() - 8.0 * s;
        let item_h = alt - 8.0 * s;
        self.partes.clear();
        let texto = e.texto();

        // ---- esquerda
        let mut x = x0;
        let lw = 32.0 * s;
        self.partes.push((ret(x, cy - item_h / 2.0, lw, item_h).unwrap(), Parte::Logo));
        x += lw + 2.0 * s;
        let nome = gfx::cortar(Fonte::Seminegrito, fs, &d.app_nome, 220.0 * s);
        let nw = gfx::medir(Fonte::Seminegrito, fs, &nome) + 16.0 * s;
        self.partes.push((ret(x, cy - item_h / 2.0, nw, item_h).unwrap(), Parte::App));
        x += nw;
        if cfg.mostrar_menus_app {
            for (i, m) in d.menus.iter().enumerate() {
                let mw = gfx::medir(Fonte::Normal, fs, m) + 16.0 * s;
                if x + mw > w * 0.55 {
                    break;
                }
                self.partes.push((ret(x, cy - item_h / 2.0, mw, item_h).unwrap(), Parte::Menu(i)));
                x += mw;
            }
        }

        // ---- direita (de tras para frente)
        let mut xr = x1;
        let rw = gfx::medir(Fonte::Normal, fs, &d.relogio) + 16.0 * s;
        xr -= rw;
        self.partes.push((ret(xr, cy - item_h / 2.0, rw, item_h).unwrap(), Parte::Relogio));
        let iw = 32.0 * s; // 4 x 8
        // Na ordem escolhida (esquerda -> direita); aqui monta da direita para a esquerda.
        let mut status = Vec::new();
        for k in cfg.ordem_status.iter().rev() {
            let p = match k.as_str() {
                "Rede" if cfg.item_rede => Parte::Rede,
                "Monitor" if cfg.item_monitor => Parte::Monitor,
                "Energia" if cfg.item_energia => Parte::Energia,
                "Volume" if cfg.item_volume => Parte::Volume,
                "Mouse" if cfg.item_mouse_hider => Parte::Mouse,
                // So com adaptador Bluetooth.
                "Bluetooth" if cfg.item_bluetooth && d.bluetooth.is_some() => Parte::Bluetooth,
                "Bandeja" if cfg.item_bandeja => Parte::Bandeja,
                // Idioma so faz sentido com mais de um layout instalado.
                "Teclado" if cfg.item_teclado && d.teclados > 1 => Parte::Teclado,
                "Central" if cfg.item_central => Parte::Central,
                _ => continue,
            };
            status.push(p);
        }
        // Icone recem-ligado: abre espaco deslizando os vizinhos e cresce com a mola.
        let chaves: HashSet<String> = status.iter().map(Parte::chave).collect();
        if let Some(vistos) = &self.status_vistos {
            for k in chaves.difference(vistos) {
                self.surgindo.push((k.clone(), Instant::now()));
            }
        }
        self.status_vistos = Some(chaves.clone());
        self.surgindo.retain(|(k, t)| chaves.contains(k) && t.elapsed().as_secs_f32() < SURGIR);
        let progresso = |p: &Parte, surgindo: &[(String, Instant)]| -> f32 {
            let k = p.chave();
            surgindo.iter().find(|(c, _)| *c == k).map_or(1.0, |(_, t)| (t.elapsed().as_secs_f32() / SURGIR).clamp(0.0, 1.0))
        };
        let mut crescer: Vec<(Parte, f32)> = Vec::new();
        for p in status {
            let t = progresso(&p, &self.surgindo);
            let largura = iw * crate::shell::suavizar((t * 1.6).min(1.0));
            xr -= largura;
            if t < 1.0 {
                crescer.push((p.clone(), t));
            }
            self.partes.push((ret(xr + (largura - iw) / 2.0, cy - item_h / 2.0, iw, item_h).unwrap(), p));
        }

        // ---- pintura
        let agora = Instant::now();
        let dt = agora.duration_since(self.ultimo_desenho).as_secs_f32().min(0.05);
        self.ultimo_desenho = agora;
        let partes = self.partes.clone();
        for (r, p) in &partes {
            let ativo = aberto == Some(p);
            let sobre = self.hover.as_ref() == Some(p);
            if ativo || sobre {
                match p {
                    // Z e menus do app: so um quadrado translucido simples, sem o vidro da gota.
                    // No tema escuro, escurecer o vidro escuro nao aparece: la ele clareia de leve.
                    Parte::Logo | Parte::App | Parte::Menu(_) => {
                        let a = if ativo { 0.18 } else { 0.11 };
                        gfx::encher(&mut self.sup.pix, *r, 6.0 * s, if e.escuro { gfx::branco(a) } else { gfx::preto(a) })
                    }
                    _ => gfx::gota(&mut self.sup.pix, *r, 8.0 * s, e, if ativo { 1.0 } else { 0.7 }),
                }
            }
            let (cx, cy) = (r.left() + r.width() / 2.0, r.top() + r.height() / 2.0);
            // Entrando: comeca pequeno e passa um pouco do tamanho antes de acomodar.
            let entrada = crescer.iter().find(|(q, _)| q == p).map_or(1.0, |(_, t)| crate::shell::mola(*t).max(0.05));
            let g = 17.0 * s;
            match p {
                Parte::App => {
                    gfx::texto(&mut self.sup.pix, Fonte::Seminegrito, fs, r.left() + 8.0 * s, cy, texto, &nome);
                    continue;
                }
                Parte::Menu(i) => {
                    gfx::texto(&mut self.sup.pix, Fonte::Normal, fs, r.left() + 8.0 * s, cy, texto, &d.menus[*i]);
                    continue;
                }
                Parte::Relogio => {
                    gfx::texto(&mut self.sup.pix, Fonte::Normal, fs, r.left() + 8.0 * s, cy, texto, &d.relogio);
                    continue;
                }
                _ => {}
            }
            let visual = visual_da_parte(p, d);
            let cor = match p {
                Parte::Rede if !(d.rede.conectada && !d.rede.sem_internet) => e.texto2(),
                Parte::Bluetooth if d.bluetooth != Some(true) => e.texto2(),
                _ => texto,
            };
            // Estado da animacao deste icone.
            let a = self.anim.entry(p.chave()).or_default();
            if let Some(v) = visual
                && a.atual != Some(v)
            {
                if a.atual.is_some() && self.animado {
                    a.antigo = a.atual;
                    a.troca = Some(agora);
                }
                a.atual = Some(v);
            }
            if *p == Parte::Teclado && a.texto != d.teclado {
                if !a.texto.is_empty() && self.animado {
                    a.mudou = Some(agora);
                }
                a.texto = d.teclado.clone();
            }
            if *p == Parte::Volume {
                if (a.valor - d.volume.0).abs() > 0.004 && self.animado && a.troca.is_none_or(|t| t.elapsed().as_secs_f32() > 0.05) {
                    a.mudou = Some(agora);
                }
                a.valor = d.volume.0;
            }
            if sobre && a.sobre <= 0.001 && self.animado {
                a.entrou = Some(agora);
            }
            if ativo && a.aberto <= 0.001 && self.animado {
                a.abriu = Some(agora);
            }
            let passo = |x: &mut f32, alvo: f32, tempo: f32| {
                *x = if !self.animado { alvo } else if alvo > *x { (*x + dt / tempo).min(alvo) } else { (*x - dt / tempo).max(alvo) };
            };
            passo(&mut a.sobre, if sobre { 1.0 } else { 0.0 }, 0.08);
            passo(&mut a.aberto, if ativo { 1.0 } else { 0.0 }, 0.25);
            let pose = pose_da_parte(p, a, s, entrada);
            let antigo = a.antigo.filter(|_| desde(a.troca) < TROCA);
            let ft = (desde(a.troca) / TROCA).clamp(0.0, 1.0);
            // Troca de estado: o antigo encolhe e some, o novo nasce com a mola.
            if let Some(v) = antigo {
                let k = 1.0 - 0.55 * crate::shell::suavizar(ft);
                let sai = Pose { sx: pose.sx * k, sy: pose.sy * k, alfa: (1.0 - ft * 1.6).max(0.0), graus: pose.graus - 25.0 * ft, ..pose };
                pintar_icone(&mut self.sup.pix, p, Some(v), d, e, cor, g, cx, cy, s, sai);
            }
            let pose = if antigo.is_some() {
                let k = 0.45 + 0.55 * crate::shell::mola(ft);
                Pose { sx: pose.sx * k, sy: pose.sy * k, alfa: pose.alfa * ft.min(1.0), graus: pose.graus + 25.0 * (1.0 - ft), ..pose }
            } else {
                pose
            };
            // Ondas (rede) e brilho (monitor) por baixo do icone.
            let fa = desde(a.abriu);
            match p {
                Parte::Rede | Parte::Bluetooth if fa < IMPULSO => {
                    for k in 0..2 {
                        let f = ((fa - k as f32 * 0.18) / 0.6).clamp(0.0, 1.0);
                        if f > 0.0 && f < 1.0 {
                            let raio = g * (0.35 + 0.55 * crate::shell::suavizar(f));
                            gfx::anel(&mut self.sup.pix, cx, cy, raio, 1.4 * s, comalfa(cor, 0.55 * (1.0 - f)));
                        }
                    }
                }
                Parte::Monitor if fa < IMPULSO => {
                    let f = (fa / 0.6).clamp(0.0, 1.0);
                    gfx::circulo(&mut self.sup.pix, cx, cy, g * (0.4 + 0.4 * f), comalfa(e.destaque(1.0), 0.35 * (1.0 - f)));
                }
                _ => {}
            }
            pintar_icone(&mut self.sup.pix, p, visual, d, e, cor, g, cx, cy, s, pose);
        }

        let desfoque = e.forca_desfoque;
        let forma = (fundo.left() as i32, fundo.top() as i32, fundo.width() as i32, fundo.height() as i32, raio as i32);
        self.sup.definir_desfoque(desfoque, &[forma]);
        self.sup.apresentar();
        self.sujo = false;
    }

    pub fn parte_em(&self, x: f32, y: f32) -> Option<Parte> {
        self.partes.iter().find(|(r, _)| x >= r.left() && x < r.right() && y >= r.top() - 4.0 && y < r.bottom() + 4.0).map(|(_, p)| p.clone())
    }

    pub fn ret_parte(&self, p: &Parte) -> Option<Rect> {
        self.partes.iter().find(|(_, q)| q == p).map(|(r, _)| *r)
    }
}


fn comalfa(c: Color, a: f32) -> Color {
    let mut c = c;
    c.set_alpha((c.alpha() * a).clamp(0.0, 1.0));
    c
}

/// Icone de cada parte no estado atual (None = nao e um icone da biblioteca: logo, teclado).
fn visual_da_parte(p: &Parte, d: &Dados) -> Option<Visual> {
    Some(match p {
        Parte::Rede => {
            let ok = d.rede.conectada && !d.rede.sem_internet;
            match (ok, d.rede.wifi) {
                (true, true) => ("wifi-high", false),
                (true, false) => ("network", false),
                (false, true) => ("wifi-slash", false),
                (false, false) => ("network-slash", false),
            }
        }
        Parte::Bluetooth => (if d.bluetooth == Some(true) { "bluetooth" } else { "bluetooth-slash" }, false),
        Parte::Monitor => ("monitor", false),
        Parte::Energia => {
            let (tem, tomada, pct) = d.bateria;
            let nome = if !tem {
                "plug"
            } else if tomada {
                "battery-charging"
            } else {
                match pct {
                    0..=10 => "battery-empty",
                    11..=35 => "battery-low",
                    36..=65 => "battery-medium",
                    66..=90 => "battery-high",
                    _ => "battery-full",
                }
            };
            (nome, false)
        }
        Parte::Volume => {
            let (v, mudo) = d.volume;
            let nome = if mudo || v <= 0.0 {
                "speaker-x"
            } else if v < 0.34 {
                "speaker-none"
            } else if v < 0.67 {
                "speaker-low"
            } else {
                "speaker-high"
            };
            (nome, false)
        }
        Parte::Bandeja => ("triangulo-baixo", true),
        Parte::Busca => ("magnifying-glass", false),
        Parte::Central => ("sliders-horizontal", false),
        Parte::Mouse => ("cursor", d.mouse_hider),
        _ => return None,
    })
}

/// O efeito de interacao de cada icone (mouse por cima, menu aberto, valor mudando).
fn pose_da_parte(p: &Parte, a: &AnimIcone, s: f32, entrada: f32) -> Pose {
    let sobre = crate::shell::suavizar(a.sobre);
    let aberto = crate::shell::suavizar(a.aberto);
    let (fa, fe, fm) = (desde(a.abriu), desde(a.entrou), desde(a.mudou));
    // Base: cresce um pouco com o mouse por cima.
    let k = (1.0 + 0.08 * sobre) * entrada;
    let mut pose = Pose { sx: k, sy: k, ..Pose::NORMAL };
    match p {
        // Logo: inclina com o mouse e da uma volta inteira ao abrir o menu.
        Parte::Logo => {
            pose.graus = -8.0 * sobre * (1.0 - aberto);
            if fa < IMPULSO {
                pose.graus += 360.0 * crate::shell::mola((fa / 0.7).min(1.0));
            }
        }
        // Bandeja: seta para cima que gira para baixo com o mouse por cima ou o menu aberto.
        Parte::Bandeja => pose.graus = 180.0 * (1.0 - crate::shell::mola(sobre.max(aberto).min(1.0)).min(1.08)),
        // Rede: sobe um pouco com o mouse (as ondas sao desenhadas por fora).
        Parte::Rede | Parte::Bluetooth => pose.dy = -1.5 * s * sobre,
        // Monitor: o "pulo" de quem acende (o brilho e desenhado por fora).
        Parte::Monitor => {
            if fa < IMPULSO {
                let b = balanco(fa, 0.5, 0.5).abs();
                pose.sx *= 1.0 + 0.12 * b;
                pose.sy *= 1.0 + 0.12 * b;
            }
        }
        // Bateria: balanca de um lado para o outro quando o mouse chega.
        Parte::Energia => pose.graus = 12.0 * balanco(fe, 0.7, 2.0) + 10.0 * balanco(fa, 0.6, 1.5),
        // Som: bate no ritmo ao mudar o volume; balanca de leve ao chegar o mouse.
        Parte::Volume => {
            let b = balanco(fm, 0.35, 0.5).abs();
            pose.sx *= 1.0 + 0.22 * b;
            pose.sy *= 1.0 + 0.22 * b;
            pose.graus = 8.0 * balanco(fe, 0.5, 1.5);
        }
        // Teclado: a etiqueta vira como uma carta ao abrir ou ao trocar de idioma.
        Parte::Teclado => {
            let t = fa.min(fm);
            if t < 0.45 {
                pose.sx *= (t / 0.45 * std::f32::consts::TAU / 2.0).cos().abs().max(0.05);
            }
        }
        // Central: amassa e volta ao abrir, como um botao de gel.
        Parte::Central => {
            if fa < IMPULSO {
                let b = balanco(fa, 0.55, 1.0);
                pose.sx *= 1.0 + 0.18 * b;
                pose.sy *= 1.0 - 0.18 * b;
            }
            pose.graus = 90.0 * aberto;
        }
        // Mouse Hider: o cursor da um empurraozinho na diagonal.
        Parte::Mouse => {
            let b = balanco(fe, 0.45, 0.5).abs() + balanco(fa, 0.45, 0.5).abs();
            pose.dx = -2.0 * s * b;
            pose.dy = -2.0 * s * b;
        }
        _ => {}
    }
    pose
}

/// Desenha o icone da parte em (cx, cy) com a pose. Fora da pose normal, desenha numa camada
/// propria e compoe girado/escalado/esmaecido (com filtro, sem serrilhado).
#[allow(clippy::too_many_arguments)]
fn pintar_icone(pix: &mut Pixmap, p: &Parte, visual: Option<Visual>, d: &Dados, e: &Estilo, cor: Color, g: f32, cx: f32, cy: f32, s: f32, pose: Pose) {
    let direto = |alvo: &mut Pixmap, x: f32, y: f32| match p {
        Parte::Logo => {
            let t = 15.0 * s;
            crate::logo::desenhar_z(alvo, ret(x - t / 2.0, y - t / 2.0, t, t).unwrap(), cor);
        }
        Parte::Teclado => {
            let bw = (gfx::medir(Fonte::Seminegrito, 9.5 * s, &d.teclado) + 8.0 * s).max(18.0 * s);
            let b = ret((x - bw / 2.0).round(), (y - 8.0 * s).round(), bw.round(), (16.0 * s).round()).unwrap();
            gfx::contorno(alvo, b, 8.0 * s, 1.3 * s, cor);
            gfx::texto_centrado(alvo, Fonte::Seminegrito, 9.5 * s, x, y, cor, &d.teclado);
        }
        Parte::Bandeja => {
            if let Some((n, c)) = visual {
                icones::desenhar(alvo, n, c, (10.0 * s).round(), x, y, cor);
            }
        }
        _ => {
            if let Some((n, c)) = visual {
                icones::desenhar(alvo, n, c, g, x, y, cor);
            }
        }
    };
    let _ = e;
    if pose.normal() {
        direto(pix, cx, cy);
        return;
    }
    if pose.alfa <= 0.01 {
        return;
    }
    let lado = (g * 2.4).ceil().max(8.0) as u32;
    let Some(mut camada) = Pixmap::new(lado, lado) else { return };
    let m = lado as f32 / 2.0;
    direto(&mut camada, m, m);
    let t = Transform::from_translate(cx + pose.dx, cy + pose.dy).pre_rotate(pose.graus).pre_scale(pose.sx, pose.sy).pre_translate(-m, -m);
    let paint = PixmapPaint { opacity: pose.alfa.clamp(0.0, 1.0), quality: tiny_skia::FilterQuality::Bilinear, ..PixmapPaint::default() };
    pix.draw_pixmap(0, 0, camada.as_ref(), &paint, t, None);
}
