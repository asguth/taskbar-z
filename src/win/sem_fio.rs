//! Redes Wi-Fi por perto (WLAN API) e dispositivos Bluetooth (pareados e, numa busca, os
//! proximos). Tudo bloqueante: chame de uma thread de fundo.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Devices::Bluetooth::*;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::WiFi::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RedeWifi {
    pub ssid: String,
    /// 0..100
    pub sinal: u32,
    pub protegida: bool,
    pub conectada: bool,
    /// Perfil salvo (vazio = nunca conectou: precisa da senha no painel do Windows).
    pub perfil: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DispBt {
    pub nome: String,
    pub conectado: bool,
    pub pareado: bool,
    /// Class of Device (major em bits 8..12).
    pub classe: u32,
}

fn texto(u: &[u16]) -> String {
    String::from_utf16_lossy(&u[..u.iter().position(|&c| c == 0).unwrap_or(u.len())])
}

/// Abre a WLAN e roda `f` em cada interface Wi-Fi.
fn com_interfaces<T>(mut f: impl FnMut(HANDLE, &windows_sys::core::GUID) -> Option<T>) -> Option<T> {
    unsafe {
        let (mut versao, mut h) = (0u32, null_mut());
        if WlanOpenHandle(2, null(), &mut versao, &mut h) != 0 {
            return None;
        }
        let mut lista: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        let mut res = None;
        if WlanEnumInterfaces(h, null(), &mut lista) == 0 && !lista.is_null() {
            let n = (*lista).dwNumberOfItems as usize;
            let itens = std::slice::from_raw_parts((*lista).InterfaceInfo.as_ptr(), n);
            for i in itens {
                if let Some(v) = f(h, &i.InterfaceGuid) {
                    res = Some(v);
                    break;
                }
            }
            WlanFreeMemory(lista as _);
        }
        WlanCloseHandle(h, null());
        res
    }
}

/// Redes visiveis agora (uma por SSID, a de sinal mais forte), da mais forte para a mais fraca.
/// `escanear` pede uma busca nova antes e espera ela terminar (alguns segundos).
pub fn redes(escanear: bool) -> Vec<RedeWifi> {
    let mut v: Vec<RedeWifi> = Vec::new();
    com_interfaces(|h, guid| unsafe {
        if escanear {
            WlanScan(h, guid, null(), null(), null());
            // O Windows avisa o fim do scan por notificacao; 4 s cobrem todo adaptador.
            std::thread::sleep(std::time::Duration::from_secs(4));
        }
        let mut lista: *mut WLAN_AVAILABLE_NETWORK_LIST = null_mut();
        if WlanGetAvailableNetworkList(h, guid, 0, null(), &mut lista) != 0 || lista.is_null() {
            return None::<()>;
        }
        let n = (*lista).dwNumberOfItems as usize;
        for r in std::slice::from_raw_parts((*lista).Network.as_ptr(), n) {
            let len = (r.dot11Ssid.uSSIDLength as usize).min(32);
            let ssid = String::from_utf8_lossy(&r.dot11Ssid.ucSSID[..len]).to_string();
            if ssid.is_empty() {
                continue; // rede oculta
            }
            let nova = RedeWifi {
                ssid,
                sinal: r.wlanSignalQuality,
                protegida: r.bSecurityEnabled != 0,
                conectada: r.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                perfil: texto(&r.strProfileName),
            };
            match v.iter_mut().find(|x| x.ssid == nova.ssid) {
                Some(x) => {
                    x.sinal = x.sinal.max(nova.sinal);
                    x.conectada |= nova.conectada;
                    if x.perfil.is_empty() {
                        x.perfil = nova.perfil;
                    }
                }
                None => v.push(nova),
            }
        }
        WlanFreeMemory(lista as _);
        None::<()>
    });
    v.sort_by(|a, b| b.conectada.cmp(&a.conectada).then(b.sinal.cmp(&a.sinal)));
    v
}

/// Conecta usando o perfil salvo. false = nao deu (sem adaptador ou perfil).
pub fn conectar(perfil: &str) -> bool {
    let nome = super::wide(perfil);
    com_interfaces(|h, guid| unsafe {
        let p = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: nome.as_ptr(),
            pDot11Ssid: null_mut(),
            pDesiredBssidList: null_mut(),
            dot11BssType: dot11_BSS_type_any,
            dwFlags: 0,
        };
        (WlanConnect(h, guid, &p, null()) == 0).then_some(true)
    })
    .unwrap_or(false)
}

/// Dispositivos Bluetooth: os pareados/conectados e, com `buscar`, os que estao por perto
/// (a busca leva uns 5 s).
pub fn bluetooth(buscar: bool) -> Vec<DispBt> {
    let mut v = Vec::new();
    unsafe {
        let p = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: 1,
            fReturnRemembered: 1,
            fReturnUnknown: buscar as i32,
            fReturnConnected: 1,
            fIssueInquiry: buscar as i32,
            cTimeoutMultiplier: if buscar { 4 } else { 0 },
            hRadio: null_mut(),
        };
        let mut info: BLUETOOTH_DEVICE_INFO = std::mem::zeroed();
        info.dwSize = size_of::<BLUETOOTH_DEVICE_INFO>() as u32;
        let h = BluetoothFindFirstDevice(&p, &mut info);
        if h.is_null() {
            return v;
        }
        loop {
            let nome = texto(&info.szName);
            if !nome.is_empty() && !v.iter().any(|d: &DispBt| d.nome == nome) {
                v.push(DispBt { nome, conectado: info.fConnected != 0, pareado: info.fRemembered != 0 || info.fAuthenticated != 0, classe: info.ulClassofDevice });
            }
            if BluetoothFindNextDevice(h, &mut info) == 0 {
                break;
            }
        }
        BluetoothFindDeviceClose(h);
    }
    v.sort_by(|a, b| b.conectado.cmp(&a.conectado).then(b.pareado.cmp(&a.pareado)).then(a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
    v
}

/// Icone da Phosphor para a classe do dispositivo.
pub fn icone_bt(classe: u32) -> &'static str {
    match (classe >> 8) & 0x1F {
        1 => "laptop",
        4 => "headphones",
        5 if classe & 0x40 != 0 => "keyboard",
        5 if classe & 0x80 != 0 => "mouse-simple",
        6 => "printer",
        _ => "bluetooth",
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn icone_pela_classe() {
        assert_eq!(icone_bt(0x240404), "headphones"); // fone (audio/video)
        assert_eq!(icone_bt(0x002540), "keyboard");
        assert_eq!(icone_bt(0x002580), "mouse-simple");
        assert_eq!(icone_bt(0x5a020c), "bluetooth"); // celular
    }
}
