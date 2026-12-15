//! O conteudo de cada popup: menu Z, menu do Taskbar Z, menus genericos do app em foco,
//! menus de status (rede, monitor, energia, som, bandeja, teclado), central de controle e o
//! menu de contexto da dock.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

use super::barra::Parte;
use super::dock::Tipo;
use super::popup::{Dono, Item, SliderId};
use super::{App, Cmd};
use crate::mouse_hider;
use crate::win::{self, assinc, audio, sistema};

const CTRL: u16 = VK_CONTROL;

fn sep() -> Item {
    Item::Sep
}

impl App {
    pub fn abrir_menu_barra(&mut self, i: usize, p: Parte) {
        let Some(b) = self.barras.get(i) else { return };
        let Some(r) = b.ret_parte(&p) else { return };
        let s = b.mon.escala;
        let mon = b.mon.clone();
        let ancora = (b.sup.x + r.left() as i32, b.sup.y + r.bottom() as i32 + (5.0 * s) as i32, false);
        match p {
            Parte::Rede => assinc::pedir(assinc::Pedido::BuscarRedes),
            Parte::Bluetooth => assinc::pedir(assinc::Pedido::BuscarBluetooth),
            _ => {}
        }
        if p == Parte::Monitor || p == Parte::Central {
            let hmons: Vec<isize> = win::monitores().iter().map(|m| m.hmon).collect();
            assinc::pedir(assinc::Pedido::LerBrilho(hmons));
        }
        let (itens, largura) = self.itens_parte(&p);
        self.abrir_popup(itens, largura, Dono::Barra(i, p.chave()), ancora, &mon);
    }

    /// Reconstroi o popup aberto (estado mudou: volume, saida, radio...).
    pub fn atualizar_popup_aberto(&mut self) {
        let Some(super::popup::Popup { dono: Dono::Barra(i, k), .. }) = &self.popup else {
            self.desenhar_popup_publico();
            return;
        };
        let (i, k) = (*i, k.clone());
        let Some(parte) = self.barras.get(i).and_then(|b| b.partes.iter().find(|(_, p)| p.chave() == k).map(|(_, p)| p.clone())) else { return };
        let (itens, _) = self.itens_parte(&parte);
        if let Some(p) = &mut self.popup
            && p.arrastando.is_none()
        {
            p.itens = itens;
        }
        self.desenhar_popup_publico();
    }

    fn desenhar_popup_publico(&mut self) {
        self.desenhar_popup();
    }

    fn itens_parte(&self, p: &Parte) -> (Vec<Item>, f32) {
        match p {
            Parte::Logo => (self.menu_z(), 250.0),
            Parte::App => (self.menu_taskbar_z(), 250.0),
            Parte::Menu(n) => (self.menu_generico(*n), 250.0),
            Parte::Rede => (self.menu_rede(), 280.0),
            Parte::Bluetooth => (self.menu_bluetooth(), 280.0),
            Parte::Monitor => (self.menu_monitor(), 300.0),
            Parte::Energia => (self.menu_energia(), 280.0),
            Parte::Volume => (self.menu_som(), 300.0),
            Parte::Bandeja => (self.menu_bandeja(), 260.0),
            Parte::Teclado => (self.menu_teclado(), 250.0),
            Parte::Central => (self.central(), 304.0),
            Parte::Mouse => (self.menu_mouse(), 260.0),
            Parte::Relogio => (self.calendario(), 272.0),
            Parte::Busca => (Vec::new(), 200.0),
        }
    }

    fn menu_z(&self) -> Vec<Item> {
        vec![
            Item::com_icone("Sobre este PC", Cmd::Abrir("ms-settings:about".into()), "laptop"),
            sep(),
            Item::com_icone("Configurações do Sistema…", Cmd::Abrir("ms-settings:".into()), "gear-six"),
            Item::com_icone("Microsoft Store…", Cmd::Abrir("ms-windows-store:".into()), "storefront"),
            Item::com_icone("Gerenciador de Tarefas…", Cmd::Abrir("taskmgr.exe".into()), "pulse"),
            sep(),
            // O que e do proprio Taskbar Z fica num grupo so dele.
            Item::com_icone("Preferências do Taskbar Z…", Cmd::Preferencias, "sliders"),
            Item::com_icone("Reiniciar o Taskbar Z", Cmd::ReiniciarShell, "arrows-clockwise"),
            Item::com_icone("Sair do Taskbar Z", Cmd::Sair, "x-circle"),
            sep(),
            Item::com_icone("Suspender", Cmd::Dormir, "moon"),
            Item::com_icone("Reiniciar…", Cmd::Reiniciar, "arrow-clockwise"),
            Item::com_icone("Desligar…", Cmd::Desligar, "power"),
            sep(),
            Item::com_icone("Bloquear Tela", Cmd::Bloquear, "lock-simple"),
            Item::com_icone("Sair da Conta…", Cmd::SairConta, "sign-out"),
        ]
    }

