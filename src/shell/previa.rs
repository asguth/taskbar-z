//! Miniaturas ao vivo das janelas de um app, sobre a dock (DWM thumbnails: o conteudo real
//! da janela, atualizado pelo compositor). Painel de vidro + titulo + hover; clique ativa.
//!
//! As miniaturas sao desenhadas pelo DWM na janela de desfoque (a de apoio, que nao e layered);
//! a superficie layered por cima so tem o vidro em volta, os titulos e os buracos quase
//! transparentes onde ficam as miniaturas (para ainda receber o clique).

use tiny_skia::{BlendMode, Color, Paint, Rect, Transform};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;

use super::superficie::Superficie;
use crate::gfx::{self, Estilo, Fonte, ret};
use crate::win::janelas;

const CAIXA_W: f32 = 192.0;
const CAIXA_H: f32 = 120.0;
const TITULO: f32 = 24.0;
const PAD: f32 = 8.0;

pub struct Previa {
    pub dock: usize,
    pub item: usize,
    pub sup: Superficie,
    /// (thumbnail, janela, area no painel em px locais da superficie)
    caixas: Vec<(isize, isize, Rect)>,
    pub hover: Option<usize>,
    /// Mouse sobre o X de fechar da caixa em hover.
    pub hover_x: bool,
    margem: f32,
    titulos: bool,
}

impl Previa {
    /// `centro`: ponto de tela (x do icone, topo do painel da dock).
    pub fn nova(dock: usize, item: usize, janelas_app: &[isize], centro: (i32, i32), escala: f32, limites: (i32, i32), titulos: bool) -> Previa {
        let s = escala;
        let n = janelas_app.len().min(6);
        let m = 32.0 * s;
        let w = (n as f32 * (CAIXA_W + PAD) + PAD) * s;
        let h = (PAD + TITULO + CAIXA_H + PAD) * s;
        let mut sup = Superficie::nova(false, false);
        let x = (centro.0 as f32 - w / 2.0 - m).round() as i32;
        let x = x.clamp(limites.0 - m as i32, limites.1 - (w + m) as i32);
        let y = (centro.1 as f32 - h - 8.0 * s - m).round() as i32;
        sup.mover(x, y, (w + 2.0 * m) as i32, (h + 2.0 * m) as i32);
        let mut caixas = Vec::new();
        for (i, &j) in janelas_app.iter().take(n).enumerate() {
            let r = ret(m + (PAD + i as f32 * (CAIXA_W + PAD)) * s, m + (PAD + TITULO) * s, CAIXA_W * s, CAIXA_H * s).unwrap();
            caixas.push((0, j, r));
        }
        Previa { dock, item, sup, caixas, hover: None, hover_x: false, margem: m, titulos }
    }

