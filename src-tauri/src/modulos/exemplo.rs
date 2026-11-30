//! Módulo de exemplo: tarefa que "trabalha" por N milissegundos em passos.

use crate::nucleo::tarefas::{Tarefas, TrabalhoErro};
use std::time::{Duration, Instant};
use tauri::{AppHandle, State};

#[tauri::command]
pub fn exemplo_iniciar(app: AppHandle, tarefas: State<'_, Tarefas>, duracao_ms: u64) -> u64 {
    let duracao_ms = duracao_ms.clamp(100, 600_000);
    tarefas.iniciar(app, move |ctx| {
        let passos = 200u64;
        let inicio = Instant::now();
        for i in 1..=passos {
            ctx.checar()?;
            std::thread::sleep(Duration::from_millis(duracao_ms / passos));
            let fracao = i as f64 / passos as f64;
            ctx.progresso(Some(fracao), format!("Passo {i} de {passos}"));
        }
        if duracao_ms == 13_000 {
            return Err(TrabalhoErro::Falha("Erro simulado (13 s)".into()));
        }
        Ok(serde_json::json!({
            "passos": passos,
            "segundos": inicio.elapsed().as_secs_f64(),
        }))
    })
}