    fn menu_taskbar_z(&self) -> Vec<Item> {
        let escondida = self.cfg.ocultar_barra_windows;
        // Uma entrada por funcao: "Sobre" e "Preferencias" abriam a mesma janela, e mostrar/
        // ocultar a barra do Windows vira uma marca so.
        vec![
            Item::acao("Preferências…", Cmd::Preferencias),
            sep(),
            Item::acao_se("Esvaziar Lixeira", Cmd::EsvaziarLixeira, sistema::lixeira_cheia()),
            Item::marca("Ocultar Barra do Windows", Cmd::BarraWindows(escondida), escondida),
        ]
    }

    fn menu_generico(&self, n: usize) -> Vec<Item> {
        let a = self.alvo;
        let tem = a != 0;
        let k = |vks: &[u16]| Cmd::Teclas(a, vks.to_vec());
        match n {
            0 => vec![
                Item::acao_se("Nova Janela", Cmd::Abrir(self.alvo_exe.clone()), !self.alvo_exe.is_empty()),
                Item::acao_se("Abrir Local do Arquivo", Cmd::MostrarNaPasta(self.alvo_exe.clone()), !self.alvo_exe.is_empty()),
                sep(),
                Item::acao_se("Salvar", k(&[CTRL, b'S' as u16]), tem),
                Item::acao_se("Imprimir…", k(&[CTRL, b'P' as u16]), tem),
                sep(),
                Item::acao_se("Fechar Janela", Cmd::Fechar(a), tem),
                Item::acao_se(crate::i18n::trf("Encerrar {}", &[&self.dados.app_nome]), Cmd::FecharApp(self.alvo_exe.clone()), tem),
            ],
            1 => vec![
                Item::acao_se("Desfazer", k(&[CTRL, b'Z' as u16]), tem),
                Item::acao_se("Refazer", k(&[CTRL, b'Y' as u16]), tem),
                sep(),
                Item::acao_se("Recortar", k(&[CTRL, b'X' as u16]), tem),
                Item::acao_se("Copiar", k(&[CTRL, b'C' as u16]), tem),
                Item::acao_se("Colar", k(&[CTRL, b'V' as u16]), tem),
                Item::acao_se("Selecionar Tudo", k(&[CTRL, b'A' as u16]), tem),
                sep(),
                Item::acao_se("Localizar…", k(&[CTRL, b'F' as u16]), tem),
                Item::acao("Emojis e Símbolos", Cmd::Emoji),
            ],
            2 => vec![
                Item::acao_se("Tela Cheia", k(&[VK_F11]), tem),
                sep(),
                Item::acao_se("Ampliar", k(&[CTRL, VK_OEM_PLUS]), tem),
                Item::acao_se("Reduzir", k(&[CTRL, VK_OEM_MINUS]), tem),
                Item::acao_se("Tamanho Real", k(&[CTRL, b'0' as u16]), tem),
                sep(),
                Item::acao_se("Atualizar", k(&[VK_F5]), tem),
            ],
            3 => {
                let mut v = vec![
                    Item::acao_se("Minimizar", Cmd::Minimizar(a), tem),
                    Item::acao_se("Maximizar / Restaurar", Cmd::Maximizar(a), tem),
                    Item::marca("Sempre no Topo", Cmd::Topo(a), tem && win::janelas::sempre_no_topo(a)),
                    sep(),
                ];
                let mesmas: Vec<_> = self.janelas.iter().filter(|j| j.exe == self.alvo_exe).collect();
                for j in mesmas.iter().take(12) {
                    v.push(Item::marca(j.titulo.clone(), Cmd::Ativar(j.hwnd), j.hwnd == a));
                }
                if !mesmas.is_empty() {
                    v.push(sep());
                }
                v.push(Item::acao("Visão de Tarefas", Cmd::Teclas(0, vec![VK_LWIN, VK_TAB])));
                v.push(Item::acao("Mostrar Área de Trabalho", Cmd::MostrarDesktop));
                v
            }
            _ => vec![
                Item::acao_se(crate::i18n::trf("Ajuda do {}", &[&self.dados.app_nome]), k(&[VK_F1]), tem),
            ],
        }
    }

