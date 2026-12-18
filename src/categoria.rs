//! Categorias automáticas, deduzidas do programa que cada item abre.

use crate::catalogo::Item;
use crate::dados::Usuario;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Categoria {
    Jogos,
    #[serde(alias = "Comunicacao", alias = "AcessoRemoto")]
    Internet,
    Multimidia,
    Produtividade,
    Desenvolvimento,
    #[serde(alias = "Utilitarios", alias = "Acessibilidade")]
    Sistema,
    #[default]
    Outros,
}

impl Categoria {
    pub const TODAS: [Self; 7] = [
        Self::Jogos,
        Self::Internet,
        Self::Multimidia,
        Self::Produtividade,
        Self::Desenvolvimento,
        Self::Sistema,
        Self::Outros,
    ];

    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Jogos => "Jogos",
            Self::Internet => "Internet",
            Self::Multimidia => "Multimídia",
            Self::Produtividade => "Produtividade",
            Self::Desenvolvimento => "Desenvolvimento",
            Self::Sistema => "Sistema",
            Self::Outros => "Outros",
        }
    }

    /// Categoria automática com esse nome; as criadas pelo usuário devolvem `None`.
    pub fn de_rotulo(nome: &str) -> Option<Self> {
        Self::TODAS.into_iter().find(|c| c.rotulo() == nome)
    }

    /// Glifo da Segoe Fluent Icons.
    pub fn glifo(self) -> &'static str {
        match self {
            Self::Jogos => "\u{e7fc}",
            Self::Internet => "\u{e774}",
            Self::Multimidia => "\u{e8b2}",
            Self::Produtividade => "\u{e821}",
            Self::Desenvolvimento => "\u{e943}",
            Self::Sistema => "\u{e770}",
            Self::Outros => "\u{e7b8}",
        }
    }
}

