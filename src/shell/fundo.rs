//! Desfoque recortado de verdade: Windows.UI.Composition com HostBackdropBrush (o que esta
//! atras da janela, borrado pelo DWM) num SpriteVisual com recorte de retangulo arredondado
//! (com antialias). O accent sozinho borra o retangulo inteiro no Windows 11 e ignora a regiao
//! da janela; aqui a forma do desfoque e exatamente a forma do vidro.

use std::cell::RefCell;

use windows_numerics::Vector2;
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, SpriteVisual};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
use windows::core::Interface;

struct Global {
    _fila: DispatcherQueueController,
    comp: Compositor,
}

thread_local! {
    static GLOBAL: RefCell<Option<Global>> = const { RefCell::new(None) };
}

fn compositor() -> Option<Compositor> {
    GLOBAL.with(|g| {
        let mut g = g.borrow_mut();
        if g.is_none() {
            let opcoes = DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            };
            let fila = unsafe { CreateDispatcherQueueController(opcoes) }.ok()?;
            let comp = Compositor::new().ok()?;
            *g = Some(Global { _fila: fila, comp });
        }
        g.as_ref().map(|g| g.comp.clone())
    })
}

/// O desfoque de uma janela de apoio.
pub struct Fundo {
    _alvo: DesktopWindowTarget,
    visual: SpriteVisual,
    forma: CompositionRoundedRectangleGeometry,
}

impl Fundo {
    pub fn novo(hwnd: isize) -> Option<Fundo> {
        let comp = compositor()?;
        let interop: ICompositorDesktopInterop = comp.cast().ok()?;
        let alvo = unsafe { interop.CreateDesktopWindowTarget(HWND(hwnd as _), false) }.ok()?;
        let visual = comp.CreateSpriteVisual().ok()?;
        let pincel = comp.CreateHostBackdropBrush().ok()?;
        visual.SetBrush(&pincel).ok()?;
        let forma = comp.CreateRoundedRectangleGeometry().ok()?;
        let recorte = comp.CreateGeometricClipWithGeometry(&forma).ok()?;
        visual.SetClip(&recorte).ok()?;
        alvo.SetRoot(&visual).ok()?;
        Some(Fundo { _alvo: alvo, visual, forma })
    }

    /// Quanto do fundo borrado aparece (0..1); o resto e o fundo nitido por tras.
    pub fn opacidade(&self, k: f32) {
        let _ = self.visual.SetOpacity(k);
    }

    /// Tamanho da janela e raio dos cantos, em pixels.
    pub fn ajustar(&self, w: f32, h: f32, raio: f32) {
        let t = Vector2 { X: w, Y: h };
        let _ = self.visual.SetSize(t);
        let _ = self.forma.SetSize(t);
        let _ = self.forma.SetCornerRadius(Vector2 { X: raio, Y: raio });
    }
}
