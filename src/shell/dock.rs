//! A dock: botao Iniciar, apps fixados, apps abertos, lixeira. Lupa no hover, pontinho de
//! app aberto, arrastar para reordenar/remover e soltar arquivos do Explorer para fixar.
//! Funciona embaixo, na esquerda ou na direita; o desenho e feito em coordenadas (u, v):
//! u corre ao longo da dock, v sai da borda da tela.

use std::rc::Rc;
use std::time::Instant;

use tiny_skia::{Pixmap, Rect};

use super::superficie::Superficie;
use crate::config::{self, Lado};
use crate::gfx::{self, Estilo, Fonte, branco, ret};
use crate::win::Monitor;

#[derive(Clone, Debug, PartialEq)]
pub enum Tipo {
    Iniciar,
    App { caminho: String, exe: String, fixado: Option<usize> },
    /// Separador fixado pelo usuario (indice em cfg.fixados).
    Separador(Option<usize>),
    Lixeira,
}

#[derive(Clone, Debug)]
pub struct ItemDock {
    pub tipo: Tipo,
    pub nome: String,
    pub icone: String,
    pub janelas: Vec<isize>,
    pub ativo: bool,
    pub escala: f32,
    /// 0..1 do "pulo" de quando o app e aberto.
    pub pulo: f32,
}

impl ItemDock {
    pub fn e_sep(&self) -> bool {
        matches!(self.tipo, Tipo::Separador(_))
    }

    /// Indice em cfg.fixados (apps fixados e separadores podem ser arrastados).
    pub fn fixado(&self) -> Option<usize> {
        match &self.tipo {
            Tipo::App { fixado, .. } => *fixado,
            Tipo::Separador(i) => *i,
            _ => None,
        }
    }

