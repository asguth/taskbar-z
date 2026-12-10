//! Icones em alta resolucao: IShellItemImageFactory (entende exe, lnk, pastas, apps da Store)
//! e, para janelas sem exe util, o HICON da propria janela. Tudo vira Pixmap pre-multiplicado.

use std::ffi::c_void;
use std::ptr::null_mut;

use tiny_skia::{IntSize, Pixmap};
use windows::Win32::Foundation::SIZE;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, IShellLinkW, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, ShellLink,
};
use windows::core::{Interface, PCWSTR};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DrawIconEx};

use super::wide;

/// Le um HBITMAP 32 bpp como RGBA pre-multiplicado.
fn bitmap_para_pixmap(hbmp: *mut c_void) -> Option<Pixmap> {
    let mut bm: BITMAP = unsafe { std::mem::zeroed() };
    if unsafe { GetObjectW(hbmp, size_of::<BITMAP>() as i32, (&raw mut bm).cast()) } == 0 {
        return None;
    }
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: -h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..unsafe { std::mem::zeroed() }
    };
    let mut px = vec![0u8; (w * h * 4) as usize];
    let dc = unsafe { GetDC(null_mut()) };
    let n = unsafe { GetDIBits(dc, hbmp, 0, h as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS) };
    unsafe { ReleaseDC(null_mut(), dc) };
    if n == 0 {
        return None;
    }
    corrigir_alfa(&mut px);
    Pixmap::from_vec(px, IntSize::from_wh(w as u32, h as u32)?)
}

/// BGRA -> RGBA; sem alfa nenhum = opaco; alfa "reto" vira pre-multiplicado.
fn corrigir_alfa(px: &mut [u8]) {
    let sem_alfa = px.chunks_exact(4).all(|p| p[3] == 0);
    let reto = px.chunks_exact(4).any(|p| p[0] > p[3] || p[1] > p[3] || p[2] > p[3]);
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
        if sem_alfa {
            p[3] = 255;
        } else if reto {
            let a = p[3] as u32;
            p[0] = (p[0] as u32 * a / 255) as u8;
            p[1] = (p[1] as u32 * a / 255) as u8;
            p[2] = (p[2] as u32 * a / 255) as u8;
        }
    }
}

pub fn icone_arquivo(caminho: &str, lado: i32) -> Option<Pixmap> {
    // Exe antigo (icone sem canal alfa): o shell devolve um quadrado preto opaco. Pega o HICON
    // direto do exe, que traz a mascara de transparencia.
    if caminho.to_lowercase().ends_with(".exe")
        && let Some(p) = icone_do_exe_sem_alfa(caminho, lado)
    {
        return Some(p);
    }
    let w = wide(caminho);
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None).ok()?;
        let hbmp = f.GetImage(SIZE { cx: lado, cy: lado }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let p = bitmap_para_pixmap(hbmp.0);
        DeleteObject(hbmp.0);
        p.map(aparar)
    }
}

/// Exe antigo so tem icone de 32/48 px: o shell devolve ele no meio de uma tela de 256 px
/// transparente e o icone sai minusculo. Corta a sobra para ele ocupar o quadrado como os outros.
fn aparar(p: Pixmap) -> Pixmap {
    let (w, h) = (p.width() as i32, p.height() as i32);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, -1, -1);
    for (i, px) in p.pixels().iter().enumerate() {
        if px.alpha() > 8 {
            let (x, y) = (i as i32 % w, i as i32 / w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    let lado = (x1 - x0 + 1).max(y1 - y0 + 1);
    if x1 < 0 || lado as f32 > w as f32 * 0.7 {
        return p; // icone moderno: ja ocupa a tela
    }
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    let x = (cx - lado / 2).clamp(0, w - lado);
    let y = (cy - lado / 2).clamp(0, h - lado);
    tiny_skia::IntRect::from_xywh(x, y, lado as u32, lado as u32).and_then(|r| p.clone_rect(r)).unwrap_or(p)
}

/// So devolve algo se o maior icone do exe nao tiver alfa (icone antigo de 1, 4, 8 ou 24 bits).
fn icone_do_exe_sem_alfa(caminho: &str, lado: i32) -> Option<Pixmap> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, PrivateExtractIconsW};
    let w = wide(caminho);
    let mut buf = [0u16; 260];
    for (i, c) in w.iter().take(259).enumerate() {
        buf[i] = *c;
    }
    let mut h: windows_sys::Win32::UI::WindowsAndMessaging::HICON = null_mut();
    let n = unsafe { PrivateExtractIconsW(buf.as_ptr(), 0, lado, lado, &mut h, null_mut(), 1, 0) };
    if n == 0 || n == u32::MAX || h.is_null() {
        return None;
    }
    let tem_alfa = unsafe { desenhar_icone(h as isize, lado, DI_NORMAL) }.is_some_and(|px| px.chunks_exact(4).any(|p| p[3] != 0));
    let r = if tem_alfa { None } else { icone_hicon(h as isize, lado).map(aparar) };
    unsafe { DestroyIcon(h) };
    r
}

/// Desenha o icone num DIB 32 bpp zerado e devolve os bytes BGRA.
unsafe fn desenhar_icone(hicon: isize, lado: i32, modo: u32) -> Option<Vec<u8>> {
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: lado,
            biHeight: -lado,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let tela = GetDC(null_mut());
        let dc = CreateCompatibleDC(tela);
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() {
            DeleteDC(dc);
            ReleaseDC(null_mut(), tela);
            return None;
        }
        let velho = SelectObject(dc, bmp);
        DrawIconEx(dc, 0, 0, hicon as _, lado, lado, 0, null_mut(), modo);
        let px = std::slice::from_raw_parts(bits as *const u8, (lado * lado * 4) as usize).to_vec();
        SelectObject(dc, velho);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(null_mut(), tela);
        Some(px)
    }
}

/// HICON -> Pixmap, desenhando num DIB 32 bpp (preserva o alfa de icones modernos).
pub fn icone_hicon(hicon: isize, lado: i32) -> Option<Pixmap> {
    if hicon == 0 {
        return None;
    }
    let mut px = unsafe { desenhar_icone(hicon, lado, DI_NORMAL) }?;
    if px.chunks_exact(4).all(|p| p[3] == 0) {
        // Icone sem alfa: a mascara (branco = transparente) vira o canal alfa.
        let mascara = unsafe { desenhar_icone(hicon, lado, windows_sys::Win32::UI::WindowsAndMessaging::DI_MASK) }?;
        for (p, m) in px.chunks_exact_mut(4).zip(mascara.chunks_exact(4)) {
            let a = 255 - m[0];
            p[3] = a;
            for c in 0..3 {
                p[c] = (p[c] as u32 * a as u32 / 255) as u8;
            }
            p.swap(0, 2);
        }
        return Pixmap::from_vec(px, IntSize::from_wh(lado as u32, lado as u32)?);
    }
    corrigir_alfa(&mut px);
    Pixmap::from_vec(px, IntSize::from_wh(lado as u32, lado as u32)?)
}
/// Destino de um .lnk (para casar o atalho fixado com a janela aberta).
pub fn alvo_do_atalho(lnk: &str) -> Option<String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let arquivo: IPersistFile = link.cast().ok()?;
        let w = wide(lnk);
        arquivo.Load(PCWSTR(w.as_ptr()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, null_mut(), 0).ok()?;
        let s = super::de_wide(&buf);
        (!s.is_empty()).then_some(s)
    }
}
