//! Popups de vidro: menus (com submenu), central de controle, som, monitor, calendario...
//! Tudo descrito como uma lista de `Item`; o mesmo passe mede, desenha e registra as areas
//! clicaveis. Grade de 8 px em tudo que e borda: padding 8, cantos 8/16/24, alturas 24/32/40.

use tiny_skia::{Pixmap, Rect};

use super::Cmd;
use super::superficie::Superficie;
use crate::gfx::{self, Estilo, Fonte, branco, preto, ret};
use crate::icones;

#[derive(Clone, Debug, PartialEq)]
pub enum SliderId {
    Volume,
    Brilho(isize),
}

type Ic = &'static str;

#[derive(Clone, Debug)]
pub enum Item {
    Titulo(String),
    Info(String),
    Sep,
    Acao { txt: String, cmd: Cmd, icone: Option<Ic>, imagem: Option<String>, marca: Option<bool>, ativo: bool },
    Sub { txt: String, itens: Vec<Item>, icone: Option<Ic> },
    Slider { id: SliderId, valor: f32, icone: Option<Ic>, titulo: Option<String>, botao: Option<(Ic, Cmd, bool)> },
    /// Bolinha com icone (azul quando ligada) + texto. Saidas de som, planos, projecao...
    Opcao { txt: String, sub: Option<String>, cmd: Cmd, icone: Ic, on: bool },
    Ladrilho { txt: String, cmd: Cmd, icone: Ic, on: bool },
    Bloco(Vec<Item>),
    Linha(Vec<Item>),
    Midia { titulo: String, artista: String, tocando: bool },
    /// Mes inteiro: (ano, mes 1..12) mostrado e o dia de hoje.
    Calendario { ano: i32, mes: u32, hoje: (i32, u32, u32) },
    /// Cabecalho grande (data por extenso, hora).
    Destaque { grande: String, pequeno: String },
}

impl Item {
    pub fn acao(txt: impl Into<String>, cmd: Cmd) -> Item {
        Item::Acao { txt: txt.into(), cmd, icone: None, imagem: None, marca: None, ativo: true }
    }
    pub fn acao_se(txt: impl Into<String>, cmd: Cmd, ativo: bool) -> Item {
        Item::Acao { txt: txt.into(), cmd, icone: None, imagem: None, marca: None, ativo }
    }
    pub fn marca(txt: impl Into<String>, cmd: Cmd, on: bool) -> Item {
        Item::Acao { txt: txt.into(), cmd, icone: None, imagem: None, marca: Some(on), ativo: true }
    }
    pub fn com_icone(txt: impl Into<String>, cmd: Cmd, icone: Ic) -> Item {
        Item::Acao { txt: txt.into(), cmd, icone: Some(icone), imagem: None, marca: None, ativo: true }
    }
    pub fn com_imagem(txt: impl Into<String>, cmd: Cmd, chave: String) -> Item {
        Item::Acao { txt: txt.into(), cmd, icone: None, imagem: Some(chave), marca: None, ativo: true }
    }
}

#[derive(Clone, Debug)]
pub enum Alvo {
    Cmd(Cmd),
    Sub(Vec<Item>),
    Slider(SliderId, Rect),
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub r: Rect,
    pub alvo: Alvo,
}

/// Quem abriu o popup (para destacar o botao e para nao reabrir no mesmo clique).
#[derive(Clone, Debug, PartialEq)]
pub enum Dono {
    Barra(usize, String),
    Dock(usize, usize),
    Nenhum,
}

/// Icone de app (exe, AppsFolder...) ja no tamanho pedido.
pub type Imagens<'a> = &'a dyn Fn(&str, u32) -> Option<std::rc::Rc<Pixmap>>;

pub struct Popup {
    pub sup: Superficie,
    pub itens: Vec<Item>,
    pub dono: Dono,
    pub hits: Vec<Hit>,
    pub hover: Option<usize>,
    pub largura: f32,
    pub escala: f32,
    pub arrastando: Option<SliderId>,
    pub sub: Option<Box<Popup>>,
    pub sub_de: Option<usize>,
    /// Submenu aberto por clique direito: nao fecha so de passar o mouse em outro item.
    pub sub_fixo: bool,
    pub anim: f32,
    pub ancora: (i32, i32, bool),
    pub limites: (i32, i32, i32, i32),
    /// Algum item com texto cortado: o texto rola (precisa de quadros seguidos).
    pub rolando: bool,
    aberto: std::time::Instant,
    /// Brilho do destaque de cada area clicavel (0..1): acende e apaga em vez de piscar.
    pub luz: Vec<f32>,
    /// Itens entram em cascata e o destaque e suave (desligado em Aparencia > Animacoes).
    pub animado: bool,
}

