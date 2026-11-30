//! Catálogo de apps oferecidos no Instalador.
//! - Fonte winget: o ID existe no repositório oficial (teste `todos_os_ids_existem`).
//! - Fonte GitHub: release oficial do próprio projeto, com SHA-256 publicado.
//! O ícone de cada app fica em `static/icones/<id em minúsculas>.png`, com
//! caracteres fora de `a-z 0-9 . -` trocados por `_` (ex.: `2015+` → `2015_`).

use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Fonte {
    Winget,
    Github {
        /// "dono/repositorio"
        repo: &'static str,
        /// Nome exato do arquivo do instalador na release.
        #[serde(skip)]
        arquivo: &'static str,
        /// Argumentos de instalação silenciosa.
        #[serde(skip)]
        args: &'static [&'static str],
        /// Nome da chave em ...\CurrentVersion\Uninstall (para saber se está instalado).
        #[serde(skip)]
        desinstalacao: &'static str,
    },
}

#[derive(Clone, Copy, Serialize)]
pub struct App {
    pub id: &'static str,
    pub nome: &'static str,
    pub categoria: &'static str,
    pub fonte: Fonte,
}

const fn a(categoria: &'static str, nome: &'static str, id: &'static str) -> App {
    App { id, nome, categoria, fonte: Fonte::Winget }
}

/// Argumentos silenciosos padrão de instaladores Inno Setup.
const INNO_SILENCIOSO: &[&str] = &["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"];

pub const CATALOGO: &[App] = &[
    // Navegadores
    a("Navegadores", "Chrome", "Google.Chrome"),
    a("Navegadores", "Firefox", "Mozilla.Firefox"),
    a("Navegadores", "Brave", "Brave.Brave"),
    a("Navegadores", "Opera", "Opera.Opera"),
    // Mensagens
    a("Mensagens", "Zoom", "Zoom.Zoom"),
    a("Mensagens", "Discord", "Discord.Discord"),
    a("Mensagens", "Telegram", "Telegram.TelegramDesktop"),
    // Mídia
    a("Mídia", "VLC", "VideoLAN.VLC"),
    a("Mídia", "foobar2000", "PeterPawlowski.foobar2000"),
    a("Mídia", "Spotify", "Spotify.Spotify"),
    a("Mídia", "OBS Studio", "OBSProject.OBSStudio"),
    a("Mídia", "Jellyfin Server", "Jellyfin.Server"),
    a("Mídia", "Jellyfin Media Player", "Jellyfin.JellyfinMediaPlayer"),
    App {
        id: "f0e.blur",
        nome: "Blur (tekno)",
        categoria: "Mídia",
        fonte: Fonte::Github {
            repo: "f0e/blur",
            arquivo: "blur-Windows-Installer-x64.exe",
            args: INNO_SILENCIOSO,
            // AppId do setup.iss do projeto + sufixo "_is1" do Inno Setup.
            desinstalacao: "{D283CF94-CD1F-432D-B4BE-0516562C258B}_is1",
        },
    },
    // Download e conversão
    a("Download e conversão", "yt-dlp", "yt-dlp.yt-dlp"),
    a("Download e conversão", "FFmpeg for yt-dlp", "yt-dlp.FFmpeg"),
    a("Download e conversão", "gallery-dl", "mikf.gallery-dl"),
    a("Download e conversão", "FFmpeg", "Gyan.FFmpeg"),
    // Jogos
    a("Jogos", "Steam", "Valve.Steam"),
    a("Jogos", "Epic Games", "EpicGames.EpicGamesLauncher"),
    a("Jogos", "League of Legends (BR)", "RiotGames.LeagueOfLegends.BR"),
    a("Jogos", "Blitz", "Blitz.Blitz"),
    // Documentos
    a("Documentos", "Obsidian", "Obsidian.Obsidian"),
    // Armazenamento online
    a("Armazenamento online", "Google Drive", "Google.GoogleDrive"),
    // Utilitários
    a("Utilitários", "qBittorrent", "qBittorrent.qBittorrent"),
    a("Utilitários", "Logitech G HUB", "Logitech.GHUB"),
    // Compactação
    a("Compactação", "7-Zip", "7zip.7zip"),
    a("Compactação", "WinRAR", "RARLab.WinRAR"),
    // Inteligência artificial
    a("Inteligência artificial", "Claude", "Anthropic.Claude"),
    a("Inteligência artificial", "ChatGPT", "OpenAI.ChatGPT"),
    a("Inteligência artificial", "ArtCraft", "ArtCraft.ArtCraft"),
    // Runtimes
    a("Runtimes", ".NET Desktop Runtime 8", "Microsoft.DotNet.DesktopRuntime.8"),
    a("Runtimes", "Visual C++ 2015+ x64", "Microsoft.VCRedist.2015+.x64"),
    a("Runtimes", "Java 21 (Temurin JRE)", "EclipseAdoptium.Temurin.21.JRE"),
    a("Runtimes", "Edge WebView2", "Microsoft.EdgeWebView2Runtime"),
    // Desenvolvimento
    a("Desenvolvimento", "Python 3.13", "Python.Python.3.13"),
    a("Desenvolvimento", "Git", "Git.Git"),
    a("Desenvolvimento", "GitHub Desktop", "GitHub.GitHubDesktop"),
    a("Desenvolvimento", "Docker Desktop", "Docker.DockerDesktop"),
    a("Desenvolvimento", "Node.js LTS", "OpenJS.NodeJS.LTS"),
    a("Desenvolvimento", "VS Code", "Microsoft.VisualStudioCode"),
    a("Desenvolvimento", "Cursor", "Anysphere.Cursor"),
];
