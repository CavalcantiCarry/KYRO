//! Registro dos módulos do hub. Para adicionar um módulo:
//! 1. crie `modulos/<nome>.rs` com seus comandos;
//! 2. adicione uma entrada em `MODULOS`;
//! 3. registre os comandos em `lib.rs` e crie a tela em `src/lib/modulos/`.

pub mod exemplo;
pub mod instalador;
pub mod tamanho_pastas;

use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
#[allow(dead_code)] // `Estavel` será usado quando o primeiro módulo sair do beta
pub enum Status {
    Estavel,
    Beta,
    Planejado,
}

#[derive(Clone, Copy, Serialize)]
pub struct ModuloInfo {
    pub id: &'static str,
    pub nome: &'static str,
    pub icone: &'static str,
    pub descricao: &'static str,
    pub status: Status,
}

pub const MODULOS: &[ModuloInfo] = &[
    ModuloInfo {
        id: "exemplo",
        nome: "Tarefa de exemplo",
        icone: "⏱️",
        descricao: "Demonstra tarefas em segundo plano com progresso, pausa e cancelamento.",
        status: Status::Beta,
    },
    ModuloInfo {
        id: "tamanho_pastas",
        nome: "Tamanho de pastas",
        icone: "📁",
        descricao: "Mostra quanto espaço cada pasta ocupa.",
        status: Status::Beta,
    },
    ModuloInfo {
        id: "instalador",
        nome: "Instalador de apps",
        icone: "📦",
        descricao: "Escolha vários apps e instale ou atualize todos de uma vez, pela fonte oficial (winget).",
        status: Status::Beta,
    },
    ModuloInfo {
        id: "duplicados",
        nome: "Duplicados",
        icone: "🧬",
        descricao: "Encontra arquivos iguais.",
        status: Status::Planejado,
    },
    ModuloInfo {
        id: "limpeza",
        nome: "Limpeza de disco",
        icone: "🧹",
        descricao: "Remove temporários e caches.",
        status: Status::Planejado,
    },
    ModuloInfo {
        id: "renomeador",
        nome: "Renomeador em lote",
        icone: "✏️",
        descricao: "Renomeia vários arquivos com regras.",
        status: Status::Planejado,
    },
    ModuloInfo {
        id: "monitor",
        nome: "Monitor do sistema",
        icone: "📈",
        descricao: "CPU, memória, disco e processos.",
        status: Status::Planejado,
    },
];

#[tauri::command]
pub fn modulos_listar() -> Vec<ModuloInfo> {
    MODULOS.to_vec()
}
