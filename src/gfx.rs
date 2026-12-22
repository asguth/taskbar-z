//! Desenho em software (tiny-skia + fontdue): texto, formas e o material Liquid Glass
//! (corpo translucido com borda de lente, sombra e o destaque dos itens).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use fontdue::{Font, FontSettings, Metrics};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Pixmap, PixmapPaint, Point, Rect, SpreadMode, Stroke, Transform,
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
    pix.draw_pixmap(x.round() as i32, (cy - h as f32 / 2.0).round() as i32, tmp.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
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

/// Cola um pixmap (icone) escalado no retangulo.
pub fn imagem(pix: &mut Pixmap, img: &Pixmap, r: Rect, opacidade: f32) {
    let sx = r.width() / img.width() as f32;
    let sy = r.height() / img.height() as f32;
    let paint = PixmapPaint { opacity: opacidade, quality: tiny_skia::FilterQuality::Bicubic, ..PixmapPaint::default() };
    pix.draw_pixmap(0, 0, img.as_ref(), &paint, Transform::from_row(sx, 0.0, 0.0, sy, r.left(), r.top()), None);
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
    /// 0..1 (ver config::Aparencia::forca_desfoque).
    pub forca_desfoque: f32,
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

// ---- fatias: sombra e vidro gerados uma vez por raio e esticados so no meio

/// Raio, profundidade da lente, cor do corpo (RGBA), brilho da borda e tema.
type ChaveVidro = (i32, i32, [u8; 4], u8, bool);

thread_local! {
    static SOMBRAS: RefCell<HashMap<(i32, bool), Pixmap>> = RefCell::new(HashMap::new());
    static VIDROS: RefCell<HashMap<ChaveVidro, Pixmap>> = RefCell::new(HashMap::new());
}

const MARGEM_SOMBRA: i32 = 28;

/// Retangulo no pixel inteiro (x, y, w, h): vidro, sombra e desfoque usam a mesma conta e
/// por isso coincidem ate com a lupa andando.
pub fn no_pixel(r: Rect) -> (i32, i32, i32, i32) {
    let (x, y) = (r.left().round() as i32, r.top().round() as i32);
    (x, y, r.right().round() as i32 - x, r.bottom().round() as i32 - y)
}

/// Cola `img` (cantos de `canto` px e um meio de 2 px) em w x h, repetindo o meio.
fn colar_fatias(pix: &mut Pixmap, img: &Pixmap, canto: i32, (x0, y0, w, h): (i32, i32, i32, i32), forca: f32) {
    if w < 2 * canto || h < 2 * canto {
        return;
    }
    let lado = img.width() as i32;
    let fonte = |i: i32, n: i32| if i < canto { i } else if i >= n - canto { lado - (n - i) } else { canto };
    let (pw, ph) = (pix.width() as i32, pix.height() as i32);
    let (xi, xf) = (0.max(-x0), w.min(pw - x0));
    if xi >= xf {
        return;
    }
    let k = (forca.clamp(0.0, 1.0) * 256.0) as u32;
    let origem = img.pixels();
    let destino = pix.data_mut();
    let compor = |d: &mut [u8], s: tiny_skia::PremultipliedColorU8| {
        if s.alpha() == 0 {
            return;
        }
        let s = [s.red(), s.green(), s.blue(), s.alpha()].map(|c| (c as u32 * k) >> 8);
        let inv = 255 - s[3];
        for px in d.chunks_exact_mut(4) {
            for c in 0..4 {
                // x / 255 exato para x ate 65025.
                px[c] = (s[c] + ((px[c] as u32 * inv * 257 + 257) >> 16)) as u8;
            }
        }
    };
    for y in 0.max(-y0)..h.min(ph - y0) {
        let ly = fonte(y, h) * lado;
        let ld = (y0 + y) * pw + x0;
        let trecho = |a: i32, b: i32| ((ld + a) * 4) as usize..((ld + b) * 4) as usize;
        let cor = |x: i32| origem[(ly + fonte(x, w)) as usize];
        // Cantos pixel a pixel; o meio da linha e uma cor so.
        let (m0, m1) = (canto.clamp(xi, xf), (w - canto).clamp(xi, xf));
        for x in (xi..m0).chain(m1..xf) {
            compor(&mut destino[trecho(x, x + 1)], cor(x));
        }
        if m0 < m1 {
            compor(&mut destino[trecho(m0, m1)], cor(m0));
        }
    }
}

/// Box blur de 3 passadas (aproxima gaussiana) sobre um canal de alfa.
fn desfocar(buf: &mut [f32], w: usize, h: usize, raio: usize) {
    let mut tmp = vec![0.0f32; buf.len()];
    for _ in 0..3 {
        for y in 0..h {
            let linha = &buf[y * w..(y + 1) * w];
            let mut soma = linha[0] * raio as f32 + linha[..=raio.min(w - 1)].iter().sum::<f32>();
            for x in 0..w {
                tmp[y * w + x] = soma / (2 * raio + 1) as f32;
                soma += linha[(x + raio + 1).min(w - 1)] - linha[x.saturating_sub(raio)];
            }
        }
        for x in 0..w {
            let mut soma = tmp[x] * raio as f32 + (0..=raio.min(h - 1)).map(|y| tmp[y * w + x]).sum::<f32>();
            for y in 0..h {
                buf[y * w + x] = soma / (2 * raio + 1) as f32;
                soma += tmp[(y + raio + 1).min(h - 1) * w + x] - tmp[y.saturating_sub(raio) * w + x];
            }
        }
    }
}

/// Duas sombras somadas: uma curta 6 px para baixo e uma larga em volta (mais fortes no escuro).
fn gerar_sombra(raio: i32, escuro: bool) -> Option<Pixmap> {
    let lado = (2 * (raio + MARGEM_SOMBRA) + 2) as usize;
    let mut forma = Pixmap::new(lado as u32, lado as u32)?;
    let (m, vidro) = (MARGEM_SOMBRA as f32, (2 * raio + 2) as f32);
    encher(&mut forma, Rect::from_xywh(m, m, vidro, vidro)?, raio as f32, Color::BLACK);
    let base: Vec<f32> = forma.pixels().iter().map(|p| p.alpha() as f32 / 255.0).collect();
    let mut curta = vec![0.0f32; base.len()];
    curta[6 * lado..].copy_from_slice(&base[..base.len() - 6 * lado]);
    desfocar(&mut curta, lado, lado, 2);
    let mut larga = base.clone();
    desfocar(&mut larga, lado, lado, 6);
    let k = if escuro { 1.6 } else { 1.0 };
    let mut px = vec![0u8; base.len() * 4];
    for (i, dentro) in base.iter().enumerate() {
        // Dentro do vidro nao ha sombra: ele e transparente e ela escureceria o fundo.
        px[i * 4 + 3] = ((curta[i] * 0.2 + larga[i] * 0.1) * k * (1.0 - dentro) * 255.0) as u8;
    }
    Pixmap::from_vec(px, tiny_skia::IntSize::from_wh(lado as u32, lado as u32)?)
}

/// Sombra do vidro em `r`. `forca` 0..1 multiplica a opacidade (animacoes de entrada).
pub fn sombra(pix: &mut Pixmap, r: Rect, raio: f32, e: &Estilo, forca: f32) {
    let (x, y, w, h) = no_pixel(r);
    let raio = (raio.round() as i32).min(w / 2).min(h / 2);
    let m = MARGEM_SOMBRA;
    SOMBRAS.with_borrow_mut(|cache| {
        if cache.len() > 64 {
            cache.clear();
        }
        if let std::collections::hash_map::Entry::Vacant(v) = cache.entry((raio, e.escuro))
            && let Some(img) = gerar_sombra(raio, e.escuro)
        {
            v.insert(img);
        }
        if let Some(img) = cache.get(&(raio, e.escuro)) {
            colar_fatias(pix, img, raio + m, (x - m, y - m, w + 2 * m, h + 2 * m), forca);
        }
    });
}

/// A lente do Liquid Glass, pixel a pixel pela distancia ate a borda. O perfil e o de um domo:
/// na beirada o vidro e inclinado (corpo mais ralo, luz concentrada) e no meio e plano.
///
/// - borda: fio de luz virado para cima (luz a 0 grau) que volta mais fraco embaixo, com os
///   canais R e B levemente separados (dispersao);
/// - logo para dentro, um anel escuro e um brilho largo que some ate a parte plana.
///
/// O desktop atras nao e refratado: o Windows so entrega ao app o fundo ja desfocado.
fn gerar_vidro((raio, prof, corpo, borda, escuro): ChaveVidro) -> Option<Pixmap> {
    let lado = 2 * prof + 2;
    let meio = lado as f32 / 2.0;
    let (r, p) = (raio as f32, prof as f32);
    let [cr, cg, cb, ca] = corpo.map(|c| c as f32 / 255.0);
    let borda = borda as f32 / 255.0;
    let (fio, halo, anel) = if escuro { (0.40, 0.10, 0.16) } else { (0.90, 0.35, 0.05) };
    let sino = |x: f32, largura: f32| (-(x / largura).powi(2)).exp();
    let mut px = Vec::with_capacity((lado * lado * 4) as usize);
    for y in 0..lado {
        for x in 0..lado {
            let (dx, dy) = (x as f32 + 0.5 - meio, y as f32 + 0.5 - meio);
            let (qx, qy) = (dx.abs() - meio + r, dy.abs() - meio + r);
            // Distancia para dentro da borda e quanto a borda aponta para cima (1) ou para baixo (-1).
            let (d, cima) = if qx > 0.0 && qy > 0.0 {
                let c = qx.hypot(qy);
                (r - c, -dy.signum() * qy / c)
            } else {
                (r - qx.max(qy), if qy > qx { -dy.signum() } else { 0.0 })
            };
            let t = (d / p).clamp(0.0, 1.0);
            let plano = t * t * (3.0 - 2.0 * t);
            let luz = 0.30 + 0.70 * cima.max(0.0).powf(1.5) + 0.30 * (-cima).max(0.0).powf(1.5);
            let escurece = anel * borda * sino(d - 3.0, 1.6);
            let a = ca * (0.80 + 0.20 * plano);
            let brilho = |desvio: f32| (borda * luz * (fio * sino(d - 0.7 + desvio, 0.75) + halo * (1.0 - t).powi(3))).min(1.0);
            let hs = [brilho(-0.15), brilho(0.0), brilho(0.15)];
            let hm = hs[0].max(hs[1]).max(hs[2]);
            let cobre = (d + 0.5).clamp(0.0, 1.0) * 255.0;
            for (c, h) in [cr, cg, cb].into_iter().zip(hs) {
                px.push(((c * a * (1.0 - escurece) * (1.0 - h) + h) * cobre) as u8);
            }
            let a = a + escurece * (1.0 - a);
            px.push(((a + hm * (1.0 - a)) * cobre).ceil() as u8);
        }
    }
    Pixmap::from_vec(px, tiny_skia::IntSize::from_wh(lado as u32, lado as u32)?)
}

fn lente(pix: &mut Pixmap, r: Rect, raio: f32, corpo: Color, borda: f32, escuro: bool, forca: f32) {
    let area = no_pixel(r);
    let max = area.2.min(area.3) / 2;
    if max < 1 || forca <= 0.01 {
        return;
    }
    let raio = (raio.round() as i32).min(max);
    let c = corpo.to_color_u8();
    let chave = (raio, raio.max(8).min(max), [c.red(), c.green(), c.blue(), c.alpha()], (borda.clamp(0.0, 1.0) * 255.0) as u8, escuro);
    VIDROS.with_borrow_mut(|cache| {
        // Arrastar os sliders de Aparencia gera uma chave por passo.
        if cache.len() > 64 {
            cache.clear();
        }
        if let std::collections::hash_map::Entry::Vacant(v) = cache.entry(chave)
            && let Some(img) = gerar_vidro(chave)
        {
            v.insert(img);
        }
        if let Some(img) = cache.get(&chave) {
            colar_fatias(pix, img, chave.1, area, forca);
        }
    });
}

/// Cor do corpo do vidro: transparencia 0,72 (padrao) da ~63% de opacidade, que ainda deixa o
/// texto legivel sobre papel de parede branco. Com menos desfoque o corpo fica mais cheio.
fn corpo(e: &Estilo) -> Color {
    let base = if e.escuro { [16.0, 16.0, 20.0] } else { [246.0, 246.0, 249.0] };
    let cor = |i: usize| (base[i] * (1.0 - e.forca_tinta) + e.tinta[i] as f32 * e.forca_tinta) as u8;
    let a = 0.38 + (1.0 - e.transparencia) * 0.9 + 0.18 * (1.0 - e.forca_desfoque);
    rgba(cor(0), cor(1), cor(2), a.min(0.96))
}

/// Painel de Liquid Glass (dock, barra flutuante, menus, miniaturas). O desfoque vem do DWM,
/// por tras; a sombra externa fica em [`sombra`].
pub fn vidro(pix: &mut Pixmap, r: Rect, raio: f32, e: &Estilo) {
    lente(pix, r, raio, corpo(e), e.borda, e.escuro, 1.0);
}

/// So o corpo, sem borda nem luz: a barra de menus em largura total.
pub fn vidro_liso(pix: &mut Pixmap, r: Rect, e: &Estilo) {
    encher(pix, r, 0.0, corpo(e));
}

/// Destaque de item (hover e selecao): uma gota do mesmo vidro, clara.
pub fn gota(pix: &mut Pixmap, r: Rect, raio: f32, e: &Estilo, forca: f32) {
    lente(pix, r, raio, branco(if e.escuro { 0.14 } else { 0.5 }), 0.5, e.escuro, forca);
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
        let v = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        let bgra = (v & 0xFF00_FF00) | ((v & 0xFF) << 16) | ((v >> 16) & 0xFF);
        d.copy_from_slice(&bgra.to_le_bytes());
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
    if let Some(sh) = LinearGradient::new(
        Point::from_xy(x0, y0),
        Point::from_xy(x0 + lado, y0 + lado),
        vec![
            GradientStop::new(0.0, rgba(0x6C, 0xD5, 0xFF, opacidade)),
            GradientStop::new(0.5, rgba(0x1E, 0x9B, 0xF0, opacidade)),
            GradientStop::new(1.0, rgba(0x00, 0x5F, 0xC4, opacidade)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        let paint = Paint { anti_alias: true, shader: sh, ..Paint::default() };
        pix.fill_path(&caminho, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn estilo(escuro: bool) -> Estilo {
        Estilo { escuro, transparencia: 0.72, borda: 0.85, tinta: [255; 3], forca_tinta: 0.0, destaque: [0; 3], forca_desfoque: 1.0 }
    }

    #[test]
    fn vidro_pre_multiplicado_e_com_borda_de_lente() {
        for escuro in [true, false] {
            // 33 px de altura com raio de capsula: o caso em que as fatias quase nao cabem.
            for (w, h, raio) in [(200.0, 72.0, 24.0), (120.0, 33.0, 16.5), (40.0, 40.0, 0.0)] {
                let mut p = Pixmap::new(260, 140).unwrap();
                let r = Rect::from_xywh(30.0, 30.0, w, h).unwrap();
                sombra(&mut p, r, raio, &estilo(escuro), 1.0);
                vidro(&mut p, r, raio, &estilo(escuro));
                assert!(p.data().chunks_exact(4).all(|c| c[..3].iter().all(|v| *v <= c[3])), "{w}x{h} {escuro}");
                let px = |x: f32, y: f32| p.pixel(x as u32, y as u32).unwrap();
                let (cx, cy) = (30.0 + w / 2.0, 30.0 + h / 2.0);
                assert!(px(cx, 30.0 + h + 4.0).alpha() > 0, "sem sombra embaixo: {w}x{h}");
                assert!((155..170).contains(&px(cx, cy).alpha()), "corpo {w}x{h}: {}", px(cx, cy).alpha());
                if escuro {
                    let (topo, base) = (px(cx, 30.0).red(), px(cx, 30.0 + h - 1.0).red());
                    assert!(topo > base && base > px(cx, cy).red(), "luz de cima {topo} {base}");
                }
            }
        }
    }

    #[test]
    fn bgra_troca_so_r_e_b() {
        let mut d = [0u8; 8];
        para_bgra(&[1, 2, 3, 4, 250, 251, 252, 253], &mut d);
        assert_eq!(d, [3, 2, 1, 4, 252, 251, 250, 253]);
    }
}
