//! Módulo "Tamanho de pastas": varre pastas em segundo plano e guarda cada análise
//! na memória do back-end; a interface navega por elas e alterna entre análises.

pub mod varredura;

use crate::nucleo::shell;
use crate::nucleo::tarefas::{Tarefas, TrabalhoErro};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, State};
use varredura::{ArquivoGrande, ErroVarredura, Estado, No, Opcoes, Resultado, Sinais, TipoLink};

struct Guardado {
    r: Resultado,
    segundos: f64,
}

/// Análises concluídas, por id da tarefa que as produziu.
#[derive(Default)]
pub struct Resultados(Mutex<HashMap<u64, Arc<Mutex<Guardado>>>>);

#[derive(Serialize)]
pub struct Resumo {
    varredura: u64,
    raiz: String,
    tamanho: u64,
    em_disco: u64,
    arquivos: u64,
    pastas: u64,
    sem_acesso: u64,
    segundos: f64,
}

#[derive(Serialize)]
pub struct Filho {
    indice: usize,
    nome: String,
    caminho: String,
    tamanho: u64,
    em_disco: u64,
    arquivos: u64,
    pastas: u64,
    modificado_ms: i64,
    estado: Estado,
    link: Option<TipoLink>,
    tem_filhos: bool,
}

#[derive(Serialize)]
pub struct VistaPasta {
    caminho: String,
    nome: String,
    tamanho: u64,
    em_disco: u64,
    arquivos: u64,
    pastas: u64,
    estado: Estado,
    arquivos_diretos: u64,
    tamanho_diretos: u64,
    em_disco_diretos: u64,
    filhos: Vec<Filho>,
}

/// Item selecionado na interface.
#[derive(Deserialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Alvo {
    /// Pasta da árvore, pelos índices a partir da raiz.
    Pasta { indices: Vec<usize> },
    /// Arquivo da lista de maiores, pelo caminho completo.
    Arquivo { caminho: String },
}

#[derive(Serialize)]
pub struct ResultadoAcao {
    ok: usize,
    erros: Vec<String>,
}

#[tauri::command]
pub fn tamanho_pastas_iniciar(
    app: AppHandle,
    tarefas: State<'_, Tarefas>,
    resultados: State<'_, Arc<Resultados>>,
    raiz: String,
    max_maiores: usize,
) -> Result<u64, String> {
    let raiz = PathBuf::from(raiz.trim());
    if raiz.as_os_str().is_empty() {
        return Err("Informe uma pasta.".into());
    }
    let max_maiores = max_maiores.min(10_000);
    let resultados = resultados.inner().clone();
    Ok(tarefas.iniciar(app, move |ctx| {
        let inicio = Instant::now();
        let cancelar = || ctx.checar().is_err();
        let progresso = |pastas: u64, arquivos: u64, bytes: u64, atual: &str| {
            ctx.progresso(
                None,
                format!("{} · {pastas} pastas · {arquivos} arquivos — {atual}", formatar_bytes(bytes)),
            );
        };
        let r = varredura::varrer(&raiz, Opcoes { max_maiores }, &Sinais { cancelar: &cancelar, progresso: &progresso })
            .map_err(|e| match e {
                ErroVarredura::Cancelada => TrabalhoErro::Cancelada,
                ErroVarredura::RaizInvalida(m) => TrabalhoErro::Falha(m),
            })?;
        let g = Guardado { r, segundos: inicio.elapsed().as_secs_f64() };
        let resumo = resumo_de(ctx.id(), &g);
        resultados.0.lock().unwrap().insert(ctx.id(), Arc::new(Mutex::new(g)));
        Ok(serde_json::to_value(resumo).unwrap())
    }))
}

fn resumo_de(id: u64, g: &Guardado) -> Resumo {
    Resumo {
        varredura: id,
        raiz: g.r.raiz_exibicao.clone(),
        tamanho: g.r.raiz.tamanho,
        em_disco: g.r.raiz.em_disco,
        arquivos: g.r.raiz.arquivos,
        pastas: g.r.raiz.pastas,
        sem_acesso: g.r.sem_acesso,
        segundos: g.segundos,
    }
}

fn obter(resultados: &Resultados, varredura: u64) -> Result<Arc<Mutex<Guardado>>, String> {
    resultados
        .0
        .lock()
        .unwrap()
        .get(&varredura)
        .cloned()
        .ok_or_else(|| "Análise não encontrada (foi descartada?)".into())
}

/// Resumo de uma análise guardada (None se não existir).
#[tauri::command]
pub fn tamanho_pastas_resumo(resultados: State<'_, Arc<Resultados>>, varredura: u64) -> Option<Resumo> {
    let g = obter(&resultados, varredura).ok()?;
    let g = g.lock().unwrap();
    Some(resumo_de(varredura, &g))
}

fn caminho_de<'a>(r: &'a Resultado, indices: &[usize]) -> Option<(PathBuf, &'a No)> {
    let mut no = &r.raiz;
    let mut p = PathBuf::from(&r.raiz_exibicao);
    for &i in indices {
        no = no.filhos.get(i)?;
        p.push(&no.nome);
    }
    Some((p, no))
}

