//! Thread de fundo para o que e lento ou bloqueante: radios (Wi-Fi/Bluetooth via WinRT),
//! a midia tocando agora (GSMTC) e o brilho DDC/CI de monitores externos (~50 ms por chamada).
//! A barra le um retrato pronto e manda pedidos; nada disso trava a interface.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Gerente,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows_sys::Win32::Devices::Display::*;

#[derive(Clone, Debug, Default)]
pub struct Midia {
    pub titulo: String,
    pub artista: String,
    pub tocando: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Retrato {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub midia: Option<Midia>,
    /// (hmonitor, brilho 0..100) — None = monitor sem DDC/CI.
    pub brilho: Vec<(isize, Option<u32>)>,
    pub redes: Vec<super::sem_fio::RedeWifi>,
    pub buscando_redes: bool,
    pub dispositivos: Vec<super::sem_fio::DispBt>,
    pub buscando_bt: bool,
}

#[derive(Debug)]
pub enum Pedido {
    Atualizar,
    AlternarWifi,
    AlternarBluetooth,
    LerBrilho(Vec<isize>),
    DefinirBrilho(isize, u32),
    TocarPausar,
    Proxima,
    Anterior,
    /// Lista as redes Wi-Fi (a do cache na hora e, depois, a de um scan novo).
    BuscarRedes,
    ConectarWifi(String),
    /// Lista os pareados na hora e procura os proximos.
    BuscarBluetooth,
}

static RETRATO: Mutex<Option<Retrato>> = Mutex::new(None);
static FILA: OnceLock<Mutex<Sender<Pedido>>> = OnceLock::new();

pub fn retrato() -> Retrato {
    RETRATO.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// So o estado do Bluetooth (a barra olha a cada 500 ms: sem copiar as listas do retrato).
pub fn bluetooth() -> Option<bool> {
    RETRATO.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.bluetooth
}

fn alterar(f: impl FnOnce(&mut Retrato)) {
    let mut g = RETRATO.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Retrato::default));
}

pub fn pedir(p: Pedido) {
    if let Some(tx) = FILA.get() {
        let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(p);
    }
}

/// `acordar` e chamado (de outra thread) quando o retrato muda.
pub fn iniciar(acordar: impl Fn() + Send + Sync + Clone + 'static) {
    let (tx, rx) = channel();
    if FILA.set(Mutex::new(tx)).is_err() {
        return;
    }
    std::thread::Builder::new().name("sistema-assinc".into()).spawn(move || laco(rx, acordar)).ok();
}

