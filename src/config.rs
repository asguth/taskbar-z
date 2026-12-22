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

/// Como o icone da dock reage quando o app abre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimacaoAbrir {
    /// Quica como no macOS.
    Quicar,
    Pulsar,
    Balancar,
    Piscar,
    Subir,
    Nenhuma,
}

/// Animacao das janelas (abrir, minimizar e restaurar pela dock), no estilo do macOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EfeitoJanela {
    /// Minimizar entorta a janela para dentro do icone, como o efeito Genio.
    Genio,
    /// Minimizar encolhe a janela inteira ate o icone.
    Escala,
    /// Deixa as animacoes do Windows.
    Nenhum,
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
    /// 0..1: quanto do fundo borrado aparece (o resto e o fundo nitido). 0 = sem desfoque.
    pub forca_desfoque: f32,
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
            forca_desfoque: 1.0,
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
    pub item_bluetooth: bool,
    pub relogio_24h: bool,
    pub relogio_segundos: bool,
    pub relogio_data: bool,
    pub relogio_dia_semana: bool,
    /// Auto-ocultar: quanto o mouse fica na borda antes de a barra descer, e quanto fica fora
    /// antes de ela subir.
    pub atraso_mostrar_ms: u32,
    pub atraso_ocultar_ms: u32,
    /// Ordem dos icones de status, da esquerda para a direita (chaves de `STATUS`).
    pub ordem_status: Vec<String>,
}

/// Icones de status da barra, na ordem padrao (esquerda para a direita).
pub const STATUS: [&str; 9] = ["Rede", "Bluetooth", "Monitor", "Energia", "Volume", "Mouse", "Bandeja", "Teclado", "Central"];

impl BarraMenus {
    /// O interruptor de cada icone de status pela chave.
    pub fn item_status(&mut self, chave: &str) -> Option<&mut bool> {
        Some(match chave {
            "Rede" => &mut self.item_rede,
            "Monitor" => &mut self.item_monitor,
            "Energia" => &mut self.item_energia,
            "Volume" => &mut self.item_volume,
            "Mouse" => &mut self.item_mouse_hider,
            "Bluetooth" => &mut self.item_bluetooth,
            "Bandeja" => &mut self.item_bandeja,
            "Teclado" => &mut self.item_teclado,
            "Central" => &mut self.item_central,
            _ => return None,
        })
    }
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
            item_bluetooth: true,
            relogio_24h: true,
            relogio_segundos: false,
            relogio_data: false,
            relogio_dia_semana: false,
            atraso_mostrar_ms: 80,
            atraso_ocultar_ms: 600,
            ordem_status: STATUS.iter().map(|s| s.to_string()).collect(),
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
    pub animacao_abrir: AnimacaoAbrir,
    pub efeito_janelas: EfeitoJanela,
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
            animacao_abrir: AnimacaoAbrir::Quicar,
            efeito_janelas: EfeitoJanela::Genio,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub aparencia: Aparencia,
    pub barra: BarraMenus,
    pub dock: Dock,
    pub fixados: Vec<Fixado>,
    pub ocultar_barra_windows: bool,
    pub mouse_hider: MouseHider,
    /// Procura versoes novas no GitHub e instala sozinho (so na copia instalada).
    pub atualizar_automaticamente: bool,
    /// Ao abrir, fica so na barra/dock (sem abrir as Preferencias).
    pub iniciar_minimizado: bool,
    /// O tutorial de primeira abertura ja foi visto (ou pulado).
    pub tutorial_visto: bool,
    /// Versao do Taskbar Z que gravou este arquivo (para o backup antes de atualizar).
    pub versao: String,
    /// Idioma da interface (Sistema = o do Windows).
    pub idioma: crate::i18n::Idioma,
    /// "Fixar na barra de tarefas" do Windows tambem fixa (e desafixar desafixa) na dock.
    pub seguir_fixados_windows: bool,
    /// O que estava fixado na barra do Windows na ultima sincronizacao (None = ainda nao
    /// sincronizou: na primeira vez, tudo o que ja estava la entra na dock).
    pub fixados_windows: Option<Vec<String>>,
    /// Recebe tambem as versoes de teste (RC, pre-release no GitHub) antes de sairem.
    pub participar_rc: bool,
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
            atualizar_automaticamente: true,
            iniciar_minimizado: true,
            tutorial_visto: false,
            versao: String::new(),
            idioma: crate::i18n::Idioma::Sistema,
            seguir_fixados_windows: true,
            fixados_windows: None,
            participar_rc: false,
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
        let c = match ler_arquivo() {
            Ok(texto) => ler_tolerante(&texto),
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    log(&format!("config nao pode ser lida, usando padrao: {e}"));
                }
                Config::default()
            }
        }
        .normalizar();
        crate::i18n::definir(c.idioma);
        c
    }

    /// Le um arquivo exportado (backup) e devolve a config, sem gravar.
    pub fn de_arquivo(arquivo: &std::path::Path) -> Result<Self, String> {
        let texto = fs::read_to_string(arquivo).map_err(|e| e.to_string())?;
        let texto = texto.trim_start_matches('\u{feff}');
        serde_json::from_str::<serde_json::Value>(texto).map_err(|e| format!("arquivo invalido: {e}"))?;
        Ok(ler_tolerante(texto).normalizar())
    }

    /// Grava uma copia da config onde o usuario escolher (exportar personalizacoes).
    pub fn exportar(&self, arquivo: &std::path::Path) -> Result<(), String> {
        fs::write(arquivo, serde_json::to_string_pretty(self).unwrap_or_default()).map_err(|e| e.to_string())
    }

    fn normalizar(mut self) -> Self {
        self.barra.altura = self.barra.altura.clamp(22, 48);
        self.barra.tamanho_fonte = self.barra.tamanho_fonte.clamp(10.0, 18.0);
        self.dock.tamanho_icone = self.dock.tamanho_icone.clamp(24, 128);
        self.dock.fator_ampliacao = self.dock.fator_ampliacao.clamp(1.0, 2.5);
        self.dock.raio = self.dock.raio.min(64);
        self.mouse_hider.segundos = self.mouse_hider.segundos.clamp(1, 3600);
        self.aparencia.transparencia = self.aparencia.transparencia.clamp(0.0, 1.0);
        // "Automatico" saiu das opcoes: "Seguir o Windows" ja faz o mesmo papel.
        if self.aparencia.tema == Tema::Auto {
            self.aparencia.tema = Tema::SeguirSistema;
        }
        self.barra.atraso_mostrar_ms = self.barra.atraso_mostrar_ms.min(3000);
        self.barra.atraso_ocultar_ms = self.barra.atraso_ocultar_ms.min(5000);
        self.dock.atraso_mostrar_ms = self.dock.atraso_mostrar_ms.min(3000);
        self.dock.atraso_ocultar_ms = self.dock.atraso_ocultar_ms.min(5000);
        // Ordem dos icones: sem repetidos nem desconhecidos, e o que faltar entra no fim.
        let mut ordem: Vec<String> = Vec::new();
        for k in &self.barra.ordem_status {
            if STATUS.contains(&k.as_str()) && !ordem.contains(k) {
                ordem.push(k.clone());
            }
        }
        for k in STATUS {
            if !ordem.iter().any(|o| o == k) {
                ordem.push(k.to_string());
            }
        }
        self.barra.ordem_status = ordem;
        self
    }

    /// Grava num temporario e renomeia: quem le no meio nunca ve um json pela metade. Antes de
    /// uma versao nova gravar por cima do arquivo de outra, guarda o antigo em backups\.
    pub fn salvar(&self) {
        let mut c = self.clone();
        c.versao = env!("CARGO_PKG_VERSION").into();
        let antigo = match ler_arquivo() {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            // Existe mas esta trancada: o que temos na memoria pode ser o padrao; nao grava por cima.
            Err(e) => return log(&format!("config nao gravada (arquivo inacessivel): {e}")),
        };
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&antigo) {
            let versao = v.get("versao").and_then(|x| x.as_str()).unwrap_or("antiga").to_string();
            if versao != c.versao {
                guardar_backup(&antigo, &format!("antes-de-{}-de-{versao}", c.versao));
            }
        }
        let r = fs::create_dir_all(pasta()).and_then(|_| {
            let tmp = pasta().join("config.json.tmp");
            fs::write(&tmp, serde_json::to_string_pretty(&c).unwrap_or_default())?;
            fs::rename(&tmp, caminho())
        });
        if let Err(e) = r {
            log(&format!("falha ao salvar config: {e}"));
        }
    }
}