/// Palavras ou expressões inteiras, procuradas no nome e no caminho. A primeira regra que casar
/// vence; por isso um site aberto pelo navegador fica na categoria do site.
const REGRAS: [(Categoria, &[&str]); 7] = [
    (
        Categoria::Jogos,
        &[
            "jogos",
            "games",
            "steam",
            "steamapps",
            "league of legends",
            "valorant",
            "riotclientservices",
            "epicgameslauncher",
            "gog galaxy",
            "goggalaxy",
            "ubisoft connect",
            "ubisoftconnect",
            "uplay",
            "ea app",
            "ea desktop",
            "eadesktop",
            "battle net",
            "battlenet",
            "minecraft",
            "minecraftlauncher",
            "roblox",
            "gamingapp",
            "xbox",
            "xboxgamingoverlay",
            "playnite",
            "heroic",
            "itch",
            "prismlauncher",
            "genshin impact",
            "fortnite",
            "counter strike",
            "retroarch",
            "pcsx2",
            "rpcs3",
            "ppsspp",
            "cemu",
            "ryujinx",
            "dolphin emulator",
            "geforce now",
            "geforcenow",
            "microsoftsolitairecollection",
        ],
    ),
    (
        Categoria::Internet,
        &[
            "discord",
            "whatsapp",
            "whatsappdesktop",
            "telegram",
            "telegramdesktop",
            "slack",
            "teams",
            "msteams",
            "zoom",
            "skype",
            "signal",
            "outlook",
            "outlookforwindows",
            "thunderbird",
            "messenger",
            "guilded",
            "teamspeak",
            "mumble",
            "webex",
            "windowscommunicationsapps",
            "anydesk",
            "teamviewer",
            "rustdesk",
            "parsec",
            "sunshine",
            "moonlight",
            "mstsc",
            "remotedesktop",
            "remote desktop",
            "segunda tela",
            "tailscale",
            "zerotier",
            "wireguard",
            "openvpn",
            "nordvpn",
            "protonvpn",
            "radmin",
            "hamachi",
            "vnc",
            "ultravnc",
            "tightvnc",
            "realvnc",
        ],
    ),
    (
        Categoria::Desenvolvimento,
        &[
            "git",
            "github",
            "githubdesktop",
            "gitkraken",
            "visual studio",
            "visualstudio",
            "vs code",
            "vscode",
            "vscodium",
            "cursor",
            "rscode",
            "windsurf",
            "zed",
            "sublime text",
            "notepad++",
            "python",
            "idle",
            "node js",
            "nodejs",
            "docker",
            "mariadb",
            "mysql",
            "postgresql",
            "pgadmin",
            "pgadmin4",
            "heidisql",
            "dbeaver",
            "mongodb",
            "postman",
            "insomnia",
            "jetbrains",
            "pycharm",
            "webstorm",
            "clion",
            "rustrover",
            "android studio",
            "windows kits",
            "appverif",
            "powershell",
            "pwsh",
            "terminal",
            "windowsterminal",
            "command prompt",
            "cmd",
            "wsl",
            "ubuntu",
            "debian",
            "cmake",
            "arduino",
            "unity hub",
            "godot",
            "winscp",
            "putty",
            "filezilla",
            "wireshark",
            "vmware",
            "virtualbox",
            "laragon",
            "xampp",
        ],
    ),
    (
        Categoria::Multimidia,
        &[
            "vlc",
            "spotify",
            "spotifymusic",
            "obs",
            "obs64",
            "obs studio",
            "media player",
            "wmplayer",
            "mediaplayer32",
            "zunemusic",
            "zunevideo",
            "photos",
            "windowscamera",
            "windowssoundrecorder",
            "clipchamp",
            "paint",
            "mspaint",
            "gimp",
            "inkscape",
            "krita",
            "photoshop",
            "illustrator",
            "lightroom",
            "premiere",
            "after effects",
            "davinci resolve",
            "blender",
            "audacity",
            "figma",
            "canva",
            "capcut",
            "handbrake",
            "shotcut",
            "kdenlive",
            "potplayer",
            "kodi",
            "plex",
            "netflix",
            "prime video",
            "disney+",
            "stremio",
            "iptv",
            "tv",
            "voicemod",
            "itunes",
            "applemusic",
            "foobar2000",
            "fl studio",
            "ableton",
            "reaper",
            "deezer",
            "tidal",
        ],
    ),
    (
        Categoria::Produtividade,
        &[
            "word",
            "winword",
            "excel",
            "powerpoint",
            "powerpnt",
            "onenote",
            "microsoft office",
            "libreoffice",
            "onlyoffice",
            "acrobat",
            "foxit",
            "sumatrapdf",
            "notion",
            "obsidian",
            "evernote",
            "todoist",
            "todos",
            "trello",
            "windowsnotepad",
            "wordpad",
            "microsoftstickynotes",
            "windowscalculator",
            "onedrive",
            "google drive",
            "dropbox",
            "claude",
            "chatgpt",
            "copilot",
        ],
    ),
    (
        Categoria::Sistema,
        &[
            "7 zip",
            "7zfm",
            "winrar",
            "nanazip",
            "peazip",
            "bcuninstaller",
            "revo uninstaller",
            "wiztree",
            "windirstat",
            "treesize",
            "ccleaner",
            "everything",
            "powertoys",
            "rufus",
            "ventoy",
            "balenaetcher",
            "hwinfo",
            "hwinfo64",
            "hwmonitor",
            "cpu z",
            "gpu z",
            "crystaldiskinfo",
            "crystaldiskmark",
            "afterburner",
            "radeonsoftware",
            "amdbugreporttool",
            "nvidia",
            "geforce experience",
            "sharex",
            "greenshot",
            "lightshot",
            "screensketch",
            "autohotkey",
            "autoruns",
            "bitwarden",
            "keepass",
            "keepassxc",
            "1password",
            "malwarebytes",
            "lghub",
            "icue",
            "razer",
            "charmap",
            "psr",
            "narrator",
            "magnify",
            "osk",
            "voiceaccess",
            "livecaptions",
        ],
    ),
    (
        Categoria::Internet,
        &[
            "brave",
            "chrome",
            "firefox",
            "msedge",
            "microsoft edge",
            "opera",
            "vivaldi",
            "librewolf",
            "tor browser",
            "qbittorrent",
            "utorrent",
            "transmission",
            "jdownloader",
            "jdownloader2",
        ],
    ),
];

/// Programas que só hospedam outro: o que importa está nos argumentos.
const HOSPEDEIROS: [&str; 8] = [
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "explorer.exe",
    "notepad.exe",
    "wscript.exe",
    "cscript.exe",
    "conhost.exe",
];

