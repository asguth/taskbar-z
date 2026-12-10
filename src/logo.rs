//! O logo do Taskbar Z desenhado por codigo: um Z italico e chanfrado sobre um squircle em
//! degrade indigo -> violeta -> magenta, com o brilho de vidro por cima. Nada de asset binario:
//! o .ico sai de `TaskbarZ.exe --makeicon`, a barra e as configuracoes renderizam em memoria.

use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, RadialGradient, Rect,
    SpreadMode, Stroke, Transform,
};

/// Contorno do Z no espaco 0..1, antes da inclinacao. Cantos superior-esquerdo e
/// inferior-direito chanfrados: le como movimento mesmo em 16 px.
const Z: [(f32, f32); 12] = [
    (0.31, 0.22),
    (0.78, 0.22),
    (0.78, 0.345),
    (0.455, 0.655),
    (0.78, 0.655),
    (0.78, 0.71),
    (0.71, 0.78),
    (0.22, 0.78),
    (0.22, 0.655),
    (0.545, 0.345),
    (0.24, 0.345),
    (0.24, 0.29),
];

/// Inclinacao italica: x desloca proporcional a distancia do meio.
const INCLINACAO: f32 = 0.16;

/// Cores de marca (topo-esquerda -> base-direita).
pub const MARCA: [[u8; 3]; 3] = [[0x3D, 0x5A, 0xFE], [0x8B, 0x3D, 0xFF], [0xFF, 0x3D, 0xA8]];

/// Caminho do Z dentro de `r` (o Z ocupa ~56% do quadrado, como no icone).
pub fn caminho_z(r: Rect) -> Option<Path> {
    let mut p = PathBuilder::new();
    for (i, (x, y)) in Z.iter().enumerate() {
        let xi = x + (0.5 - y) * INCLINACAO;
        let (px, py) = (r.left() + xi * r.width(), r.top() + y * r.height());
        if i == 0 { p.move_to(px, py) } else { p.line_to(px, py) }
    }
    p.close();
    p.finish()
}

