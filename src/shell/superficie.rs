//! Janela "layered" com alfa por pixel: o pixmap do tiny-skia vai direto para a tela via
//! UpdateLayeredWindow. Pixel transparente nao recebe clique (passa para quem esta atras),
//! entao a dock pode ser uma janela larga sem bloquear nada fora do vidro.
//!
//! O desfoque de verdade vem do DWM (accent policy, a mesma usada pelo menu Iniciar) e e
//! recortado por uma regiao com as formas de vidro, para nao borrar o lado de fora.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Once;

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::core::BOOL;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Shell::DragAcceptFiles;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::gfx::para_bgra;
use crate::win::wide;

pub const CLASSE: &str = "TaskbarZ.Superficie";

pub fn registrar_classe(wndproc: WNDPROC) {
    static UMA: Once = Once::new();
    UMA.call_once(|| unsafe {
        let nome = wide(CLASSE);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: wndproc,
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: nome.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
    });
}

pub struct Superficie {
    pub hwnd: isize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub pix: Pixmap,
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u8,
    velho: HGDIOBJ,
    pub visivel: bool,
    /// Opacidade da janela inteira (o fantasma das animacoes de janela some por aqui).
    pub alfa: u8,
    desfoque: bool,
    regiao: Vec<(i32, i32, i32, i32, i32)>,
    /// Opacidade atual do desfoque (para nao chamar a Composition todo quadro).
    forca: f32,
    /// Janela do desfoque (0 = sem desfoque).
    fundo: isize,
    comp: Option<super::fundo::Fundo>,
}

