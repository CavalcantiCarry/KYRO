//! Módulo "Instalador de apps" (estilo Ninite): escolhe vários apps do catálogo e
//! instala/atualiza todos de uma vez, em silêncio, por fontes oficiais:
//! winget (Microsoft) ou a release do próprio projeto no GitHub (com SHA-256).

pub mod catalogo;
pub mod github;
pub mod winget;

use crate::nucleo::config;
use crate::nucleo::tarefas::{Tarefas, TrabalhoErro};
use catalogo::{App, Fonte, CATALOGO};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::HashMap;
use tauri::{AppHandle, State};
use winget::{Acao, Instalado};

pub const EVT_ITEM: &str = "instalador:item";
/// Versões (tags) instaladas pelos apps de fonte GitHub, guardadas pelo KYRO.
const CHAVE_VERSOES_GITHUB: &str = "instalador.versoes_github";

#[derive(Serialize)]
pub struct Status {
    /// Versão do winget, ou None se não estiver disponível.
    winget: Option<String>,
    /// Apps do catálogo instalados (chave = ID em minúsculas).
    instalados: HashMap<String, Instalado>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EstadoItem {
    Aguardando,
    Instalando,
    Atualizando,
    Concluido,
    Atualizado,
    Erro,
}

#[derive(Clone, Serialize)]
struct EventoItem {
    tarefa: u64,
    id: String,
    estado: EstadoItem,
    mensagem: String,
}

#[tauri::command]
pub fn instalador_catalogo() -> Vec<App> {
    CATALOGO.to_vec()
}

fn ids_winget() -> Vec<&'static str> {
    CATALOGO.iter().filter(|a| matches!(a.fonte, Fonte::Winget)).map(|a| a.id).collect()
}