    fn menu_rede(&self) -> Vec<Item> {
        let r = &self.dados.rede;
        let desligada = sistema::rede_desligada();
        let mut v = vec![Item::Titulo(if desligada && !r.conectada { "Rede desligada".into() } else if !r.conectada { "Sem conexão".into() } else if r.sem_internet { "Sem internet".into() } else if r.wifi { "Wi-Fi".into() } else { "Ethernet".into() })];
        if r.conectada {
            v.push(Item::Info(r.nome.clone()));
            v.push(Item::Info(if r.ip.is_empty() { "Sem IPv4".into() } else { r.ip.clone() }));
        }
        v.push(sep());
        // Liga/desliga os adaptadores (pede administrador): o "cabo de rede" virtual.
        v.push(Item::Opcao {
            txt: "Rede".into(),
            sub: Some(if desligada { "Desligada".into() } else if r.conectada { "Ligada".into() } else { "Sem conexão".into() }),
            cmd: Cmd::Rede,
            icone: if desligada { "network-slash" } else { "network" },
            on: !desligada,
        });
        let ret = assinc::retrato();
        if let Some(w) = ret.wifi {
            v.push(Item::Opcao { txt: "Wi-Fi".into(), sub: None, cmd: Cmd::Wifi, icone: "wifi-high", on: w });
            if w {
                v.push(sep());
                v.push(Item::Titulo("Redes Wi-Fi".into()));
                if ret.redes.is_empty() {
                    v.push(Item::Info(if ret.buscando_redes { "Procurando redes…" } else { "Nenhuma rede encontrada" }.into()));
                }
                for n in ret.redes.iter().take(8) {
                    // Sem perfil salvo a senha e pedida no painel de redes do proprio Windows.
                    let cmd = if n.conectada { Cmd::Nada } else if n.perfil.is_empty() { Cmd::Abrir("ms-availablenetworks:".into()) } else { Cmd::ConectarWifi(n.perfil.clone()) };
                    let sub = if n.conectada { "Conectada" } else if n.protegida { "Protegida" } else { "Aberta" };
                    v.push(Item::Opcao { txt: n.ssid.clone(), sub: Some(format!("{} · {}%", crate::i18n::tr(sub), n.sinal)), cmd, icone: if n.protegida { "lock-simple" } else { "wifi-high" }, on: n.conectada });
                }
                v.push(Item::acao("Outras Redes…", Cmd::Abrir("ms-availablenetworks:".into())));
            }
        }
        v.push(sep());
        v.push(Item::acao("Configurações de Rede…", Cmd::Abrir("ms-settings:network".into())));
        v
    }

    fn menu_bluetooth(&self) -> Vec<Item> {
        let ret = assinc::retrato();
        let ligado = ret.bluetooth == Some(true);
        let mut v = vec![Item::Opcao { txt: "Bluetooth".into(), sub: Some(if ligado { "Ligado" } else { "Desligado" }.into()), cmd: Cmd::Bluetooth, icone: if ligado { "bluetooth" } else { "bluetooth-slash" }, on: ligado }];
        if ligado {
            v.push(sep());
            v.push(Item::Titulo("Dispositivos".into()));
            if ret.dispositivos.is_empty() {
                v.push(Item::Info(if ret.buscando_bt { "Procurando dispositivos…" } else { "Nenhum dispositivo encontrado" }.into()));
            }
            for d in ret.dispositivos.iter().take(10) {
                let sub = if d.conectado { "Conectado" } else if d.pareado { "Pareado" } else { "Disponível" };
                v.push(Item::Opcao { txt: d.nome.clone(), sub: Some(sub.into()), cmd: Cmd::Abrir("ms-settings:bluetooth".into()), icone: win::sem_fio::icone_bt(d.classe), on: d.conectado });
            }
            if ret.buscando_bt && !ret.dispositivos.is_empty() {
                v.push(Item::Info("Procurando dispositivos…".into()));
            }
        }
        v.push(sep());
        v.push(Item::acao("Configurações de Bluetooth…", Cmd::Abrir("ms-settings:bluetooth".into())));
        v
    }

