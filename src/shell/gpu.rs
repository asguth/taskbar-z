//! Desenho das animacoes de janela na GPU: Direct3D 11 numa swap chain de composicao
//! (DirectComposition) dentro de uma janela que nao recebe clique.
//!
//! A imagem da janela sobe para a GPU uma vez (com mipmaps gerados pela propria GPU); cada
//! quadro manda so uma malha de ~200 linhas (duas pontas por linha) e a GPU deforma a imagem.
//! Custo por quadro ~0,2 ms em qualquer tamanho de janela, na resolucao real do monitor. As
//! bordas sao suavizadas no pixel shader (distancia ate a borda / fwidth), e a malha passa
//! 1 px de cada lado para a borda nao ficar serrilhada.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::Once;

use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual};
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Interface, PCSTR, s};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use crate::win::wide;

const SHADER: &str = r#"
Texture2D imagem : register(t0);
SamplerState amostra : register(s0);
struct VI { float2 pos : POSITION; float2 uv : TEXCOORD0; float2 borda : TEXCOORD1; float alfa : TEXCOORD2; };
struct PI { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; float2 borda : TEXCOORD1; float alfa : TEXCOORD2; };
PI vs(VI i) { PI o; o.pos = float4(i.pos, 0, 1); o.uv = i.uv; o.borda = i.borda; o.alfa = i.alfa; return o; }
float4 ps(PI i) : SV_TARGET {
    float4 c = imagem.Sample(amostra, i.uv);
    float2 d = min(i.borda, 1.0 - i.borda) / max(fwidth(i.borda), 1e-5);
    return c * (saturate(min(d.x, d.y) + 0.5) * i.alfa);
}
"#;

/// Uma ponta de linha da malha.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertice {
    /// Posicao em pixels da area (convertida para o espaco da GPU ao enviar).
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    /// Posicao relativa nas duas direcoes (0..1 dentro da janela) para suavizar a borda.
    pub borda: [f32; 2],
    pub alfa: f32,
}

const MAX_VERTICES: usize = 2 * 512;

struct Dispositivo {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    fabrica: IDXGIFactory2,
    dcomp: IDCompositionDevice,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    amostra: ID3D11SamplerState,
    raster: ID3D11RasterizerState,
    vb: ID3D11Buffer,
}

thread_local! {
    /// Criado na primeira animacao e reaproveitado (compilar os shaders leva ~30 ms).
    static DISPOSITIVO: RefCell<Option<Option<std::rc::Rc<Dispositivo>>>> = const { RefCell::new(None) };
}

fn compilar(entrada: PCSTR, alvo: PCSTR) -> Option<ID3DBlob> {
    let mut codigo = None;
    unsafe { D3DCompile(SHADER.as_ptr().cast(), SHADER.len(), PCSTR::null(), None, None, entrada, alvo, 0, 0, &mut codigo, None) }.ok()?;
    codigo
}

fn bytes(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
}

fn criar_dispositivo() -> Option<Dispositivo> {
    unsafe {
        let mut device = None;
        let mut ctx = None;
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx)).ok()?;
        let (device, ctx): (ID3D11Device, ID3D11DeviceContext) = (device?, ctx?);
        let dxgi: IDXGIDevice = device.cast().ok()?;
        let fabrica: IDXGIFactory2 = dxgi.GetAdapter().ok()?.GetParent().ok()?;
        let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi).ok()?;
        let (vsb, psb) = (compilar(s!("vs"), s!("vs_4_0"))?, compilar(s!("ps"), s!("ps_4_0"))?);
        let mut vs = None;
        device.CreateVertexShader(bytes(&vsb), None, Some(&mut vs)).ok()?;
        let mut ps = None;
        device.CreatePixelShader(bytes(&psb), None, Some(&mut ps)).ok()?;
        let campo = |nome: PCSTR, indice: u32, formato: DXGI_FORMAT, deslocamento: u32| D3D11_INPUT_ELEMENT_DESC {
            SemanticName: nome,
            SemanticIndex: indice,
            Format: formato,
            InputSlot: 0,
            AlignedByteOffset: deslocamento,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        };
        let campos = [
            campo(s!("POSITION"), 0, DXGI_FORMAT_R32G32_FLOAT, 0),
            campo(s!("TEXCOORD"), 0, DXGI_FORMAT_R32G32_FLOAT, 8),
            campo(s!("TEXCOORD"), 1, DXGI_FORMAT_R32G32_FLOAT, 16),
            campo(s!("TEXCOORD"), 2, DXGI_FORMAT_R32_FLOAT, 24),
        ];
        let mut layout = None;
        device.CreateInputLayout(&campos, bytes(&vsb), Some(&mut layout)).ok()?;
        let desc_amostra = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_ANISOTROPIC,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            MaxAnisotropy: 8,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        let mut amostra = None;
        device.CreateSamplerState(&desc_amostra, Some(&mut amostra)).ok()?;
        let desc_raster = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ..Default::default() };
        let mut raster = None;
        device.CreateRasterizerState(&desc_raster, Some(&mut raster)).ok()?;
        let desc_vb = D3D11_BUFFER_DESC {
            ByteWidth: (MAX_VERTICES * size_of::<Vertice>()) as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut vb = None;
        device.CreateBuffer(&desc_vb, None, Some(&mut vb)).ok()?;
        Some(Dispositivo { device, ctx, fabrica, dcomp, vs: vs?, ps: ps?, layout: layout?, amostra: amostra?, raster: raster?, vb: vb? })
    }
}

