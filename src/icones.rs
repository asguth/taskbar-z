//! Icones prontos da Phosphor (MIT, assets/icones), renderizados com resvg no tamanho exato e
//! na cor pedida. Cache por (nome, peso, tamanho, cor): desenhar e so copiar pixels.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use tiny_skia::{IntSize, Pixmap, PixmapPaint, Transform};

include!(concat!(env!("OUT_DIR"), "/icones.rs"));

pub fn svg(nome: &str, cheio: bool) -> Option<&'static str> {
    ICONES.binary_search_by(|(n, _, _)| (*n).cmp(nome)).ok().map(|i| if cheio { ICONES[i].2 } else { ICONES[i].1 })
}

type Chave = (&'static str, bool, u32, [u8; 3]);

thread_local! {
    static CACHE: RefCell<HashMap<Chave, Option<Rc<Pixmap>>>> = RefCell::new(HashMap::new());
}

/// Renderiza o icone em `lado` x `lado` pixels, na cor `rgb` (opaco).
pub fn render(nome: &'static str, cheio: bool, lado: u32, rgb: [u8; 3]) -> Option<Rc<Pixmap>> {
    let lado = lado.clamp(4, 512);
    let chave = (nome, cheio, lado, rgb);
    if let Some(v) = CACHE.with(|c| c.borrow().get(&chave).cloned()) {
        return v;
    }
    let img = rasterizar(nome, cheio, lado, rgb).map(Rc::new);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 2000 {
            c.clear();
        }
        c.insert(chave, img.clone());
    });
    img
}

fn rasterizar(nome: &str, cheio: bool, lado: u32, rgb: [u8; 3]) -> Option<Pixmap> {
    let texto = svg(nome, cheio)?.replace("currentColor", &format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]));
    let arvore = resvg::usvg::Tree::from_str(&texto, &resvg::usvg::Options::default()).ok()?;
    let mut p = resvg::tiny_skia::Pixmap::new(lado, lado)?;
    let t = arvore.size();
    let k = lado as f32 / t.width().max(t.height());
    resvg::render(&arvore, resvg::tiny_skia::Transform::from_scale(k, k), &mut p.as_mut());
    Pixmap::from_vec(p.take(), IntSize::from_wh(lado, lado)?)
}

/// RGBA nao pre-multiplicado (para texturas do egui).
pub fn rgba(nome: &'static str, cheio: bool, lado: u32, rgb: [u8; 3]) -> Option<Vec<u8>> {
    let p = render(nome, cheio, lado, rgb)?;
    Some(
        p.pixels()
            .iter()
            .flat_map(|px| {
                let c = px.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect(),
    )
}

/// Desenha o icone centrado em (cx, cy), alinhado ao pixel (nitido), com a cor e opacidade dadas.
pub fn desenhar(pix: &mut Pixmap, nome: &'static str, cheio: bool, lado: f32, cx: f32, cy: f32, cor: tiny_skia::Color) {
    let rgb = [(cor.red() * 255.0) as u8, (cor.green() * 255.0) as u8, (cor.blue() * 255.0) as u8];
    let l = lado.round() as u32;
    if let Some(img) = render(nome, cheio, l, rgb) {
        let x = (cx - l as f32 / 2.0).round() as i32;
        let y = (cy - l as f32 / 2.0).round() as i32;
        let paint = PixmapPaint { opacity: cor.alpha(), ..PixmapPaint::default() };
        pix.draw_pixmap(x, y, (*img).as_ref(), &paint, Transform::identity(), None);
    }
}