    fn menu_monitor(&self) -> Vec<Item> {
        let ret = assinc::retrato();
        let mut v = Vec::new();
        for m in win::monitores() {
            let nome = win::nome_amigavel_monitor(&m.nome);
            match ret.brilho.iter().find(|b| b.0 == m.hmon).and_then(|b| b.1) {
                Some(b) => v.push(Item::Slider { id: SliderId::Brilho(m.hmon), valor: b as f32 / 100.0, icone: None, titulo: Some(nome), botao: None }),
                None => {
                    v.push(Item::Titulo(nome));
                    v.push(Item::Info("Brilho via DDC/CI indisponível".into()));
                }
            }
        }
        let atual = sistema::projecao_atual();
        v.push(sep());
        v.push(Item::Titulo("Projeção".into()));
        for (txt, t, ic) in [
            ("Somente tela do PC", sistema::PROJ_INTERNO, "laptop"),
            ("Duplicar", sistema::PROJ_DUPLICAR, "copy-simple"),
            ("Estender", sistema::PROJ_ESTENDER, "arrows-out-line-horizontal"),
            ("Somente segunda tela", sistema::PROJ_EXTERNO, "monitor"),
        ] {
            v.push(Item::Opcao { txt: txt.into(), sub: None, cmd: Cmd::Projecao(t), icone: ic, on: atual == t });
        }
        v.push(sep());
        v.push(Item::Opcao { txt: "Modo Escuro".into(), sub: None, cmd: Cmd::ModoEscuro, icone: "circle-half", on: win::sistema_escuro() });
        v.push(sep());
        v.push(Item::acao("Configurações de Tela…", Cmd::Abrir("ms-settings:display".into())));
        v
    }

    fn menu_energia(&self) -> Vec<Item> {
        let (tem, tomada, pct) = self.dados.bateria;
        let mut v = Vec::new();
        if tem {
            v.push(Item::Titulo(crate::i18n::trf("Bateria {}%", &[&pct])));
            v.push(Item::Info(if tomada { "Conectado à energia".into() } else { "Usando bateria".into() }));
            v.push(sep());
        }
        for p in sistema::planos_energia() {
            let g = p.guid;
            v.push(Item::Opcao { txt: p.nome, sub: None, cmd: Cmd::Plano(g.data1, g.data2, g.data3, g.data4), icone: if p.ativo { "lightning" } else { "plug" }, on: p.ativo });
        }
        v.push(sep());
        v.push(Item::acao("Configurações de Energia…", Cmd::Abrir("ms-settings:powersleep".into())));
        v
    }

    fn menu_som(&self) -> Vec<Item> {
        let (vol, mudo) = self.dados.volume;
        let mut v = vec![
            Item::Titulo("Som".into()),
            Item::Slider { id: SliderId::Volume, valor: vol, icone: None, titulo: None, botao: Some((if mudo { "speaker-x" } else { "speaker-high" }, Cmd::Mudo, mudo)) },
            sep(),
            Item::Titulo("Saída".into()),
        ];
        for s in audio::saidas() {
            let n = s.nome.to_lowercase();
            let icone = if n.contains("fone") || n.contains("headphone") || n.contains("headset") {
                "headphones"
            } else if n.contains("digital") || n.contains("spdif") {
                "waveform"
            } else if n.contains("hdmi") || n.contains("display") || n.contains("nvidia") || n.contains("amd high") || n.contains("intel(r) display") {
                "monitor"
            } else {
                "speaker-hifi"
            };
            v.push(Item::Opcao { txt: s.nome.clone(), sub: None, cmd: Cmd::Saida(s.id.clone()), icone, on: s.padrao });
        }
        v.push(sep());
        v.push(Item::acao("Mixer de Volume…", Cmd::Abrir("ms-settings:apps-volume".into())));
        v.push(Item::acao("Configurações de Som…", Cmd::Abrir("ms-settings:sound".into())));
        v
    }

