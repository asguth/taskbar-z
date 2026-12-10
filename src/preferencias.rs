//! Janela de Preferencias (egui), no estilo do painel do macOS: barra lateral com icones
//! coloridos e paginas em cartoes de vidro. Cada mudanca vai para o config.json (com um
//! pequeno atraso para sliders) e o shell e avisado para recarregar.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Layout, Margin, Pos2,
    Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, UiBuilder, Vec2, pos2, vec2,
};

use crate::config::{Comportamento, Config, EfeitoExplorer, EstiloBarra, Fixado, Lado, MaterialExplorer, Monitores, Tema};
use crate::i18n::{tr, trf, Idioma};
use crate::{atualizacao, logo, mouse_hider, servico, win};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pagina {
    Geral,
    Aparencia,
    Barra,
    Dock,
    Fixados,
    Monitores,
    MouseHider,
    Explorer,
    Sobre,
}

const PAGINAS: [(Pagina, &str, &str, [u8; 3]); 9] = [
    (Pagina::Geral, "Geral", "gear-six", [0x8E, 0x8E, 0x93]),
    (Pagina::Aparencia, "Aparência", "palette", [0x0A, 0x84, 0xFF]),
    (Pagina::Barra, "Barra de Menus", "list", [0x5E, 0x5C, 0xE6]),
    (Pagina::Dock, "Dock", "squares-four", [0x30, 0xB0, 0xC7]),
    (Pagina::Fixados, "Apps Fixados", "push-pin", [0xFF, 0x9F, 0x0A]),
    (Pagina::Monitores, "Monitores", "monitor", [0x7D, 0x4C, 0xFF]),
    (Pagina::MouseHider, "Mouse Hider", "cursor", [0x0E, 0x7C, 0x70]),
    (Pagina::Explorer, "Explorer", "folder-simple", [0x1E, 0x9B, 0xF0]),
    (Pagina::Sobre, "Sobre", "info", [0xBF, 0x5A, 0xF2]),
];

struct MonitorInfo {
    nome: String,
    amigavel: String,
    principal: bool,
    tamanho: (i32, i32),
    /// Posicao na area de trabalho virtual (x, y).
    pos: (i32, i32),
    escala: f32,
}

struct Prefs {
    cfg: Config,
    salvo: Config,
    alterado_em: Option<Instant>,
    pagina: Pagina,
    monitores: Vec<MonitorInfo>,
    logo: Option<TextureHandle>,
    icones: HashMap<String, Option<TextureHandle>>,
    servico: Option<String>,
    status_em: Instant,
    autostart: bool,
    capturando: bool,
    mensagem: Option<(String, Instant)>,
    mon_sel: usize,
    glifos: HashMap<&'static str, TextureHandle>,
    tam_janela: (i32, i32),
    quadros: u32,
    /// Data do config.json que esta janela conhece (para ver o que o shell gravou).
    cfg_mod: Option<std::time::SystemTime>,
    /// Passo do tutorial aberto (None = fechado).
    tutorial: Option<usize>,
    /// Nome digitado para salvar o material personalizado do Explorer.
    nome_material: String,
    /// Explorer com a DLL de uma versao anterior (checado a cada poucos segundos).
    explorer_antigo: Checagem,
}

/// Resultado de uma checagem cara, refeita no maximo a cada 5 s.
struct Checagem {
    valor: bool,
    em: Option<Instant>,
}

impl Checagem {
    fn elapsed_ou_checa(&mut self) -> bool {
        if self.em.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            self.valor = win::explorer::versao_antiga_carregada();
            self.em = Some(Instant::now());
        }
        self.valor
    }

    fn forcar(&mut self, v: bool) {
        self.valor = v;
        self.em = Some(Instant::now() + Duration::from_secs(10));
    }
}

static HWND_PREFS: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

fn icones_familia() -> FontFamily {
    FontFamily::Name("icones".into())
}

fn forte() -> FontFamily {
    FontFamily::Name("forte".into())
}

pub fn rodar() -> i32 {
    // Uma janela de preferencias so.
    let nome = win::wide("Local\\TaskbarZ.Preferencias");
    let m = unsafe { windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 1, nome.as_ptr()) };
    if m.is_null() || unsafe { windows_sys::Win32::Foundation::GetLastError() } == windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS {
        let titulo = win::wide(tr("Taskbar Z — Preferências"));
        unsafe {
            let h = windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW(std::ptr::null(), titulo.as_ptr());
            if !h.is_null() {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(h, windows_sys::Win32::UI::WindowsAndMessaging::SW_RESTORE);
                windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(h);
            }
        }
        return 0;
    }
    let lado = 64;
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(tr("Taskbar Z — Preferências"))
            .with_app_id("TaskbarZ.Preferencias")
            .with_inner_size([900.0, 640.0])
            .with_min_inner_size([760.0, 520.0])
            .with_transparent(true)
            .with_visible(false)
            .with_decorations(false)
            .with_icon(egui::IconData { rgba: logo::rgba(lado), width: lado, height: lado }),
        centered: true,
        ..Default::default()
    };
    let r = eframe::run_native(
        "Taskbar Z",
        opcoes,
        Box::new(|cc| {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = cc.window_handle()
                && let RawWindowHandle::Win32(w) = h.as_raw()
            {
                vidro_da_janela(w.hwnd.get());
                HWND_PREFS.store(w.hwnd.get(), std::sync::atomic::Ordering::SeqCst);
            }
            preparar(&cc.egui_ctx);
            let cfg = Config::carregar();
            let cfg_tutorial = cfg.tutorial_visto;
            Ok(Box::new(Prefs {
                salvo: cfg.clone(),
                cfg,
                alterado_em: None,
                pagina: Pagina::Geral,
                monitores: win::monitores()
                    .into_iter()
                    .map(|m| MonitorInfo {
                        amigavel: win::nome_amigavel_monitor(&m.nome),
                        nome: m.nome,
                        principal: m.principal,
                        tamanho: (m.rect.right - m.rect.left, m.rect.bottom - m.rect.top),
                        pos: (m.rect.left, m.rect.top),
                        escala: m.escala,
                    })
                    .collect(),
                logo: None,
                icones: HashMap::new(),
                servico: servico::estado(),
                status_em: Instant::now(),
                autostart: win::sistema::autostart(),
                capturando: false,
                mensagem: None,
                mon_sel: 0,
                glifos: HashMap::new(),
                tam_janela: (0, 0),
                quadros: 0,
                cfg_mod: crate::config::modificado(),
                tutorial: if cfg_tutorial { None } else { Some(0) },
                nome_material: String::new(),
                explorer_antigo: Checagem { valor: false, em: None },
            }))
        }),
    );
    if let Err(e) = r {
        crate::config::log(&format!("falha na janela de preferencias: {e}"));
        return 1;
    }
    0
}

/// Janela sem moldura: so tema escuro e sem a borda de 1 px do Windows. O fundo e o proprio
/// vidro escuro pintado pelo egui (uma camada so, recortada nos cantos de 16).
fn vidro_da_janela(hwnd: isize) {
    use windows_sys::Win32::Graphics::Dwm::*;
    unsafe {
        let escuro: i32 = 1;
        DwmSetWindowAttribute(hwnd as _, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const escuro).cast(), 4);
        // Sem a borda clara de 1 px que o Windows 11 poe em volta (a "linha branca" no topo).
        let sem_cor: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
        DwmSetWindowAttribute(hwnd as _, DWMWA_BORDER_COLOR as u32, (&raw const sem_cor).cast(), 4);
    }
}

/// Cantos de 16 px (x escala) recortando a propria janela: o blur e o conteudo ficam
/// arredondados. Maximizada, volta a ser retangular.
fn arredondar(hwnd: isize, tam: &mut (i32, i32)) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{CreateRectRgn, CreateRoundRectRgn, SetWindowRgn};
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, IsZoomed};
    unsafe {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(hwnd as _, &mut r);
        let max = IsZoomed(hwnd as _) != 0;
        let chave = (r.right * if max { -1 } else { 1 }, r.bottom);
        if chave == *tam || r.right == 0 {
            return;
        }
        *tam = chave;
        let d = (GetDpiForWindow(hwnd as _) as f32 / 96.0 * 32.0).round() as i32;
        // Comeca em y = 1: a primeira linha e a borda que o Windows pinta de branco em janela sem moldura.
        let rgn = if max { CreateRectRgn(0, 1, r.right, r.bottom) } else { CreateRoundRectRgn(0, 1, r.right + 1, r.bottom + 1, d, d) };
        SetWindowRgn(hwnd as _, rgn, 1);
    }
}
fn preparar(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let pasta = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    let ler = |n: &[&str]| n.iter().find_map(|f| std::fs::read(format!("{pasta}{f}")).ok());
    let mut prop = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(b) = ler(&["segoeui.ttf"]) {
        defs.font_data.insert("segoe".into(), Arc::new(FontData::from_owned(b)));
        prop.insert(0, "segoe".into());
    }
    if let Some(b) = ler(&["seguisym.ttf"]) {
        defs.font_data.insert("simbolos".into(), Arc::new(FontData::from_owned(b)));
        prop.push("simbolos".into());
    }
    let mut forte_f = prop.clone();
    if let Some(b) = ler(&["seguisb.ttf", "segoeuib.ttf"]) {
        defs.font_data.insert("segoe-sb".into(), Arc::new(FontData::from_owned(b)));
        forte_f.insert(0, "segoe-sb".into());
    }
    let mut ic = Vec::new();
    if let Some(b) = ler(&["SegoeIcons.ttf", "segmdl2.ttf"]) {
        defs.font_data.insert("icones".into(), Arc::new(FontData::from_owned(b)));
        ic.push("icones".into());
    }
    ic.extend(prop.iter().cloned());
    defs.families.insert(FontFamily::Proportional, prop);
    defs.families.insert(forte(), forte_f);
    defs.families.insert(icones_familia(), ic);
    ctx.set_fonts(defs);

    ctx.options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = Color32::from_rgba_unmultiplied(30, 30, 36, 235);
    v.extreme_bg_color = Color32::from_rgba_unmultiplied(0, 0, 0, 70);
    v.selection.bg_fill = Color32::from_rgb(0x0A, 0x84, 0xFF);
    v.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    v.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 40);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 40);
    v.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 60);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);
    v.widgets.active.corner_radius = CornerRadius::same(8);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::from_gray(235));
    v.slider_trailing_fill = true;
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (egui::TextStyle::Small, FontId::proportional(11.5)),
            (egui::TextStyle::Body, FontId::proportional(13.0)),
            (egui::TextStyle::Button, FontId::proportional(12.5)),
            (egui::TextStyle::Monospace, FontId::monospace(13.0)),
            (egui::TextStyle::Heading, FontId::new(22.0, forte())),
        ]
        .into();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 4.0);
        s.spacing.interact_size.y = 24.0;
        s.spacing.slider_width = 220.0;
        s.interaction.selectable_labels = false;
        // Barra de rolagem discreta: fio fino por cima do conteudo, engrossa so com o mouse.
        let mut rolagem = egui::style::ScrollStyle::floating();
        rolagem.bar_width = 6.0;
        rolagem.floating_width = 2.0;
        rolagem.bar_outer_margin = 2.0;
        rolagem.dormant_handle_opacity = 0.0;
        rolagem.active_handle_opacity = 0.35;
        rolagem.interact_handle_opacity = 0.6;
        rolagem.dormant_background_opacity = 0.0;
        rolagem.active_background_opacity = 0.0;
        rolagem.interact_background_opacity = 0.08;
        s.spacing.scroll = rolagem;
    });
}