/// Deduz a categoria. `alvo` é o que o FinLauncher abre; `destino` e `argumentos`, o que o atalho
/// executa de fato, quando o Windows informa.
pub fn classificar(nome: &str, alvo: &str, destino: &str, argumentos: &str) -> Categoria {
    let alvo = alvo.to_lowercase();
    let alvo = alvo.strip_prefix(r"shell:appsfolder\").unwrap_or(&alvo);
    let destino = destino.to_lowercase();
    let hospedado = !argumentos.trim().is_empty()
        && destino
            .rsplit('\\')
            .next()
            .is_some_and(|programa| HOSPEDEIROS.contains(&programa));

    let programa = if hospedado { "" } else { &destino };
    let texto = palavras(&format!("{nome} | {alvo} | {programa} | {argumentos}"));
    for (categoria, termos) in REGRAS {
        if termos
            .iter()
            .any(|termo| texto.contains(&format!(" {termo} ")))
        {
            return categoria;
        }
    }
    if alvo.starts_with("http://") || alvo.starts_with("https://") {
        Categoria::Internet
    } else if !hospedado && (do_windows(alvo) || do_windows(&destino)) {
        Categoria::Sistema
    } else {
        Categoria::Outros
    }
}

/// Minúsculas, com cada palavra entre espaços simples.
fn palavras(texto: &str) -> String {
    let mut saida = String::from(" ");
    for c in texto.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() || c == '+' {
            saida.push(c);
        } else if !saida.ends_with(' ') {
            saida.push(' ');
        }
    }
    saida.push(' ');
    saida
}

fn do_windows(caminho: &str) -> bool {
    const INICIOS: [&str; 10] = [
        // System32, SysWOW64 e Windows, como aparecem na pasta de aplicativos.
        "{1ac14e77-02e7-4e5d-b744-2eb1ae5198b7}",
        "{d65231b0-b2f1-4857-a4ce-a8e7c6ea7d27}",
        "{f38bf404-1d43-42f2-9305-67de0b28fc23}",
        // Objetos do próprio Shell, como o Painel de Controle.
        "::{",
        "microsoft.windows.",
        "microsoftwindows.",
        "microsoft.windowsstore_",
        "microsoft.sechealthui_",
        "microsoft.gethelp_",
        "windows.",
    ];
    INICIOS.iter().any(|inicio| caminho.starts_with(inicio))
        || caminho.contains(r":\windows\")
        || caminho.ends_with(".msc")
}

/// Categoria em vigor: a escolhida pelo usuário ou, na falta dela, a automática.
pub fn vigente<'a>(item: &Item, usuario: &'a Usuario) -> &'a str {
    match usuario.categorias.get(&item.id) {
        Some(nome) => nome,
        None if e_jogo(item, usuario) => Categoria::Jogos.rotulo(),
        None => item.categoria.rotulo(),
    }
}

pub fn e_jogo(item: &Item, usuario: &Usuario) -> bool {
    item.origem.e_jogo()
        || usuario.jogos.contains(&item.id)
        || match usuario.categorias.get(&item.id) {
            Some(nome) => nome == Categoria::Jogos.rotulo(),
            None => item.categoria == Categoria::Jogos,
        }
}

pub fn alternar_jogo(item: &Item, usuario: &mut Usuario) {
    let outros = Categoria::Outros.rotulo();
    if !e_jogo(item, usuario) {
        usuario.jogos.insert(item.id.clone());
        if usuario
            .categorias
            .get(&item.id)
            .is_some_and(|n| n == outros)
        {
            usuario.categorias.remove(&item.id);
        }
        return;
    }
    usuario.jogos.remove(&item.id);
    // Jogo por dedução ou por escolha de categoria: só uma escolha explícita o desfaz.
    if e_jogo(item, usuario) {
        usuario
            .categorias
            .insert(item.id.clone(), outros.to_owned());
    }
}

