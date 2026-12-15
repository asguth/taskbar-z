//! Desenho em software (tiny-skia + fontdue): texto, glifos do Segoe Fluent Icons e o
//! material "Liquid Glass" — vidro bem transparente, lente clara no topo, aro especular
//! duplo (canto superior esquerdo e inferior direito) e sombra macia.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use fontdue::{Font, FontSettings, Metrics};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, Pixmap, PixmapPaint, Point, Rect, SpreadMode, Stroke,
    Transform,
};

use crate::logo::arredondado;

// ---------------------------------------------------------------- fontes

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fonte {
    Normal,
    Seminegrito,
    Icone,
}

struct Fontes {
    normal: Font,
    semi: Font,
    icone: Option<Font>,
}

fn carregar(nomes: &[&str]) -> Option<Font> {
    let pasta = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    nomes.iter().find_map(|n| {
        let bytes = std::fs::read(format!("{pasta}{n}")).ok()?;
        Font::from_bytes(bytes, FontSettings { scale: 40.0, ..FontSettings::default() }).ok()
    })
}

fn fontes() -> &'static Fontes {
    static F: OnceLock<Fontes> = OnceLock::new();
    F.get_or_init(|| {
        let normal = carregar(&["segoeui.ttf", "arial.ttf"]).expect("nenhuma fonte do sistema encontrada");
        let semi = carregar(&["seguisb.ttf", "segoeuib.ttf"]).unwrap_or_else(|| normal.clone());
        let icone = carregar(&["SegoeIcons.ttf", "segmdl2.ttf"]);
        Fontes { normal, semi, icone }
    })
}

fn fonte(f: Fonte) -> &'static Font {
    let fs = fontes();
    match f {
        Fonte::Normal => &fs.normal,
        Fonte::Seminegrito => &fs.semi,
        Fonte::Icone => fs.icone.as_ref().unwrap_or(&fs.normal),
    }
}

type Glifo = (Metrics, Vec<u8>);

thread_local! {
    static CACHE: RefCell<HashMap<(Fonte, char, u32), std::rc::Rc<Glifo>>> = RefCell::new(HashMap::new());
}

/// Fontes de reserva para o que o Segoe UI nao desenha, carregadas so quando aparecer o
/// primeiro caractere que precise delas (as CJK tem 10-20 MB).
const RESERVAS: [&[&str]; 6] = [&["YuGothM.ttc", "meiryo.ttc"], &["msyh.ttc"], &["msjh.ttc"], &["malgun.ttf"], &["LeelawUI.ttf"], &["seguisym.ttf"]];

fn reserva(n: usize) -> Option<&'static Font> {
    static R: [OnceLock<Option<Font>>; 6] = [const { OnceLock::new() }; 6];
    R[n].get_or_init(|| carregar(RESERVAS[n])).as_ref()
}

/// A fonte que desenha `c`: a pedida, se tiver o glifo; senao a reserva da escrita dele.
fn fonte_para(f: Fonte, c: char) -> &'static Font {
    let base = fonte(f);
    if c.is_ascii() || f == Fonte::Icone || base.lookup_glyph_index(c) != 0 {
        return base;
    }
    let u = c as u32;
    let ordem: &[usize] = match u {
        0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => &[3, 1],
        0x0E00..=0x0E7F => &[4],
        0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x2FFFF => match crate::i18n::idioma_atual() {
            crate::i18n::Idioma::Japones => &[0, 1, 2],
            crate::i18n::Idioma::ChinesTradicional => &[2, 1, 0],
            crate::i18n::Idioma::Coreano => &[3, 1, 0],
            _ => &[1, 2, 0],
        },
        _ => &[5, 1, 3, 4],
    };
    ordem.iter().filter_map(|&n| reserva(n)).find(|fo| fo.lookup_glyph_index(c) != 0).unwrap_or(base)
}

fn glifo(f: Fonte, c: char, px: f32) -> std::rc::Rc<Glifo> {
    let chave = (f, c, (px * 4.0) as u32);
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 4000 {
            cache.clear();
        }
        cache.entry(chave).or_insert_with(|| std::rc::Rc::new(fonte_para(f, c).rasterize(c, px))).clone()
    })
}

