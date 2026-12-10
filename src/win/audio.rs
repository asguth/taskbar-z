//! Core Audio: volume e mudo da saida padrao, mudo do microfone, lista de saidas e troca da
//! saida padrao (IPolicyConfig: nao documentado, mas e o que o proprio painel de som usa).

use std::ffi::c_void;

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, EDataFlow, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, interface};

#[derive(Clone, Debug)]
pub struct Saida {
    pub id: String,
    pub nome: String,
    pub padrao: bool,
}

fn enumerador() -> Option<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
}

fn padrao(fluxo: EDataFlow) -> Option<IMMDevice> {
    unsafe { enumerador()?.GetDefaultAudioEndpoint(fluxo, eConsole).ok() }
}

fn volume_de(fluxo: EDataFlow) -> Option<IAudioEndpointVolume> {
    unsafe { padrao(fluxo)?.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok() }
}

/// (volume 0..1, mudo)
pub fn volume() -> Option<(f32, bool)> {
    let v = volume_de(eRender)?;
    unsafe { Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool())) }
}

pub fn definir_volume(nivel: f32) {
    if let Some(v) = volume_de(eRender) {
        unsafe {
            let _ = v.SetMasterVolumeLevelScalar(nivel.clamp(0.0, 1.0), std::ptr::null());
            if nivel > 0.0 {
                let _ = v.SetMute(false, std::ptr::null());
            }
        }
    }
}

pub fn alternar_mudo() {
    if let Some(v) = volume_de(eRender) {
        unsafe {
            let m = v.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let _ = v.SetMute(!m, std::ptr::null());
        }
    }
}

pub fn microfone_mudo() -> Option<bool> {
    let v = volume_de(eCapture)?;
    unsafe { v.GetMute().ok().map(|b| b.as_bool()) }
}

pub fn alternar_microfone() {
    if let Some(v) = volume_de(eCapture) {
        unsafe {
            let m = v.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let _ = v.SetMute(!m, std::ptr::null());
        }
    }
}

fn id(d: &IMMDevice) -> Option<String> {
    unsafe {
        let p = d.GetId().ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    }
}

fn nome(d: &IMMDevice) -> Option<String> {
    unsafe {
        let loja = d.OpenPropertyStore(STGM_READ).ok()?;
        let v = loja.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let p = PropVariantToStringAlloc(&v).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    }
}

pub fn saidas() -> Vec<Saida> {
    let Some(e) = enumerador() else { return Vec::new() };
    let padrao_id = padrao(eRender).and_then(|d| id(&d)).unwrap_or_default();
    let mut v = Vec::new();
    unsafe {
        let Ok(col) = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return v };
        let n = col.GetCount().unwrap_or(0);
        for i in 0..n {
            if let Ok(d) = col.Item(i)
                && let (Some(i), Some(nm)) = (id(&d), nome(&d))
            {
                v.push(Saida { padrao: i == padrao_id, id: i, nome: nm });
            }
        }
    }
    v
}

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn GetMixFormat(&self, a: PCWSTR, b: *mut *mut c_void) -> HRESULT;
    fn GetDeviceFormat(&self, a: PCWSTR, b: i32, c: *mut *mut c_void) -> HRESULT;
    fn ResetDeviceFormat(&self, a: PCWSTR) -> HRESULT;
    fn SetDeviceFormat(&self, a: PCWSTR, b: *mut c_void, c: *mut c_void) -> HRESULT;
    fn GetProcessingPeriod(&self, a: PCWSTR, b: i32, c: *mut i64, d: *mut i64) -> HRESULT;
    fn SetProcessingPeriod(&self, a: PCWSTR, b: *mut i64) -> HRESULT;
    fn GetShareMode(&self, a: PCWSTR, b: *mut c_void) -> HRESULT;
    fn SetShareMode(&self, a: PCWSTR, b: *mut c_void) -> HRESULT;
    fn GetPropertyValue(&self, a: PCWSTR, b: *const c_void, c: *mut c_void) -> HRESULT;
    fn SetPropertyValue(&self, a: PCWSTR, b: *const c_void, c: *const c_void) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: i32) -> HRESULT;
    fn SetEndpointVisibility(&self, a: PCWSTR, b: i32) -> HRESULT;
}

const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// Torna `id` a saida padrao (console, multimidia e comunicacao).
pub fn definir_saida(id: &str) {
    let w = super::wide(id);
    unsafe {
        if let Ok(pc) = CoCreateInstance::<_, IPolicyConfig>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) {
            for papel in 0..3 {
                let _ = pc.SetDefaultEndpoint(PCWSTR(w.as_ptr()), papel);
            }
        }
    }
}