fn dispositivo() -> Option<std::rc::Rc<Dispositivo>> {
    DISPOSITIVO.with(|d| {
        let mut d = d.borrow_mut();
        if d.is_none() {
            let novo = criar_dispositivo().map(std::rc::Rc::new);
            if novo.is_none() {
                crate::config::log("animacoes: sem Direct3D 11, efeitos de janela desligados");
            }
            *d = Some(novo);
        }
        d.clone().flatten()
    })
}

/// Uma animacao na tela: janela sem clique cobrindo `area`, com a imagem ja na GPU.
pub struct Cena {
    hwnd: isize,
    disp: std::rc::Rc<Dispositivo>,
    troca: IDXGISwapChain1,
    _alvo: IDCompositionTarget,
    _visual: IDCompositionVisual,
    rtv: ID3D11RenderTargetView,
    srv: ID3D11ShaderResourceView,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    visivel: bool,
}

impl Drop for Cena {
    fn drop(&mut self) {
        unsafe { wm::DestroyWindow(self.hwnd as _) };
    }
}

impl Cena {
    /// `area` = (x, y, w, h) de tela; `px` = imagem BGRA pre-multiplicada `iw` x `ih`; a janela
    /// fica logo abaixo de `abaixo_de` (a dock), se houver.
    pub fn nova(area: [i32; 4], px: &[u32], iw: u32, ih: u32, abaixo_de: isize) -> Option<Cena> {
        let disp = dispositivo()?;
        let [x, y, w, h] = area;
        if w <= 0 || h <= 0 || w > 16384 || h > 16384 {
            return None;
        }
        static UMA: Once = Once::new();
        UMA.call_once(|| unsafe {
            let nome = wide("TaskbarZ.EfeitoGpu");
            let wc = wm::WNDCLASSW { lpfnWndProc: Some(wm::DefWindowProcW), hInstance: GetModuleHandleW(null()), lpszClassName: nome.as_ptr(), ..std::mem::zeroed() };
            wm::RegisterClassW(&wc);
        });
        unsafe {
            let ex = wm::WS_EX_NOREDIRECTIONBITMAP | wm::WS_EX_LAYERED | wm::WS_EX_TRANSPARENT | wm::WS_EX_TOOLWINDOW | wm::WS_EX_TOPMOST | wm::WS_EX_NOACTIVATE;
            let jan = wm::CreateWindowExW(ex, wide("TaskbarZ.EfeitoGpu").as_ptr(), null(), wm::WS_POPUP, x, y, w, h, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            if jan.is_null() {
                return None;
            }
            // Layered + transparente = o mouse passa direto; alfa 255 deixa o conteudo da GPU aparecer.
            wm::SetLayeredWindowAttributes(jan, 0, 255, wm::LWA_ALPHA);
            let cena = (|| -> Option<Cena> {
                let d = &disp;
                let desc = DXGI_SWAP_CHAIN_DESC1 {
                    Width: w as u32,
                    Height: h as u32,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    Scaling: DXGI_SCALING_STRETCH,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                    AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                    ..Default::default()
                };
                let troca = d.fabrica.CreateSwapChainForComposition(&d.device, &desc, None).ok()?;
                let alvo = d.dcomp.CreateTargetForHwnd(HWND(jan), true).ok()?;
                let visual = d.dcomp.CreateVisual().ok()?;
                visual.SetContent(&troca).ok()?;
                alvo.SetRoot(&visual).ok()?;
                d.dcomp.Commit().ok()?;
                let fundo: ID3D11Texture2D = troca.GetBuffer(0).ok()?;
                let mut rtv = None;
                d.device.CreateRenderTargetView(&fundo, None, Some(&mut rtv)).ok()?;
                // A imagem com a cadeia inteira de mipmaps (a GPU gera os menores).
                let desc_tex = D3D11_TEXTURE2D_DESC {
                    Width: iw,
                    Height: ih,
                    MipLevels: 0,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
                };
                let mut tex = None;
                d.device.CreateTexture2D(&desc_tex, None, Some(&mut tex)).ok()?;
                let tex: ID3D11Texture2D = tex?;
                d.ctx.UpdateSubresource(&tex, 0, None, px.as_ptr().cast(), iw * 4, 0);
                let mut srv = None;
                d.device.CreateShaderResourceView(&tex, None, Some(&mut srv)).ok()?;
                let srv: ID3D11ShaderResourceView = srv?;
                d.ctx.GenerateMips(&srv);
                Some(Cena { hwnd: jan as isize, disp: disp.clone(), troca, _alvo: alvo, _visual: visual, rtv: rtv?, srv, x: x as f32, y: y as f32, w: w as f32, h: h as f32, visivel: false })
            })();
            if cena.is_none() {
                wm::DestroyWindow(jan);
                // Driver atualizado ou GPU reiniciada: a proxima animacao cria outro dispositivo.
                if disp.device.GetDeviceRemovedReason().is_err() {
                    DISPOSITIVO.with(|d| *d.borrow_mut() = None);
                }
                return None;
            }
            // Logo abaixo da dock: a janela entra "atras" do icone, como no macOS.
            let depois = if abaixo_de != 0 { abaixo_de as _ } else { wm::HWND_TOPMOST };
            wm::SetWindowPos(jan, depois, 0, 0, 0, 0, wm::SWP_NOMOVE | wm::SWP_NOSIZE | wm::SWP_NOACTIVATE);
            cena
        }
    }

    /// Desenha a malha (tiras de triangulos; posicoes em pixels de tela).
    pub fn desenhar(&mut self, malha: &[Vertice]) {
        let d = &self.disp;
        let n = malha.len().min(MAX_VERTICES);
        unsafe {
            let ctx = &d.ctx;
            ctx.ClearRenderTargetView(&self.rtv, &[0.0; 4]);
            if n >= 3 {
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                if ctx.Map(&d.vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).is_ok() {
                    let destino = std::slice::from_raw_parts_mut(m.pData as *mut Vertice, n);
                    for (v, o) in destino.iter_mut().zip(malha) {
                        *v = Vertice { pos: [(o.pos[0] - self.x) / self.w * 2.0 - 1.0, 1.0 - (o.pos[1] - self.y) / self.h * 2.0], ..*o };
                    }
                    ctx.Unmap(&d.vb, 0);
                    let passo = size_of::<Vertice>() as u32;
                    ctx.IASetVertexBuffers(0, 1, Some(&Some(d.vb.clone())), Some(&passo), Some(&0));
                    ctx.IASetInputLayout(&d.layout);
                    ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
                    ctx.VSSetShader(&d.vs, None);
                    ctx.PSSetShader(&d.ps, None);
                    ctx.PSSetShaderResources(0, Some(&[Some(self.srv.clone())]));
                    ctx.PSSetSamplers(0, Some(&[Some(d.amostra.clone())]));
                    ctx.RSSetState(&d.raster);
                    ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: self.w, Height: self.h, MinDepth: 0.0, MaxDepth: 1.0 }]));
                    ctx.OMSetRenderTargets(Some(&[Some(self.rtv.clone())]), None);
                    ctx.Draw(n as u32, 0);
                }
            }
            let _ = self.troca.Present(0, DXGI_PRESENT(0));
            if !self.visivel {
                wm::ShowWindow(self.hwnd as _, wm::SW_SHOWNOACTIVATE);
                self.visivel = true;
            }
        }
    }
}