    fn menu_bandeja(&self) -> Vec<Item> {
        let mut v = Vec::new();
        if win::bandeja::ativo() {
            // Os icones reais: mesmo icone e dica da barra do Windows; o clique vai para o app.
            let mut ic: Vec<(String, Cmd, String)> = win::bandeja::icones()
                .into_iter()
                .map(|i| {
                    let dica = i.dica.lines().next().unwrap_or("").trim().to_string();
                    let nome = if dica.is_empty() { win::exe_do_pid(i.pid).map(|e| win::nome_do_produto(&e)).unwrap_or_default() } else { dica };
                    (nome, Cmd::Bandeja(i.hwnd, i.uid, false), format!("hicon:{}#{}", i.hicon, i.serie))
                })
                .collect();
            ic.sort_by_key(|i| i.0.to_lowercase());
            if ic.is_empty() {
                v.push(Item::Info("Nenhum app na área de notificação".into()));
            }
            for (nome, cmd, chave) in ic {
                v.push(Item::com_imagem(nome, cmd, chave));
            }
            v.push(sep());
            v.push(Item::acao("Ícones da Área de Notificação…", Cmd::Abrir("ms-settings:taskbar".into())));
            return v;
        }
        let itens = sistema::itens_bandeja();
        if itens.is_empty() {
            v.push(Item::Info("Nenhum app na área de notificação".into()));
        }
        for i in itens {
            v.push(Item::com_imagem(i.nome, Cmd::Abrir(i.abrir.clone()), i.icone));
        }
        v.push(sep());
        v.push(Item::acao("Ícones da Área de Notificação…", Cmd::Abrir("ms-settings:taskbar".into())));
        v
    }

    /// Menu do clique direito num app da bandeja.
    pub fn menu_app_bandeja(&self, abrir: &str) -> Vec<Item> {
        let Some(i) = sistema::itens_bandeja().into_iter().find(|i| i.abrir == abrir) else { return vec![Item::Info("App não encontrado".into())] };
        let arquivo = std::path::Path::new(&i.exe).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        vec![
            Item::Titulo(i.nome.clone()),
            Item::com_icone("Abrir", Cmd::Abrir(i.abrir.clone()), "app-window"),
            Item::com_icone("Abrir Local do Arquivo", Cmd::MostrarNaPasta(i.exe.clone()), "folder-simple"),
            sep(),
            Item::com_icone("Encerrar", Cmd::EncerrarProcesso(arquivo.clone()), "x"),
            Item::com_icone("Forçar Encerramento", Cmd::ForcarEncerramento(arquivo), "power"),
        ]
    }

    fn menu_teclado(&self) -> Vec<Item> {
        let atual = sistema::layout_atual();
        let mut v: Vec<Item> = sistema::layouts()
            .into_iter()
            .map(|l| Item::marca(format!("{}  ·  {}", l.sigla, l.nome), Cmd::Layout(l.hkl), l.hkl == atual.hkl))
            .collect();
        v.push(sep());
        v.push(Item::acao("Mostrar Emojis e Símbolos", Cmd::Emoji));
        v.push(Item::acao("Mostrar Teclado Virtual", Cmd::Abrir("osk.exe".into())));
        v.push(sep());
        v.push(Item::acao("Configurações de Teclado…", Cmd::Abrir("ms-settings:keyboard".into())));
        v
    }

    fn menu_mouse(&self) -> Vec<Item> {
        let c = &self.cfg.mouse_hider;
        vec![
            Item::Titulo("Mouse Hider".into()),
            Item::Opcao { txt: "Esconder cursor parado".into(), sub: Some(crate::i18n::trf("Depois de {} s sem mexer", &[&c.segundos])), cmd: Cmd::MouseHider, icone: "cursor", on: mouse_hider::ativo() },
            Item::Info(crate::i18n::trf("Atalho para esconder já: {}", &[&c.atalho])),
            sep(),
            Item::acao("Preferências do Mouse Hider…", Cmd::Preferencias),
        ]
    }