/// Automáticas na ordem fixa, depois as do usuário em ordem alfabética e "Outros" no fim.
pub fn ordenar(nomes: &BTreeSet<&str>) -> Vec<String> {
    let posicao = |nome: &str| match Categoria::de_rotulo(nome) {
        Some(Categoria::Outros) => usize::MAX,
        Some(categoria) => categoria as usize,
        None => Categoria::TODAS.len(),
    };
    let mut nomes: Vec<String> = nomes.iter().map(|&nome| nome.to_owned()).collect();
    nomes.sort_by_key(|nome| posicao(nome));
    nomes
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn classifica_pelo_programa_aberto() {
        use Categoria::*;
        let sys = r"shell:AppsFolder\{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}";
        let casos = [
            (
                "League of Legends",
                "x",
                r"C:\Riot Games\Riot Client\RiotClientServices.exe",
                "--launch",
                Jogos,
            ),
            (
                "Brave",
                "x",
                r"C:\A\Brave-Browser\Application\brave.exe",
                "--source",
                Internet,
            ),
            (
                "WhatsApp",
                "x",
                r"C:\A\Chrome\chrome_proxy.exe",
                "--app-id=1",
                Internet,
            ),
            (
                "Git CMD",
                "x",
                r"C:\Program Files\Git\git-cmd.exe",
                "",
                Desenvolvimento,
            ),
            (
                "Notepad++",
                r"C:\Program Files\Notepad++\notepad++.exe",
                "",
                "",
                Desenvolvimento,
            ),
            (
                "Paint",
                r"shell:AppsFolder\Microsoft.Paint_8wekyb3d8bbwe!App",
                "",
                "",
                Multimidia,
            ),
            (
                "Conexão",
                r"shell:AppsFolder\Microsoft.Windows.RemoteDesktop",
                r"C:\Windows\system32\mstsc.exe",
                "",
                Internet,
            ),
            ("Lupa", &format!(r"{sys}\magnify.exe"), "", "", Sistema),
            ("Serviços", &format!(r"{sys}\services.msc"), "", "", Sistema),
            (
                "Agendador",
                "x",
                r"C:\Windows\system32\taskschd.msc",
                "/s",
                Sistema,
            ),
            ("Painel", "x", "::{5399E694-6CE5}", "", Sistema),
            ("Receita", "https://exemplo.com/bolo", "", "", Internet),
            ("Pasta", r"D:\Fotos da viagem", "", "", Outros),
        ];
        for (nome, alvo, destino, argumentos, esperada) in casos {
            assert_eq!(
                classificar(nome, alvo, destino, argumentos),
                esperada,
                "{nome}"
            );
        }
    }

    #[test]
    fn script_vale_pelo_que_executa_e_nao_pelo_interpretador() {
        let ps = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        let c = |nome, args| classificar(nome, r"C:\x.lnk", ps, args);
        assert_eq!(
            c("TV - Segunda tela", r#"-File "C:\TV Segunda Tela\a.ps1""#),
            Categoria::Internet
        );
        assert_eq!(c("Rotina", r#"-File "C:\rotina.ps1""#), Categoria::Outros);
    }

    #[test]
    fn escolha_do_usuario_prevalece() {
        let mut item = Item::manual("X", "x").unwrap();
        item.categoria = Categoria::Jogos;
        let mut usuario = Usuario::default();
        assert!(e_jogo(&item, &usuario));
        alternar_jogo(&item, &mut usuario);
        assert!(!e_jogo(&item, &usuario));
        assert_eq!(vigente(&item, &usuario), "Outros");
        alternar_jogo(&item, &mut usuario);
        assert!(e_jogo(&item, &usuario));
        assert_eq!(vigente(&item, &usuario), "Jogos");
        usuario
            .categorias
            .insert(item.id.clone(), "Trabalho".into());
        assert_eq!(vigente(&item, &usuario), "Trabalho");
    }

    #[test]
    fn outros_fica_por_ultimo() {
        let nomes = BTreeSet::from(["Outros", "Zelda", "Sistema", "Casa", "Internet"]);
        let esperado = ["Internet", "Sistema", "Casa", "Zelda", "Outros"];
        assert_eq!(ordenar(&nomes), esperado);
    }

    #[test]
    fn le_o_cache_com_categorias_antigas() {
        let ler = |nome: &str| serde_json::from_str::<Categoria>(&format!("\"{nome}\"")).unwrap();
        assert_eq!(ler("AcessoRemoto"), Categoria::Internet);
        assert_eq!(ler("Comunicacao"), Categoria::Internet);
        assert_eq!(ler("Utilitarios"), Categoria::Sistema);
        assert_eq!(ler("Acessibilidade"), Categoria::Sistema);
    }
}