/// Navega pela árvore seguindo `caminho` (índices dos filhos a partir da raiz).
#[tauri::command]
pub fn tamanho_pastas_pasta(
    resultados: State<'_, Arc<Resultados>>,
    varredura: u64,
    caminho: Vec<usize>,
) -> Result<VistaPasta, String> {
    let g = obter(&resultados, varredura)?;
    let g = g.lock().unwrap();
    let (completo, no) = caminho_de(&g.r, &caminho).ok_or("Pasta não existe mais nesta análise")?;
    Ok(VistaPasta {
        caminho: completo.to_string_lossy().into_owned(),
        nome: no.nome.clone(),
        tamanho: no.tamanho,
        em_disco: no.em_disco,
        arquivos: no.arquivos,
        pastas: no.pastas,
        estado: no.estado,
        arquivos_diretos: no.arquivos_diretos,
        tamanho_diretos: no.tamanho_diretos,
        em_disco_diretos: no.em_disco_diretos,
        filhos: no
            .filhos
            .iter()
            .enumerate()
            .map(|(indice, f)| Filho {
                indice,
                nome: f.nome.clone(),
                caminho: completo.join(&f.nome).to_string_lossy().into_owned(),
                tamanho: f.tamanho,
                em_disco: f.em_disco,
                arquivos: f.arquivos,
                pastas: f.pastas,
                modificado_ms: f.modificado_ms,
                estado: f.estado,
                link: f.link,
                tem_filhos: !f.filhos.is_empty() || f.arquivos_diretos > 0,
            })
            .collect(),
    })
}

#[tauri::command]
pub fn tamanho_pastas_maiores(
    resultados: State<'_, Arc<Resultados>>,
    varredura: u64,
) -> Result<Vec<ArquivoGrande>, String> {
    Ok(obter(&resultados, varredura)?.lock().unwrap().r.maiores.clone())
}

#[tauri::command]
pub fn tamanho_pastas_descartar(resultados: State<'_, Arc<Resultados>>, varredura: u64) {
    resultados.0.lock().unwrap().remove(&varredura);
}

/// Exclui (Lixeira ou permanente) os itens e atualiza a árvore.
#[tauri::command]
pub fn tamanho_pastas_excluir(
    resultados: State<'_, Arc<Resultados>>,
    varredura: u64,
    alvos: Vec<Alvo>,
    permanente: bool,
) -> Result<ResultadoAcao, String> {
    aplicar(&resultados, varredura, alvos, Some(permanente))
}

/// Só tira os itens da análise (não mexe no disco).
#[tauri::command]
pub fn tamanho_pastas_remover_da_lista(
    resultados: State<'_, Arc<Resultados>>,
    varredura: u64,
    alvos: Vec<Alvo>,
) -> Result<ResultadoAcao, String> {
    aplicar(&resultados, varredura, alvos, None)
}

fn aplicar(
    resultados: &Resultados,
    varredura: u64,
    alvos: Vec<Alvo>,
    excluir: Option<bool>,
) -> Result<ResultadoAcao, String> {
    let g = obter(resultados, varredura)?;
    let mut g = g.lock().unwrap();
    let r = &mut g.r;

    let mut pastas: Vec<Vec<usize>> = Vec::new();
    let mut arquivos: Vec<String> = Vec::new();
    for a in alvos {
        match a {
            Alvo::Pasta { indices } if !indices.is_empty() => pastas.push(indices),
            Alvo::Pasta { .. } => return Err("A raiz da análise não pode ser removida.".into()),
            Alvo::Arquivo { caminho } => arquivos.push(caminho),
        }
    }
    // Do índice maior para o menor: remover um item não muda os índices dos restantes.
    pastas.sort();
    pastas.dedup();
    pastas.reverse();

    let mut res = ResultadoAcao { ok: 0, erros: Vec::new() };
    for idx in pastas {
        let Some((caminho, _)) = caminho_de(r, &idx) else { continue };
        if let Some(permanente) = excluir {
            if let Err(e) = shell::excluir(&caminho, permanente) {
                res.erros.push(e);
                continue;
            }
        }
        if varredura::remover_pasta(&mut r.raiz, &idx).is_some() {
            // Arquivos da lista de maiores que estavam dentro da pasta removida.
            let prefixo = format!("{}\\", caminho.to_string_lossy().to_lowercase());
            r.maiores.retain(|m| !m.caminho.to_lowercase().starts_with(&prefixo));
            res.ok += 1;
        }
    }
    for caminho in arquivos {
        let Some(pos) = r.maiores.iter().position(|m| m.caminho.eq_ignore_ascii_case(&caminho)) else {
            res.erros.push(format!("{caminho}: não está nesta análise"));
            continue;
        };
        if let Some(permanente) = excluir {
            if let Err(e) = shell::excluir(Path::new(&caminho), permanente) {
                res.erros.push(e);
                continue;
            }
        }
        let m = r.maiores.remove(pos);
        if let Some(rel) = relativo(&r.raiz_exibicao, &m.caminho) {
            let comps: Vec<&str> = rel.split('\\').filter(|c| !c.is_empty()).collect();
            varredura::remover_arquivo(&mut r.raiz, &comps, m.tamanho, m.em_disco);
        }
        res.ok += 1;
    }
    Ok(res)
}

fn relativo<'a>(raiz: &str, caminho: &'a str) -> Option<&'a str> {
    let raiz = raiz.trim_end_matches('\\');
    if caminho.len() <= raiz.len() || !caminho[..raiz.len()].eq_ignore_ascii_case(raiz) {
        return None;
    }
    Some(caminho[raiz.len()..].trim_start_matches('\\'))
}

fn formatar_bytes(b: u64) -> String {
    const UNIDADES: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNIDADES.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{b} B")
    } else {
        format!("{v:.1} {}", UNIDADES[u]).replace('.', ",")
    }
}

#[cfg(test)]
mod testes {
    use super::relativo;

    #[test]
    fn caminho_relativo() {
        assert_eq!(relativo(r"D:\", r"D:\Musicas\a.mp3"), Some(r"Musicas\a.mp3"));
        assert_eq!(relativo(r"C:\Users\x", r"c:\users\X\doc\a.txt"), Some(r"doc\a.txt"));
        assert_eq!(relativo(r"C:\Users\x", r"C:\Outro\a.txt"), None);
    }
}