// ---------------------------------------------------------------- widgets de vidro

const TEXTO: Color32 = Color32::from_gray(240);
const FRACO: Color32 = Color32::from_gray(160);

fn cartao<R>(ui: &mut egui::Ui, titulo: &str, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if !titulo.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(tr(titulo)).size(11.5).color(FRACO).family(forte()));
    }
    let r = Frame::new()
        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 14))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin { left: 16, right: 16, top: 8, bottom: 8 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            f(ui)
        });
    ui.add_space(6.0);
    r.inner
}

fn interruptor(ui: &mut egui::Ui, ligado: &mut bool) -> egui::Response {
    // Pilula 40 x 24 (raio 12 = meia altura); bolinha de raio 9 com 3 px de folga em volta.
    let (rect, mut r) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
    if r.clicked() {
        *ligado = !*ligado;
        r.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(r.id, *ligado);
    let sobre = ui.ctx().animate_bool_responsive(r.id.with("h"), r.hovered());
    let verde = Color32::from_rgb(0x34, 0xC7, 0x59);
    let desligado = Color32::from_rgba_unmultiplied(255, 255, 255, 34 + (14.0 * sobre) as u8);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(12), desligado.lerp_to_gamma(verde, t));
    vidro_capsula(p, rect, 12);
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    bolinha(p, pos2(x, rect.center().y), 9.0);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Aro e lente do Liquid Glass numa capsula: borda clara mais forte em cima e brilho suave
/// na metade de cima, recortado na mesma curva.
fn vidro_capsula(p: &egui::Painter, r: Rect, raio: u8) {
    let cima = Rect::from_min_max(r.min + vec2(1.0, 1.0), pos2(r.right() - 1.0, r.center().y));
    p.rect_filled(cima, CornerRadius { nw: raio.saturating_sub(1), ne: raio.saturating_sub(1), sw: 0, se: 0 }, Color32::from_white_alpha(10));
    p.rect_stroke(r, CornerRadius::same(raio), Stroke::new(1.0, Color32::from_white_alpha(46)), StrokeKind::Inside);
}

/// Botao redondo de vidro (interruptor e slider): sombra macia, corpo branco e reflexo em cima.
fn bolinha(p: &egui::Painter, c: Pos2, raio: f32) {
    p.circle_filled(c + vec2(0.0, 1.5), raio + 1.0, Color32::from_black_alpha(28));
    p.circle_filled(c + vec2(0.0, 1.0), raio, Color32::from_black_alpha(46));
    p.circle_filled(c, raio, Color32::from_gray(246));
    p.circle_filled(c - vec2(0.0, raio * 0.35), raio * 0.55, Color32::from_white_alpha(120));
    p.circle_stroke(c, raio - 0.5, Stroke::new(1.0, Color32::from_black_alpha(18)));
}

/// Linha "rotulo ......... controle".
fn linha<R>(ui: &mut egui::Ui, rotulo: &str, dica: &str, controle: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(24.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(if dica.is_empty() { 4.0 } else { 0.0 });
            ui.label(RichText::new(tr(rotulo)).color(TEXTO));
            if !dica.is_empty() {
                ui.label(RichText::new(tr(dica)).size(11.0).color(FRACO));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), controle).inner
    })
    .inner
}

fn chave(ui: &mut egui::Ui, rotulo: &str, dica: &str, v: &mut bool) {
    linha(ui, rotulo, dica, |ui| interruptor(ui, v));
}

/// Quadradinho colorido com o glifo branco (o mesmo da barra lateral), 24 x 24 raio 8.
fn ladrilho(ui: &mut egui::Ui, glifo: Option<egui::TextureId>, cor: [u8; 3]) {
    let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(8), rgb(cor));
    if let Some(id) = glifo {
        ui.painter().image(id, Rect::from_center_size(r.center(), vec2(14.0, 14.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// Linha de interruptor com o icone na frente do titulo.
fn chave_icone(ui: &mut egui::Ui, glifo: Option<egui::TextureId>, cor: [u8; 3], rotulo: &str, dica: &str, v: &mut bool) {
    ui.horizontal(|ui| {
        ui.set_min_height(32.0);
        ladrilho(ui, glifo, cor);
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(if dica.is_empty() { 6.0 } else { 0.0 });
            ui.label(RichText::new(tr(rotulo)).color(TEXTO));
            if !dica.is_empty() {
                ui.label(RichText::new(tr(dica)).size(11.0).color(FRACO));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| interruptor(ui, v));
    });
}

/// Capsula de status: bolinha colorida + texto (ex. "Rodando").
fn capsula_status(ui: &mut egui::Ui, txt: &str, cor: Color32) {
    let fonte = FontId::proportional(11.5);
    let larg = ui.fonts_mut(|f| f.layout_no_wrap(tr(txt).to_string(), fonte.clone(), TEXTO).size().x) + 32.0;
    let (r, _) = ui.allocate_exact_size(vec2(larg, 24.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(12), cor.gamma_multiply(0.18));
    p.rect_stroke(r, CornerRadius::same(12), Stroke::new(1.0, cor.gamma_multiply(0.45)), StrokeKind::Inside);
    let c = pos2(r.left() + 12.0, r.center().y);
    p.circle_filled(c, 6.0, cor.gamma_multiply(0.25));
    p.circle_filled(c, 3.5, cor);
    p.text(pos2(r.left() + 22.0, r.center().y), egui::Align2::LEFT_CENTER, tr(txt), fonte, TEXTO);
}

/// Pede para o shell mostrar a dock (true) ou a barra (false) por uns segundos: a previa ao
/// vivo do que esta sendo mexido aqui, mesmo com o auto-ocultar ligado.
fn previa_no_shell(dock: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let h = FindWindowW(win::wide(crate::shell::CLASSE_PRINCIPAL).as_ptr(), std::ptr::null());
        if !h.is_null() {
            let m = RegisterWindowMessageW(win::wide(crate::shell::MSG_PREVIA).as_ptr());
            PostMessageW(h, m, if dock { 1 } else { 2 }, 0);
        }
    }
}

fn segmentado<T: PartialEq + Copy>(ui: &mut egui::Ui, v: &mut T, opcoes: &[(T, &str)]) {
    // Trilho de 32 com raio 16 e a opcao escolhida numa pilula de 24 com raio 12: a folga de
    // 4 px e igual em volta e as duas curvas sao concentricas (16 - 4 = 12).
    let fonte = FontId::proportional(12.0);
    let larguras: Vec<f32> = opcoes.iter().map(|(_, t)| (ui.fonts_mut(|f| f.layout_no_wrap(tr(t).to_string(), fonte.clone(), TEXTO).size().x) / 8.0).ceil() * 8.0 + 16.0).collect();
    let total: f32 = larguras.iter().sum::<f32>() + 8.0 + 4.0 * (larguras.len().saturating_sub(1)) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 32.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(16), Color32::from_rgba_unmultiplied(0, 0, 0, 60));
    p.rect_stroke(rect, CornerRadius::same(16), Stroke::new(1.0, Color32::from_white_alpha(22)), StrokeKind::Inside);
    let mut x = rect.left() + 4.0;
    for (i, (valor, txt)) in opcoes.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top() + 4.0), vec2(larguras[i], 24.0));
        let resp = ui.interact(r, ui.id().with(("seg", txt)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            *v = *valor;
        }
        if *v == *valor {
            p.rect_filled(r, CornerRadius::same(12), Color32::from_rgba_unmultiplied(255, 255, 255, 46));
            vidro_capsula(&p, r, 12);
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(12), Color32::from_rgba_unmultiplied(255, 255, 255, 18));
        }
        p.text(r.center(), egui::Align2::CENTER_CENTER, tr(txt), fonte.clone(), if *v == *valor { Color32::WHITE } else { FRACO });
        x += larguras[i] + 4.0;
    }
}