pub fn medir(f: Fonte, px: f32, s: &str) -> f32 {
    let mut w = 0.0;
    let mut ant: Option<(char, *const Font)> = None;
    for c in s.chars() {
        let fo = fonte_para(f, c);
        if let Some((a, fa)) = ant
            && std::ptr::eq(fa, fo)
        {
            w += fo.horizontal_kern(a, c, px).unwrap_or(0.0);
        }
        w += fo.metrics(c, px).advance_width;
        ant = Some((c, fo));
    }
    w
}

/// Corta com reticencias ate caber em `max`.
pub fn cortar(f: Fonte, px: f32, s: &str, max: f32) -> String {
    if medir(f, px, s) <= max {
        return s.to_string();
    }
    let mut out: String = s.to_string();
    while !out.is_empty() && medir(f, px, &(out.clone() + "…")) > max {
        out.pop();
    }
    out + "…"
}

/// Desenha `s` a partir de `x`, centralizado verticalmente em `cy`. Devolve a largura.
pub fn texto(pix: &mut Pixmap, f: Fonte, px: f32, x: f32, cy: f32, cor: Color, s: &str) -> f32 {
    let fo = fonte(f);
    let lm = fo.horizontal_line_metrics(px);
    let (asc, desc) = lm.map_or((px * 0.8, -px * 0.2), |m| (m.ascent, m.descent));
    // Para icones, centraliza pela caixa do glifo; para texto, pela altura de maiusculas.
    let base = if f == Fonte::Icone { cy + px / 2.0 } else { cy + (asc + desc) / 2.0 };
    let mut pen = x;
    let mut ant: Option<(char, *const Font)> = None;
    for c in s.chars() {
        let fc = fonte_para(f, c);
        if let Some((a, fa)) = ant
            && std::ptr::eq(fa, fc)
        {
            pen += fc.horizontal_kern(a, c, px).unwrap_or(0.0);
        }
        let g = glifo(f, c, px);
        let (m, cov) = (&g.0, &g.1);
        let gx = (pen + m.xmin as f32).round() as i32;
        let gy = (base - m.height as f32 - m.ymin as f32).round() as i32;
        misturar(pix, gx, gy, m.width, m.height, cov, cor);
        pen += m.advance_width;
        ant = Some((c, fc));
    }
    pen - x
}