/// Z monocromatico (para a barra de menus), ocupando o quadrado inteiro de `r`.
pub fn desenhar_z(pix: &mut Pixmap, r: Rect, cor: Color) {
    // Expande o retangulo: no icone o Z tem margem; na barra ele deve encher o espaco.
    let e = r.width() * 0.28;
    let Some(r2) = Rect::from_xywh(r.left() - e, r.top() - e, r.width() + 2.0 * e, r.height() + 2.0 * e) else { return };
    if let Some(c) = caminho_z(r2) {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(cor);
        pix.fill_path(&c, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn cor(c: [u8; 3], a: f32) -> Color {
    Color::from_rgba(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, a).unwrap()
}

/// Desenha o icone completo dentro de `r` (usado no ico, nas configuracoes e no "Sobre").
pub fn desenhar_em(pix: &mut Pixmap, r: Rect) {
    let s = r.width();
    let raio = s * 0.235;
    let Some(fundo) = arredondado(r, raio) else { return };

    // Fundo em degrade diagonal.
    let mut tinta = Paint { anti_alias: true, ..Paint::default() };
    tinta.shader = LinearGradient::new(
        Point::from_xy(r.left(), r.top()),
        Point::from_xy(r.right(), r.bottom()),
        vec![
            GradientStop::new(0.0, cor(MARCA[0], 1.0)),
            GradientStop::new(0.55, cor(MARCA[1], 1.0)),
            GradientStop::new(1.0, cor(MARCA[2], 1.0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap();
    pix.fill_path(&fundo, &tinta, FillRule::Winding, Transform::identity(), None);

    // Luz interna (lente): brilho radial vindo do topo.
    let mut luz = Paint { anti_alias: true, ..Paint::default() };
    if let Some(g) = RadialGradient::new(
        Point::from_xy(r.left() + s * 0.3, r.top() + s * 0.05),
        0.0,
        Point::from_xy(r.left() + s * 0.3, r.top() + s * 0.05),
        s * 0.95,
        vec![
            GradientStop::new(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.42).unwrap()),
            GradientStop::new(1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.0).unwrap()),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        luz.shader = g;
        pix.fill_path(&fundo, &luz, FillRule::Winding, Transform::identity(), None);
    }

    // Sombra do Z.
    if let Some(sombra) = Rect::from_xywh(r.left() + s * 0.012, r.top() + s * 0.035, s, s).and_then(caminho_z) {
        let mut p = Paint { anti_alias: true, ..Paint::default() };
        p.set_color(Color::from_rgba(0.08, 0.0, 0.25, 0.35).unwrap());
        pix.fill_path(&sombra, &p, FillRule::Winding, Transform::identity(), None);
    }

    // O Z em branco com leve degrade (vidro leitoso na base).
    if let Some(z) = caminho_z(r) {
        let mut branco = Paint { anti_alias: true, ..Paint::default() };
        branco.shader = LinearGradient::new(
            Point::from_xy(0.0, r.top() + s * 0.2),
            Point::from_xy(0.0, r.top() + s * 0.8),
            vec![
                GradientStop::new(0.0, Color::WHITE),
                GradientStop::new(0.6, Color::from_rgba(1.0, 1.0, 1.0, 0.97).unwrap()),
                GradientStop::new(1.0, Color::from_rgba(0.93, 0.9, 1.0, 0.92).unwrap()),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        pix.fill_path(&z, &branco, FillRule::Winding, Transform::identity(), None);
    }

    // Aro especular do squircle (topo claro, base quase sumida): a assinatura do Liquid Glass.
    if s >= 24.0 {
        let mut aro = Paint { anti_alias: true, ..Paint::default() };
        aro.shader = LinearGradient::new(
            Point::from_xy(r.left(), r.top()),
            Point::from_xy(r.right(), r.bottom()),
            vec![
                GradientStop::new(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.75).unwrap()),
                GradientStop::new(0.45, Color::from_rgba(1.0, 1.0, 1.0, 0.08).unwrap()),
                GradientStop::new(1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.45).unwrap()),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        let w = (s * 0.018).max(1.0);
        let inset = Rect::from_xywh(r.left() + w / 2.0, r.top() + w / 2.0, s - w, s - w).unwrap();
        if let Some(c) = arredondado(inset, raio - w / 2.0) {
            pix.stroke_path(&c, &aro, &Stroke { width: w, ..Stroke::default() }, Transform::identity(), None);
        }
    }
}

pub fn desenhar(lado: u32) -> Pixmap {
    let mut pixmap = Pixmap::new(lado, lado).expect("tamanho de icone valido");
    let s = lado as f32;
    let margem = if lado <= 16 { 0.0 } else { s / 16.0 };
    let r = Rect::from_xywh(margem, margem, s - 2.0 * margem, s - 2.0 * margem).unwrap();
    desenhar_em(&mut pixmap, r);
    pixmap
}

/// Logo em RGBA (sem pre-multiplicar), lado x lado.
pub fn rgba(lado: u32) -> Vec<u8> {
    desenhar(lado)
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

pub fn png(lado: u32) -> Vec<u8> {
    desenhar(lado).encode_png().unwrap_or_default()
}

pub fn arredondado(r: Rect, raio: f32) -> Option<Path> {
    let raio = raio.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let k = raio * 0.5523;
    let (x0, y0, x1, y1) = (r.left(), r.top(), r.right(), r.bottom());
    let mut p = PathBuilder::new();
    p.move_to(x0 + raio, y0);
    p.line_to(x1 - raio, y0);
    p.cubic_to(x1 - raio + k, y0, x1, y0 + raio - k, x1, y0 + raio);
    p.line_to(x1, y1 - raio);
    p.cubic_to(x1, y1 - raio + k, x1 - raio + k, y1, x1 - raio, y1);
    p.line_to(x0 + raio, y1);
    p.cubic_to(x0 + raio - k, y1, x0, y1 - raio + k, x0, y1 - raio);
    p.line_to(x0, y0 + raio);
    p.cubic_to(x0, y0 + raio - k, x0 + raio - k, y0, x0 + raio, y0);
    p.close();
    p.finish()
}

/// .ico multi-resolucao: DIB classico ate 48 px e PNG so no 256.
pub fn ico() -> Vec<u8> {
    let lados = [16u32, 20, 24, 32, 40, 48, 64, 256];
    let imagens: Vec<Vec<u8>> = lados.iter().map(|&l| if l >= 256 { png(l) } else { dib(l) }).collect();
    let mut saida = Vec::new();
    saida.extend_from_slice(&0u16.to_le_bytes());
    saida.extend_from_slice(&1u16.to_le_bytes());
    saida.extend_from_slice(&(lados.len() as u16).to_le_bytes());
    let mut deslocamento = 6 + 16 * lados.len() as u32;
    for (lado, img) in lados.iter().zip(&imagens) {
        let byte = if *lado >= 256 { 0 } else { *lado as u8 };
        saida.extend_from_slice(&[byte, byte, 0, 0]);
        saida.extend_from_slice(&1u16.to_le_bytes());
        saida.extend_from_slice(&32u16.to_le_bytes());
        saida.extend_from_slice(&(img.len() as u32).to_le_bytes());
        saida.extend_from_slice(&deslocamento.to_le_bytes());
        deslocamento += img.len() as u32;
    }
    for img in &imagens {
        saida.extend_from_slice(img);
    }
    saida
}

fn dib(lado: u32) -> Vec<u8> {
    let rgba = rgba(lado);
    let linha = lado as usize * 4;
    let mascara = lado.div_ceil(32) as usize * 4 * lado as usize;
    let mut saida = Vec::with_capacity(40 + rgba.len() + mascara);
    for v in [40u32, lado, lado * 2] {
        saida.extend_from_slice(&v.to_le_bytes());
    }
    saida.extend_from_slice(&1u16.to_le_bytes());
    saida.extend_from_slice(&32u16.to_le_bytes());
    for v in [0u32, (rgba.len() + mascara) as u32, 0, 0, 0, 0] {
        saida.extend_from_slice(&v.to_le_bytes());
    }
    for y in (0..lado as usize).rev() {
        for px in rgba[y * linha..(y + 1) * linha].chunks_exact(4) {
            saida.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
    }
    saida.resize(saida.len() + mascara, 0);
    saida
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ico_coerente() {
        let ico = ico();
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 8, 0]);
    }

    #[test]
    fn centro_branco_canto_transparente() {
        let px = rgba(64);
        assert_eq!(px[3], 0);
        // ponto na barra de cima do Z
        let i = ((64.0 * 0.27) as usize * 64 + 32) * 4;
        assert!(px[i] > 230 && px[i + 1] > 230);
    }
}