    fn central(&self) -> Vec<Item> {
        let r = assinc::retrato();
        let estado = |o: Option<bool>| if o == Some(true) { "Ligado" } else { "Desligado" }.to_string();
        let rede = &self.dados.rede;
        // Coluna da esquerda: so o que existe nesta maquina (sem "Indisponivel" morto).
        let mut esquerda = Vec::new();
        match r.wifi {
            Some(w) => esquerda.push(Item::Opcao { txt: "Wi-Fi".into(), sub: Some(if w && rede.wifi { rede.nome.clone() } else { estado(Some(w)) }), cmd: Cmd::Wifi, icone: "wifi-high", on: w }),
            None => esquerda.push(Item::Opcao {
                txt: if rede.conectada { "Ethernet".into() } else { "Rede".into() },
                sub: Some(if rede.conectada { rede.ip.clone() } else { "Desconectado".into() }),
                cmd: Cmd::Abrir("ms-settings:network".into()),
                icone: "network",
                on: rede.conectada,
            }),
        }
        match r.bluetooth {
            Some(b) => esquerda.push(Item::Opcao { txt: "Bluetooth".into(), sub: Some(estado(Some(b))), cmd: Cmd::Bluetooth, icone: "bluetooth", on: b }),
            None => esquerda.push(Item::Opcao { txt: "Bluetooth".into(), sub: Some("Dispositivos".into()), cmd: Cmd::Abrir("ms-settings:bluetooth".into()), icone: "bluetooth", on: false }),
        }
        esquerda.push(Item::Opcao { txt: "Hotspot".into(), sub: Some("Configurar".into()), cmd: Cmd::Abrir("ms-settings:network-mobilehotspot".into()), icone: "broadcast", on: false });
        let mut v = vec![Item::Linha(vec![
            Item::Bloco(esquerda),
            Item::Bloco(vec![
                // O Win+N abre a central do Windows, onde fica o "Nao perturbe" de verdade.
                Item::Opcao { txt: "Não Perturbe".into(), sub: Some("Notificações".into()), cmd: Cmd::Notificacoes, icone: "moon", on: false },
                Item::Linha(vec![
                    Item::Ladrilho { txt: "Tarefas".into(), cmd: Cmd::Teclas(0, vec![VK_LWIN, VK_TAB]), icone: "squares-four", on: false },
                    Item::Ladrilho { txt: "Projetar".into(), cmd: Cmd::Teclas(0, vec![VK_LWIN, b'P' as u16]), icone: "projector-screen", on: false },
                ]),
            ]),
        ])];
        if let Some(m) = win::monitores().into_iter().find(|m| m.principal)
            && let Some(b) = r.brilho.iter().find(|b| b.0 == m.hmon).and_then(|b| b.1)
        {
            v.push(Item::Bloco(vec![Item::Slider { id: SliderId::Brilho(m.hmon), valor: b as f32 / 100.0, icone: Some("sun"), titulo: Some("Tela".into()), botao: None }]));
        }
        let (vol, _) = self.dados.volume;
        let mic = audio::microfone_mudo();
        v.push(Item::Bloco(vec![Item::Slider {
            id: SliderId::Volume,
            valor: vol,
            icone: Some("speaker-high"),
            titulo: Some("Som".into()),
            botao: mic.map(|m| (if m { "microphone-slash" } else { "microphone" }, Cmd::Microfone, !m)),
        }]));
        // Midia so aparece com algo tocando/pausado (cartao morto nao ajuda ninguem).
        if let Some(m) = r.midia.clone().filter(|m| !m.titulo.is_empty()) {
            v.push(Item::Bloco(vec![Item::Midia { titulo: m.titulo, artista: m.artista, tocando: m.tocando }]));
        }
        v.push(Item::Linha(vec![
            Item::Ladrilho { txt: "Mouse Hider".into(), cmd: Cmd::MouseHider, icone: "cursor", on: mouse_hider::ativo() },
            Item::Ladrilho { txt: "Modo Escuro".into(), cmd: Cmd::ModoEscuro, icone: "circle-half", on: win::sistema_escuro() },
            Item::Ladrilho { txt: "Preferências".into(), cmd: Cmd::Preferencias, icone: "gear-six", on: false },
        ]));
        v
    }