/// Texto que nao cabe em `max`: desenhado deslocado `desloc` px para a esquerda, recortado na
/// caixa e com as bordas esmaecidas do lado em que ainda ha texto escondido.
pub fn texto_rolando(pix: &mut Pixmap, f: Fonte, px: f32, x: f32, cy: f32, cor: Color, s: &str, max: f32, desloc: f32) {
    let total = medir(f, px, s);
    let (w, h) = (max.ceil().max(1.0) as u32, (px * 2.0).ceil() as u32);
    let Some(mut tmp) = Pixmap::new(w, h) else { return };
    texto(&mut tmp, f, px, -desloc, h as f32 / 2.0, cor, s);
    let fade = (px * 1.2).min(max / 4.0);
    let (esq, dir) = (desloc > 0.5, desloc + max < total - 0.5);
    let dados = tmp.data_mut();
    for xx in 0..w as usize {
        let xf = xx as f32 + 0.5;
        let mut a = 1.0f32;
        if esq {
            a = a.min(xf / fade);
        }
        if dir {
            a = a.min((max - xf) / fade);
        }
        if a >= 1.0 {
            continue;
        }
        let a = a.max(0.0);
        for yy in 0..h as usize {
            let i = (yy * w as usize + xx) * 4;
            for c in &mut dados[i..i + 4] {
                *c = (*c as f32 * a) as u8;
            }
        }
    }
    pix.draw_pixmap(x.round() as i32, (cy - h as f32 / 2.0).round() as i32, tmp.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
}

/// Deslocamento do letreiro: parado 1 s, rola ate o fim, parado 1,2 s, volta, e repete.
pub fn letreiro(t: f32, sobra: f32, vel: f32) -> f32 {
    if sobra <= 0.0 {
        return 0.0;
    }
    let (p1, p2) = (1.0, 1.2);
    let ida = sobra / vel;
    let volta = ida * 0.5;
    let ciclo = p1 + ida + p2 + volta;
    let t = t % ciclo;
    if t < p1 {
        0.0
    } else if t < p1 + ida {
        sobra * crate::shell::suavizar((t - p1) / ida)
    } else if t < p1 + ida + p2 {
        sobra
    } else {
        sobra * (1.0 - crate::shell::suavizar((t - p1 - ida - p2) / volta))
    }
}

/// Icone (glifo do Segoe Fluent Icons) centrado em (cx, cy).
pub fn icone(pix: &mut Pixmap, c: char, px: f32, cx: f32, cy: f32, cor: Color) {
    let g = glifo(Fonte::Icone, c, px);
    let m = &g.0;
    let gx = (cx - m.width as f32 / 2.0).round() as i32;
    let gy = (cy - m.height as f32 / 2.0).round() as i32;
    misturar(pix, gx, gy, m.width, m.height, &g.1, cor);
}

pub fn texto_centrado(pix: &mut Pixmap, f: Fonte, px: f32, cx: f32, cy: f32, cor: Color, s: &str) {
    let w = medir(f, px, s);
    texto(pix, f, px, cx - w / 2.0, cy, cor, s);
}

fn misturar(pix: &mut Pixmap, x0: i32, y0: i32, w: usize, h: usize, cov: &[u8], cor: Color) {
    let (pw, ph) = (pix.width() as i32, pix.height() as i32);
    let dados = pix.data_mut();
    let (r, g, b, a) = (cor.red(), cor.green(), cor.blue(), cor.alpha());
    for yy in 0..h as i32 {
        let y = y0 + yy;
        if y < 0 || y >= ph {
            continue;
        }
        for xx in 0..w as i32 {
            let x = x0 + xx;
            if x < 0 || x >= pw {
                continue;
            }
            let c = cov[(yy as usize) * w + xx as usize];
            if c == 0 {
                continue;
            }
            // Gama leve: o fontdue e linear e o texto fino some sobre o vidro.
            let k = (c as f32 / 255.0).powf(0.78) * a;
            let i = ((y * pw + x) * 4) as usize;
            let inv = 1.0 - k;
            dados[i] = (r * k * 255.0 + dados[i] as f32 * inv) as u8;
            dados[i + 1] = (g * k * 255.0 + dados[i + 1] as f32 * inv) as u8;
            dados[i + 2] = (b * k * 255.0 + dados[i + 2] as f32 * inv) as u8;
            dados[i + 3] = (k * 255.0 + dados[i + 3] as f32 * inv) as u8;
        }
    }
}

// ---------------------------------------------------------------- formas

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn branco(a: f32) -> Color {
    rgba(255, 255, 255, a)
}

pub fn preto(a: f32) -> Color {
    rgba(0, 0, 0, a)
}

pub fn ret(x: f32, y: f32, w: f32, h: f32) -> Option<Rect> {
    Rect::from_xywh(x, y, w.max(0.5), h.max(0.5))
}

pub fn encher(pix: &mut Pixmap, r: Rect, raio: f32, cor: Color) {
    if let Some(p) = arredondado(r, raio) {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(cor);
        pix.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

pub fn contorno(pix: &mut Pixmap, r: Rect, raio: f32, largura: f32, cor: Color) {
    if let Some(p) = arredondado(r, raio) {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(cor);
        pix.stroke_path(&p, &paint, &Stroke { width: largura, ..Stroke::default() }, Transform::identity(), None);
    }
}

pub fn circulo(pix: &mut Pixmap, cx: f32, cy: f32, raio: f32, cor: Color) {
    if let Some(r) = ret(cx - raio, cy - raio, raio * 2.0, raio * 2.0) {
        encher(pix, r, raio, cor);
    }
}

/// Circulo so de contorno (ondas da rede).
pub fn anel(pix: &mut Pixmap, cx: f32, cy: f32, raio: f32, largura: f32, cor: Color) {
    if let Some(r) = ret(cx - raio, cy - raio, raio * 2.0, raio * 2.0) {
        contorno(pix, r, raio, largura, cor);
    }
}

pub fn caminho_cor(pix: &mut Pixmap, p: &Path, cor: Color) {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color(cor);
    pix.fill_path(p, &paint, FillRule::Winding, Transform::identity(), None);
}

pub fn traco(pix: &mut Pixmap, p: &Path, largura: f32, cor: Color) {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color(cor);
    let s = Stroke { width: largura, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Stroke::default() };
    pix.stroke_path(p, &paint, &s, Transform::identity(), None);
}

/// Cola um pixmap (icone) escalado no retangulo.
pub fn imagem(pix: &mut Pixmap, img: &Pixmap, r: Rect, opacidade: f32) {
    let sx = r.width() / img.width() as f32;
    let sy = r.height() / img.height() as f32;
    let paint = PixmapPaint { opacity: opacidade, quality: tiny_skia::FilterQuality::Bicubic, ..PixmapPaint::default() };
    pix.draw_pixmap(0, 0, img.as_ref(), &paint, Transform::from_row(sx, 0.0, 0.0, sy, r.left(), r.top()), None);
}

pub fn gradiente(p0: Point, p1: Point, stops: Vec<GradientStop>) -> Option<tiny_skia::Shader<'static>> {
    LinearGradient::new(p0, p1, stops, SpreadMode::Pad, Transform::identity())
}

// ---------------------------------------------------------------- Liquid Glass

#[derive(Clone, Debug)]
pub struct Estilo {
    pub escuro: bool,
    /// 0..1, 1 = vidro limpo.
    pub transparencia: f32,
    pub borda: f32,
    pub tinta: [u8; 3],
    pub forca_tinta: f32,
    pub destaque: [u8; 3],
    pub desfoque: bool,
}

impl Estilo {
    pub fn texto(&self) -> Color {
        if self.escuro { branco(0.96) } else { rgba(18, 18, 22, 0.92) }
    }
    pub fn texto2(&self) -> Color {
        if self.escuro { branco(0.55) } else { rgba(18, 18, 22, 0.5) }
    }
    pub fn destaque(&self, a: f32) -> Color {
        rgba(self.destaque[0], self.destaque[1], self.destaque[2], a)
    }
    /// Fundo de controles (trilho de slider, botao redondo desligado).
    pub fn controle(&self) -> Color {
        if self.escuro { branco(0.14) } else { preto(0.08) }
    }
}

// ---- sombra desfocada de verdade, em cache por tamanho

thread_local! {
    static FATIAS: RefCell<HashMap<(u32, bool), std::rc::Rc<Vec<Option<std::rc::Rc<Pixmap>>>>>> = RefCell::new(HashMap::new());
}

const MARGEM_SOMBRA: i32 = 28;

/// Box blur de 3 passadas (aproxima gaussiana) sobre um canal de alfa.
fn desfocar(buf: &mut [f32], w: usize, h: usize, raio: usize) {
    if raio == 0 {
        return;
    }
    let mut tmp = vec![0.0f32; buf.len()];
    for _ in 0..3 {
        // horizontal
        for y in 0..h {
            let linha = &buf[y * w..(y + 1) * w];
            let mut soma = 0.0;
            for x in 0..=raio.min(w - 1) {
                soma += linha[x];
            }
            soma += linha[0] * raio as f32;
            for x in 0..w {
                tmp[y * w + x] = soma / (2 * raio + 1) as f32;
                let entra = linha[(x + raio + 1).min(w - 1)];
                let sai = linha[x.saturating_sub(raio)];
                soma += entra - sai;
            }
        }
        // vertical
        for x in 0..w {
            let mut soma = 0.0;
            for y in 0..=raio.min(h - 1) {
                soma += tmp[y * w + x];
            }
            soma += tmp[x] * raio as f32;
            for y in 0..h {
                buf[y * w + x] = soma / (2 * raio + 1) as f32;
                let entra = tmp[(y + raio + 1).min(h - 1) * w + x];
                let sai = tmp[y.saturating_sub(raio) * w + x];
                soma += entra - sai;
            }
        }
    }
}

/// `box-shadow: 0 6px 6px rgba(0,0,0,.2), 0 0 20px rgba(0,0,0,.1)` (mais forte no escuro).
fn gerar_sombra(w: u32, h: u32, raio: u32, escuro: bool) -> Option<Pixmap> {
    let m = MARGEM_SOMBRA as u32;
    let (tw, th) = (w + 2 * m, h + 2 * m);
    let mut forma = Pixmap::new(tw, th)?;
    encher(&mut forma, Rect::from_xywh(m as f32, m as f32, w as f32, h as f32)?, raio as f32, Color::BLACK);
    let base: Vec<f32> = forma.pixels().iter().map(|p| p.alpha() as f32 / 255.0).collect();
    let (tw, th) = (tw as usize, th as usize);
    // Sombra 1: deslocada 6 px para baixo, desfoque 6.
    let mut a = vec![0.0f32; base.len()];
    for y in 6..th {
        a[y * tw..(y + 1) * tw].copy_from_slice(&base[(y - 6) * tw..(y - 5) * tw]);
    }
    desfocar(&mut a, tw, th, 2);
    // Sombra 2: centrada, desfoque 20.
    let mut b = base.clone();
    desfocar(&mut b, tw, th, 6);
    let k = if escuro { 1.6 } else { 1.0 };
    let mut px = vec![0u8; tw * th * 4];
    for i in 0..base.len() {
        // Dentro do vidro nao ha sombra (o vidro e transparente e ela escureceria o fundo).
        let fora = 1.0 - base[i];
        let al = ((a[i] * 0.2 + b[i] * 0.1) * k * fora).min(1.0);
        px[i * 4 + 3] = (al * 255.0) as u8;
    }
    Pixmap::from_vec(px, tiny_skia::IntSize::from_wh(tw as u32, th as u32)?)
}

/// Sombra do vidro em (r). `forca` 0..1 multiplica a opacidade (animacoes de entrada).
///
/// Nove fatias: a sombra e gerada uma vez para um quadrado minimo (2 x raio) e recortada em
/// 8 pedacos (o miolo nao tem sombra). Desenhar e colar cantos e esticar os lados: a dock pode
/// mudar de largura todo quadro (lupa) sem refazer o desfoque.
pub fn sombra(pix: &mut Pixmap, r: Rect, raio: f32, e: &Estilo, forca: f32) {
    if forca <= 0.01 {
        return;
    }
    let raio_i = raio.round().max(1.0) as u32;
    let m = MARGEM_SOMBRA as u32;
    let c = m + raio_i + 1; // tamanho da fatia de canto
    let chave = (raio_i, e.escuro);
    let fatias = FATIAS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(f) = cache.get(&chave) {
            return Some(f.clone());
        }
        let lado = 2 * raio_i + 4; // 2 px de meio esticavel (com +2 o meio tinha largura zero)
        let img = gerar_sombra(lado, lado, raio_i, e.escuro)?;
        let tot = img.width();
        let meio = tot - 2 * c;
        let cortes = [(0, c), (c, meio), (tot - c, c)];
        let mut v = Vec::new();
        for (iy, &(sy, sh)) in cortes.iter().enumerate() {
            for (ix, &(sx, sw)) in cortes.iter().enumerate() {
                if ix == 1 && iy == 1 {
                    v.push(None);
                    continue;
                }
                v.push(tiny_skia::IntRect::from_xywh(sx as i32, sy as i32, sw, sh).and_then(|ir| img.clone_rect(ir)).map(std::rc::Rc::new));
            }
        }
        let f = std::rc::Rc::new(v);
        cache.insert(chave, f.clone());
        Some(f)
    });
    let Some(fatias) = fatias else { return };
    let (cf, mf) = (c as f32, m as f32);
    let (x0, y0) = ((r.left() - mf).round(), (r.top() - mf).round());
    let (x1, y1) = ((r.right() + mf).round(), (r.bottom() + mf).round());
    let (lw, lh) = (x1 - x0 - 2.0 * cf, y1 - y0 - 2.0 * cf);
    if lw < 0.0 || lh < 0.0 {
        return;
    }
    let xs = [(x0, cf), (x0 + cf, lw), (x1 - cf, cf)];
    let ys = [(y0, cf), (y0 + cf, lh), (y1 - cf, cf)];
    let paint = PixmapPaint { opacity: forca, quality: tiny_skia::FilterQuality::Nearest, ..PixmapPaint::default() };
    for (iy, &(dy, dh)) in ys.iter().enumerate() {
        for (ix, &(dx, dw)) in xs.iter().enumerate() {
            let Some(Some(f)) = fatias.get(iy * 3 + ix) else { continue };
            if dw <= 0.0 || dh <= 0.0 {
                continue;
            }
            let t = Transform::from_row(dw / f.width() as f32, 0.0, 0.0, dh / f.height() as f32, dx, dy);
            pix.draw_pixmap(0, 0, (**f).as_ref(), &paint, t, None);
        }
    }
}
/// Pinta `forma` menos `forma` deslocada (dx, dy): o crescente de luz do `box-shadow: inset`.
fn crescente(pix: &mut Pixmap, forma: &Path, mascara: &tiny_skia::Mask, dx: f32, dy: f32, cor: Color) {
    let mut pb = tiny_skia::PathBuilder::new();
    pb.push_path(forma);
    if let Some(desl) = forma.clone().transform(Transform::from_translate(dx, dy)) {
        pb.push_path(&desl);
    }
    if let Some(p) = pb.finish() {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(cor);
        pix.fill_path(&p, &paint, FillRule::EvenOdd, Transform::identity(), Some(mascara));
    }
}