    pub fn desenhar(&mut self, e: &Estilo) {
        let s = self.sup.w as f32; // so para inferir a escala abaixo
        let _ = s;
        let m = self.margem;
        let (w, h) = (self.sup.w as f32 - 2.0 * m, self.sup.h as f32 - 2.0 * m);
        let painel = ret(m, m, w, h).unwrap();
        let k = h / (PAD + TITULO + CAIXA_H + PAD);
        let raio = 16.0 * k;
        self.sup.limpar();
        gfx::sombra(&mut self.sup.pix, painel, raio, e, 1.0);
        gfx::vidro(&mut self.sup.pix, painel, raio, e);
        for (i, &(_, j, r)) in self.caixas.iter().enumerate() {
            let sobre = self.hover == Some(i);
            // Moldura do hover a 4 px do painel em todos os lados e com raio 16 - 4 = 12: a
            // curva acompanha a do painel de tras, e a miniatura (raio 8) acompanha a moldura.
            let moldura = self.moldura(r, k);
            if sobre {
                gfx::gota(&mut self.sup.pix, moldura, raio - 4.0 * k, e, 0.9);
            }
            let fs = 12.0 * k;
            let x = Self::botao_x(r, k);
            if self.titulos {
                let titulo = janelas::titulo(j as HWND);
                let livre = r.width() - if sobre { 24.0 * k } else { 0.0 };
                gfx::texto(&mut self.sup.pix, Fonte::Normal, fs, r.left(), r.top() - 12.0 * k, e.texto(), &gfx::cortar(Fonte::Normal, fs, &titulo, livre));
            }
            if sobre {
                // X de fechar: bolinha de vidro que acende no hover, com o x desenhado no centro.
                let aceso = self.hover_x;
                let mut p = Paint { anti_alias: true, ..Paint::default() };
                let (cx, cy, rr) = (x.0, x.1, 8.0 * k);
                if let Some(c) = tiny_skia::PathBuilder::from_circle(cx, cy, rr) {
                    let fundo = if aceso { Color::from_rgba8(255, 69, 58, 235) } else { Color::from_rgba8(255, 255, 255, if e.escuro { 46 } else { 150 }) };
                    p.set_color(fundo);
                    self.sup.pix.fill_path(&c, &p, tiny_skia::FillRule::Winding, Transform::identity(), None);
                    let mut aro = Paint { anti_alias: true, ..Paint::default() };
                    aro.set_color(Color::from_rgba8(255, 255, 255, if aceso { 120 } else { 70 }));
                    self.sup.pix.stroke_path(&c, &aro, &tiny_skia::Stroke { width: 1.0 * k, ..Default::default() }, Transform::identity(), None);
                }
                let d = 3.0 * k;
                let mut pb = tiny_skia::PathBuilder::new();
                pb.move_to(cx - d, cy - d);
                pb.line_to(cx + d, cy + d);
                pb.move_to(cx + d, cy - d);
                pb.line_to(cx - d, cy + d);
                if let Some(xis) = pb.finish() {
                    let cor = if aceso || e.escuro { Color::from_rgba8(255, 255, 255, 240) } else { Color::from_rgba8(40, 40, 40, 220) };
                    p.set_color(cor);
                    let tr = tiny_skia::Stroke { width: 1.5 * k, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
                    self.sup.pix.stroke_path(&xis, &p, &tr, Transform::identity(), None);
                }
            }
            // Buraco quase transparente: a miniatura do DWM aparece, e o clique ainda chega aqui.
            if let Some(c) = crate::logo::arredondado(r, 8.0 * k) {
                let mut p = Paint { anti_alias: true, blend_mode: BlendMode::Source, ..Paint::default() };
                p.set_color(Color::from_rgba8(0, 0, 0, 1));
                self.sup.pix.fill_path(&c, &p, tiny_skia::FillRule::Winding, Transform::identity(), None);
            }
            if unsafe { IsIconic(j as HWND) } != 0 {
                gfx::texto_centrado(&mut self.sup.pix, Fonte::Normal, 11.0 * k, r.left() + r.width() / 2.0, r.top() + r.height() / 2.0, e.texto2(), crate::i18n::tr("Minimizada"));
            }
        }
        let forma = (painel.left() as i32, painel.top() as i32, painel.width() as i32, painel.height() as i32, raio as i32);
        self.sup.definir_desfoque(true, &[forma]);
        self.sup.mostrar(false);
        self.sup.apresentar();
        self.registrar();
    }

    /// Liga cada janela a sua caixa (o DWM desenha a miniatura na janela de desfoque).
    fn registrar(&mut self) {
        let destino = self.sup.hwnd_fundo();
        if destino == 0 {
            return;
        }
        let m = self.margem;
        for (thumb, j, r) in &mut self.caixas {
            unsafe {
                if *thumb == 0 {
                    let mut t: isize = 0;
                    if DwmRegisterThumbnail(destino as HWND, *j as HWND, &mut t) != 0 {
                        continue;
                    }
                    *thumb = t;
                }
                let mut tam = SIZE { cx: 0, cy: 0 };
                DwmQueryThumbnailSourceSize(*thumb, &mut tam);
                if tam.cx <= 0 || tam.cy <= 0 {
                    continue;
                }
                // Cabe na caixa mantendo a proporcao, centralizada. Coordenadas da janela de
                // desfoque, que comeca no canto do painel (margem m da superficie).
                let k = (r.width() / tam.cx as f32).min(r.height() / tam.cy as f32);
                let (dw, dh) = (tam.cx as f32 * k, tam.cy as f32 * k);
                let x = r.left() - m + (r.width() - dw) / 2.0;
                let y = r.top() - m + (r.height() - dh) / 2.0;
                let props = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                    rcDestination: RECT { left: x as i32, top: y as i32, right: (x + dw) as i32, bottom: (y + dh) as i32 },
                    rcSource: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                    opacity: 255,
                    fVisible: 1,
                    fSourceClientAreaOnly: 0,
                };
                DwmUpdateThumbnailProperties(*thumb, &props);
            }
        }
    }

    fn k(&self) -> f32 {
        (self.sup.h as f32 - 2.0 * self.margem) / (PAD + TITULO + CAIXA_H + PAD)
    }

    fn moldura(&self, r: Rect, k: f32) -> Rect {
        ret(r.left() - 4.0 * k, r.top() - (TITULO + 4.0) * k, r.width() + 8.0 * k, r.height() + (TITULO + 8.0) * k).unwrap()
    }

    /// Centro do X de fechar, no canto direito da faixa do titulo.
    fn botao_x(r: Rect, k: f32) -> (f32, f32) {
        (r.right() - 8.0 * k, r.top() - 12.0 * k)
    }

    pub fn caixa_em(&self, x: f32, y: f32) -> Option<usize> {
        let k = self.k();
        self.caixas.iter().position(|&(_, _, r)| {
            let m = self.moldura(r, k);
            x >= m.left() && x < m.right() && y >= m.top() && y < m.bottom()
        })
    }

    /// O ponto cai no X de fechar da caixa `i`?
    pub fn no_x(&self, i: usize, x: f32, y: f32) -> bool {
        let k = self.k();
        self.caixas.get(i).is_some_and(|&(_, _, r)| {
            let (cx, cy) = Self::botao_x(r, k);
            (x - cx).powi(2) + (y - cy).powi(2) <= (11.0 * k).powi(2)
        })
    }

    pub fn janela(&self, i: usize) -> Option<isize> {
        self.caixas.get(i).map(|c| c.1)
    }

    /// Area da tela coberta (para decidir quando esconder).
    pub fn contem(&self, p: POINT) -> bool {
        let m = self.margem as i32;
        p.x >= self.sup.x + m - 8 && p.x < self.sup.x + self.sup.w - m + 8 && p.y >= self.sup.y + m - 8 && p.y < self.sup.y + self.sup.h - m + 16
    }
}

impl Drop for Previa {
    fn drop(&mut self) {
        for &(t, _, _) in &self.caixas {
            if t != 0 {
                unsafe { DwmUnregisterThumbnail(t) };
            }
        }
    }
}