/// Entrada em cascata: cada item comeca `CASCATA` s depois do anterior e leva `ENTRADA` s.
const CASCATA: f32 = 0.022;
const ENTRADA: f32 = 0.26;
/// Itens depois deste entram todos juntos (menus compridos nao demoram a aparecer).
const CASCATA_MAX: usize = 14;

const PAD: f32 = 8.0;
const PAD_CARTAO: f32 = 8.0;
const GAP: f32 = 8.0;
const MARGEM: f32 = 32.0;

pub struct Ctx<'a> {
    pix: Option<&'a mut Pixmap>,
    hits: Vec<Hit>,
    hover: Option<usize>,
    /// Brilho animado do destaque por area clicavel (vazio = sem animacao: usa `hover`).
    luz: &'a [f32],
    e: &'a Estilo,
    s: f32,
    imagens: Imagens<'a>,
    /// Segundos desde que o popup abriu (relogio do letreiro).
    t: f32,
    rolando: bool,
}

impl Popup {
    pub fn novo(itens: Vec<Item>, largura: f32, escala: f32, dono: Dono, ancora: (i32, i32, bool), limites: (i32, i32, i32, i32), submenu: bool) -> Popup {
        Popup {
            sup: Superficie::nova(!submenu, false),
            itens,
            dono,
            hits: Vec::new(),
            hover: None,
            largura,
            escala,
            arrastando: None,
            sub: None,
            sub_de: None,
            sub_fixo: false,
            anim: 0.0,
            ancora,
            limites,
            rolando: false,
            aberto: std::time::Instant::now(),
            luz: Vec::new(),
            animado: true,
        }
    }

    /// Progresso (0..1) da entrada do item `i`.
    fn entrada(&self, i: usize) -> f32 {
        if !self.animado {
            return 1.0;
        }
        let t = self.aberto.elapsed().as_secs_f32() - i.min(CASCATA_MAX) as f32 * CASCATA;
        (t / ENTRADA).clamp(0.0, 1.0)
    }

    /// Avanca o brilho do destaque. Devolve true se algo mudou (precisa redesenhar).
    pub fn passo(&mut self, dt: f32) -> bool {
        self.luz.resize(self.hits.len(), 0.0);
        let mut mudou = false;
        for (i, l) in self.luz.iter_mut().enumerate() {
            let alvo = if self.hover == Some(i) { 1.0 } else { 0.0 };
            if *l == alvo {
                continue;
            }
            // Acende rapido (~90 ms) e apaga devagar (~180 ms), como no macOS.
            let v = if !self.animado { 1.0 } else if alvo > *l { dt / 0.09 } else { dt / 0.18 };
            *l = if alvo > *l { (*l + v).min(alvo) } else { (*l - v).max(alvo) };
            mudou = true;
        }
        let entrando = self.animado && self.aberto.elapsed().as_secs_f32() < ENTRADA + CASCATA * self.itens.len().min(CASCATA_MAX) as f32 + 0.05;
        let sub = self.sub.as_mut().is_some_and(|s| s.passo(dt));
        mudou || entrando || sub
    }

    /// Ainda tem animacao de item rodando (entrada ou destaque)?
    pub fn animando(&self) -> bool {
        let alvo = |i: usize| if self.hover == Some(i) { 1.0 } else { 0.0 };
        (self.animado && self.aberto.elapsed().as_secs_f32() < ENTRADA + CASCATA * self.itens.len().min(CASCATA_MAX) as f32 + 0.05)
            || self.luz.len() != self.hits.len()
            || self.luz.iter().enumerate().any(|(i, l)| *l != alvo(i))
            || self.sub.as_ref().is_some_and(|s| s.animando())
    }