fn versoes_github(app: &AppHandle) -> Map<String, Value> {
    config::config_obter(app.clone(), CHAVE_VERSOES_GITHUB.into())
        .ok()
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn salvar_versao_github(app: &AppHandle, id: &str, tag: &str) {
    let mut m = versoes_github(app);
    m.insert(id.to_lowercase(), Value::String(tag.into()));
    let _ = config::config_definir(app.clone(), CHAVE_VERSOES_GITHUB.into(), Value::Object(m));
}

/// Status de um app de fonte GitHub: None se não instalado. `ultima` é a tag mais
/// recente (se o GitHub respondeu). Instalado sem tag conhecida = oferece atualizar.
fn status_github(a: &App, versoes: &Map<String, Value>, ultima: Option<&str>) -> Option<Instalado> {
    let Fonte::Github { desinstalacao, .. } = a.fonte else { return None };
    if !github::instalado(desinstalacao) {
        return None;
    }
    let conhecida = versoes.get(&a.id.to_lowercase()).and_then(Value::as_str);
    let disponivel = match (conhecida, ultima) {
        (Some(c), Some(u)) if c == u => None,
        (_, Some(u)) => Some(u.to_string()),
        (_, None) => None,
    };
    Some(Instalado { versao: conhecida.unwrap_or("instalado").to_string(), disponivel })
}

/// Consulta winget e GitHub (alguns segundos) fora da thread principal.
#[tauri::command]
pub async fn instalador_status(app: AppHandle) -> Result<Status, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let versao = winget::versao();
        let mut instalados = match versao {
            Some(_) => winget::listar_instalados(&ids_winget())?,
            None => HashMap::new(),
        };
        let versoes = versoes_github(&app);
        for a in CATALOGO {
            if let Fonte::Github { repo, arquivo, .. } = a.fonte {
                let ultima = github::ultima_release(repo, arquivo).ok().map(|r| r.tag);
                if let Some(s) = status_github(a, &versoes, ultima.as_deref()) {
                    instalados.insert(a.id.to_lowercase(), s);
                }
            }
        }
        Ok(Status { winget: versao, instalados })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn instalador_iniciar(app: AppHandle, tarefas: State<'_, Tarefas>, ids: Vec<String>) -> Result<u64, String> {
    // Só IDs do catálogo, na ordem do catálogo, sem repetição.
    let escolhidos: Vec<&'static App> = CATALOGO
        .iter()
        .filter(|a| ids.iter().any(|i| i.eq_ignore_ascii_case(a.id)))
        .collect();
    if escolhidos.is_empty() {
        return Err("Escolha pelo menos um app.".into());
    }
    let precisa_winget = escolhidos.iter().any(|a| matches!(a.fonte, Fonte::Winget));
    if precisa_winget && winget::versao().is_none() {
        return Err(MSG_SEM_WINGET.into());
    }

    Ok(tarefas.iniciar(app, move |ctx| {
        let item = |id: &str, estado: EstadoItem, mensagem: String| {
            ctx.emitir(EVT_ITEM, EventoItem { tarefa: ctx.id(), id: id.to_string(), estado, mensagem });
        };
        for a in &escolhidos {
            item(a.id, EstadoItem::Aguardando, String::new());
        }

        ctx.progresso(Some(0.0), "Verificando o que já está instalado…");
        let instalados = if precisa_winget {
            winget::listar_instalados(&ids_winget()).map_err(TrabalhoErro::Falha)?
        } else {
            HashMap::new()
        };

        let total = escolhidos.len();
        let (mut ok, mut erros, mut em_dia) = (0, 0, 0);
        for (i, a) in escolhidos.iter().enumerate() {
            ctx.checar()?;
            ctx.progresso(Some(i as f64 / total as f64), format!("{} ({}/{total})", a.nome, i + 1));
            let r = match a.fonte {
                Fonte::Winget => instalar_winget(a, &instalados, &item),
                Fonte::Github { .. } => instalar_github(ctx.app(), a, &item, &|| ctx.checar().is_err()),
            };
            match r {
                Resultado::Ok => ok += 1,
                Resultado::EmDia => em_dia += 1,
                Resultado::Erro => erros += 1,
            }
        }
        ctx.checar()?;
        ctx.progresso(Some(1.0), "Concluído");
        Ok(serde_json::json!({ "ok": ok, "erros": erros, "em_dia": em_dia, "total": total }))
    }))
}

enum Resultado {
    Ok,
    EmDia,
    Erro,
}

type Avisar<'a> = dyn Fn(&str, EstadoItem, String) + 'a;

fn instalar_winget(a: &App, instalados: &HashMap<String, Instalado>, item: &Avisar) -> Resultado {
    let acao = match instalados.get(&a.id.to_lowercase()) {
        None => Acao::Instalar,
        Some(Instalado { disponivel: Some(_), .. }) => Acao::Atualizar,
        Some(Instalado { versao, disponivel: None }) => {
            item(a.id, EstadoItem::Atualizado, format!("Já está na versão mais recente ({versao})"));
            return Resultado::EmDia;
        }
    };
    item(
        a.id,
        match acao {
            Acao::Instalar => EstadoItem::Instalando,
            Acao::Atualizar => EstadoItem::Atualizando,
        },
        String::new(),
    );
    match winget::executar(acao, a.id) {
        Ok(r) if r.codigo == 0 => {
            item(a.id, EstadoItem::Concluido, "Pronto".into());
            Resultado::Ok
        }
        Ok(r) if r.codigo == winget::REBOOT_REQUIRED_TO_FINISH => {
            item(a.id, EstadoItem::Concluido, "Pronto — reinicie o PC para concluir".into());
            Resultado::Ok
        }
        Ok(r) if r.codigo == winget::UPDATE_NOT_APPLICABLE || r.codigo == winget::PACKAGE_ALREADY_INSTALLED => {
            item(a.id, EstadoItem::Atualizado, "Já está na versão mais recente".into());
            Resultado::EmDia
        }
        Ok(r) => {
            let msg = if r.ultima_linha.is_empty() {
                format!("Falhou (código {:#X})", r.codigo as u32)
            } else {
                format!("{} (código {:#X})", r.ultima_linha, r.codigo as u32)
            };
            item(a.id, EstadoItem::Erro, msg);
            Resultado::Erro
        }
        Err(e) => {
            item(a.id, EstadoItem::Erro, e);
            Resultado::Erro
        }
    }
}

fn instalar_github(app: &AppHandle, a: &App, item: &Avisar, cancelado: &dyn Fn() -> bool) -> Resultado {
    let Fonte::Github { repo, arquivo, args, .. } = a.fonte else { return Resultado::Erro };
    let rel = match github::ultima_release(repo, arquivo) {
        Ok(r) => r,
        Err(e) => {
            item(a.id, EstadoItem::Erro, e);
            return Resultado::Erro;
        }
    };
    let versoes = versoes_github(app);
    let atual = status_github(a, &versoes, Some(&rel.tag));
    if let Some(Instalado { versao, disponivel: None }) = &atual {
        item(a.id, EstadoItem::Atualizado, format!("Já está na versão mais recente ({versao})"));
        return Resultado::EmDia;
    }
    let estado = if atual.is_some() { EstadoItem::Atualizando } else { EstadoItem::Instalando };

    let ultimo_pct = std::cell::Cell::new(u64::MAX);
    let progresso = |baixado: u64, total: u64| {
        let pct = if total > 0 { baixado * 100 / total } else { 0 };
        if pct != ultimo_pct.get() {
            ultimo_pct.set(pct);
            item(
                a.id,
                estado.clone(),
                format!("Baixando {} — {pct}% de {} MB", rel.tag, total / (1024 * 1024)),
            );
        }
    };
    let caminho = match github::baixar(&rel, &progresso, cancelado) {
        Ok(p) => p,
        Err(e) => {
            item(a.id, EstadoItem::Erro, if e == "cancelado" { "Cancelado".into() } else { e });
            return Resultado::Erro;
        }
    };
    item(a.id, estado, format!("SHA-256 conferido · instalando {}…", rel.tag));
    let r = github::executar_instalador(&caminho, args);
    let _ = std::fs::remove_file(&caminho);
    match r {
        Ok(0) => {
            salvar_versao_github(app, a.id, &rel.tag);
            item(a.id, EstadoItem::Concluido, format!("Pronto ({})", rel.tag));
            Resultado::Ok
        }
        Ok(codigo) => {
            item(a.id, EstadoItem::Erro, format!("O instalador terminou com código {codigo}"));
            Resultado::Erro
        }
        Err(e) => {
            item(a.id, EstadoItem::Erro, e);
            Resultado::Erro
        }
    }
}

const MSG_SEM_WINGET: &str = "O winget não foi encontrado. Instale ou atualize o \"Instalador de Aplicativo\" \
(App Installer) pela Microsoft Store e tente de novo.";

#[cfg(test)]
mod testes {
    use super::catalogo::{Fonte, CATALOGO};
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalogo_sem_ids_repetidos() {
        let mut vistos = HashSet::new();
        for a in CATALOGO {
            assert!(vistos.insert(a.id.to_lowercase()), "ID repetido: {}", a.id);
        }
    }

    #[test]
    fn status_github_compara_tags() {
        let blur = CATALOGO.iter().find(|a| a.id == "f0e.blur").unwrap();
        // Não instalado neste PC de teste → None (independe das tags).
        let mut v = Map::new();
        v.insert("f0e.blur".into(), Value::String("v2.45".into()));
        if !matches!(blur.fonte, Fonte::Github { desinstalacao, .. } if github::instalado(desinstalacao)) {
            assert!(status_github(blur, &v, Some("v2.45")).is_none());
        }
    }

    /// Confere no winget se todos os IDs existem (lento; precisa de internet):
    /// `cargo test todos_os_ids_existem -- --ignored`
    #[test]
    #[ignore]
    fn todos_os_ids_existem() {
        let mut faltando = Vec::new();
        for id in ids_winget() {
            let o = std::process::Command::new("winget")
                .args(["show", "--id", id, "--exact", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"])
                .output()
                .unwrap();
            if !o.status.success() {
                faltando.push(id);
            }
        }
        assert!(faltando.is_empty(), "IDs inexistentes no winget: {faltando:?}");
    }

    /// Lê o status real do PC: `cargo test status_real -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn status_real() {
        let m = winget::listar_instalados(&ids_winget()).unwrap();
        let mut v: Vec<_> = m.iter().collect();
        v.sort_by_key(|(k, _)| k.as_str());
        for (id, i) in v {
            println!("STATUS {id} = {} -> {:?}", i.versao, i.disponivel);
        }
    }
}