/// O Liquid Glass, seguindo a receita do CSS de referencia:
/// desfoque (DWM, por tras) + tinta branca 25% + brilho `inset 2px 2px 1px` e
/// `inset -1px -1px 1px 1px` branco 50%. A sombra externa fica em [`sombra`].
pub fn vidro(pix: &mut Pixmap, r: Rect, raio: f32, e: &Estilo) {
    vidro_com(pix, r, raio, e, true);
}

/// Vidro sem o brilho de borda (barra de menus em largura total: sem bordas).
pub fn vidro_liso(pix: &mut Pixmap, r: Rect, e: &Estilo) {
    vidro_com(pix, r, 0.0, e, false);
}

fn vidro_com(pix: &mut Pixmap, r: Rect, raio: f32, e: &Estilo, brilho: bool) {
    let Some(forma) = arredondado(r, raio) else { return };
    // Tinta: transparencia 0.72 (padrao) = 25% de branco, como no CSS.
    let opaco = 1.0 - e.transparencia;
    let extra = if e.desfoque { 0.0 } else { 0.2 };
    let k = e.forca_tinta;
    let (br, bg, bb) = if e.escuro { (28.0, 28.0, 34.0) } else { (255.0, 255.0, 255.0) };
    let mix = |a: f32, t: u8| (a * (1.0 - k) + t as f32 * k) as u8;
    let a = (0.07 + opaco * 0.65 + extra).min(0.95);
    let mut corpo = Paint { anti_alias: true, ..Paint::default() };
    corpo.set_color(rgba(mix(br, e.tinta[0]), mix(bg, e.tinta[1]), mix(bb, e.tinta[2]), a));
    pix.fill_path(&forma, &corpo, FillRule::Winding, Transform::identity(), None);
    if !brilho || e.borda <= 0.01 {
        return;
    }
    let Some(mut mascara) = tiny_skia::Mask::new(pix.width(), pix.height()) else { return };
    mascara.fill_path(&forma, FillRule::Winding, true, Transform::identity());
    let f = e.borda * if e.escuro { 0.55 } else { 1.0 };
    // inset 2px 2px 1px rgba(255,255,255,.5): duas passadas meio deslocadas = o 1px de blur.
    // So a luz de cima/esquerda, suave: o contorno claro em volta (o inset de baixo/direita)
    // lia como uma borda cinza.
    crescente(pix, &forma, &mascara, 2.0, 2.0, branco(0.14 * f));
    crescente(pix, &forma, &mascara, 1.0, 1.0, branco(0.18 * f));
}