    pub fn hwnds(&self) -> Vec<isize> {
        let mut v = vec![self.sup.hwnd];
        if let Some(s) = &self.sub {
            v.extend(s.hwnds());
        }
        v
    }

    /// Menus de lista (so itens de texto) usam raio grande, como o `.menu` do CSS.
    fn e_menu(&self) -> bool {
        self.itens.iter().all(|i| matches!(i, Item::Acao { .. } | Item::Sub { .. } | Item::Sep | Item::Info(_) | Item::Titulo(_)))
    }

    pub fn desenhar(&mut self, e: &Estilo, imagens: Imagens) {
        let s = self.escala;
        let m = MARGEM * s;
        let w = (self.largura * s).round();
        let espaco = if self.e_menu() { 0.0 } else { GAP * s };
        let mut seco = Ctx { pix: None, hits: Vec::new(), hover: None, luz: &[], e, s, imagens, t: 0.0, rolando: false };
        let mut h = PAD * s;
        for (i, it) in self.itens.iter().enumerate() {
            if i > 0 {
                h += espaco;
            }
            h += passar(&mut seco, it, PAD * s, h, w - 2.0 * PAD * s);
        }
        h = (h + PAD * s).round();

        let (ax, ay, acima) = self.ancora;
        let (lx0, ly0, lx1, ly1) = self.limites;
        let tw = (w + 2.0 * m) as i32;
        let th = (h + 2.0 * m) as i32;
        let x = (ax - m as i32).min(lx1 - tw + m as i32).max(lx0 - m as i32);
        let y = if acima { ay - th + m as i32 } else { ay - m as i32 };
        let y = y.max(ly0 - m as i32).min(ly1 - th + m as i32);
        self.sup.mover(x, y, tw, th);
        self.sup.limpar();

        // Entrada com mola (o cubic-bezier com overshoot do CSS): cresce de 96% a 100%.
        let t = crate::shell::mola(self.anim);
        let enc = (1.0 - t) * 0.04;
        let (cw, ch) = (w * (1.0 - enc), h * (1.0 - enc));
        let cx = m + (w - cw) / 2.0;
        let cy = if acima { m + h - ch } else { m };
        let corpo = ret(cx.round(), cy.round(), cw.round(), ch.round()).unwrap();
        let raio = if self.e_menu() { 16.0 } else { 24.0 } * s;
        gfx::sombra(&mut self.sup.pix, corpo, raio, e, self.anim.min(1.0));
        gfx::vidro(&mut self.sup.pix, corpo, raio, e);

        let t = self.aberto.elapsed().as_secs_f32();
        let mut hits: Vec<Hit> = Vec::new();
        let mut rolando = false;
        let mut yy = m + PAD * s;
        for (i, it) in self.itens.iter().enumerate() {
            if i > 0 {
                yy += espaco;
            }
            let ent = self.entrada(i);
            if ent >= 1.0 {
                let mut ctx = Ctx { pix: Some(&mut self.sup.pix), hits: std::mem::take(&mut hits), hover: self.hover, luz: &self.luz, e, s, imagens, t, rolando: false };
                yy += passar(&mut ctx, it, m + PAD * s, yy, w - 2.0 * PAD * s);
                hits = ctx.hits;
                rolando |= ctx.rolando;
                continue;
            }
            // Entrando: as areas clicaveis ja ficam no lugar certo; o desenho vai numa camada
            // propria que aparece (opacidade) e desliza 6 px ate o lugar, com a mola.
            let antes = hits.clone();
            let mut seco = Ctx { pix: None, hits: std::mem::take(&mut hits), hover: self.hover, luz: &self.luz, e, s, imagens, t, rolando: false };
            let hh = passar(&mut seco, it, m + PAD * s, yy, w - 2.0 * PAD * s);
            hits = seco.hits;
            let folga = (8.0 * s).ceil();
            if let Some(mut camada) = Pixmap::new(self.sup.pix.width(), (hh + 2.0 * folga).ceil().max(1.0) as u32) {
                let mut c = Ctx { pix: Some(&mut camada), hits: antes, hover: self.hover, luz: &self.luz, e, s, imagens, t, rolando: false };
                passar(&mut c, it, m + PAD * s, folga, w - 2.0 * PAD * s);
                rolando |= c.rolando;
                let suave = crate::shell::suavizar(ent);
                let desliza = (1.0 - crate::shell::mola(ent)) * 6.0 * s * if acima { 1.0 } else { -1.0 };
                let paint = tiny_skia::PixmapPaint { opacity: suave, ..Default::default() };
                self.sup.pix.draw_pixmap(0, (yy - folga + desliza).round() as i32, camada.as_ref(), &paint, tiny_skia::Transform::identity(), None);
            }
            yy += hh;
        }
        self.hits = hits;
        self.rolando = rolando;
        let r = raio as i32;
        self.sup.definir_desfoque(e.desfoque, &[(corpo.left() as i32, corpo.top() as i32, corpo.width() as i32, corpo.height() as i32, r)]);
        self.sup.apresentar();
    }