impl Superficie {
    /// `ativavel`: popups precisam de foco (para fechar ao clicar fora e ouvir o Esc).
    pub fn nova(ativavel: bool, aceita_arquivos: bool) -> Self {
        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        if !ativavel {
            ex |= WS_EX_NOACTIVATE;
        }
        let classe = wide(CLASSE);
        let hwnd = unsafe {
            CreateWindowExW(ex, classe.as_ptr(), wide("Taskbar Z").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), GetModuleHandleW(null()), null())
        };
        if aceita_arquivos {
            unsafe {
                DragAcceptFiles(hwnd, 1);
                // Com o Taskbar Z elevado (servico), o Explorer comum ainda consegue soltar arquivos.
                for m in [WM_DROPFILES, WM_COPYDATA, 0x0049] {
                    ChangeWindowMessageFilterEx(hwnd, m, MSGFLT_ALLOW, null_mut());
                }
            }
        }
        let mut s = Superficie {
            hwnd: hwnd as isize,
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            pix: Pixmap::new(1, 1).unwrap(),
            dc: null_mut(),
            bmp: null_mut(),
            bits: null_mut(),
            velho: null_mut(),
            visivel: false,
            alfa: 255,
            desfoque: false,
            regiao: Vec::new(),
            forca: -1.0,
            fundo: 0,
            comp: None,
        };
        s.mover(0, 0, 1, 1);
        s
    }

    pub fn mover(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (w, h) = (w.max(1), h.max(1));
        self.x = x;
        self.y = y;
        if w == self.w && h == self.h {
            return;
        }
        self.w = w;
        self.h = h;
        self.liberar_dib();
        unsafe {
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let tela = GetDC(null_mut());
            self.dc = CreateCompatibleDC(tela);
            ReleaseDC(null_mut(), tela);
            let mut bits: *mut c_void = null_mut();
            self.bmp = CreateDIBSection(self.dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            self.bits = bits.cast();
            self.velho = SelectObject(self.dc, self.bmp);
        }
        self.pix = Pixmap::new(w as u32, h as u32).unwrap();
        self.regiao.clear();
    }

    fn liberar_dib(&mut self) {
        unsafe {
            if !self.dc.is_null() {
                SelectObject(self.dc, self.velho);
                DeleteObject(self.bmp);
                DeleteDC(self.dc);
                self.dc = null_mut();
            }
        }
    }

    pub fn limpar(&mut self) {
        self.pix.fill(tiny_skia::Color::TRANSPARENT);
    }

    /// Copia o pixmap para o DIB e atualiza a janela na posicao atual.
    pub fn apresentar(&mut self) {
        if self.bits.is_null() {
            return;
        }
        let destino = unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) };
        para_bgra(self.pix.data(), destino);
        let pos = POINT { x: self.x, y: self.y };
        let tam = SIZE { cx: self.w, cy: self.h };
        let origem = POINT { x: 0, y: 0 };
        let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: self.alfa, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe { UpdateLayeredWindow(self.hwnd as HWND, null_mut(), &pos, &tam, self.dc, &origem, 0, &mistura, ULW_ALPHA) };
    }

    pub fn mostrar(&mut self, ativar: bool) {
        if !self.visivel {
            unsafe { ShowWindow(self.hwnd as HWND, if ativar { SW_SHOW } else { SW_SHOWNOACTIVATE }) };
            self.visivel = true;
            self.sincronizar_fundo();
        }
        if ativar {
            unsafe { SetForegroundWindow(self.hwnd as HWND) };
        }
    }

    pub fn esconder(&mut self) {
        if self.visivel {
            unsafe { ShowWindow(self.hwnd as HWND, SW_HIDE) };
            self.visivel = false;
            self.sincronizar_fundo();
        }
    }

    /// Mantem por cima das janelas comuns (outras "topmost" podem ter subido).
    pub fn ao_topo(&self) {
        unsafe { SetWindowPos(self.hwnd as HWND, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        self.sincronizar_fundo();
    }

    /// Desfoque no formato exato do vidro (x, y, w, h, raio em pixels locais).
    ///
    /// Em janela layered o DWM borra o retangulo inteiro; entao o desfoque mora numa janela
    /// de apoio ("fundo") logo abaixo da superficie, desenhada pelo Windows.UI.Composition:
    /// HostBackdropBrush com recorte arredondado. As formas viram a caixa que as contem, com o
    /// raio da primeira (barra, dock e popups tem uma forma so).
    pub fn definir_desfoque(&mut self, forca: f32, formas: &[(i32, i32, i32, i32, i32)]) {
        if forca <= 0.01 || formas.is_empty() {
            if self.fundo != 0 {
                self.comp = None;
                unsafe { DestroyWindow(self.fundo as HWND) };
                self.fundo = 0;
                self.regiao.clear();
            }
            self.desfoque = false;
            return;
        }
        self.desfoque = true;
        if self.fundo == 0 {
            self.fundo = criar_fundo(true);
            self.comp = super::fundo::Fundo::novo(self.fundo);
            self.regiao.clear();
            self.forca = -1.0;
        }
        if (forca - self.forca).abs() > 0.001 {
            self.forca = forca;
            if let Some(c) = &self.comp {
                c.opacidade(forca);
            }
        }
        let x0 = formas.iter().map(|f| f.0).min().unwrap_or(0);
        let y0 = formas.iter().map(|f| f.1).min().unwrap_or(0);
        let x1 = formas.iter().map(|f| f.0 + f.2).max().unwrap_or(0);
        let y1 = formas.iter().map(|f| f.1 + f.3).max().unwrap_or(0);
        let (w, h) = ((x1 - x0).max(1), (y1 - y0).max(1));
        let raio = formas[0].4;
        let chave = vec![(0, 0, w, h, raio)];
        if chave != self.regiao {
            self.regiao = chave;
            if let Some(c) = &self.comp {
                // Meio pixel para dentro: a borda antialiasada do vidro cobre a do desfoque.
                c.ajustar(w as f32, h as f32, raio as f32);
            }
        }
        let mostrar = if self.visivel { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
        unsafe { SetWindowPos(self.fundo as HWND, self.hwnd as HWND, self.x + x0, self.y + y0, w, h, SWP_NOACTIVATE | mostrar) };
    }
    /// Janela de desfoque (destino das miniaturas do DWM); 0 se nao houver.
    pub fn hwnd_fundo(&self) -> isize {
        self.fundo
    }

    fn sincronizar_fundo(&self) {
        if self.fundo != 0 {
            let mostrar = if self.visivel { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
            unsafe { SetWindowPos(self.fundo as HWND, self.hwnd as HWND, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | mostrar) };
        }
    }
}

impl Drop for Superficie {
    fn drop(&mut self) {
        self.liberar_dib();
        unsafe {
            self.comp = None;
            if self.fundo != 0 {
                DestroyWindow(self.fundo as HWND);
            }
            DestroyWindow(self.hwnd as HWND);
        }
    }
}

const CLASSE_FUNDO: &str = "TaskbarZ.Fundo";

/// Janela de apoio sem bitmap de redirecionamento (o conteudo vem todo da Composition) e com o
/// accent de "host backdrop", que e o que alimenta o HostBackdropBrush. Nunca recebe clique.
pub fn criar_fundo(topo: bool) -> isize {
    static UMA: Once = Once::new();
    UMA.call_once(|| unsafe {
        let nome = wide(CLASSE_FUNDO);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: nome.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
    });
    unsafe {
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | if topo { WS_EX_TOPMOST } else { 0 } | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP,
            wide(CLASSE_FUNDO).as_ptr(),
            wide("").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        // Sem borda de 1 px nem cantos do Windows 11: a forma e so a do recorte.
        let sem_cor: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
        DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR as u32, (&raw const sem_cor).cast(), 4);
        let cantos: u32 = 1; // DWMWCP_DONOTROUND
        DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const cantos).cast(), 4);
        accent(h as isize, 5); // ACCENT_ENABLE_HOSTBACKDROP
        h as isize
    }
}
#[repr(C)]
struct Accent {
    estado: u32,
    flags: u32,
    cor: u32,
    animacao: u32,
}

#[repr(C)]
struct Atributo {
    atributo: u32,
    dados: *mut c_void,
    tamanho: usize,
}

/// SetWindowCompositionAttribute (user32, nao documentada): 3 = blur behind.
fn accent(hwnd: isize, estado: u32) {
    type Swca = unsafe extern "system" fn(HWND, *mut Atributo) -> BOOL;
    unsafe {
        let user = LoadLibraryW(wide("user32.dll").as_ptr());
        let Some(f) = GetProcAddress(user, c"SetWindowCompositionAttribute".as_ptr().cast()) else { return };
        let f: Swca = std::mem::transmute(f);
        let mut a = Accent { estado, flags: 0, cor: 0, animacao: 0 };
        let mut d = Atributo { atributo: 19, dados: (&raw mut a).cast(), tamanho: size_of::<Accent>() };
        f(hwnd as HWND, &mut d);
        // Sem a borda/sombra que o DWM poe em janelas popup no Windows 11.
        let cantos: u32 = 1; // DWMWCP_DONOTROUND
        DwmSetWindowAttribute(hwnd as HWND, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const cantos).cast(), 4);
    }
}