/// Hover/selecao: `background: rgba(255,255,255,.5)` + `box-shadow: inset -2px -2px 2px rgba(0,0,0,.1)`.
pub fn gota(pix: &mut Pixmap, r: Rect, raio: f32, e: &Estilo, forca: f32) {
    if forca <= 0.01 {
        return;
    }
    let Some(forma) = arredondado(r, raio) else { return };
    let mut p = Paint { anti_alias: true, ..Paint::default() };
    p.set_color(if e.escuro { branco(0.20 * forca) } else { branco(0.5 * forca) });
    pix.fill_path(&forma, &p, FillRule::Winding, Transform::identity(), None);
    if let Some(mut m) = tiny_skia::Mask::new(pix.width(), pix.height()) {
        m.fill_path(&forma, FillRule::Winding, true, Transform::identity());
        crescente(pix, &forma, &m, -2.0, -2.0, preto(0.10 * forca));
        crescente(pix, &forma, &m, 1.0, 1.0, branco(0.25 * forca));
    }
}

/// Reduz um icone com media de area (nitido, sem serrilhado) para `lado` x `lado`.
pub fn reduzir(src: &Pixmap, lado: u32) -> Option<Pixmap> {
    let (sw, sh) = (src.width() as usize, src.height() as usize);
    let d = lado as usize;
    if d == 0 || d >= sw {
        // Ampliar: bicubico do tiny-skia.
        let mut p = Pixmap::new(lado, lado)?;
        imagem(&mut p, src, Rect::from_xywh(0.0, 0.0, lado as f32, lado as f32)?, 1.0);
        return Some(p);
    }
    let s = src.data();
    let pesos = |n_src: usize, n_dst: usize| -> Vec<Vec<(usize, f32)>> {
        let k = n_src as f32 / n_dst as f32;
        (0..n_dst)
            .map(|i| {
                let (a, b) = (i as f32 * k, (i + 1) as f32 * k);
                let mut v = Vec::new();
                let mut j = a.floor() as usize;
                while (j as f32) < b && j < n_src {
                    let cob = (b.min(j as f32 + 1.0) - a.max(j as f32)) / k;
                    if cob > 0.0 {
                        v.push((j, cob));
                    }
                    j += 1;
                }
                v
            })
            .collect()
    };
    let px = pesos(sw, d);
    let py = pesos(sh, d);
    let mut meio = vec![0.0f32; d * sh * 4];
    for y in 0..sh {
        for (x, ws) in px.iter().enumerate() {
            let mut acc = [0.0f32; 4];
            for &(j, w) in ws {
                let i = (y * sw + j) * 4;
                for c in 0..4 {
                    acc[c] += s[i + c] as f32 * w;
                }
            }
            meio[(y * d + x) * 4..(y * d + x) * 4 + 4].copy_from_slice(&acc);
        }
    }
    let mut out = vec![0u8; d * d * 4];
    for (y, ws) in py.iter().enumerate() {
        for x in 0..d {
            let mut acc = [0.0f32; 4];
            for &(j, w) in ws {
                let i = (j * d + x) * 4;
                for c in 0..4 {
                    acc[c] += meio[i + c] * w;
                }
            }
            for c in 0..4 {
                out[(y * d + x) * 4 + c] = acc[c].round().clamp(0.0, 255.0) as u8;
            }
            // pre-multiplicado: cor nunca passa do alfa
            let a = out[(y * d + x) * 4 + 3];
            for c in 0..3 {
                out[(y * d + x) * 4 + c] = out[(y * d + x) * 4 + c].min(a);
            }
        }
    }
    Pixmap::from_vec(out, tiny_skia::IntSize::from_wh(lado, lado)?)
}