    pub fn acertar(&self, x: f32, y: f32) -> Option<usize> {
        self.hits.iter().position(|h| x >= h.r.left() && x < h.r.right() && y >= h.r.top() && y < h.r.bottom())
    }
}

pub fn valor_slider(trilho: Rect, x: f32) -> f32 {
    ((x - trilho.left()) / trilho.width()).clamp(0.0, 1.0)
}

fn hit(ctx: &mut Ctx, r: Rect, alvo: Alvo) -> bool {
    ctx.hits.push(Hit { r, alvo });
    ctx.hover == Some(ctx.hits.len() - 1)
}

/// Como `hit`, mas devolve o brilho animado do destaque (0..1).
fn hit_luz(ctx: &mut Ctx, r: Rect, alvo: Alvo) -> f32 {
    let sobre = hit(ctx, r, alvo);
    let i = ctx.hits.len() - 1;
    match ctx.luz.get(i) {
        // Acabou de entrar o mouse e o passo ainda nao rodou: comeca aceso um pouco.
        Some(l) if sobre => l.max(0.15),
        Some(l) => *l,
        None => if sobre { 1.0 } else { 0.0 },
    }
}

fn ic(p: &mut Pixmap, nome: Ic, lado: f32, cx: f32, cy: f32, cor: tiny_skia::Color) {
    icones::desenhar(p, nome, false, lado, cx, cy, cor);
}

fn ic_cheio(p: &mut Pixmap, nome: Ic, lado: f32, cx: f32, cy: f32, cor: tiny_skia::Color) {
    icones::desenhar(p, nome, true, lado, cx, cy, cor);
}

/// Altura natural de um item (sem desenhar).
fn medir(ctx: &Ctx, it: &Item, w: f32) -> f32 {
    let mut seco = Ctx { pix: None, hits: Vec::new(), hover: None, luz: &[], e: ctx.e, s: ctx.s, imagens: ctx.imagens, t: 0.0, rolando: false };
    passar(&mut seco, it, 0.0, 0.0, w)
}

/// Mede (e desenha se houver pixmap) um item em (x, y) com largura w. Devolve a altura.
fn passar(ctx: &mut Ctx, it: &Item, x: f32, y: f32, w: f32) -> f32 {
    passar_com(ctx, it, x, y, w, 0.0)
}