    fn calendario(&self) -> Vec<Item> {
        let t = win::hora_local();
        let hoje = (t.wYear as i32, t.wMonth as u32, t.wDay as u32);
        let (ano, mes) = if self.cal.0 == 0 { (hoje.0, hoje.1) } else { self.cal };
        const DIAS: [&str; 7] = ["Domingo", "Segunda-feira", "Terça-feira", "Quarta-feira", "Quinta-feira", "Sexta-feira", "Sábado"];
        let semana = crate::i18n::tr(DIAS[t.wDayOfWeek as usize % 7]);
        vec![
            Item::Destaque {
                grande: format!("{:02}:{:02}", t.wHour, t.wMinute),
                pequeno: crate::i18n::data_longa(semana, t.wDay, t.wMonth, t.wYear),
            },
            Item::Bloco(vec![Item::Calendario { ano, mes, hoje }]),
            Item::Linha(vec![
                Item::Ladrilho { txt: "Notificações".into(), cmd: Cmd::Notificacoes, icone: "bell", on: false },
                Item::Ladrilho { txt: "Agenda".into(), cmd: Cmd::Abrir("outlookcal:".into()), icone: "calendar-blank", on: false },
                Item::Ladrilho { txt: "Data e Hora".into(), cmd: Cmd::Abrir("ms-settings:dateandtime".into()), icone: "gear-six", on: false },
            ]),
        ]
    }
    fn menu_programa(&self) -> Vec<Item> {
        vec![
            Item::acao("Preferências…", Cmd::Preferencias),
            sep(),
            Item::marca("Ocultar Barra do Windows", Cmd::BarraWindows(self.cfg.ocultar_barra_windows), self.cfg.ocultar_barra_windows),
            Item::marca("Travar Arrasto dos Ícones", Cmd::TravarIcones, self.cfg.dock.travar_icones),
            sep(),
            Item::acao("Reiniciar o Taskbar Z", Cmd::ReiniciarShell),
            Item::acao("Sair do Taskbar Z", Cmd::Sair),
        ]
    }

    pub fn abrir_menu_dock(&mut self, i: usize, item: Option<usize>) {
        let Some(d) = self.docks.get(i) else { return };
        let mon = d.mon.clone();
        let idx = item.unwrap_or(usize::MAX);
        let it = item.and_then(|k| d.itens.get(k)).cloned();
        let itens = match it.as_ref().map(|i| &i.tipo) {
            Some(Tipo::Lixeira) => vec![
                Item::acao("Abrir", Cmd::Abrir("shell:RecycleBinFolder".into())),
                sep(),
                Item::acao_se("Esvaziar Lixeira", Cmd::EsvaziarLixeira, sistema::lixeira_cheia()),
            ],
            Some(Tipo::Separador(Some(k))) => vec![Item::com_icone("Remover Separador", Cmd::RemoverFixado(*k), "x")],
            Some(Tipo::App { caminho, exe, fixado }) => {
                let it = it.as_ref().unwrap();
                let mut v = Vec::new();
                for &h in it.janelas.iter().take(10) {
                    let t = win::janelas::titulo(h as _);
                    v.push(Item::com_icone(if t.is_empty() { it.nome.clone() } else { t }, Cmd::Ativar(h), "app-window"));
                }
                if !v.is_empty() {
                    v.push(sep());
                }
                v.push(Item::acao("Executar Novamente", Cmd::Abrir(caminho.clone())));
                v.push(Item::acao("Executar como Administrador", Cmd::AbrirAdmin(caminho.clone())));
                v.push(sep());
                v.push(Item::acao("Abrir Local do Arquivo", Cmd::MostrarNaPasta(caminho.clone())));
                // Separador entra logo depois deste app (na lista de fixados).
                let pos = fixado.map(|f| f + 1).unwrap_or(self.cfg.fixados.len());
                v.push(Item::acao("Adicionar Separador Depois", Cmd::AdicionarSeparador(pos)));
                v.push(Item::Sub { txt: "Menu do Programa".into(), icone: None, itens: self.menu_programa() });
                v.push(sep());
                if fixado.is_some() {
                    v.push(Item::acao("Remover da Dock", Cmd::Desafixar(exe.clone())));
                } else {
                    v.push(Item::acao("Manter na Dock", Cmd::Fixar(caminho.clone())));
                }
                if !it.janelas.is_empty() {
                    v.push(Item::acao("Encerrar", Cmd::FecharApp(exe.clone())));
                }
                v
            }
            _ => {
                let mut v = vec![Item::acao("Adicionar Separador", Cmd::AdicionarSeparador(self.cfg.fixados.len())), sep()];
                v.extend(self.menu_programa());
                v
            }
        };
        let ancora = if item.is_some() {
            self.docks[i].ancora(idx)
        } else {
            let p = win::cursor();
            (p.x, p.y - 8, true)
        };
        self.abrir_popup(itens, 240.0, Dono::Dock(i, idx), ancora, &mon);
    }
}