    pub fn chave(&self) -> String {
        match &self.tipo {
            Tipo::App { exe, caminho, .. } => if exe.is_empty() { caminho.to_lowercase() } else { exe.clone() },
            t => format!("{t:?}"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Arrasto {
    pub idx: usize,
    pub x0: i32,
    pub y0: i32,
    pub ativo: bool,
    pub u: f32,
    pub v: f32,
    pub remover: bool,
}

pub type Icones<'a> = &'a dyn Fn(&str, u32) -> Option<Rc<Pixmap>>;

pub struct Dock {
    pub sup: Superficie,
    pub mon: Monitor,
    pub lado: Lado,
    pub itens: Vec<ItemDock>,
    pub hover: Option<usize>,
    /// Mouse em (u, v) quando sobre a dock.
    pub mouse: Option<(f32, f32)>,
    pub oculta: f32,
    pub quer_oculta: bool,
    pub mudanca: Option<Instant>,
    pub appbar: bool,
    pub arrasto: Option<Arrasto>,
    /// (u inicial, tamanho) de cada item no ultimo desenho.
    pub geo: Vec<(f32, f32)>,
    pub painel: (f32, f32),
    pub espessura: f32,
    pub comprimento: f32,
    pub sujo: bool,
    /// Mola do padding do painel (posicao extra, velocidade): cresce no hover, como no CSS.
    pub mola: (f32, f32),
    /// Lupa, pulo ou mola ainda andando no ultimo passo (com o mouse parado em cima, a dock
    /// para de pedir quadros).
    pub mexendo: bool,
}

/// Pose do icone durante a animacao de abrir: (desvio ao longo da dock, altura extra, escala,
/// opacidade). `t` vai de 1 (acabou de abrir) a 0.
pub(crate) fn animacao_abrir(a: config::AnimacaoAbrir, t: f32, base: f32) -> (f32, f32, f32, f32) {
    use config::AnimacaoAbrir::*;
    use std::f32::consts::PI;
    if t <= 0.0 {
        return (0.0, 0.0, 1.0, 1.0);
    }
    let f = 1.0 - t;
    let onda = (f * PI * 3.0).sin().abs() * t;
    match a {
        Quicar => (0.0, onda * base * 0.45, 1.0, 1.0),
        Pulsar => (0.0, 0.0, 1.0 + 0.22 * onda, 1.0),
        Balancar => ((f * PI * 6.0).sin() * t * base * 0.14, 0.0, 1.0, 1.0),
        Piscar => (0.0, 0.0, 1.0, 1.0 - 0.7 * onda),
        Subir => (0.0, (f * PI).sin() * base * 0.35, 1.0 + 0.08 * (f * PI).sin(), 1.0),
        Nenhuma => (0.0, 0.0, 1.0, 1.0),
    }
}

fn lupa(d: f32, base: f32, fator: f32) -> f32 {
    let k = d / (base * 1.45);
    1.0 + (fator - 1.0) * (-k * k).exp()
}

impl Dock {
    pub fn nova(mon: Monitor, lado: Lado) -> Dock {
        Dock {
            sup: Superficie::nova(false, true),
            mon,
            lado,
            itens: Vec::new(),
            hover: None,
            mouse: None,
            oculta: 0.0,
            quer_oculta: false,
            mudanca: None,
            appbar: false,
            arrasto: None,
            geo: Vec::new(),
            painel: (0.0, 0.0),
            espessura: 0.0,
            comprimento: 0.0,
            sujo: true,
            mola: (0.0, 0.0),
            mexendo: false,
        }
    }

    fn s(&self) -> f32 {
        self.mon.escala
    }

    fn tamanho_item(&self, it: &ItemDock, base: f32) -> f32 {
        if it.e_sep() { 16.0 * self.s() } else { base }
    }

    /// Espessura reservada pelo modo fixo (sem a lupa).
    pub fn reserva(&self, cfg: &config::Dock) -> i32 {
        let s = self.s();
        ((cfg.margem as f32 + 16.0 + cfg.tamanho_icone as f32) * s).round() as i32
    }

    /// Mapeia um retangulo (u, v, du, dv) para pixels locais da janela.
    fn r(&self, u: f32, v: f32, du: f32, dv: f32) -> Option<Rect> {
        let t = self.espessura;
        match self.lado {
            Lado::Inferior => ret(u, t - v - dv, du, dv),
            Lado::Esquerda => ret(v, u, dv, du),
            Lado::Direita => ret(t - v - dv, u, dv, du),
        }
    }

    pub fn local_para_uv(&self, x: f32, y: f32) -> (f32, f32) {
        let t = self.espessura;
        match self.lado {
            Lado::Inferior => (x, t - y),
            Lado::Esquerda => (y, x),
            Lado::Direita => (y, t - x),
        }
    }

    /// Ponto de tela (centro do item, na beirada de dentro) para ancorar popups.
    pub fn ancora(&self, i: usize) -> (i32, i32, bool) {
        let Some(&(u, tam)) = self.geo.get(i) else { return (self.sup.x, self.sup.y, true) };
        let s = self.s();
        let v = self.painel_v1() + 6.0 * s;
        let c = u + tam / 2.0;
        match self.lado {
            Lado::Inferior => (self.sup.x + c as i32 - (110.0 * s) as i32, self.sup.y + (self.espessura - v) as i32, true),
            Lado::Esquerda => (self.sup.x + v as i32, self.sup.y + c as i32 - (20.0 * s) as i32, false),
            Lado::Direita => (self.sup.x + (self.espessura - v) as i32 - (230.0 * s) as i32, self.sup.y + c as i32 - (20.0 * s) as i32, false),
        }
    }

    /// Retangulo do icone na tela (x, y, w, h): de onde a janela sai e para onde ela volta.
    pub fn rect_icone(&self, i: usize) -> Option<[f32; 4]> {
        let &(u, tam) = self.geo.get(i)?;
        let v = self.painel.0 + (self.painel.1 - self.painel.0 - tam) / 2.0;
        let r = self.r(u, v, tam, tam)?;
        Some([self.sup.x as f32 + r.left(), self.sup.y as f32 + r.top(), r.width(), r.height()])
    }

    fn painel_v1(&self) -> f32 {
        self.painel.1
    }

    /// Avanca a lupa e o pulo. true = precisa redesenhar.
    pub fn passo(&mut self, cfg: &config::Dock, animar: bool, dt: f32) -> bool {
        let s = self.s();
        let base = cfg.tamanho_icone as f32 * s;
        let fator = if cfg.ampliacao && self.arrasto.as_ref().is_none_or(|a| !a.ativo) { cfg.fator_ampliacao } else { 1.0 };
        // Centros sem lupa: a lupa e calculada sobre a geometria base (estavel).
        let gap = cfg.espaco as f32 * s;
        let total: f32 = self.itens.iter().map(|i| self.tamanho_item(i, base) + gap).sum::<f32>() - gap;
        let mut u = (self.comprimento - total) / 2.0;
        let mut mudou = false;
        let mouse = self.mouse;
        let tamanhos: Vec<f32> = self.itens.iter().map(|i| self.tamanho_item(i, base)).collect();
        for (i, it) in self.itens.iter_mut().enumerate() {
            let tam = tamanhos[i];
            let c = u + tam / 2.0;
            u += tam + gap;
            let alvo = match mouse {
                Some((mu, mv)) if !it.e_sep() && mv < cfg.margem as f32 * s + base * fator + 30.0 * s => lupa((mu - c).abs(), base, fator),
                _ => 1.0,
            };
            let k = 1.0 - (1.0f32 - 0.30).powf(dt * 60.0);
            let novo = if animar { it.escala + (alvo - it.escala) * k } else { alvo };
            let novo = if (novo - alvo).abs() < 0.002 { alvo } else { novo };
            if (novo - it.escala).abs() > 0.0005 {
                it.escala = novo;
                mudou = true;
            }
            if it.pulo > 0.0 {
                it.pulo = (it.pulo - dt * 1.4).max(0.0);
                mudou = true;
            }
        }
        // Mola subamortecida (o cubic-bezier(.175,.885,.32,2.2) do CSS): passa do alvo e volta.
        let alvo = if mouse.is_some() && animar { 4.0 } else { 0.0 };
        let (x, v) = self.mola;
        let a = 420.0 * (alvo - x) - 22.0 * v;
        let v = v + a * dt.min(0.05);
        let x = x + v * dt.min(0.05);
        if (x - alvo).abs() > 0.01 || v.abs() > 0.05 {
            self.mola = (x, v);
            mudou = true;
        } else {
            self.mola = (alvo, 0.0);
        }
        mudou
    }

    /// Reposiciona a janela (tamanho cobre a lupa maxima e o rotulo).
    pub fn posicionar(&mut self, cfg: &config::Dock) {
        let s = self.s();
        let base = cfg.tamanho_icone as f32 * s;
        let fator = if cfg.ampliacao { cfg.fator_ampliacao } else { 1.0 };
        let gap = cfg.espaco as f32 * s;
        let total: f32 = self.itens.iter().map(|i| self.tamanho_item(i, base) + gap).sum::<f32>();
        let mon = self.mon.rect;
        let (mw, mh) = ((mon.right - mon.left) as f32, (mon.bottom - mon.top) as f32);
        let limite = if self.lado == Lado::Inferior { mw } else { mh };
        self.comprimento = (total + base * (fator - 1.0) * 3.0 + 80.0 * s).min(limite).max(100.0);
        // Cabe a dock com a lupa no maximo + 8 px + o rotulo (32 px) + 8 px de folga + a mola.
        self.espessura = cfg.margem as f32 * s + 24.0 * s + base * fator + 56.0 * s;
        let (l, t) = (self.comprimento as i32, self.espessura as i32);
        let desl = (crate::shell::suavizar(self.oculta) * (self.reserva(cfg) as f32 + 4.0 * s)) as i32;
        match self.lado {
            Lado::Inferior => self.sup.mover(mon.left + (mw as i32 - l) / 2, mon.bottom - t + desl, l, t),
            Lado::Esquerda => self.sup.mover(mon.left - desl, mon.top + (mh as i32 - l) / 2, t, l),
            Lado::Direita => self.sup.mover(mon.right - t + desl, mon.top + (mh as i32 - l) / 2, t, l),
        }
    }

    pub fn desenhar(&mut self, cfg: &config::Dock, e: &Estilo, icones: Icones, aberto: Option<usize>, foco_exe: &str) {
        self.posicionar(cfg);
        self.sup.limpar();
        let s = self.s();
        let base = cfg.tamanho_icone as f32 * s;
        let gap = cfg.espaco as f32 * s;
        let pad = (8.0 + self.mola.0) * s;
        let margem = cfg.margem as f32 * s;

        // Geometria real (com a lupa).
        let tams: Vec<f32> = self.itens.iter().map(|i| if i.e_sep() { 16.0 * s } else { base * i.escala }).collect();
        let total: f32 = tams.iter().sum::<f32>() + gap * (tams.len().saturating_sub(1)) as f32;
        let u0 = (self.comprimento - total) / 2.0;
        let painel_u = (u0 - pad, u0 + total + pad);
        let painel_v = (margem, margem + base + 2.0 * pad);
        self.painel = painel_v;
        self.geo.clear();
        let mut u = u0;
        for t in &tams {
            self.geo.push((u, *t));
            u += t + gap;
        }

        // Painel de vidro.
        let raio = (cfg.raio as f32 * s).min((base + 2.0 * pad) / 2.0);
        let painel = self.r(painel_u.0, painel_v.0, painel_u.1 - painel_u.0, painel_v.1 - painel_v.0).unwrap();
        gfx::sombra(&mut self.sup.pix, painel, raio, e, 1.0);
        gfx::vidro(&mut self.sup.pix, painel, raio, e);

        let arrasto = self.arrasto.clone().filter(|a| a.ativo);
        for (i, it) in self.itens.clone().iter().enumerate() {
            let (iu, tam) = self.geo[i];
            if it.e_sep() {
                let linha = self.r(iu + tam / 2.0 - 0.5 * s, painel_v.0 + pad + 4.0 * s, 1.0 * s, base - 8.0 * s).unwrap();
                gfx::encher(&mut self.sup.pix, linha, 0.5, if e.escuro { branco(0.22) } else { gfx::preto(0.18) });
                continue;
            }
            if arrasto.as_ref().is_some_and(|a| a.idx == i) {
                continue; // desenhado por ultimo, preso ao cursor
            }
            let (du, dv, k, opac) = animacao_abrir(cfg.animacao_abrir, it.pulo, base);
            let (m, v) = (tam * (k - 1.0) / 2.0, painel_v.0 + pad + dv);
            if let Some(r) = self.r(iu + du - m, v - m, tam * k, tam * k) {
                self.icone_item(it, r, icones, opac, e);
            }
            // Pontinho de app aberto.
            if cfg.mostrar_indicadores && !it.janelas.is_empty() {
                let ativo = matches!(&it.tipo, Tipo::App { exe, .. } if exe == foco_exe);
                let (cu, cv) = (iu + tam / 2.0, painel_v.0 + 3.5 * s);
                if let Some(rr) = self.r(cu - 2.2 * s, cv - 2.2 * s, 4.4 * s, 4.4 * s) {
                    let cor = if ativo { e.texto() } else { e.texto2() };
                    gfx::encher(&mut self.sup.pix, rr, 2.2 * s, cor);
                }
            }
        }

        // Item arrastado, seguindo o mouse.
        if let Some(a) = &arrasto
            && let Some(it) = self.itens.get(a.idx).cloned()
        {
            let tam = base * 1.1;
            if let Some(r) = self.r(a.u - tam / 2.0, a.v.clamp(0.0, self.espessura - tam) , tam, tam) {
                self.icone_item(&it, r, icones, if a.remover { 0.45 } else { 0.95 }, e);
            }
        }

        // Rotulo de vidro com o nome do app.
        if cfg.mostrar_nomes
            && arrasto.is_none()
            && aberto.is_none()
            && let Some(i) = self.hover
            && let Some(it) = self.itens.get(i)
            && !it.e_sep()
        {
            let (iu, tam) = self.geo[i];
            self.rotulo(&it.nome.clone(), iu + tam / 2.0, painel_v.0 + pad + tam + 10.0 * s, e);
        }

        let desfoque = e.forca_desfoque;
        let forma = (painel.left() as i32, painel.top() as i32, painel.width() as i32, painel.height() as i32, raio as i32);
        self.sup.definir_desfoque(desfoque, &[forma]);
        self.sup.apresentar();
        self.sujo = false;
    }

    fn icone_item(&mut self, it: &ItemDock, r: Rect, icones: Icones, opac: f32, e: &Estilo) {
        let pix = &mut self.sup.pix;
        let lado = r.width().round() as u32;
        match &it.tipo {
            Tipo::Iniciar => gfx::logo_windows(pix, r, opac),
            // Icone ja reduzido para o tamanho exato e colado no pixel inteiro: nitido.
            _ => match icones(&it.icone, lado) {
                Some(img) => {
                    let paint = tiny_skia::PixmapPaint { opacity: opac, ..Default::default() };
                    pix.draw_pixmap(r.left().round() as i32, r.top().round() as i32, (*img).as_ref(), &paint, tiny_skia::Transform::identity(), None);
                }
                None => {
                    gfx::encher(pix, r, r.width() * 0.22, e.controle());
                    let letra: String = it.nome.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                    gfx::texto_centrado(pix, Fonte::Seminegrito, r.width() * 0.45, r.left() + r.width() / 2.0, r.top() + r.height() / 2.0, e.texto(), &letra);
                }
            },
        }
    }

    fn rotulo(&mut self, txt: &str, u: f32, v: f32, e: &Estilo) {
        let s = self.s();
        let fs = 12.5 * s;
        let tw = (gfx::medir(Fonte::Normal, fs, txt) / 8.0).ceil() * 8.0 + 24.0 * s;
        let th = 32.0 * s;
        let r = match self.lado {
            Lado::Inferior => ret(u - tw / 2.0, self.espessura - v - th, tw, th),
            Lado::Esquerda => ret(v, u - th / 2.0, tw, th),
            Lado::Direita => ret(self.espessura - v - tw, u - th / 2.0, tw, th),
        };
        let Some(mut r) = r else { return };
        // Nao deixar o rotulo sair da janela.
        let w = self.sup.w as f32;
        if r.left() < 2.0 {
            r = ret(2.0, r.top(), r.width(), r.height()).unwrap();
        } else if r.right() > w - 2.0 {
            r = ret(w - 2.0 - r.width(), r.top(), r.width(), r.height()).unwrap();
        }
        gfx::sombra(&mut self.sup.pix, r, th / 2.0, e, 0.8);
        gfx::vidro(&mut self.sup.pix, r, th / 2.0, e);
        gfx::texto_centrado(&mut self.sup.pix, Fonte::Normal, fs, r.left() + r.width() / 2.0, r.top() + th / 2.0, e.texto(), txt);
    }

    /// Item sob o ponto (coordenadas locais).
    pub fn item_em(&self, x: f32, y: f32) -> Option<usize> {
        let (u, v) = self.local_para_uv(x, y);
        let s = self.s();
        if v < self.painel.0 - 4.0 * s {
            return None;
        }
        self.geo.iter().position(|&(iu, tam)| u >= iu - 3.0 * s && u < iu + tam + 3.0 * s && v <= self.painel.0 + 8.0 * s + tam + 8.0 * s)
    }

    /// Posicao de insercao (entre itens) para um u qualquer.
    pub fn indice_insercao(&self, u: f32) -> usize {
        self.geo.iter().position(|&(iu, tam)| u < iu + tam / 2.0).unwrap_or(self.geo.len())
    }

    pub fn dentro_do_painel(&self, x: f32, y: f32) -> bool {
        let (u, v) = self.local_para_uv(x, y);
        let (u0, u1) = (self.geo.first().map_or(0.0, |g| g.0) - 12.0, self.geo.last().map_or(0.0, |g| g.0 + g.1) + 12.0);
        u >= u0 && u <= u1 && v >= 0.0 && v <= self.painel.1 + 6.0
    }
}


#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn animacoes_terminam_na_pose_normal() {
        use config::AnimacaoAbrir::*;
        for a in [Quicar, Pulsar, Balancar, Piscar, Subir, Nenhuma] {
            let (du, dv, k, o) = animacao_abrir(a, 0.0, 48.0);
            assert_eq!((du, dv, k, o), (0.0, 0.0, 1.0, 1.0), "{a:?}");
            // No meio fica dentro de limites sensatos (nada some ou explode).
            let (du, dv, k, o) = animacao_abrir(a, 0.5, 48.0);
            assert!(du.abs() < 10.0 && (0.0..30.0).contains(&dv) && (0.9..1.3).contains(&k) && (0.25..=1.0).contains(&o), "{a:?}");
        }
    }
}