/// O texto do config.json. Trancado por outro programa (antivirus, backup) = tenta por 0,5 s.
fn ler_arquivo() -> std::io::Result<String> {
    let mut tentativas = 10;
    loop {
        match fs::read(caminho()) {
            Ok(b) => return Ok(String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound || tentativas == 0 => return Err(e),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
        tentativas -= 1;
    }
}

/// Le o json aproveitando tudo o que der: uma secao que nao casa mais com esta versao (campo
/// com outro tipo, opcao que deixou de existir) volta ao padrao sozinha, sem levar as outras
/// junto. O arquivo original ilegivel fica guardado em backups\.
fn ler_tolerante(texto: &str) -> Config {
    if let Ok(c) = serde_json::from_str::<Config>(texto) {
        return c;
    }
    let Ok(serde_json::Value::Object(lido)) = serde_json::from_str::<serde_json::Value>(texto) else {
        log("config ilegivel, usando padrao (copia guardada em backups)");
        guardar_backup(texto, "ilegivel");
        return Config::default();
    };
    // Uma copia por execucao (o shell rele o arquivo toda vez que ele muda).
    static GUARDADA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !GUARDADA.swap(true, std::sync::atomic::Ordering::SeqCst) {
        guardar_backup(texto, "convertida");
    }
    let mut juntos = serde_json::to_value(Config::default()).unwrap_or_default();
    for (chave, valor) in lido {
        let mut tentativa = juntos.clone();
        tentativa[&chave] = valor.clone();
        if serde_json::from_value::<Config>(tentativa.clone()).is_ok() {
            juntos = tentativa;
            continue;
        }
        // Secao com um campo estranho: campo a campo dentro dela.
        if let serde_json::Value::Object(campos) = valor {
            for (k, v) in campos {
                let mut t = juntos.clone();
                t[&chave][&k] = v;
                if serde_json::from_value::<Config>(t.clone()).is_ok() {
                    juntos = t;
                }
            }
        }
        log(&format!("config: secao \"{chave}\" nao casou inteira com esta versao; o resto foi mantido"));
    }
    serde_json::from_value(juntos).unwrap_or_default()
}

/// Copia em %AppData%\TaskbarZ\backups (guarda as 10 mais novas).
pub fn guardar_backup(texto: &str, motivo: &str) {
    let dir = pasta().join("backups");
    let _ = fs::create_dir_all(&dir);
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = fs::write(dir.join(format!("config-{s}-{motivo}.json")), texto);
    if let Ok(d) = fs::read_dir(&dir) {
        let mut v: Vec<_> = d.flatten().map(|e| e.path()).collect();
        v.sort();
        while v.len() > 10 {
            let _ = fs::remove_file(v.remove(0));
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