fn laco(rx: Receiver<Pedido>, acordar: impl Fn() + Send + Clone + 'static) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let _ = Radio::RequestAccessAsync().and_then(|a| a.get());
    atualizar();
    acordar();
    let mut fila = VecDeque::new();
    loop {
        let pedido = match fila.pop_front().map_or_else(|| rx.recv_timeout(Duration::from_secs(3)), Ok) {
            Ok(p) => p,
            Err(RecvTimeoutError::Timeout) => Pedido::Atualizar,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        match pedido {
            Pedido::Atualizar => atualizar(),
            // Ligou o radio com o menu aberto: ja lista as redes / dispositivos.
            Pedido::AlternarWifi => {
                alternar_radio(RadioKind::WiFi);
                buscar(acordar.clone(), |r| &mut r.buscando_redes, super::sem_fio::redes, |r, v| r.redes = v);
            }
            Pedido::AlternarBluetooth => {
                alternar_radio(RadioKind::Bluetooth);
                buscar(acordar.clone(), |r| &mut r.buscando_bt, super::sem_fio::bluetooth, |r, v| r.dispositivos = v);
            }
            Pedido::LerBrilho(mons) => {
                let v = mons.into_iter().map(|m| (m, ler_brilho(m))).collect();
                alterar(|r| r.brilho = v);
            }
            Pedido::DefinirBrilho(m, v) => {
                // Arrastar o slider gera dezenas de pedidos: aplica so o ultimo de cada monitor.
                let mut valores = vec![(m, v)];
                while let Ok(p) = rx.try_recv() {
                    match p {
                        Pedido::DefinirBrilho(m, v) => {
                            valores.retain(|x| x.0 != m);
                            valores.push((m, v));
                        }
                        p => fila.push_back(p),
                    }
                }
                for (m, v) in valores {
                    definir_brilho(m, v);
                    alterar(|r| {
                        if let Some(b) = r.brilho.iter_mut().find(|b| b.0 == m) {
                            b.1 = Some(v);
                        }
                    });
                }
            }
            Pedido::BuscarRedes => buscar(acordar.clone(), |r| &mut r.buscando_redes, super::sem_fio::redes, |r, v| r.redes = v),
            Pedido::BuscarBluetooth => buscar(acordar.clone(), |r| &mut r.buscando_bt, super::sem_fio::bluetooth, |r, v| r.dispositivos = v),
            Pedido::ConectarWifi(perfil) => {
                let ok = super::sem_fio::conectar(&perfil);
                crate::config::log(&format!("wifi conectar {perfil:?}: {ok}"));
                // Relista (a rede conectada sobe para o topo do menu).
                buscar(acordar.clone(), |r| &mut r.buscando_redes, super::sem_fio::redes, |r, v| r.redes = v);
            }
            Pedido::TocarPausar | Pedido::Proxima | Pedido::Anterior => {
                controlar_midia(&pedido);
                std::thread::sleep(Duration::from_millis(250));
                atualizar();
            }
        }
        acordar();
    }
}

/// Busca lenta (scan) numa thread propria, para nao travar volume e brilho: publica o resultado
/// rapido (cache/pareados) na hora e o completo quando terminar. Uma busca de cada tipo por vez.
fn buscar<T: Send + 'static>(acordar: impl Fn() + Send + 'static, flag: fn(&mut Retrato) -> &mut bool, obter: fn(bool) -> T, gravar: fn(&mut Retrato, T)) {
    let mut ja = false;
    alterar(|r| ja = std::mem::replace(flag(r), true));
    if ja {
        return;
    }
    std::thread::spawn(move || {
        for completo in [false, true] {
            let v = obter(completo);
            alterar(|r| {
                gravar(r, v);
                if completo {
                    *flag(r) = false;
                }
            });
            acordar();
        }
    });
}

fn atualizar() {
    let (wifi, bt) = estado_radios();
    let midia = ler_midia();
    alterar(|r| {
        r.wifi = wifi;
        r.bluetooth = bt;
        r.midia = midia;
    });
}

fn estado_radios() -> (Option<bool>, Option<bool>) {
    let mut wifi = None;
    let mut bt = None;
    let res = Radio::GetRadiosAsync().and_then(|a| a.get());
    static LOGADO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGADO.swap(true, std::sync::atomic::Ordering::SeqCst) {
        match &res {
            Ok(l) => crate::config::log(&format!(
                "radios: {:?}",
                l.into_iter().map(|r| format!("{:?}={:?}", r.Kind().map(|k| k.0), r.State().map(|s| s.0))).collect::<Vec<_>>()
            )),
            Err(e) => crate::config::log(&format!("radios indisponiveis: {e}")),
        }
    }
    if let Ok(lista) = res {
        for r in lista {
            let ligado = r.State().map(|s| s == RadioState::On).ok();
            match r.Kind() {
                Ok(RadioKind::WiFi) => wifi = wifi.or(ligado),
                Ok(RadioKind::Bluetooth) => bt = bt.or(ligado),
                _ => {}
            }
        }
    }
    // Sem nada na lista geral (comum em apps sem pacote): pergunta ao adaptador Bluetooth.
    if bt.is_none()
        && let Some(r) = radio_bluetooth()
    {
        bt = r.State().map(|s| s == RadioState::On).ok();
    }
    (wifi, bt)
}

