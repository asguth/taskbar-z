//! A barra de menus do topo: logo Z, app em foco, menus do app e, a direita, os icones de
//! status e o relogio. Uma por monitor.

use std::time::Instant;

use tiny_skia::Rect;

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
}

impl Barra {
    pub fn nova(mon: Monitor) -> Barra {
        Barra { sup: Superficie::nova(false, false), mon, partes: Vec::new(), hover: None, oculta: 0.0, quer_oculta: false, mudanca: None, appbar: false, sujo: true }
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
        let mut status = Vec::new();
        if cfg.item_central {
            status.push(Parte::Central);
        }
        // Idioma so faz sentido com mais de um layout instalado.
        if cfg.item_teclado && d.teclados > 1 {
            status.push(Parte::Teclado);
        }
        if cfg.item_bandeja {
            status.push(Parte::Bandeja);
        }
        if cfg.item_mouse_hider {
            status.push(Parte::Mouse);
        }
        if cfg.item_volume {
            status.push(Parte::Volume);
        }
        if cfg.item_energia {
            status.push(Parte::Energia);
        }
        if cfg.item_monitor {
            status.push(Parte::Monitor);
        }
        if cfg.item_rede {
            status.push(Parte::Rede);
        }
        for p in status {
            xr -= iw;
            self.partes.push((ret(xr, cy - item_h / 2.0, iw, item_h).unwrap(), p));
        }

        // ---- pintura
        let partes = self.partes.clone();
        for (r, p) in &partes {
            let ativo = aberto == Some(p);
            let sobre = self.hover.as_ref() == Some(p);
            if ativo || sobre {
                gfx::gota(&mut self.sup.pix, *r, 8.0 * s, e, if ativo { 1.0 } else { 0.7 });
            }
            let (cx, cy) = (r.left() + r.width() / 2.0, r.top() + r.height() / 2.0);
            let pix = &mut self.sup.pix;
            let g = 17.0 * s;
            match p {
                Parte::Logo => {
                    let t = 15.0 * s;
                    crate::logo::desenhar_z(pix, ret(cx - t / 2.0, cy - t / 2.0, t, t).unwrap(), texto);
                }
                Parte::App => {
                    gfx::texto(pix, Fonte::Seminegrito, fs, r.left() + 8.0 * s, cy, texto, &nome);
                }
                Parte::Menu(i) => {
                    gfx::texto(pix, Fonte::Normal, fs, r.left() + 8.0 * s, cy, texto, &d.menus[*i]);
                }
                Parte::Relogio => {
                    gfx::texto(pix, Fonte::Normal, fs, r.left() + 8.0 * s, cy, texto, &d.relogio);
                }
                Parte::Rede => {
                    let ok = d.rede.conectada && !d.rede.sem_internet;
                    let nome = match (ok, d.rede.wifi) {
                        (true, true) => "wifi-high",
                        (true, false) => "network",
                        (false, true) => "wifi-slash",
                        (false, false) => "network-slash",
                    };
                    icones::desenhar(pix, nome, false, g, cx, cy, if ok { texto } else { e.texto2() });
                }
                Parte::Monitor => icones::desenhar(pix, "monitor", false, g, cx, cy, texto),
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
                    icones::desenhar(pix, nome, false, g, cx, cy, texto);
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
                    icones::desenhar(pix, nome, false, g, cx, cy, texto);
                }
                Parte::Bandeja => icones::desenhar(pix, "triangulo-baixo", true, (10.0 * s).round(), cx, cy, texto),
                Parte::Teclado => {
                    let bw = (gfx::medir(Fonte::Seminegrito, 9.5 * s, &d.teclado) + 8.0 * s).max(18.0 * s);
                    let b = ret((cx - bw / 2.0).round(), (cy - 8.0 * s).round(), bw.round(), (16.0 * s).round()).unwrap();
                    gfx::contorno(pix, b, 8.0 * s, 1.3 * s, texto);
                    gfx::texto_centrado(pix, Fonte::Seminegrito, 9.5 * s, cx, cy, texto, &d.teclado);
                }
                Parte::Busca => icones::desenhar(pix, "magnifying-glass", false, g, cx, cy, texto),
                Parte::Central => icones::desenhar(pix, "sliders-horizontal", false, g, cx, cy, texto),
                Parte::Mouse => icones::desenhar(pix, "cursor", d.mouse_hider, g, cx, cy, if d.mouse_hider { e.destaque(1.0) } else { texto }),            }
        }

        let desfoque = e.desfoque;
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