/// Converte RGBA pre-multiplicado (tiny-skia) para BGRA pre-multiplicado (GDI).
pub fn para_bgra(origem: &[u8], destino: &mut [u8]) {
    for (s, d) in origem.chunks_exact(4).zip(destino.chunks_exact_mut(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = s[3];
    }
}

/// O logo do Windows 11 como o do sistema: quatro quadrados com o degrade azul unico
/// (claro no canto superior esquerdo, escuro no inferior direito), do tamanho de um icone.
pub fn logo_windows(pix: &mut Pixmap, r: Rect, opacidade: f32) {
    let lado = r.width() * 0.84;
    let x0 = r.left() + (r.width() - lado) / 2.0;
    let y0 = r.top() + (r.height() - lado) / 2.0;
    let vao = (lado * 0.045).max(1.0);
    let q = (lado - vao) / 2.0;
    let mut pb = tiny_skia::PathBuilder::new();
    for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        if let Some(rr) = Rect::from_xywh(x0 + dx * (q + vao), y0 + dy * (q + vao), q, q)
            && let Some(p) = arredondado(rr, q * 0.06)
        {
            pb.push_path(&p);
        }
    }
    let Some(caminho) = pb.finish() else { return };
    if let Some(sh) = gradiente(
        Point::from_xy(x0, y0),
        Point::from_xy(x0 + lado, y0 + lado),
        vec![
            GradientStop::new(0.0, rgba(0x6C, 0xD5, 0xFF, opacidade)),
            GradientStop::new(0.5, rgba(0x1E, 0x9B, 0xF0, opacidade)),
            GradientStop::new(1.0, rgba(0x00, 0x5F, 0xC4, opacidade)),
        ],
    ) {
        let paint = Paint { anti_alias: true, shader: sh, ..Paint::default() };
        pix.fill_path(&caminho, &paint, FillRule::Winding, Transform::identity(), None);
    }
}