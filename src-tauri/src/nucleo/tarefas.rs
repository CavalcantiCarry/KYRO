//! Gerenciador de tarefas em segundo plano: cada tarefa roda numa thread,
//! envia progresso por eventos e pode ser pausada, retomada ou cancelada.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

pub const EVT_PROGRESSO: &str = "tarefa:progresso";
pub const EVT_FIM: &str = "tarefa:fim";

/// Controle compartilhado entre a thread da tarefa e os comandos.
#[derive(Default)]
pub struct Controle {
    cancelada: AtomicBool,
    pausada: AtomicBool,
}

/// Erro devolvido quando a tarefa foi cancelada pelo usuário.
#[derive(Debug)]
pub struct Cancelada;

/// Passado para o corpo da tarefa: consulta cancelamento/pausa e reporta progresso.
pub struct Contexto {
    id: u64,
    app: AppHandle,
    controle: Arc<Controle>,
    ultimo_envio: Mutex<Instant>,
}

impl Contexto {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn app(&self) -> &AppHandle {
        &self.app
    }

    /// Emite um evento próprio do módulo (ex.: estado de cada item de uma tarefa).
    pub fn emitir<S: Serialize + Clone>(&self, evento: &str, dados: S) {
        let _ = self.app.emit(evento, dados);
    }

    /// Deve ser chamado com frequência pelo trabalho. Bloqueia enquanto pausada.
    pub fn checar(&self) -> Result<(), Cancelada> {
        loop {
            if self.controle.cancelada.load(Ordering::Relaxed) {
                return Err(Cancelada);
            }
            if !self.controle.pausada.load(Ordering::Relaxed) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Envia progresso no máximo a cada 100 ms (fracao: 0..1, ou None se indeterminado).
    pub fn progresso(&self, fracao: Option<f64>, mensagem: impl Into<String>) {
        let mut ultimo = self.ultimo_envio.lock().unwrap();
        if ultimo.elapsed() < Duration::from_millis(100) && fracao != Some(1.0) {
            return;
        }
        *ultimo = Instant::now();
        let _ = self.app.emit(
            EVT_PROGRESSO,
            Progresso { id: self.id, fracao, mensagem: mensagem.into() },
        );
    }
}

#[derive(Clone, Serialize)]
struct Progresso {
    id: u64,
    fracao: Option<f64>,
    mensagem: String,
}

#[derive(Clone, Serialize)]
#[serde(tag = "estado", rename_all = "lowercase")]
enum Fim {
    Concluida { id: u64, resultado: serde_json::Value },
    Cancelada { id: u64 },
    Erro { id: u64, mensagem: String },
}

#[derive(Default)]
pub struct GerenciadorTarefas {
    proximo_id: AtomicU64,
    ativas: Mutex<HashMap<u64, Arc<Controle>>>,
}

impl GerenciadorTarefas {
    /// Inicia `trabalho` numa nova thread e devolve o id da tarefa.
    pub fn iniciar<F>(self: &Arc<Self>, app: AppHandle, trabalho: F) -> u64
    where
        F: FnOnce(&Contexto) -> Result<serde_json::Value, TrabalhoErro> + Send + 'static,
    {
        let id = self.proximo_id.fetch_add(1, Ordering::Relaxed) + 1;
        let controle = Arc::new(Controle::default());
        self.ativas.lock().unwrap().insert(id, controle.clone());
        let ger = self.clone();
        std::thread::spawn(move || {
            let ctx = Contexto {
                id,
                app: app.clone(),
                controle,
                ultimo_envio: Mutex::new(Instant::now() - Duration::from_secs(1)),
            };
            let fim = match trabalho(&ctx) {
                Ok(resultado) => Fim::Concluida { id, resultado },
                Err(TrabalhoErro::Cancelada) => Fim::Cancelada { id },
                Err(TrabalhoErro::Falha(mensagem)) => Fim::Erro { id, mensagem },
            };
            ger.ativas.lock().unwrap().remove(&id);
            let _ = app.emit(EVT_FIM, fim);
        });
        id
    }

    fn controle(&self, id: u64) -> Result<Arc<Controle>, String> {
        self.ativas
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("tarefa {id} não está ativa"))
    }
}

pub enum TrabalhoErro {
    Cancelada,
    Falha(String),
}

impl From<Cancelada> for TrabalhoErro {
    fn from(_: Cancelada) -> Self {
        TrabalhoErro::Cancelada
    }
}

pub type Tarefas = Arc<GerenciadorTarefas>;

#[tauri::command]
pub fn tarefa_cancelar(id: u64, tarefas: State<'_, Tarefas>) -> Result<(), String> {
    tarefas.controle(id)?.cancelada.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub fn tarefa_pausar(id: u64, pausar: bool, tarefas: State<'_, Tarefas>) -> Result<(), String> {
    tarefas.controle(id)?.pausada.store(pausar, Ordering::Relaxed);
    Ok(())
}
