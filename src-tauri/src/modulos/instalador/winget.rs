//! Chamadas ao winget (Gerenciador de Pacotes do Windows) e leitura da saída.

use serde::Serialize;
use std::collections::HashMap;
use std::process::{Command, Output};

/// Nenhuma atualização aplicável (já está na versão mais recente).
pub const UPDATE_NOT_APPLICABLE: i32 = 0x8A15002Bu32 as i32;
/// Pacote já instalado.
pub const PACKAGE_ALREADY_INSTALLED: i32 = 0x8A150061u32 as i32;
/// Instalado, mas precisa reiniciar para terminar.
pub const REBOOT_REQUIRED_TO_FINISH: i32 = 0x8A150109u32 as i32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Instalado {
    pub versao: String,
    /// Versão disponível para atualizar (se houver).
    pub disponivel: Option<String>,
}

fn comando() -> Command {
    let mut c = Command::new("winget");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

fn rodar(args: &[&str]) -> std::io::Result<Output> {
    comando().args(args).output()
}

pub fn versao() -> Option<String> {
    let o = rodar(&["--version"]).ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Lista os pacotes instalados reconhecidos no catálogo (chave = ID em minúsculas).
pub fn listar_instalados(ids: &[&str]) -> Result<HashMap<String, Instalado>, String> {
    let o = rodar(&[
        "list",
        "--source",
        "winget",
        "--accept-source-agreements",
        "--disable-interactivity",
    ])
    .map_err(|e| format!("Não foi possível executar o winget: {e}"))?;
    let texto = String::from_utf8_lossy(&o.stdout);
    Ok(interpretar_lista(&texto, ids))
}

/// Interpreta a tabela do `winget list` sem depender do idioma do cabeçalho:
/// cada linha é reconhecida pelo ID do pacote; depois dele vêm versão e,
/// se houver, a versão disponível.
pub fn interpretar_lista(texto: &str, ids: &[&str]) -> HashMap<String, Instalado> {
    let mut saida = HashMap::new();
    for linha in limpar(texto) {
        let tokens: Vec<&str> = linha.split_whitespace().collect();
        let Some((pos, id)) = tokens.iter().enumerate().find_map(|(i, t)| {
            casar_id(t, ids).map(|id| (i, id))
        }) else {
            continue;
        };
        // Junta prefixos "<" / ">" à versão seguinte.
        let mut resto: Vec<String> = Vec::new();
        let mut prefixo = String::new();
        for t in &tokens[pos + 1..] {
            if *t == "<" || *t == ">" {
                prefixo = format!("{t} ");
            } else {
                resto.push(format!("{prefixo}{t}"));
                prefixo.clear();
            }
        }
        let Some(versao) = resto.first().cloned() else { continue };
        let disponivel = resto.get(1).filter(|v| !v.eq_ignore_ascii_case("winget")).cloned();
        saida.insert(id.to_lowercase(), Instalado { versao, disponivel });
    }
    saida
}

fn casar_id<'a>(token: &str, ids: &[&'a str]) -> Option<&'a str> {
    if let Some(id) = ids.iter().find(|id| id.eq_ignore_ascii_case(token)) {
        return Some(id);
    }
    // ID cortado pelo winget com reticências.
    let base = token.strip_suffix('…')?;
    if base.len() < 8 {
        return None;
    }
    let base = base.to_lowercase();
    let candidatos: Vec<&&str> = ids.iter().filter(|id| id.to_lowercase().starts_with(&base)).collect();
    (candidatos.len() == 1).then(|| *candidatos[0])
}

/// Remove barras de progresso e girador; devolve linhas não vazias.
pub fn limpar(texto: &str) -> Vec<String> {
    texto
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| !l.chars().all(|c| matches!(c, '-' | '\\' | '|' | '/' | ' ')))
        .filter(|l| !l.contains('█') && !l.contains('▒'))
        .map(str::to_string)
        .collect()
}

pub enum Acao {
    Instalar,
    Atualizar,
}

pub struct Resultado {
    pub codigo: i32,
    pub ultima_linha: String,
}

/// Instala ou atualiza um pacote em modo silencioso, a partir da fonte oficial.
pub fn executar(acao: Acao, id: &str) -> Result<Resultado, String> {
    let verbo = match acao {
        Acao::Instalar => "install",
        Acao::Atualizar => "upgrade",
    };
    let o = rodar(&[
        verbo,
        "--id",
        id,
        "--exact",
        "--source",
        "winget",
        "--silent",
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity",
    ])
    .map_err(|e| format!("Não foi possível executar o winget: {e}"))?;
    let texto = String::from_utf8_lossy(&o.stdout);
    let linhas = limpar(&texto);
    Ok(Resultado {
        codigo: o.status.code().unwrap_or(-1),
        ultima_linha: linhas.last().cloned().unwrap_or_default(),
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    const AMOSTRA: &str = "\r   - \r   \\ \r\
Name                                                               Id                                    Version                       Available\n\
--------------------------------------------------------------------------------------------------------------------------------------------------------------------\n\
App Installer                                                      Microsoft.AppInstaller                1.29.379.0                    1.29.380\n\
7-Zip 24.09 (x64)                                                  7zip.7zip                             24.09                         25.01\n\
Google Chrome                                                      Google.Chrome                         131.0.6778.86\n\
Node.js                                                            OpenJS.NodeJS.LTS                     < 22.0.0                      24.11.1\n\
Visual C++ 2015-2022 x64                                           Microsoft.VCRedist.2015+.x64          14.44.35211.0\n\
Programa Longo                                                     CodecGuide.K-LiteCodec…               18.0                          \n";

    #[test]
    fn interpreta_tabela_do_winget() {
        let ids = ["7zip.7zip", "Google.Chrome", "OpenJS.NodeJS.LTS", "Microsoft.VCRedist.2015+.x64", "CodecGuide.K-LiteCodecPack.Standard", "Mozilla.Firefox"];
        let m = interpretar_lista(AMOSTRA, &ids);
        assert_eq!(m["7zip.7zip"], Instalado { versao: "24.09".into(), disponivel: Some("25.01".into()) });
        assert_eq!(m["google.chrome"], Instalado { versao: "131.0.6778.86".into(), disponivel: None });
        assert_eq!(m["openjs.nodejs.lts"].versao, "< 22.0.0");
        assert_eq!(m["openjs.nodejs.lts"].disponivel.as_deref(), Some("24.11.1"));
        assert!(m.contains_key("microsoft.vcredist.2015+.x64"));
        assert_eq!(m["codecguide.k-litecodecpack.standard"].versao, "18.0");
        assert!(!m.contains_key("mozilla.firefox"));
        assert!(!m.contains_key("microsoft.appinstaller"), "fora do catálogo não entra");
    }

    #[test]
    fn limpa_progresso() {
        let l = limpar("  ██████▒▒▒  2 MB / 5 MB\r\n   -\r  \\ \r\nInstalado com êxito\n");
        assert_eq!(l, vec!["Instalado com êxito".to_string()]);
    }
}
