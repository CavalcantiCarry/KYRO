mod modulos;
mod nucleo;

use modulos::tamanho_pastas::Resultados;
use nucleo::tarefas::{GerenciadorTarefas, Tarefas};
use std::sync::Arc;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let tarefas: Tarefas = Arc::new(GerenciadorTarefas::default());
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(tarefas)
        .manage(Arc::new(Resultados::default()))
        .invoke_handler(tauri::generate_handler![
            nucleo::tarefas::tarefa_cancelar,
            nucleo::tarefas::tarefa_pausar,
            nucleo::config::config_obter,
            nucleo::config::config_definir,
            nucleo::shell::unidades_listar,
            nucleo::shell::shell_abrir,
            nucleo::shell::shell_propriedades,
            modulos::modulos_listar,
            modulos::exemplo::exemplo_iniciar,
            modulos::instalador::instalador_catalogo,
            modulos::instalador::instalador_status,
            modulos::instalador::instalador_iniciar,
            modulos::tamanho_pastas::tamanho_pastas_iniciar,
            modulos::tamanho_pastas::tamanho_pastas_resumo,
            modulos::tamanho_pastas::tamanho_pastas_pasta,
            modulos::tamanho_pastas::tamanho_pastas_maiores,
            modulos::tamanho_pastas::tamanho_pastas_descartar,
            modulos::tamanho_pastas::tamanho_pastas_excluir,
            modulos::tamanho_pastas::tamanho_pastas_remover_da_lista,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o KYRO");
}
