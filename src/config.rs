//! `%AppData%\TaskbarZ\config.json`: tudo que a tela de configuracoes edita e a barra le.
//! Campo faltando cai no padrao, entao config de versao antiga continua valendo.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tema {
    Claro,
    Escuro,
    /// Escuro das 18h as 7h.
    Auto,
    SeguirSistema,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Comportamento {
    /// Reserva espaco na tela (AppBar): janelas maximizadas param antes da barra.
    Fixa,
    /// Some e volta quando o mouse encosta na borda.
    AutoOcultar,
    /// Sempre visivel por cima das janelas, sem reservar espaco.
    Sobreposta,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Monitores {
    Todos,
    Principal,
    /// So os listados em `monitores_escolhidos` (nome do dispositivo, ex. \\.\DISPLAY2).
    Escolhidos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lado {
    Inferior,
    Esquerda,
    Direita,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EstiloBarra {
    /// Vidro de ponta a ponta, colado no topo.
    LarguraTotal,
    /// Capsula de vidro solta do topo.
    Flutuante,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aparencia {
    pub tema: Tema,
    /// 0..1: quanto do fundo aparece atraves do vidro (1 = vidro limpo).
    pub transparencia: f32,
    /// Desfoque real do DWM atras do vidro.
    pub desfoque: bool,
    /// 0..1: forca do aro especular (o brilho de borda do Liquid Glass).
    pub brilho_borda: f32,
    /// Matiz do vidro [r,g,b].
    pub tinta: [u8; 3],
    /// 0..1: quanto da tinta entra no vidro.
    pub forca_tinta: f32,
    /// Cor de destaque (selecao, controles ligados).
    pub destaque: [u8; 3],
    pub animacoes: bool,
}

impl Default for Aparencia {
    fn default() -> Self {
        Self {
            tema: Tema::SeguirSistema,
            transparencia: 0.72,
            desfoque: true,
            brilho_borda: 0.85,
            tinta: [255, 255, 255],
            forca_tinta: 0.0,
            destaque: [0x0A, 0x84, 0xFF],
            animacoes: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarraMenus {
    pub ativa: bool,
    pub monitores: Monitores,
    pub monitores_escolhidos: Vec<String>,
    pub comportamento: Comportamento,
    pub estilo: EstiloBarra,
    pub altura: u32,
    pub tamanho_fonte: f32,
    pub mostrar_menus_app: bool,
    /// Usa o menu Win32 de verdade do app em foco quando ele tiver um.
    pub menus_nativos: bool,
    pub ocultar_tela_cheia: bool,
    pub item_rede: bool,
    pub item_monitor: bool,
    pub item_energia: bool,
    pub item_volume: bool,
    pub item_bandeja: bool,
    pub item_teclado: bool,
    pub item_busca: bool,
    pub item_central: bool,
    pub item_mouse_hider: bool,
    pub relogio_24h: bool,
    pub relogio_segundos: bool,
    pub relogio_data: bool,
    pub relogio_dia_semana: bool,
}

impl Default for BarraMenus {
    fn default() -> Self {
        Self {
            ativa: true,
            monitores: Monitores::Todos,
            monitores_escolhidos: Vec::new(),
            comportamento: Comportamento::Fixa,
            estilo: EstiloBarra::LarguraTotal,
            altura: 32,
            tamanho_fonte: 13.0,
            mostrar_menus_app: true,
            menus_nativos: true,
            ocultar_tela_cheia: true,
            item_rede: true,
            item_monitor: true,
            item_energia: true,
            item_volume: true,
            item_bandeja: true,
            item_teclado: true,
            item_busca: true,
            item_central: true,
            item_mouse_hider: false,
            relogio_24h: true,
            relogio_segundos: false,
            relogio_data: false,
            relogio_dia_semana: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dock {
    pub ativa: bool,
    pub monitores: Monitores,
    pub monitores_escolhidos: Vec<String>,
    pub lado: Lado,
    pub comportamento: Comportamento,
    pub tamanho_icone: u32,
    pub ampliacao: bool,
    /// Fator maximo da lupa (1.0..2.5).
    pub fator_ampliacao: f32,
    pub espaco: u32,
    /// Distancia da borda da tela.
    pub margem: u32,
    pub raio: u32,
    pub mostrar_iniciar: bool,
    pub mostrar_abertos: bool,
    pub mostrar_lixeira: bool,
    pub mostrar_indicadores: bool,
    pub mostrar_nomes: bool,
    /// Titulo das janelas em cima das miniaturas ao vivo.
    pub titulos_previa: bool,
    pub travar_icones: bool,
    pub clique_minimiza: bool,
    /// Abertos so do monitor da dock (bom em multi-monitor).
    pub apenas_janelas_do_monitor: bool,
    pub ocultar_tela_cheia: bool,
    pub atraso_mostrar_ms: u32,
    pub atraso_ocultar_ms: u32,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            ativa: true,
            monitores: Monitores::Todos,
            monitores_escolhidos: Vec::new(),
            lado: Lado::Inferior,
            comportamento: Comportamento::AutoOcultar,
            tamanho_icone: 48,
            ampliacao: true,
            fator_ampliacao: 1.6,
            espaco: 8,
            margem: 8,
            raio: 24,
            mostrar_iniciar: true,
            mostrar_abertos: true,
            mostrar_lixeira: true,
            mostrar_indicadores: true,
            mostrar_nomes: true,
            titulos_previa: true,
            travar_icones: false,
            clique_minimiza: true,
            apenas_janelas_do_monitor: false,
            ocultar_tela_cheia: true,
            atraso_mostrar_ms: 120,
            atraso_ocultar_ms: 450,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fixado {
    /// .exe, .lnk ou qualquer coisa que o ShellExecute abra.
    pub caminho: String,
    pub nome: String,
    /// Exe de destino em minusculas: e por ele que a janela aberta casa com o icone.
    pub exe: String,
    #[serde(default)]
    pub separador: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseHider {
    pub ativo: bool,
    pub segundos: u32,
    pub atalho: String,
}

impl Default for MouseHider {
    fn default() -> Self {
        Self { ativo: false, segundos: 5, atalho: "Ctrl+Alt+H".into() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EfeitoExplorer {
    /// Acrilico (desfoque + matiz), o padrao do Translucent Explorer11.
    Acrilico,
    Mica,
    MicaAlt,
}

/// Tema proprio do Taskbar Z para o Explorador de Arquivos (aplicado pelo DWM, sem mods).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExplorerTema {
    pub ativo: bool,
    pub efeito: EfeitoExplorer,
    pub escuro: bool,
    /// Cantos arredondados do Windows 11 (redondos ou mais discretos).
    pub cantos_redondos: bool,
    /// Borda fina translucida no lugar da borda colorida do Windows.
    pub borda_vidro: bool,
    // Lidos pela DLL do tema dentro do Explorer (explorer-tap):
    /// Abas, endereco, faixa de comandos, Inicio, Galeria e detalhes sem fundo.
    pub barras_transparentes: bool,
    /// Vidro continua quando a janela perde o foco.
    pub vidro_sem_foco: bool,
    /// Selecao e hover da lateral em pilula translucida.
    pub pilula_lateral: bool,
    /// Cabecalho das colunas (Nome, Data...) em vidro.
    pub cabecalho_vidro: bool,
    /// Sem a faixa escura entre a lateral e a lista.
    pub divisoria_oculta: bool,
    /// Forca das pilulas de selecao, em % (100 = padrao).
    pub intensidade_selecao: u32,
}

impl Default for ExplorerTema {
    fn default() -> Self {
        Self {
            ativo: false,
            efeito: EfeitoExplorer::Acrilico,
            escuro: true,
            cantos_redondos: true,
            borda_vidro: true,
            barras_transparentes: true,
            vidro_sem_foco: true,
            pilula_lateral: true,
            cabecalho_vidro: true,
            divisoria_oculta: true,
            intensidade_selecao: 100,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub aparencia: Aparencia,
    pub barra: BarraMenus,
    pub dock: Dock,
    pub fixados: Vec<Fixado>,
    pub ocultar_barra_windows: bool,
    pub mouse_hider: MouseHider,
    pub explorer: ExplorerTema,
    /// Procura versoes novas no GitHub e instala sozinho (so na copia instalada).
    pub atualizar_automaticamente: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            aparencia: Aparencia::default(),
            barra: BarraMenus::default(),
            dock: Dock::default(),
            fixados: fixados_padrao(),
            ocultar_barra_windows: true,
            mouse_hider: MouseHider::default(),
            explorer: ExplorerTema::default(),
            atualizar_automaticamente: true,
        }
    }
}

fn fixados_padrao() -> Vec<Fixado> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let mut v = vec![Fixado {
        caminho: format!("{windir}\\explorer.exe"),
        nome: "Explorador de Arquivos".into(),
        exe: format!("{windir}\\explorer.exe").to_lowercase(),
        separador: false,
    }];
    for (caminho, nome) in [
        ("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", "Google Chrome"),
        ("C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe", "Microsoft Edge"),
        ("C:\\Program Files\\BraveSoftware\\Brave-Browser\\Application\\brave.exe", "Brave"),
        ("C:\\Program Files\\Microsoft VS Code\\Code.exe", "Visual Studio Code"),
    ] {
        if std::path::Path::new(caminho).exists() {
            v.push(Fixado { caminho: caminho.into(), nome: nome.into(), exe: caminho.to_lowercase(), separador: false });
        }
    }
    v.push(Fixado {
        caminho: format!("{windir}\\System32\\cmd.exe"),
        nome: "Prompt de Comando".into(),
        exe: format!("{windir}\\system32\\cmd.exe").to_lowercase(),
        separador: false,
    });
    v
}

impl Config {
    pub fn carregar() -> Self {
        if let Err(e) = fs::read_to_string(caminho()) {
            let _ = fs::create_dir_all(pasta_comum());
            let _ = fs::write(pasta_comum().join("diag.txt"), format!("ler {:?}: {e} | APPDATA={:?} USERPROFILE={:?}", caminho(), std::env::var("APPDATA"), std::env::var("USERPROFILE")));
        }
        match fs::read_to_string(caminho()) {
            Ok(texto) => serde_json::from_str::<Config>(texto.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
                log(&format!("config ilegivel, usando padrao: {e}"));
                Config::default()
            }),
            Err(_) => Config::default(),
        }
        .normalizar()
    }

    fn normalizar(mut self) -> Self {
        self.barra.altura = self.barra.altura.clamp(22, 48);
        self.barra.tamanho_fonte = self.barra.tamanho_fonte.clamp(10.0, 18.0);
        self.dock.tamanho_icone = self.dock.tamanho_icone.clamp(24, 128);
        self.dock.fator_ampliacao = self.dock.fator_ampliacao.clamp(1.0, 2.5);
        self.dock.raio = self.dock.raio.min(64);
        self.mouse_hider.segundos = self.mouse_hider.segundos.clamp(1, 3600);
        self.aparencia.transparencia = self.aparencia.transparencia.clamp(0.0, 1.0);
        self
    }

    /// Grava num temporario e renomeia: quem le no meio nunca ve um json pela metade.
    pub fn salvar(&self) {
        let r = fs::create_dir_all(pasta()).and_then(|_| {
            let tmp = pasta().join("config.json.tmp");
            fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
            fs::rename(&tmp, caminho())
        });
        if let Err(e) = r {
            log(&format!("falha ao salvar config: {e}"));
        }
    }
}

/// %AppData%\TaskbarZ do usuario dono do processo. Pergunta ao shell pelo token (e nao pela
/// variavel de ambiente): aberto pelo servico, o ambiente pode ser o do SYSTEM.
pub fn pasta() -> PathBuf {
    static PASTA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PASTA
        .get_or_init(|| {
            use windows_sys::Win32::System::Com::CoTaskMemFree;
            use windows_sys::Win32::UI::Shell::{FOLDERID_RoamingAppData, SHGetKnownFolderPath};
            unsafe {
                let mut p: *mut u16 = std::ptr::null_mut();
                if SHGetKnownFolderPath(&FOLDERID_RoamingAppData, 0, std::ptr::null_mut(), &mut p) == 0 && !p.is_null() {
                    let mut n = 0;
                    while *p.add(n) != 0 {
                        n += 1;
                    }
                    let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
                    CoTaskMemFree(p.cast());
                    return PathBuf::from(s).join("TaskbarZ");
                }
            }
            std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("TaskbarZ")
        })
        .clone()
}

pub fn caminho() -> PathBuf {
    pasta().join("config.json")
}

pub fn modificado() -> Option<std::time::SystemTime> {
    fs::metadata(caminho()).and_then(|m| m.modified()).ok()
}

/// Pasta compartilhada com o servico (que roda como SYSTEM e nao enxerga o AppData do usuario).
pub fn pasta_comum() -> PathBuf {
    std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| "C:\\ProgramData".into()).join("TaskbarZ")
}

pub fn log(mensagem: &str) {
    let _ = (|| -> std::io::Result<()> {
        fs::create_dir_all(pasta())?;
        let caminho = pasta().join("log.txt");
        if fs::metadata(&caminho).is_ok_and(|m| m.len() > 256 * 1024) {
            fs::remove_file(&caminho)?;
        }
        let novo = !caminho.exists();
        let mut arquivo = fs::OpenOptions::new().create(true).append(true).open(&caminho)?;
        if novo {
            arquivo.write_all(b"\xEF\xBB\xBF")?;
        }
        let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        writeln!(arquivo, "{s}  {mensagem}\r")
    })();
}