fn radio_bluetooth() -> Option<Radio> {
    let a = windows::Devices::Bluetooth::BluetoothAdapter::GetDefaultAsync().ok()?.get().ok()?;
    a.GetRadioAsync().ok()?.get().ok()
}

fn alternar_radio(tipo: RadioKind) {
    if tipo == RadioKind::Bluetooth
        && let Some(r) = radio_bluetooth()
    {
        let novo = if r.State().ok() == Some(RadioState::On) { RadioState::Off } else { RadioState::On };
        let res = r.SetStateAsync(novo).and_then(|a| a.get());
        crate::config::log(&format!("bluetooth -> {:?}: {:?}", novo.0, res.map(|s| s.0)));
        atualizar();
        return;
    }
    if let Ok(lista) = Radio::GetRadiosAsync().and_then(|a| a.get()) {
        for r in lista {
            if r.Kind().ok() == Some(tipo) {
                let novo = if r.State().ok() == Some(RadioState::On) { RadioState::Off } else { RadioState::On };
                let _ = r.SetStateAsync(novo).and_then(|a| a.get());
            }
        }
    }
    atualizar();
}

fn ler_midia() -> Option<Midia> {
    let g = Gerente::RequestAsync().ok()?.get().ok()?;
    let s = g.GetCurrentSession().ok()?;
    let p = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let tocando = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map(|st| st == Status::Playing).unwrap_or(false);
    Some(Midia {
        titulo: p.Title().map(|t| t.to_string()).unwrap_or_default(),
        artista: p.Artist().map(|t| t.to_string()).unwrap_or_default(),
        tocando,
    })
}

fn controlar_midia(p: &Pedido) {
    let Some(s) = Gerente::RequestAsync().ok().and_then(|a| a.get().ok()).and_then(|g| g.GetCurrentSession().ok()) else {
        // Sem sessao GSMTC: a tecla de midia ainda serve para players antigos.
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        super::teclas(&[match p {
            Pedido::Proxima => VK_MEDIA_NEXT_TRACK,
            Pedido::Anterior => VK_MEDIA_PREV_TRACK,
            _ => VK_MEDIA_PLAY_PAUSE,
        }]);
        return;
    };
    let _ = match p {
        Pedido::Proxima => s.TrySkipNextAsync().and_then(|a| a.get()),
        Pedido::Anterior => s.TrySkipPreviousAsync().and_then(|a| a.get()),
        _ => s.TryTogglePlayPauseAsync().and_then(|a| a.get()),
    };
}

fn fisicos(hmon: isize) -> Vec<PHYSICAL_MONITOR> {
    let mut n = 0u32;
    unsafe {
        if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon as _, &mut n) == 0 || n == 0 {
            return Vec::new();
        }
        let mut v = vec![std::mem::zeroed::<PHYSICAL_MONITOR>(); n as usize];
        if GetPhysicalMonitorsFromHMONITOR(hmon as _, n, v.as_mut_ptr()) == 0 {
            return Vec::new();
        }
        v
    }
}

fn ler_brilho(hmon: isize) -> Option<u32> {
    let v = fisicos(hmon);
    let mut res = None;
    for m in &v {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if unsafe { GetMonitorBrightness(m.hPhysicalMonitor, &mut min, &mut cur, &mut max) } != 0 && max > min {
            res = Some((cur - min) * 100 / (max - min));
            break;
        }
    }
    if !v.is_empty() {
        unsafe { DestroyPhysicalMonitors(v.len() as u32, v.as_ptr()) };
    }
    res
}

fn definir_brilho(hmon: isize, valor: u32) {
    let v = fisicos(hmon);
    for m in &v {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 100u32);
        unsafe {
            if GetMonitorBrightness(m.hPhysicalMonitor, &mut min, &mut cur, &mut max) != 0 {
                SetMonitorBrightness(m.hPhysicalMonitor, min + (max - min) * valor.min(100) / 100);
            }
        }
    }
    if !v.is_empty() {
        unsafe { DestroyPhysicalMonitors(v.len() as u32, v.as_ptr()) };
    }
}