fn passar_com(ctx: &mut Ctx, it: &Item, x: f32, y: f32, w: f32, alt_min: f32) -> f32 {
    let s = ctx.s;
    let e = ctx.e;
    let fs = 13.0 * s;
    match it {
        Item::Titulo(t) => {
            let h = 24.0 * s;
            if let Some(p) = ctx.pix.as_deref_mut() {
                gfx::texto(p, Fonte::Seminegrito, fs, x + 10.0 * s, y + h / 2.0, e.texto(), &gfx::cortar(Fonte::Seminegrito, fs, crate::i18n::tr(t), w - 20.0 * s));
            }
            h
        }
        Item::Info(t) => {
            let h = 24.0 * s;
            if let Some(p) = ctx.pix.as_deref_mut() {
                gfx::texto(p, Fonte::Normal, 12.0 * s, x + 10.0 * s, y + h / 2.0, e.texto2(), &gfx::cortar(Fonte::Normal, 12.0 * s, crate::i18n::tr(t), w - 20.0 * s));
            }
            h
        }
        Item::Sep => {
            let h = 8.0 * s;
            if let Some(p) = ctx.pix.as_deref_mut() {
                let cor = if e.escuro { branco(0.12) } else { preto(0.10) };
                gfx::encher(p, ret(x + 10.0 * s, (y + h / 2.0).round(), w - 20.0 * s, 1.0).unwrap(), 0.0, cor);
            }
            h
        }
        Item::Acao { txt, cmd, icone, imagem, marca, ativo } => {
            let h = 24.0 * s;
            let r = ret(x, y, w, h).unwrap();
            let luz = if *ativo { hit_luz(ctx, r, Alvo::Cmd(cmd.clone())) } else { 0.0 };
            let lado_img = (16.0 * s).round() as u32;
            let img = imagem.as_ref().and_then(|k| (ctx.imagens)(k, lado_img));
            if let Some(p) = ctx.pix.as_deref_mut() {
                gfx::gota(p, r, 8.0 * s, e, luz);
                let cor = if *ativo { e.texto() } else { e.texto2() };
                let mut tx = x + 10.0 * s;
                if let Some(m) = marca {
                    if *m {
                        ic(p, "check", 14.0 * s, tx + 7.0 * s, y + h / 2.0, cor);
                    }
                    tx += 20.0 * s;
                }
                if let Some(i) = icone {
                    // O icone do item em foco cresce um pouco e anda 1 px para a direita.
                    let ef = crate::shell::suavizar(luz);
                    ic(p, i, (16.0 + 2.0 * ef) * s, tx + (8.0 + ef) * s, y + h / 2.0, cor);
                    tx += 26.0 * s;
                }
                if imagem.is_some() {
                    if let Some(img) = img {
                        let l = img.width() as f32;
                        p.draw_pixmap((tx).round() as i32, (y + (h - l) / 2.0).round() as i32, (*img).as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                    }
                    tx += 24.0 * s;
                }
                let t = crate::i18n::tr(txt);
                let max = x + w - tx - 8.0 * s;
                let sobra = gfx::medir(Fonte::Normal, fs, t) - max;
                if sobra > 0.0 {
                    let d = gfx::letreiro(ctx.t, sobra, 40.0 * s);
                    gfx::texto_rolando(p, Fonte::Normal, fs, tx, y + h / 2.0, cor, t, max, d);
                    ctx.rolando = true;
                } else {
                    gfx::texto(p, Fonte::Normal, fs, tx, y + h / 2.0, cor, &gfx::cortar(Fonte::Normal, fs, t, max));
                }
            }
            h
        }
        Item::Sub { txt, itens, icone } => {
            let h = 24.0 * s;
            let r = ret(x, y, w, h).unwrap();
            let luz = hit_luz(ctx, r, Alvo::Sub(itens.clone()));
            if let Some(p) = ctx.pix.as_deref_mut() {
                gfx::gota(p, r, 8.0 * s, e, luz);
                let ef = crate::shell::suavizar(luz);
                let mut tx = x + 10.0 * s;
                if let Some(i) = icone {
                    ic(p, i, (16.0 + 2.0 * ef) * s, tx + (8.0 + ef) * s, y + h / 2.0, e.texto());
                    tx += 26.0 * s;
                }
                gfx::texto(p, Fonte::Normal, fs, tx, y + h / 2.0, e.texto(), crate::i18n::tr(txt));
                // A seta anda 2 px para a direita, apontando o submenu.
                ic(p, "caret-right", 12.0 * s, x + w - (14.0 - 2.0 * ef) * s, y + h / 2.0, e.texto2());
            }
            h
        }
        Item::Slider { id, valor, icone, titulo, botao } => {
            let mut yy = y;
            if let Some(t) = titulo {
                if let Some(p) = ctx.pix.as_deref_mut() {
                    gfx::texto(p, Fonte::Seminegrito, fs, x + 2.0 * s, yy + 10.0 * s, e.texto(), crate::i18n::tr(t));
                }
                yy += 24.0 * s;
            }
            let ht = 24.0 * s;
            let bw = if botao.is_some() { ht + 8.0 * s } else { 0.0 };
            let trilho = ret(x, yy, w - bw, ht).unwrap();
            hit(ctx, trilho, Alvo::Slider(id.clone(), trilho));
            if let Some((g, cmd, on)) = botao {
                let rb = ret(trilho.right() + 8.0 * s, yy, ht, ht).unwrap();
                let sobre = hit(ctx, rb, Alvo::Cmd(cmd.clone()));
                if let Some(p) = ctx.pix.as_deref_mut() {
                    gfx::encher(p, rb, ht / 2.0, if *on { e.destaque(0.95) } else { e.controle() });
                    if sobre {
                        gfx::gota(p, rb, ht / 2.0, e, 0.6);
                    }
                    ic(p, g, 15.0 * s, rb.left() + ht / 2.0, rb.top() + ht / 2.0, if *on { branco(1.0) } else { e.texto() });
                }
            }
            if let Some(p) = ctx.pix.as_deref_mut() {
                let rr = ht / 2.0;
                gfx::encher(p, trilho, rr, e.controle());
                let v = valor.clamp(0.0, 1.0);
                let cheio = ret(trilho.left(), trilho.top(), (trilho.width() * v).max(ht), ht).unwrap();
                gfx::encher(p, cheio, rr, branco(if e.escuro { 0.9 } else { 1.0 }));
                let cx = cheio.right() - rr;
                gfx::circulo(p, cx, trilho.top() + rr, rr - 1.0 * s, branco(1.0));
                gfx::contorno(p, ret(cx - rr + 1.0 * s, trilho.top() + 1.0 * s, ht - 2.0 * s, ht - 2.0 * s).unwrap(), rr - 1.0 * s, 1.0, preto(0.12));
                let tcor = gfx::rgba(60, 60, 67, 0.7);
                match icone {
                    Some(i) => ic_cheio(p, i, 14.0 * s, trilho.left() + rr, trilho.top() + rr, tcor),
                    None => {
                        gfx::texto(p, Fonte::Normal, 11.0 * s, trilho.left() + 10.0 * s, trilho.top() + rr, tcor, &format!("{}", (v * 100.0).round()));
                    }
                }
            }
            yy - y + ht
        }
        Item::Opcao { txt, sub, cmd, icone, on } => {
            let h = 32.0 * s;
            let r = ret(x, y, w, h).unwrap();
            let luz = hit_luz(ctx, r, Alvo::Cmd(cmd.clone()));
            if let Some(p) = ctx.pix.as_deref_mut() {
                gfx::gota(p, r, 8.0 * s, e, 0.8 * luz);
                let d = 24.0 * s;
                let cx = x + 4.0 * s + d / 2.0;
                let cy = y + h / 2.0;
                gfx::circulo(p, cx, cy, d / 2.0, if *on { e.destaque(1.0) } else { e.controle() });
                if *on {
                    ic_cheio(p, icone, 13.0 * s, cx, cy, branco(1.0));
                } else {
                    ic(p, icone, 13.0 * s, cx, cy, e.texto());
                }
                let tx = x + 4.0 * s + d + 8.0 * s;
                let mw = x + w - tx - 6.0 * s;
                match sub {
                    Some(sb) => {
                        gfx::texto(p, Fonte::Seminegrito, 12.0 * s, tx, cy - 6.0 * s, e.texto(), &gfx::cortar(Fonte::Seminegrito, 12.0 * s, crate::i18n::tr(txt), mw));
                        gfx::texto(p, Fonte::Normal, 10.5 * s, tx, cy + 7.0 * s, e.texto2(), &gfx::cortar(Fonte::Normal, 11.0 * s, crate::i18n::tr(sb), mw));
                    }
                    None => {
                        gfx::texto(p, Fonte::Normal, fs, tx, cy, e.texto(), &gfx::cortar(Fonte::Normal, fs, crate::i18n::tr(txt), mw));
                    }
                }
            }
            h
        }
        Item::Ladrilho { txt, cmd, icone, on } => {
            let h = (56.0 * s).max(alt_min);
            let r = ret(x, y, w, h).unwrap();
            let luz = hit_luz(ctx, r, Alvo::Cmd(cmd.clone()));
            if let Some(p) = ctx.pix.as_deref_mut() {
                gfx::encher(p, r, 16.0 * s, if *on { e.destaque(0.9) } else { e.controle() });
                gfx::gota(p, r, 16.0 * s, e, 0.7 * luz);
                let cor = if *on { branco(1.0) } else { e.texto() };
                let cy = y + h / 2.0;
                if *on {
                    ic_cheio(p, icone, 18.0 * s, x + w / 2.0, cy - 8.0 * s, cor);
                } else {
                    ic(p, icone, 18.0 * s, x + w / 2.0, cy - 8.0 * s, cor);
                }
                gfx::texto_centrado(p, Fonte::Seminegrito, 10.5 * s, x + w / 2.0, cy + 13.0 * s, cor, &gfx::cortar(Fonte::Seminegrito, 10.5 * s, crate::i18n::tr(txt), w - 8.0 * s));
            }
            h
        }
        Item::Bloco(filhos) => {
            let pad = PAD_CARTAO * s;
            let gap = 8.0 * s;
            let mut h = pad;
            for (i, f) in filhos.iter().enumerate() {
                if i > 0 && matches!(f, Item::Linha(_)) {
                    h += gap;
                }
                h += medir(ctx, f, w - 2.0 * pad);
            }
            h += pad;
            let h = h.max(alt_min);
            if let Some(p) = ctx.pix.as_deref_mut() {
                let r = ret(x, y, w, h).unwrap();
                gfx::encher(p, r, 16.0 * s, if e.escuro { branco(0.07) } else { branco(0.32) });
                gfx::contorno(p, r, 16.0 * s, 1.0, if e.escuro { branco(0.10) } else { branco(0.6) });
            }
            let mut yy = y + pad;
            for (i, f) in filhos.iter().enumerate() {
                if i > 0 && matches!(f, Item::Linha(_)) {
                    yy += gap;
                }
                yy += passar(ctx, f, x + pad, yy, w - 2.0 * pad);
            }
            h
        }
        Item::Linha(filhos) => {
            let n = filhos.len().max(1) as f32;
            let gap = GAP * s;
            let cw = ((w - gap * (n - 1.0)) / n).floor();
            // Todos com a altura do maior: cartoes lado a lado nunca ficam desalinhados.
            let hmax = filhos.iter().map(|f| medir(ctx, f, cw)).fold(alt_min, f32::max);
            for (i, f) in filhos.iter().enumerate() {
                passar_com(ctx, f, x + i as f32 * (cw + gap), y, cw, hmax);
            }
            hmax
        }
        Item::Midia { titulo, artista, tocando } => {
            let h = 40.0 * s;
            let bt = 24.0 * s;
            let bx = x + w - 3.0 * bt;
            let cy = y + h / 2.0;
            let botoes = [("skip-back", Cmd::Midia(2)), (if *tocando { "pause" } else { "play" }, Cmd::Midia(0)), ("skip-forward", Cmd::Midia(1))];
            let mut sobre = [false; 3];
            for (i, (_, c)) in botoes.iter().enumerate() {
                let r = ret(bx + i as f32 * bt, cy - bt / 2.0, bt, bt).unwrap();
                sobre[i] = hit(ctx, r, Alvo::Cmd(c.clone()));
            }
            if let Some(p) = ctx.pix.as_deref_mut() {
                let capa = ret(x, y, 40.0 * s, 40.0 * s).unwrap();
                gfx::encher(p, capa, 8.0 * s, e.controle());
                ic_cheio(p, "music-notes", 16.0 * s, capa.left() + 20.0 * s, capa.top() + 20.0 * s, e.texto2());
                let tx = capa.right() + 8.0 * s;
                let mw = bx - tx - 4.0 * s;
                gfx::texto(p, Fonte::Seminegrito, fs, tx, cy - 8.0 * s, e.texto(), &gfx::cortar(Fonte::Seminegrito, fs, titulo, mw));
                gfx::texto(p, Fonte::Normal, 11.5 * s, tx, cy + 9.0 * s, e.texto2(), &gfx::cortar(Fonte::Normal, 11.5 * s, artista, mw));
                for (i, (g, _)) in botoes.iter().enumerate() {
                    let r = ret(bx + i as f32 * bt, cy - bt / 2.0, bt, bt).unwrap();
                    if sobre[i] {
                        gfx::gota(p, r, bt / 2.0, e, 1.0);
                    }
                    ic_cheio(p, g, 16.0 * s, r.left() + bt / 2.0, cy, e.texto());
                }
            }
            h
        }
        Item::Destaque { grande, pequeno } => {
            let h = 48.0 * s;
            if let Some(p) = ctx.pix.as_deref_mut() {
                gfx::texto(p, Fonte::Seminegrito, 18.0 * s, x + 8.0 * s, y + 16.0 * s, e.texto(), grande);
                gfx::texto(p, Fonte::Normal, 12.0 * s, x + 8.0 * s, y + 36.0 * s, e.texto2(), pequeno);
            }
            h
        }
        Item::Calendario { ano, mes, hoje } => calendario(ctx, *ano, *mes, *hoje, x, y, w),
    }
}

fn dias_no_mes(ano: i32, mes: u32) -> u32 {
    match mes {
        2 if (ano % 4 == 0 && ano % 100 != 0) || ano % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Dia da semana (0 = domingo), algoritmo de Sakamoto.
pub fn dia_semana(ano: i32, mes: u32, dia: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let a = if mes < 3 { ano - 1 } else { ano };
    ((a + a / 4 - a / 100 + a / 400 + T[(mes - 1) as usize] + dia as i32).rem_euclid(7)) as u32
}

pub const MESES: [&str; 12] = ["Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro"];

fn calendario(ctx: &mut Ctx, ano: i32, mes: u32, hoje: (i32, u32, u32), x: f32, y: f32, w: f32) -> f32 {
    let s = ctx.s;
    let e = ctx.e;
    let cab = 32.0 * s;
    let cel = (w / 7.0).floor();
    let lin = 32.0 * s;
    let primeiro = dia_semana(ano, mes, 1);
    let n = dias_no_mes(ano, mes);
    let semanas = (primeiro + n).div_ceil(7);
    let h = cab + 24.0 * s + semanas as f32 * lin;

    // Setas de mes anterior/proximo.
    let bt = 32.0 * s;
    let ant = ret(x + w - 2.0 * bt - 8.0 * s, y + (cab - bt) / 2.0, bt, bt).unwrap();
    let prox = ret(x + w - bt, y + (cab - bt) / 2.0, bt, bt).unwrap();
    let s_ant = hit(ctx, ant, Alvo::Cmd(Cmd::Calendario(-1)));
    let s_prox = hit(ctx, prox, Alvo::Cmd(Cmd::Calendario(1)));
    let r_mes = ret(x, y, w - 2.0 * bt - 8.0 * s, cab).unwrap();
    let s_hoje = hit(ctx, r_mes, Alvo::Cmd(Cmd::Calendario(0)));
    let Some(p) = ctx.pix.as_deref_mut() else { return h };
    if s_hoje {
        gfx::gota(p, r_mes, 8.0 * s, e, 0.5);
    }
    gfx::texto(p, Fonte::Seminegrito, 15.0 * s, x + 8.0 * s, y + cab / 2.0, e.texto(), &format!("{} {}", crate::i18n::tr(MESES[(mes - 1) as usize]), ano));
    for (r, sob, nome) in [(ant, s_ant, "caret-left"), (prox, s_prox, "caret-right")] {
        if sob {
            gfx::gota(p, r, bt / 2.0, e, 1.0);
        }
        ic(p, nome, 15.0 * s, r.left() + bt / 2.0, r.top() + bt / 2.0, e.texto());
    }
    let yd = y + cab + 8.0 * s;
    for (i, d) in crate::i18n::iniciais_semana().iter().enumerate() {
        gfx::texto_centrado(p, Fonte::Seminegrito, 11.0 * s, x + cel * (i as f32 + 0.5), yd, e.texto2(), d);
    }
    let y0 = y + cab + 24.0 * s;
    for dia in 1..=n {
        let pos = primeiro + dia - 1;
        let (col, li) = (pos % 7, pos / 7);
        let cx = x + cel * (col as f32 + 0.5);
        let cy = y0 + lin * (li as f32 + 0.5);
        let e_hoje = (ano, mes, dia) == hoje;
        let fim_semana = col == 0 || col == 6;
        if e_hoje {
            gfx::circulo(p, cx, cy, 12.0 * s, e.destaque(1.0));
        }
        let cor = if e_hoje { branco(1.0) } else if fim_semana { e.texto2() } else { e.texto() };
        gfx::texto_centrado(p, if e_hoje { Fonte::Seminegrito } else { Fonte::Normal }, 13.0 * s, cx, cy, cor, &dia.to_string());
    }
    h
}