/// Slider no estilo macOS: trilho fino, parte cheia azul, botao branco com sombra e o valor
/// numa capsula a esquerda. Arrastar e clicar no trilho funcionam.
fn slider(ui: &mut egui::Ui, v: &mut f32, faixa: std::ops::RangeInclusive<f32>, texto: String) -> egui::Response {
    let largura = 224.0;
    let raio = 9.0;
    let (rect, mut r) = ui.allocate_exact_size(vec2(largura + 64.0, 24.0), Sense::click_and_drag());
    // O trilho comeca 8 px depois da capsula + o raio da bolinha: no zero ela nao encosta no valor.
    let trilho = Rect::from_min_max(pos2(rect.left() + 56.0 + 8.0 + raio, rect.center().y - 2.0), pos2(rect.right() - raio - 1.0, rect.center().y + 2.0));
    let (a, b) = (*faixa.start(), *faixa.end());
    if (r.dragged() || r.clicked())
        && let Some(p) = r.interact_pointer_pos()
    {
        let t = ((p.x - trilho.left()) / trilho.width()).clamp(0.0, 1.0);
        let novo = a + (b - a) * t;
        if (novo - *v).abs() > f32::EPSILON {
            *v = novo;
            r.mark_changed();
        }
    }
    let t = ((*v - a) / (b - a)).clamp(0.0, 1.0);
    let p = ui.painter();
    let capsula = Rect::from_min_size(pos2(rect.left(), rect.top()), vec2(56.0, 24.0));
    p.rect_filled(capsula, CornerRadius::same(12), Color32::from_rgba_unmultiplied(255, 255, 255, 18));
    vidro_capsula(p, capsula, 12);
    p.text(capsula.center(), egui::Align2::CENTER_CENTER, texto, FontId::proportional(12.0), TEXTO);
    p.rect_filled(trilho, CornerRadius::same(2), Color32::from_rgba_unmultiplied(255, 255, 255, 40));
    let x = trilho.left() + trilho.width() * t;
    p.rect_filled(Rect::from_min_max(trilho.min, pos2(x, trilho.bottom())), CornerRadius::same(2), Color32::from_rgb(0x0A, 0x84, 0xFF));
    bolinha(p, pos2(x, trilho.center().y), raio);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn deslizante(ui: &mut egui::Ui, rotulo: &str, v: &mut f32, faixa: std::ops::RangeInclusive<f32>, sufixo: &str, decimais: usize) {
    linha(ui, rotulo, "", |ui| {
        let txt = format!("{:.*}{sufixo}", decimais, *v);
        slider(ui, v, faixa, txt);
    });
}

fn deslizante_u(ui: &mut egui::Ui, rotulo: &str, v: &mut u32, faixa: std::ops::RangeInclusive<u32>, sufixo: &str) {
    linha(ui, rotulo, "", |ui| {
        let mut f = *v as f32;
        if slider(ui, &mut f, *faixa.start() as f32..=*faixa.end() as f32, format!("{}{sufixo}", *v)).changed() {
            *v = f.round() as u32;
        }
    });
}
fn botao(ui: &mut egui::Ui, txt: &str, primario: bool) -> egui::Response {
    let b = egui::Button::new(RichText::new(tr(txt)).color(Color32::WHITE)).corner_radius(CornerRadius::same(12)).min_size(vec2(0.0, 24.0));
    let b = if primario { b.fill(Color32::from_rgb(0x0A, 0x84, 0xFF)) } else { b.fill(Color32::from_rgba_unmultiplied(255, 255, 255, 26)) };
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

// ---------------------------------------------------------------- app

impl Prefs {
    fn logo(&mut self, ctx: &egui::Context) -> egui::TextureId {
        self.logo
            .get_or_insert_with(|| {
                let lado = 128;
                ctx.load_texture("logo", ColorImage::from_rgba_unmultiplied([lado, lado], &logo::rgba(lado as u32)), TextureOptions::LINEAR)
            })
            .id()
    }

    fn icone(&mut self, ctx: &egui::Context, caminho: &str) -> Option<egui::TextureId> {
        self.icones
            .entry(caminho.to_string())
            .or_insert_with(|| {
                let p = win::icones::icone_arquivo(caminho, 48)?;
                let (w, h) = (p.width() as usize, p.height() as usize);
                Some(ctx.load_texture(caminho, ColorImage::from_rgba_premultiplied([w, h], p.data()), TextureOptions::LINEAR))
            })
            .as_ref()
            .map(|t| t.id())
    }

    fn avisar(&mut self, txt: impl Into<String>) {
        let t: String = txt.into();
        self.mensagem = Some((tr(&t).to_string(), Instant::now()));
    }

    /// Icone da Phosphor (branco) como textura do egui.
    fn glifo(&mut self, ctx: &egui::Context, nome: &'static str) -> Option<egui::TextureId> {
        if !self.glifos.contains_key(nome) {
            let lado = 56;
            let px = crate::icones::rgba(nome, true, lado, [255, 255, 255])?;
            let t = ctx.load_texture(nome, ColorImage::from_rgba_unmultiplied([lado as usize, lado as usize], &px), TextureOptions::LINEAR);
            self.glifos.insert(nome, t);
        }
        self.glifos.get(nome).map(|t| t.id())
    }

    /// Fechar / minimizar / maximizar, no lugar da barra de titulo do Windows. Sem simbolos:
    /// passar o mouse acende a bolinha (halo macio em camadas, reflexo e aro claro).
    fn semaforo(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            for (i, cor) in [[0xFF, 0x5F, 0x57], [0xFE, 0xBC, 0x2E], [0x28, 0xC8, 0x40]].iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
                let p = ui.painter();
                let luz = ui.ctx().animate_bool_responsive(resp.id, resp.hovered());
                let c = rgb(*cor);
                let centro = r.center();
                // Halo: varias camadas finas que somem para fora (no lugar de um disco chapado).
                if luz > 0.01 {
                    for k in 0..6 {
                        let f = k as f32 / 6.0;
                        p.circle_filled(centro, 6.0 + 7.0 * (1.0 - f) * luz, c.gamma_multiply(0.07 * luz * (0.4 + f)));
                    }
                }
                // Corpo: mais escuro embaixo, aceso em cima, com reflexo de vidro.
                let corpo = c.lerp_to_gamma(Color32::WHITE, 0.18 * luz);
                p.circle_filled(centro, 6.0, corpo.lerp_to_gamma(Color32::BLACK, 0.12));
                p.circle_filled(centro - vec2(0.0, 0.6), 5.2, corpo);
                p.circle_stroke(centro, 5.75, Stroke::new(0.75, Color32::from_white_alpha((40.0 + 60.0 * luz) as u8)));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    let ctx = ui.ctx().clone();
                    match i {
                        0 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                        1 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                        _ => {
                            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                        }
                    }
                }
            }
        });
    }

    fn lateral(&mut self, ui: &mut egui::Ui) {
        ui.add_space(16.0);
        self.semaforo(ui);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let id = self.logo(ui.ctx());
            ui.add(egui::Image::new((id, vec2(32.0, 32.0))));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(tr("Taskbar Z")).family(forte()).size(14.0).color(TEXTO));
                ui.label(RichText::new(trf("versão {}", &[&env!("CARGO_PKG_VERSION")])).size(11.0).color(FRACO));
            });
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt("lateral").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| self.itens_laterais(ui));
    }

    fn itens_laterais(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (pg, nome, glifo, cor) in PAGINAS {
            if pg == Pagina::Fixados || pg == Pagina::MouseHider {
                ui.add_space(8.0);
                let txt = if pg == Pagina::Fixados { "Dock" } else { "Extras" };
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(RichText::new(tr(txt)).size(11.0).color(FRACO));
                });
            }
            let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
            let rect = rect.shrink2(vec2(8.0, 0.0));
            let p = ui.painter();
            if self.pagina == pg {
                p.rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(0x0A, 0x84, 0xFF));
            } else if r.hovered() {
                p.rect_filled(rect, CornerRadius::same(8), Color32::from_rgba_unmultiplied(255, 255, 255, 18));
            }
            let ic = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(24.0, 24.0));
            p.rect_filled(ic, CornerRadius::same(8), rgb(cor));
            if let Some(id) = self.glifo(ui.ctx(), glifo) {
                ui.painter().image(id, Rect::from_center_size(ic.center(), vec2(13.0, 13.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            p.text(pos2(ic.right() + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, tr(nome), FontId::proportional(13.0), TEXTO);
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.pagina = pg;
            }
        }
    }

    fn pagina_geral(&mut self, ui: &mut egui::Ui) {
        cartao(ui, "Idioma", |ui| {
            let antes = self.cfg.idioma;
            linha(ui, "Idioma da interface", "\"Seguir o Windows\" usa o idioma de exibição do sistema", |ui| {
                segmentado(ui, &mut self.cfg.idioma, &[(Idioma::Sistema, "Seguir o Windows"), (Idioma::Portugues, "Português"), (Idioma::Ingles, "English"), (Idioma::Espanhol, "Español")]);
            });
            if self.cfg.idioma != antes {
                crate::i18n::definir(self.cfg.idioma);
            }
        });
        cartao(ui, "Inicialização", |ui| {
            let mut a = self.autostart;
            chave(ui, "Abrir com o Windows", "Entrada em HKCU\\…\\Run, só para o seu usuário", &mut a);
            if a != self.autostart {
                win::sistema::definir_autostart(a);
                self.autostart = win::sistema::autostart();
            }
            chave(ui, "Iniciar minimizado", "Ao abrir, fica só a barra e a dock, sem esta janela", &mut self.cfg.iniciar_minimizado);
        });
        self.cartao_servico(ui);
        cartao(ui, "Barra de tarefas do Windows", |ui| {
            chave(ui, "Ocultar a barra do Windows", "Restaurada ao sair do Taskbar Z (até depois de um crash)", &mut self.cfg.ocultar_barra_windows);
        });
        let mut importar = None;
        cartao(ui, "Backup das personalizações", |ui| {
            ui.label(RichText::new(tr("Suas personalizações ficam em %AppData%\\TaskbarZ, fora da pasta do programa: atualizações não as apagam. Antes de cada versão nova gravar a configuração, uma cópia da anterior é guardada em backups.")).size(12.0).color(FRACO));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if botao(ui, "Exportar…", true).clicked()
                    && let Some(a) = rfd::FileDialog::new().set_file_name("TaskbarZ-personalizacoes.json").add_filter(tr("Configuração do Taskbar Z"), &["json"]).save_file()
                {
                    match self.cfg.exportar(&a) {
                        Ok(()) => self.avisar("Personalizações exportadas."),
                        Err(e) => self.avisar(trf("Não deu para exportar: {}", &[&e])),
                    }
                }
                if botao(ui, "Importar…", false).clicked()
                    && let Some(a) = rfd::FileDialog::new().add_filter(tr("Configuração do Taskbar Z"), &["json"]).pick_file()
                {
                    importar = Some(a);
                }
                if botao(ui, "Abrir backups", false).clicked() {
                    let pasta = crate::config::pasta().join("backups");
                    let _ = std::fs::create_dir_all(&pasta);
                    win::abrir(&pasta.to_string_lossy());
                }
            });
        });
        if let Some(a) = importar {
            match Config::de_arquivo(&a) {
                Ok(c) => {
                    crate::config::guardar_backup(&serde_json::to_string_pretty(&self.cfg).unwrap_or_default(), "antes-de-importar");
                    self.cfg = Config { tutorial_visto: true, ..c };
                    self.avisar("Personalizações importadas e aplicadas.");
                }
                Err(e) => self.avisar(trf("Não deu para importar: {}", &[&e])),
            }
        }
        cartao(ui, "Taskbar Z", |ui| {
            ui.horizontal(|ui| {
                if botao(ui, "Mostrar tutorial", false).clicked() {
                    self.tutorial = Some(0);
                }
                if botao(ui, "Reiniciar o Taskbar Z", false).clicked()
                    && let Ok(exe) = std::env::current_exe()
                {
                    let _ = std::process::Command::new(exe).spawn();
                }
                if botao(ui, "Abrir pasta de configuração", false).clicked() {
                    win::abrir(&crate::config::pasta().to_string_lossy());
                }
                if botao(ui, "Restaurar padrões", false).clicked() {
                    let fixados = self.cfg.fixados.clone();
                    let materiais = self.cfg.materiais_explorer.clone();
                    self.cfg = Config { fixados, materiais_explorer: materiais, tutorial_visto: true, ..Config::default() };
                }
            });
        });
    }

    /// O servico num cartao proprio: icone, estado numa capsula colorida, o que ele faz em
    /// tres pontos e um botao so.
    fn cartao_servico(&mut self, ui: &mut egui::Ui) {
        let estado = self.servico.clone();
        let glifo = self.glifo(ui.ctx(), "arrows-clockwise");
        let mut acao: Option<&str> = None;
        cartao(ui, "Serviço do Windows", |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(r, CornerRadius::same(12), Color32::from_rgb(0x30, 0xB0, 0xC7));
                vidro_capsula(p, r, 12);
                if let Some(id) = glifo {
                    p.image(id, Rect::from_center_size(r.center(), vec2(22.0, 22.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(tr("Iniciar como serviço")).family(forte()).size(14.0).color(TEXTO));
                    match &estado {
                        Some(s) => {
                            let cor = if s == "Rodando" { Color32::from_rgb(0x34, 0xC7, 0x59) } else { Color32::from_rgb(0xFF, 0x9F, 0x0A) };
                            capsula_status(ui, &trf("Instalado · {}", &[&tr(s)]), cor);
                        }
                        None => capsula_status(ui, "Não instalado", Color32::from_gray(150)),
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| match &estado {
                    Some(_) => {
                        if botao(ui, "Remover serviço", false).clicked() {
                            acao = Some("--remover-servico");
                        }
                    }
                    None => {
                        if botao(ui, "Instalar serviço", true).clicked() {
                            acao = Some("--instalar-servico");
                        }
                    }
                });
            });
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            for txt in [
                "Reabre o Taskbar Z a cada logon, antes da área de trabalho aparecer",
                "Se ele fechar por erro, volta sozinho em segundos",
                "Instalar ou remover pede administrador uma vez",
            ] {
                ui.horizontal(|ui| {
                    // Marcador: bolinha de 6 px na cor do icone, centrada na linha.
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.0, Color32::from_rgb(0x30, 0xB0, 0xC7));
                    ui.label(RichText::new(tr(txt)).size(12.0).color(FRACO));
                });
            }
            if estado.is_some() && self.autostart {
                ui.add_space(2.0);
                ui.label(RichText::new(tr("Com o serviço instalado, \"Abrir com o Windows\" pode ficar desligado.")).size(11.5).color(FRACO));
            }
            ui.add_space(4.0);
        });
        if let Some(arg) = acao {
            if let Ok(exe) = std::env::current_exe() {
                win::abrir_admin(&exe.to_string_lossy(), arg);
            }
            self.avisar("Confirme o pedido de administrador do Windows.");
        }
    }

    fn previa_tema(ui: &mut egui::Ui, largura: f32, escuro: Option<bool>, ativo: bool, txt: &str) -> bool {
        let (rect, r) = ui.allocate_exact_size(vec2(largura, 96.0), Sense::click());
        let p = ui.painter();
        let tela = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(largura - 16.0, 56.0));
        let (fundo, vidro) = match escuro {
            Some(true) => (Color32::from_rgb(28, 30, 40), Color32::from_rgba_unmultiplied(70, 70, 80, 220)),
            Some(false) => (Color32::from_rgb(170, 200, 235), Color32::from_rgba_unmultiplied(250, 250, 255, 220)),
            None => (Color32::from_rgb(90, 110, 150), Color32::from_rgba_unmultiplied(160, 160, 170, 220)),
        };
        p.rect_filled(tela, CornerRadius::same(8), fundo);
        p.rect_filled(Rect::from_min_size(tela.min, vec2(tela.width(), 9.0)), CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, vidro);
        let dock = Rect::from_center_size(pos2(tela.center().x, tela.bottom() - 10.0), vec2(56.0, 12.0));
        p.rect_filled(dock, CornerRadius::same(8), vidro);
        for i in 0..5 {
            p.circle_filled(pos2(dock.left() + 8.0 + i as f32 * 10.0, dock.center().y), 3.2, Color32::from_rgb([0x0A, 0x30, 0xFF, 0x34, 0xBF][i], [0x84, 0xB0, 0x9F, 0xC7, 0x5A][i], [0xFF, 0xC7, 0x0A, 0x59, 0xF2][i]));
        }
        if escuro.is_none() {
            p.line_segment([pos2(tela.left(), tela.bottom()), pos2(tela.right(), tela.top())], Stroke::new(1.0, Color32::from_white_alpha(60)));
        }
        if ativo {
            p.rect_stroke(tela.expand(4.0), CornerRadius::same(8), Stroke::new(2.5, Color32::from_rgb(0x0A, 0x84, 0xFF)), StrokeKind::Outside);
        }
        p.text(pos2(rect.center().x, rect.bottom() - 12.0), egui::Align2::CENTER_CENTER, tr(txt), FontId::proportional(12.0), if ativo { Color32::WHITE } else { FRACO });
        r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    fn pagina_aparencia(&mut self, ui: &mut egui::Ui) {
        cartao(ui, "Modo de cor da interface", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let largura = ((ui.available_width() - 24.0) / 4.0).floor();
                let a = &mut self.cfg.aparencia;
                for (t, txt, esc) in [(Tema::Claro, "Claro", Some(false)), (Tema::Escuro, "Escuro", Some(true)), (Tema::Auto, "Automático", None), (Tema::SeguirSistema, "Seguir o Windows", None)] {
                    if Self::previa_tema(ui, largura, esc, a.tema == t, txt) {
                        a.tema = t;
                    }
                }
            });
        });
        let a = &mut self.cfg.aparencia;
        cartao(ui, "Liquid Glass", |ui| {
            chave(ui, "Desfoque do fundo", "Desfoque real do Windows atrás do vidro (DWM)", &mut a.desfoque);
            deslizante(ui, "Transparência do vidro", &mut a.transparencia, 0.0..=1.0, "", 2);
            deslizante(ui, "Brilho da borda", &mut a.brilho_borda, 0.0..=1.0, "", 2);
            linha(ui, "Matiz do vidro", "Cor misturada ao vidro", |ui| {
                ui.color_edit_button_srgb(&mut a.tinta);
            });
            deslizante(ui, "Força da matiz", &mut a.forca_tinta, 0.0..=1.0, "", 2);
            linha(ui, "Cor de destaque", "Seleção nos menus e controles ligados", |ui| {
                ui.color_edit_button_srgb(&mut a.destaque);
            });
            chave(ui, "Animações", "Lupa, deslizar do auto-ocultar e entrada dos menus", &mut a.animacoes);
        });
    }

    fn escolha_monitores(ui: &mut egui::Ui, modo: &mut Monitores) {
        linha(ui, "Mostrar em", "Em \"Escolhidos\", marque os monitores na página Monitores", |ui| {
            segmentado(ui, modo, &[(Monitores::Todos, "Todos"), (Monitores::Principal, "Principal"), (Monitores::Escolhidos, "Escolhidos")]);
        });
    }

    fn comportamento(ui: &mut egui::Ui, c: &mut Comportamento) {
        linha(ui, "Comportamento", "Fixa reserva espaço; Sobreposta fica por cima das janelas", |ui| {
            segmentado(ui, c, &[(Comportamento::Fixa, "Fixa"), (Comportamento::AutoOcultar, "Auto-ocultar"), (Comportamento::Sobreposta, "Sobreposta")]);
        });
    }

    fn pagina_barra(&mut self, ui: &mut egui::Ui) {
        let antes = self.cfg.barra.clone();
        let mut glifos = HashMap::new();
        for n in ["network", "monitor", "battery-high", "speaker-high", "triangulo-baixo", "keyboard", "cursor", "sliders-horizontal"] {
            glifos.insert(n, self.glifo(ui.ctx(), n));
        }
        let g = |n: &str| glifos.get(n).copied().flatten();
        let b = &mut self.cfg.barra;
        cartao(ui, "Barra de menus", |ui| {
            chave(ui, "Mostrar a barra de menus", "", &mut b.ativa);
            Self::escolha_monitores(ui, &mut b.monitores);
            Self::comportamento(ui, &mut b.comportamento);
            linha(ui, "Estilo", "", |ui| segmentado(ui, &mut b.estilo, &[(EstiloBarra::LarguraTotal, "Largura total"), (EstiloBarra::Flutuante, "Flutuante")]));
            deslizante_u(ui, "Altura", &mut b.altura, 22..=48, " px");
            deslizante(ui, "Tamanho do texto", &mut b.tamanho_fonte, 10.0..=18.0, " pt", 1);
            chave(ui, "Ocultar com app em tela cheia", "Jogos e vídeos em tela cheia escondem a barra", &mut b.ocultar_tela_cheia);
        });
        cartao(ui, "Menus do app", |ui| {
            chave(ui, "Mostrar menus do app em foco", "Arquivo, Editar, Visualizar, Janela, Ajuda", &mut b.mostrar_menus_app);
            chave(ui, "Usar o menu nativo quando existir", "Apps Win32 clássicos (Bloco de Notas antigo, MMC…) mostram os menus reais", &mut b.menus_nativos);
        });
        cartao(ui, "Ícones de status", |ui| {
            chave_icone(ui, g("network"), [0x0A, 0x84, 0xFF], "Rede", "", &mut b.item_rede);
            chave_icone(ui, g("monitor"), [0x7D, 0x4C, 0xFF], "Monitores e brilho", "", &mut b.item_monitor);
            chave_icone(ui, g("battery-high"), [0x34, 0xC7, 0x59], "Energia", "", &mut b.item_energia);
            chave_icone(ui, g("speaker-high"), [0xFF, 0x37, 0x5F], "Som", "Role a roda do mouse sobre o ícone para mudar o volume", &mut b.item_volume);
            chave_icone(ui, g("triangulo-baixo"), [0x8E, 0x8E, 0x93], "Área de notificação (bandeja)", "", &mut b.item_bandeja);
            chave_icone(ui, g("keyboard"), [0x5E, 0x5C, 0xE6], "Idioma do teclado", "", &mut b.item_teclado);
            chave_icone(ui, g("cursor"), [0x0E, 0x7C, 0x70], "Mouse Hider", "", &mut b.item_mouse_hider);
            chave_icone(ui, g("sliders-horizontal"), [0xFF, 0x9F, 0x0A], "Central de Controle", "", &mut b.item_central);
        });
        cartao(ui, "Relógio", |ui| {
            chave(ui, "24 horas", "", &mut b.relogio_24h);
            chave(ui, "Mostrar segundos", "", &mut b.relogio_segundos);
            chave(ui, "Mostrar data", "", &mut b.relogio_data);
            chave(ui, "Mostrar dia da semana", "", &mut b.relogio_dia_semana);
        });
        // Mexeu em algo da barra: ela aparece (mesmo em auto-ocultar) para ver o resultado.
        if self.cfg.barra != antes {
            previa_no_shell(false);
        }
    }

    fn pagina_dock(&mut self, ui: &mut egui::Ui) {
        let antes = self.cfg.dock.clone();
        self.pagina_dock_conteudo(ui);
        // Mexendo nos sliders (tamanho, lupa, espaco...): a dock aparece e acompanha ao vivo.
        if self.cfg.dock != antes {
            previa_no_shell(true);
        }
    }

    fn pagina_dock_conteudo(&mut self, ui: &mut egui::Ui) {
        let d = &mut self.cfg.dock;
        cartao(ui, "Dock", |ui| {
            chave(ui, "Mostrar a dock", "", &mut d.ativa);
            Self::escolha_monitores(ui, &mut d.monitores);
            linha(ui, "Posição na tela", "", |ui| segmentado(ui, &mut d.lado, &[(Lado::Esquerda, "Esquerda"), (Lado::Inferior, "Embaixo"), (Lado::Direita, "Direita")]));
            Self::comportamento(ui, &mut d.comportamento);
            chave(ui, "Ocultar com app em tela cheia", "", &mut d.ocultar_tela_cheia);
            chave(ui, "Só janelas deste monitor", "Em multi-monitor, cada dock mostra os apps abertos no próprio monitor", &mut d.apenas_janelas_do_monitor);
        });
        cartao(ui, "Tamanho e lupa", |ui| {
            deslizante_u(ui, "Tamanho dos ícones", &mut d.tamanho_icone, 24..=128, " px");
            chave(ui, "Ampliação (lupa)", "", &mut d.ampliacao);
            deslizante(ui, "Ampliação máxima", &mut d.fator_ampliacao, 1.0..=2.5, "×", 2);
            deslizante_u(ui, "Espaço entre ícones", &mut d.espaco, 0..=24, " px");
            deslizante_u(ui, "Distância da borda", &mut d.margem, 0..=40, " px");
            deslizante_u(ui, "Arredondamento", &mut d.raio, 0..=64, " px");
        });
        cartao(ui, "Conteúdo", |ui| {
            chave(ui, "Botão Iniciar", "", &mut d.mostrar_iniciar);
            chave(ui, "Apps abertos não fixados", "", &mut d.mostrar_abertos);
            chave(ui, "Lixeira", "", &mut d.mostrar_lixeira);
            chave(ui, "Indicador de app aberto", "", &mut d.mostrar_indicadores);
            chave(ui, "Nome do app ao passar o mouse", "Desligue para esconder o rótulo com o nome em cima do ícone", &mut d.mostrar_nomes);
            chave(ui, "Título das janelas nas miniaturas", "Nome da janela em cima de cada miniatura ao vivo", &mut d.titulos_previa);
            chave(ui, "Travar arrasto dos ícones", "", &mut d.travar_icones);
            chave(ui, "Clicar no app ativo minimiza", "", &mut d.clique_minimiza);
        });
        cartao(ui, "Auto-ocultar", |ui| {
            deslizante_u(ui, "Atraso para mostrar", &mut d.atraso_mostrar_ms, 0..=1500, " ms");
            deslizante_u(ui, "Atraso para ocultar", &mut d.atraso_ocultar_ms, 0..=3000, " ms");
        });
    }

    fn pagina_fixados(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Arraste arquivos do Explorer direto para a dock para fixar. Separadores: clique direito na própria dock. Aqui você reordena e remove.")).color(FRACO));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if botao(ui, "Adicionar app…", true).clicked()
                && let Some(arqs) = rfd::FileDialog::new().add_filter(tr("Apps e atalhos"), &["exe", "lnk", "url", "bat", "cmd"]).add_filter(tr("Tudo"), &["*"]).pick_files()
            {
                for a in arqs {
                    let c = a.to_string_lossy().to_string();
                    let baixo = c.to_lowercase();
                    let exe = if baixo.ends_with(".lnk") { win::icones::alvo_do_atalho(&c).unwrap_or(c.clone()) } else { c.clone() };
                    let nome = if baixo.ends_with(".exe") { win::nome_do_exe(&c) } else { a.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() };
                    self.cfg.fixados.push(Fixado { caminho: c, nome, exe: exe.to_lowercase(), separador: false });
                }
            }
        });
        ui.add_space(6.0);
        cartao(ui, "", |ui| {
            chave(ui, "Seguir \"Fixar na barra de tarefas\" do Windows", "Fixar ou desafixar um app pelo menu do Iniciar ou do Windows também muda a dock", &mut self.cfg.seguir_fixados_windows);
        });
        let mut acao: Option<(usize, i32)> = None;
        let n = self.cfg.fixados.len();
        let lista = self.cfg.fixados.clone();
        cartao(ui, "", |ui| {
            if lista.is_empty() {
                ui.label(RichText::new(tr("Nenhum app fixado.")).color(FRACO));
            }
            for (i, f) in lista.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.set_min_height(40.0);
                    if f.separador {
                        ui.label(RichText::new(tr("———  separador  ———")).color(FRACO));
                    } else {
                        match self.icone(ui.ctx(), &f.caminho) {
                            Some(t) => {
                                ui.add(egui::Image::new((t, vec2(28.0, 28.0))));
                            }
                            None => {
                                ui.add_space(32.0);
                            }
                        }
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&f.nome).color(TEXTO));
                            ui.label(RichText::new(&f.caminho).size(11.0).color(FRACO));
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if botao(ui, "Remover", false).clicked() {
                            acao = Some((i, 0));
                        }
                        if i + 1 < n && botao(ui, "↓", false).clicked() {
                            acao = Some((i, 1));
                        }
                        if i > 0 && botao(ui, "↑", false).clicked() {
                            acao = Some((i, -1));
                        }
                    });
                });
            }
        });
        match acao {
            Some((i, 0)) => {
                self.cfg.fixados.remove(i);
            }
            Some((i, d)) => {
                let j = (i as i32 + d) as usize;
                self.cfg.fixados.swap(i, j);
            }
            None => {}
        }
    }

    /// Como em Configuracoes > Tela do Windows: os monitores na posicao real, numerados, e o
    /// selecionado em azul. As opcoes valem para o monitor escolhido.
    fn pagina_monitores(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Selecione um monitor para escolher se ele mostra a barra de menus e a dock.")).color(FRACO));
        ui.add_space(6.0);
        let n = self.monitores.len();
        if n == 0 {
            return;
        }
        self.mon_sel = self.mon_sel.min(n - 1);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(area, CornerRadius::same(16), Color32::from_rgba_unmultiplied(0, 0, 0, 70));
        p.rect_stroke(area, CornerRadius::same(16), Stroke::new(1.0, Color32::from_white_alpha(25)), StrokeKind::Inside);
        // Caixa que contem todos os monitores, encaixada no centro da area.
        let x0 = self.monitores.iter().map(|m| m.pos.0).min().unwrap_or(0);
        let y0 = self.monitores.iter().map(|m| m.pos.1).min().unwrap_or(0);
        let x1 = self.monitores.iter().map(|m| m.pos.0 + m.tamanho.0).max().unwrap_or(1);
        let y1 = self.monitores.iter().map(|m| m.pos.1 + m.tamanho.1).max().unwrap_or(1);
        let k = ((area.width() - 80.0) / (x1 - x0) as f32).min((area.height() - 60.0) / (y1 - y0) as f32);
        let ox = area.center().x - (x1 - x0) as f32 * k / 2.0;
        let oy = area.center().y - (y1 - y0) as f32 * k / 2.0;
        for (i, m) in self.monitores.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(ox + (m.pos.0 - x0) as f32 * k, oy + (m.pos.1 - y0) as f32 * k),
                vec2(m.tamanho.0 as f32 * k, m.tamanho.1 as f32 * k),
            )
            .shrink(3.0);
            let resp = ui.interact(r, ui.id().with(("mon", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.mon_sel = i;
            }
            let sel = i == self.mon_sel;
            let fundo = if sel { Color32::from_rgb(0x00, 0x67, 0xC0) } else if resp.hovered() { Color32::from_gray(78) } else { Color32::from_gray(62) };
            p.rect_filled(r, CornerRadius::same(5), fundo);
            if sel {
                p.rect_stroke(r, CornerRadius::same(5), Stroke::new(2.0, Color32::from_rgb(0x4C, 0xC2, 0xFF)), StrokeKind::Outside);
            }
            let numero: String = m.nome.chars().filter(|c| c.is_ascii_digit()).collect();
            p.text(r.center(), egui::Align2::CENTER_CENTER, if numero.is_empty() { (i + 1).to_string() } else { numero }, FontId::new(30.0, forte()), Color32::WHITE);
        }
        ui.add_space(8.0);
        let m = &self.monitores[self.mon_sel];
        let nome = m.nome.clone();
        let titulo = format!("{}{}", m.amigavel, if m.principal { tr("  ·  monitor principal") } else { "" });
        let info = format!("{} × {}  ·  {} {:.0}%  ·  {}", m.tamanho.0, m.tamanho.1, tr("escala"), m.escala * 100.0, m.nome.trim_start_matches("\\\\.\\"));
        let vis_barra = self.monitores_visiveis(self.cfg.barra.monitores);
        let vis_dock = self.monitores_visiveis(self.cfg.dock.monitores);
        let principal = m.principal;
        let cfg = &mut self.cfg;
        cartao(ui, &titulo, |ui| {
            ui.label(RichText::new(info).size(12.0).color(FRACO));
            for (rotulo, modo, lista, visiveis) in [
                ("Barra de menus neste monitor", &mut cfg.barra.monitores, &mut cfg.barra.monitores_escolhidos, &vis_barra),
                ("Dock neste monitor", &mut cfg.dock.monitores, &mut cfg.dock.monitores_escolhidos, &vis_dock),
            ] {
                let antes = match *modo {
                    Monitores::Todos => true,
                    Monitores::Principal => principal,
                    Monitores::Escolhidos => lista.iter().any(|n| n.eq_ignore_ascii_case(&nome)),
                };
                let mut agora = antes;
                chave(ui, rotulo, "", &mut agora);
                if agora != antes {
                    // Mexer aqui passa o modo para "Escolhidos", mantendo o que ja aparecia.
                    if *modo != Monitores::Escolhidos {
                        *lista = visiveis.clone();
                        *modo = Monitores::Escolhidos;
                    }
                    lista.retain(|n| !n.eq_ignore_ascii_case(&nome));
                    if agora {
                        lista.push(nome.clone());
                    }
                }
            }
        });
        let d = &mut self.cfg.dock;
        cartao(ui, "Em todos os monitores", |ui| {
            chave(ui, "Cada dock mostra só as janelas do próprio monitor", "", &mut d.apenas_janelas_do_monitor);
        });
    }
    fn monitores_visiveis(&self, modo: Monitores) -> Vec<String> {
        self.monitores.iter().filter(|m| modo == Monitores::Todos || m.principal).map(|m| m.nome.clone()).collect()
    }

    fn pagina_mouse(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Esconde o cursor depois de alguns segundos sem uso e o traz de volta no primeiro movimento.")).color(FRACO));
        let m = &mut self.cfg.mouse_hider;
        cartao(ui, "Mouse Hider", |ui| {
            chave(ui, "Esconder o cursor parado", "", &mut m.ativo);
            deslizante_u(ui, "Esconder depois de", &mut m.segundos, 1..=300, " s");
            // Atalhos de tempo e a contagem ao vivo.
            let mut escolha = m.segundos;
            ui.add_space(4.0);
            segmentado(ui, &mut escolha, &[(3, "3 s"), (5, "5 s"), (10, "10 s"), (30, "30 s"), (60, "1 min"), (300, "5 min")]);
            m.segundos = escolha;
            ui.add_space(8.0);
            let total = m.segundos as f32 * 1000.0;
            let escondido = mouse_hider::sentinela_existe();
            let restante = if escondido { 0.0 } else { (total - mouse_hider::ocioso_ms() as f32).max(0.0) };
            let (rotulo, valor) = if !m.ativo {
                ("Pausado", String::new())
            } else if restante <= 0.0 {
                ("Cursor escondido", String::new())
            } else {
                ("Esconde em", format!("{:.1} s", restante / 1000.0))
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr(rotulo)).size(12.0).color(FRACO));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(valor).family(forte()).size(12.0).color(TEXTO));
                });
            });
            let fracao = if !m.ativo || total <= 0.0 { 0.0 } else { restante / total };
            let (barra, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(barra, CornerRadius::same(8), Color32::from_rgba_unmultiplied(255, 255, 255, 30));
            let cheia = Rect::from_min_size(barra.min, vec2(barra.width() * fracao, barra.height()));
            p.rect_filled(cheia, CornerRadius::same(8), if m.ativo { rgb(crate::logo::MARCA[0]) } else { FRACO });
            ui.add_space(4.0);
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        });        let capturando = self.capturando;
        let mut novo: Option<String> = None;
        let mut iniciar = false;
        cartao(ui, "Atalho global", |ui| {
            linha(ui, "Esconder agora", "Precisa de Ctrl, Alt ou Shift", |ui| {
                let txt = if capturando { "Pressione o atalho…".to_string() } else { mouse_hider::atalho::partes(&m.atalho).join(" + ") };
                if botao(ui, &txt, capturando).clicked() {
                    iniciar = true;
                }
            });
            if capturando {
                ui.input(|i| {
                    for e in &i.events {
                        if let egui::Event::Key { key, pressed: true, modifiers, .. } = e
                            && let Some(t) = mouse_hider::atalho::formatar(*key, *modifiers)
                        {
                            novo = Some(t);
                        }
                    }
                });
            }
        });
        if iniciar {
            self.capturando = !self.capturando;
        }
        if let Some(t) = novo {
            self.cfg.mouse_hider.atalho = t;
            self.capturando = false;
        }
    }

    /// Tema Liquid Glass proprio do Explorer (sem Windhawk): acrilico atras da janela, escuro,
    /// cantos e aro.
    fn pagina_explorer(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Tema Liquid Glass do Taskbar Z para o Explorador de Arquivos. Aplicado em todas as janelas do Explorer enquanto o Taskbar Z estiver aberto; desligando, elas voltam ao normal.")).color(FRACO));
        // Atualizou e o Explorer ainda roda a DLL antiga: o tema novo so entra reiniciando.
        if self.cfg.explorer.ativo && self.explorer_antigo.elapsed_ou_checa() {
            cartao(ui, "", |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new(tr("O Explorer precisa reiniciar")).family(forte()).color(Color32::from_rgb(0xFF, 0x9F, 0x0A)));
                        ui.label(RichText::new(tr("Ele ainda está com a versão anterior do tema. Reiniciar fecha as janelas de pastas abertas.")).size(11.5).color(FRACO));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if botao(ui, "Reiniciar o Explorer", true).clicked() {
                            std::thread::spawn(win::explorer::reiniciar_explorer);
                            self.explorer_antigo.forcar(false);
                        }
                    });
                });
            });
        }
        let t = &mut self.cfg.explorer;
        cartao(ui, "Tema", |ui| {
            chave(ui, "Liquid Glass no Explorer", "Fundo translúcido do Windows atrás da janela inteira", &mut t.ativo);
            linha(ui, "Material", "Acrílico desfoca o que está atrás; Mica usa a cor do papel de parede", |ui| {
                segmentado(ui, &mut t.efeito, &[(EfeitoExplorer::Acrilico, "Acrílico"), (EfeitoExplorer::Mica, "Mica"), (EfeitoExplorer::MicaAlt, "Mica Alt"), (EfeitoExplorer::Personalizado, "Personalizado")]);
            });
            chave(ui, "Modo escuro", "Barra de título e controles escuros", &mut t.escuro);
            chave(ui, "Cantos arredondados", "Desligado usa o canto pequeno do Windows 11", &mut t.cantos_redondos);
            chave(ui, "Aro de vidro", "Borda fina neutra no lugar da cor de destaque do Windows", &mut t.borda_vidro);
        });
        if t.efeito == EfeitoExplorer::Personalizado {
            let materiais = &mut self.cfg.materiais_explorer;
            let nome = &mut self.nome_material;
            let mut aviso = None;
            cartao(ui, "Material personalizado", |ui| {
                linha(ui, "Cor do material", "Misturada ao acrílico em toda a janela", |ui| {
                    ui.color_edit_button_srgb(&mut t.material_cor);
                });
                deslizante_u(ui, "Força da cor", &mut t.material_opacidade, 0..=90, " %");
                // Amostra: o vidro com a cor por cima.
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(r, CornerRadius::same(12), Color32::from_rgb(40, 60, 90));
                for k in 0..6 {
                    let x = r.left() + r.width() * (k as f32 + 0.5) / 6.0;
                    p.circle_filled(pos2(x, r.center().y), 10.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30));
                }
                let a = (t.material_opacidade.min(100) * 255 / 100) as u8;
                p.rect_filled(r, CornerRadius::same(12), Color32::from_rgba_unmultiplied(t.material_cor[0], t.material_cor[1], t.material_cor[2], a));
                vidro_capsula(p, r, 12);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(nome).hint_text(tr("Nome do material")).desired_width(180.0));
                    if botao(ui, "Salvar material", true).clicked() {
                        let n = if nome.trim().is_empty() { trf("Material {}", &[&(materiais.len() + 1)]) } else { nome.trim().to_string() };
                        materiais.retain(|m| m.nome != n);
                        materiais.push(MaterialExplorer { nome: n.clone(), cor: t.material_cor, opacidade: t.material_opacidade });
                        nome.clear();
                        aviso = Some(trf("Material \"{}\" salvo.", &[&n]));
                    }
                });
                if !materiais.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr("Salvos (clique para usar)")).size(11.5).color(FRACO));
                    let mut remover = None;
                    ui.horizontal_wrapped(|ui| {
                        for (i, m) in materiais.iter().enumerate() {
                            let ativo = m.cor == t.material_cor && m.opacidade == t.material_opacidade;
                            let fonte = FontId::proportional(12.0);
                            let larg = ui.fonts_mut(|f| f.layout_no_wrap(m.nome.clone(), fonte.clone(), TEXTO).size().x) + 56.0;
                            let (r, resp) = ui.allocate_exact_size(vec2(larg, 32.0), Sense::click());
                            let p = ui.painter();
                            p.rect_filled(r, CornerRadius::same(16), Color32::from_rgba_unmultiplied(255, 255, 255, if resp.hovered() { 30 } else { 16 }));
                            p.rect_stroke(r, CornerRadius::same(16), Stroke::new(if ativo { 2.0 } else { 1.0 }, if ativo { Color32::from_rgb(0x0A, 0x84, 0xFF) } else { Color32::from_white_alpha(40) }), StrokeKind::Inside);
                            // Bolinha com a cor (raio 8 dentro da pilula de 16: folga de 8).
                            let c = pos2(r.left() + 16.0, r.center().y);
                            p.circle_filled(c, 8.0, Color32::from_rgb(m.cor[0], m.cor[1], m.cor[2]));
                            p.circle_stroke(c, 8.0, Stroke::new(1.0, Color32::from_white_alpha(70)));
                            p.text(pos2(r.left() + 30.0, r.center().y), egui::Align2::LEFT_CENTER, &m.nome, fonte, TEXTO);
                            let x = Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), vec2(16.0, 16.0));
                            let rx = ui.interact(x, ui.id().with(("rm-material", i)), Sense::click());
                            p.text(x.center(), egui::Align2::CENTER_CENTER, "×", FontId::proportional(14.0), if rx.hovered() { TEXTO } else { FRACO });
                            if rx.clicked() {
                                remover = Some(i);
                            } else if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                t.material_cor = m.cor;
                                t.material_opacidade = m.opacidade;
                            }
                        }
                    });
                    if let Some(i) = remover {
                        materiais.remove(i);
                    }
                }
            });
            if let Some(a) = aviso {
                self.avisar(a);
            }
        }
        let t = &mut self.cfg.explorer;
        cartao(ui, "Personalização", |ui| {
            chave(ui, "Barras transparentes", "Abas, endereço, faixa de comandos, Início, Galeria e detalhes sem fundo", &mut t.barras_transparentes);
            chave(ui, "Cabeçalho das colunas em vidro", "Nome, Data de modificação, Tipo… sem a faixa preta", &mut t.cabecalho_vidro);
            chave(ui, "Sem divisória escura", "Some a faixa preta entre a lateral e a lista", &mut t.divisoria_oculta);
            chave(ui, "Seleção em pílula", "Hover e item escolhido em pílula de vidro com aro, na lateral e na lista", &mut t.pilula_lateral);
            deslizante_u(ui, "Intensidade da seleção", &mut t.intensidade_selecao, 25..=300, " %");
            chave(ui, "Vidro mesmo sem foco", "A janela não fica cinza sólida quando outra está na frente", &mut t.vidro_sem_foco);
        });
        ui.label(RichText::new(tr("Algumas mudanças valem para as janelas abertas a partir de agora.")).size(12.0).color(FRACO));
    }

    fn pagina_sobre(&mut self, ui: &mut egui::Ui) {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            let id = self.logo(ui.ctx());
            ui.add(egui::Image::new((id, vec2(128.0, 128.0))));
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Taskbar Z")).family(forte()).size(26.0).color(TEXTO));
            ui.label(RichText::new(trf("Versão {}", &[&env!("CARGO_PKG_VERSION")])).color(FRACO));
            ui.add_space(10.0);
            ui.label(RichText::new(tr("Barra de menus + dock em Liquid Glass para Windows 11, feita em Rust.")).color(TEXTO));
            ui.add_space(14.0);
        });
        cartao(ui, "Atualizações", |ui| {
            chave(ui, "Atualizar automaticamente", "Procura versões novas no GitHub e instala sozinho", &mut self.cfg.atualizar_automaticamente);
            let estado = atualizacao::estado();
            let ocupado = matches!(estado, atualizacao::Estado::Verificando | atualizacao::Estado::Baixando(_));
            linha(ui, "Versão instalada", &format!("Taskbar Z {}", atualizacao::VERSAO), |ui| match &estado {
                atualizacao::Estado::Disponivel(rel) => {
                    if botao(ui, &trf("Instalar {}", &[&rel.versao]), true).clicked() {
                        atualizacao::instalar_em_fundo(rel.clone());
                    }
                }
                _ => {
                    ui.add_enabled_ui(!ocupado, |ui| {
                        if botao(ui, "Verificar atualizações", false).clicked() {
                            atualizacao::verificar_em_fundo(false);
                        }
                    });
                }
            });
            let txt = match &estado {
                atualizacao::Estado::Parado => String::new(),
                atualizacao::Estado::Verificando => tr("Verificando…").into(),
                atualizacao::Estado::EmDia => tr("Você já tem a versão mais recente.").into(),
                atualizacao::Estado::Disponivel(r) => trf("Versão {} disponível.", &[&r.versao]),
                atualizacao::Estado::Baixando(v) => trf("Baixando e instalando {}… o Taskbar Z reinicia sozinho.", &[&v]),
                atualizacao::Estado::Erro(e) => trf("Não foi possível verificar: {}", &[&e]),
            };
            if !txt.is_empty() {
                ui.label(RichText::new(txt).size(12.0).color(FRACO));
            }
            if ocupado {
                ui.ctx().request_repaint_after(Duration::from_millis(250));
            }
        });
        cartao(ui, "Ajuda", |ui| {
            linha(ui, "Encontrou um problema?", "Abre uma issue no GitHub do projeto com a versão já preenchida", |ui| {
                if botao(ui, "Reportar erro", true).clicked() {
                    reportar_erro();
                }
            });
        });
        cartao(ui, "Arquivos", |ui| {
            ui.label(RichText::new(trf("Configuração: {}", &[&crate::config::caminho().display()])).size(12.0).color(FRACO));
            ui.label(RichText::new(trf("Log: {}", &[&crate::config::pasta().join("log.txt").display()])).size(12.0).color(FRACO));
        });
    }

    /// O tutorial por cima da janela: vidro escurecido atras e um cartao com o passo atual.
    fn desenhar_tutorial(&mut self, ctx: &egui::Context, total: Rect) {
        let Some(passo) = self.tutorial else { return };
        let passo = passo.min(TUTORIAL.len() - 1);
        let (glifo, cor, titulo, texto) = TUTORIAL[passo];
        let id_glifo = if glifo.is_empty() { None } else { self.glifo(ctx, glifo) };
        let logo = self.logo(ctx);
        let mut ir: Option<Option<usize>> = None;
        egui::Area::new(egui::Id::new("tutorial")).order(egui::Order::Foreground).fixed_pos(total.min).show(ctx, |ui| {
            // Come os cliques: nada embaixo responde com o tutorial aberto.
            let (fundo, _) = ui.allocate_exact_size(total.size(), Sense::click_and_drag());
            let p = ui.painter();
            p.rect_filled(fundo, CornerRadius::same(16), Color32::from_black_alpha(170));
            let cartao = Rect::from_center_size(fundo.center(), vec2(480.0, 336.0));
            // Sombra macia em camadas e o cartao de vidro escuro com aro claro.
            for k in 1..=4 {
                p.rect_filled(cartao.expand(k as f32 * 3.0).translate(vec2(0.0, 6.0)), CornerRadius::same(24 + k * 3), Color32::from_black_alpha(18));
            }
            p.rect_filled(cartao, CornerRadius::same(24), Color32::from_rgb(36, 36, 44));
            p.rect_stroke(cartao, CornerRadius::same(24), Stroke::new(1.0, Color32::from_white_alpha(46)), StrokeKind::Inside);
            // Icone grande do passo.
            let ic = Rect::from_center_size(pos2(cartao.center().x, cartao.top() + 64.0), vec2(64.0, 64.0));
            if glifo.is_empty() {
                p.image(logo, ic, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            } else {
                p.rect_filled(ic, CornerRadius::same(16), rgb(cor));
                vidro_capsula(p, ic, 16);
                if let Some(id) = id_glifo {
                    p.image(id, Rect::from_center_size(ic.center(), vec2(34.0, 34.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
            p.text(pos2(cartao.center().x, cartao.top() + 120.0), egui::Align2::CENTER_CENTER, tr(titulo), FontId::new(20.0, forte()), TEXTO);
            let galeria = ui.fonts_mut(|f| {
                f.layout(tr(texto).to_string(), FontId::proportional(13.0), FRACO, cartao.width() - 64.0)
            });
            let altura_txt = galeria.size().y;
            let mut job_pos = pos2(cartao.left() + 32.0, cartao.top() + 144.0);
            job_pos.x += (cartao.width() - 64.0 - galeria.size().x) / 2.0;
            p.galley(job_pos, galeria, FRACO);
            let _ = altura_txt;
            // Pontinhos do progresso.
            let n = TUTORIAL.len();
            let y = cartao.bottom() - 72.0;
            for i in 0..n {
                let x = cartao.center().x + (i as f32 - (n - 1) as f32 / 2.0) * 16.0;
                let atual = i == passo;
                let r = if atual { Rect::from_center_size(pos2(x, y), vec2(16.0, 8.0)) } else { Rect::from_center_size(pos2(x, y), vec2(8.0, 8.0)) };
                p.rect_filled(r, CornerRadius::same(4), if atual { Color32::from_rgb(0x0A, 0x84, 0xFF) } else { Color32::from_white_alpha(50) });
            }
            // Botoes: Pular a esquerda; Voltar e Proximo/Comecar a direita.
            let linha_b = Rect::from_min_max(pos2(cartao.left() + 24.0, cartao.bottom() - 48.0), pos2(cartao.right() - 24.0, cartao.bottom() - 16.0));
            ui.scope_builder(UiBuilder::new().max_rect(linha_b), |ui| {
                ui.horizontal(|ui| {
                    let ultimo = passo + 1 == n;
                    if !ultimo && botao(ui, "Pular", false).clicked() {
                        ir = Some(None);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if botao(ui, if ultimo { "Começar" } else { "Próximo" }, true).clicked() {
                            ir = Some(if ultimo { None } else { Some(passo + 1) });
                        }
                        if passo > 0 && botao(ui, "Voltar", false).clicked() {
                            ir = Some(Some(passo - 1));
                        }
                    });
                });
            });
        });
        // Teclado: Esc pula, setas navegam, Enter avanca.
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                ir = Some(None);
            } else if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::Enter) {
                ir = Some(if passo + 1 < TUTORIAL.len() { Some(passo + 1) } else { None });
            } else if i.key_pressed(egui::Key::ArrowLeft) && passo > 0 {
                ir = Some(Some(passo - 1));
            }
        });
        if let Some(novo) = ir {
            self.tutorial = novo;
            if novo.is_none() {
                self.cfg.tutorial_visto = true;
            }
        }
    }

    /// Grava (com atraso para sliders) e avisa o shell.
    fn sincronizar(&mut self, ctx: &egui::Context) {
        // O shell gravou (app fixado pela dock, ordem nova...): traz para ca sem perder o que
        // esta sendo editado aqui.
        let disco = crate::config::modificado();
        if disco != self.cfg_mod {
            self.cfg_mod = disco;
            let novo = Config::carregar();
            if self.cfg == self.salvo {
                self.cfg = novo.clone();
            } else if self.cfg.fixados == self.salvo.fixados {
                self.cfg.fixados = novo.fixados.clone();
            }
            self.salvo = novo;
            self.icones.clear();
        }
        if self.cfg != self.salvo {
            let agora = Instant::now();
            let desde = *self.alterado_em.get_or_insert(agora);
            // Arrastando um slider: grava a cada 150 ms para o shell acompanhar ao vivo (o shell
            // so redesenha, sem recriar as janelas, quando muda so tamanho/aparencia).
            if agora.duration_since(desde) >= Duration::from_millis(150) {
                self.cfg.salvar();
                self.cfg_mod = crate::config::modificado();
                self.salvo = self.cfg.clone();
                self.alterado_em = None;
                avisar_shell();
            } else {
                ctx.request_repaint_after(Duration::from_millis(160));
            }
        }
        if self.status_em.elapsed() > Duration::from_secs(2) {
            self.servico = servico::estado();
            self.status_em = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}

/// Passos do tutorial: (glifo, cor do ladrilho, titulo, texto).
const TUTORIAL: [(&str, [u8; 3], &str, &str); 7] = [
    ("", [0x0A, 0x84, 0xFF], "Bem-vindo ao Taskbar Z", "Uma barra de menus no topo e uma dock embaixo, em vidro Liquid Glass, no lugar da barra de tarefas do Windows. Em um minuto você conhece o principal — ou pule e explore sozinho."),
    ("list", [0x5E, 0x5C, 0xE6], "Barra de menus", "O Z abre o menu do sistema; ao lado ficam o app em foco e os menus dele. Com um menu aberto, passar o mouse por outro item troca de menu, e parar o mouse no relógio mostra o calendário."),
    ("squares-four", [0x30, 0xB0, 0xC7], "Dock", "Clique para abrir ou alternar apps. Arraste para reordenar, arraste para fora para desafixar e solte arquivos nela para fixar. Parar o mouse num app aberto mostra as miniaturas das janelas."),
    ("sliders-horizontal", [0xFF, 0x9F, 0x0A], "Ícones de status", "Rede (com botão para ligar e desligar), monitores e brilho, energia, som (role a roda do mouse para o volume), bandeja e a Central de Controle. Escolha quais aparecem em Barra de Menus."),
    ("folder-simple", [0x1E, 0x9B, 0xF0], "Explorer em vidro", "Em Explorer, ligue o tema Liquid Glass para o Explorador de Arquivos: acrílico, Mica ou um material personalizado com a sua cor, que dá para salvar e reusar."),
    ("cursor", [0x0E, 0x7C, 0x70], "Mouse Hider", "Esconde o cursor parado depois de alguns segundos e o traz de volta no primeiro movimento. Vem desligado; ligue em Mouse Hider e escolha um atalho para esconder na hora."),
    ("gear-six", [0x8E, 0x8E, 0x93], "Tudo seguro", "Para voltar à barra do Windows: botão direito na barra → Sair do Taskbar Z. Suas personalizações têm backup automático e dá para exportar em Geral, onde este tutorial também fica."),
];

/// Abre o formulario de issue do repositorio no navegador, com versao do Taskbar Z e do
/// Windows ja no texto (o usuario revisa e envia por la).
fn reportar_erro() {
    use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let chave = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let build = win::ler_texto(HKEY_LOCAL_MACHINE, chave, "CurrentBuild").unwrap_or_default();
    let versao_win = win::ler_texto(HKEY_LOCAL_MACHINE, chave, "DisplayVersion").unwrap_or_default();
    let corpo = format!(
        "**O que aconteceu**\n\n\n**Como reproduzir**\n1. \n\n**O que era esperado**\n\n\n---\nTaskbar Z {}\nWindows {} (build {})\nMonitores: {}",
        env!("CARGO_PKG_VERSION"),
        versao_win,
        build,
        win::monitores().len()
    );
    let codificar = |t: &str| -> String {
        t.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    win::abrir(&format!("https://github.com/asguth/taskbar-z/issues/new?title={}&body={}", codificar("[Erro] "), codificar(&corpo)));
}

/// Manda o shell recarregar a config (se ele estiver rodando).
pub fn avisar_shell() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let h = FindWindowW(win::wide(crate::shell::CLASSE_PRINCIPAL).as_ptr(), std::ptr::null());
        if !h.is_null() {
            let m = RegisterWindowMessageW(win::wide(crate::shell::MSG_RECARREGAR).as_ptr());
            PostMessageW(h, m, 0, 0);
        }
    }
}

impl eframe::App for Prefs {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Aparece so depois de fontes, tema e cantos prontos (sem o quadro cru do egui).
        self.quadros += 1;
        if self.quadros == 3 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        } else if self.quadros < 3 {
            ctx.request_repaint();
        }
        let h = HWND_PREFS.load(std::sync::atomic::Ordering::SeqCst);
        if h != 0 {
            arredondar(h, &mut self.tam_janela);
        }
        self.sincronizar(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let total = ui.max_rect();
        let p = ui.painter().clone();
        // Sem desfoque do Windows atras: ele vira um retangulo que vaza pelos cantos.
        p.rect_filled(total, CornerRadius::same(16), Color32::from_rgb(24, 24, 30));
        let larg = 208.0;
        let lateral = Rect::from_min_size(total.min, vec2(larg, total.height()));
        let painel = lateral.shrink(8.0);
        p.rect_filled(painel, CornerRadius::same(16), Color32::from_rgba_unmultiplied(255, 255, 255, 12));
        p.rect_stroke(painel, CornerRadius::same(16), Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 34)), StrokeKind::Inside);

        // Sem barra de titulo: a faixa de cima arrasta a janela (duplo clique maximiza).
        let faixa = Rect::from_min_size(total.min, vec2(total.width(), 40.0));
        let arrasto = ui.interact(faixa, ui.id().with("arrastar"), Sense::click_and_drag());
        if arrasto.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if arrasto.double_clicked() {
            let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        ui.scope_builder(UiBuilder::new().max_rect(painel), |ui| self.lateral(ui));

        let conteudo = Rect::from_min_max(Pos2::new(lateral.right() + 8.0, total.top() + 8.0), total.max - Vec2::splat(8.0));
        ui.scope_builder(UiBuilder::new().max_rect(conteudo), |ui| {
            let titulo = PAGINAS.iter().find(|p| p.0 == self.pagina).map_or("", |p| p.1);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(tr(titulo)).family(forte()).size(20.0).color(TEXTO));
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.0);
                match self.pagina {
                    Pagina::Geral => self.pagina_geral(ui),
                    Pagina::Aparencia => self.pagina_aparencia(ui),
                    Pagina::Barra => self.pagina_barra(ui),
                    Pagina::Dock => self.pagina_dock(ui),
                    Pagina::Fixados => self.pagina_fixados(ui),
                    Pagina::Monitores => self.pagina_monitores(ui),
                    Pagina::MouseHider => self.pagina_mouse(ui),
                    Pagina::Explorer => self.pagina_explorer(ui),
                    Pagina::Sobre => self.pagina_sobre(ui),
                }
                ui.add_space(20.0);
            });
        });

        self.desenhar_tutorial(ui.ctx(), total);

        if let Some((txt, t)) = &self.mensagem {
            if t.elapsed() < Duration::from_secs(5) {
                let r = Rect::from_center_size(pos2(conteudo.center().x, total.bottom() - 34.0), vec2(464.0, 32.0));
                p.rect_filled(r, CornerRadius::same(16), Color32::from_rgba_unmultiplied(40, 40, 50, 235));
                p.rect_stroke(r, CornerRadius::same(16), Stroke::new(1.0, Color32::from_white_alpha(60)), StrokeKind::Inside);
                p.text(r.center(), egui::Align2::CENTER_CENTER, txt, FontId::proportional(12.5), TEXTO);
            } else {
                self.mensagem = None;
            }
        }
    }
}
