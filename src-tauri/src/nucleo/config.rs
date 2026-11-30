//! Configurações do hub em JSON (%APPDATA%\com.hub.utilitarios\config.json).

use serde_json::{Map, Value};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

fn caminho(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("config.json"))
}

fn ler(app: &AppHandle) -> Result<Map<String, Value>, String> {
    let p = caminho(app)?;
    match std::fs::read_to_string(&p) {
        Ok(txt) => Ok(serde_json::from_str::<Value>(&txt)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// Devolve o valor de uma chave (ou null).
#[tauri::command]
pub fn config_obter(app: AppHandle, chave: String) -> Result<Value, String> {
    Ok(ler(&app)?.get(&chave).cloned().unwrap_or(Value::Null))
}

/// Grava uma chave, escrevendo o arquivo de forma atômica (temp + rename).
#[tauri::command]
pub fn config_definir(app: AppHandle, chave: String, valor: Value) -> Result<(), String> {
    let mut mapa = ler(&app)?;
    mapa.insert(chave, valor);
    let p = caminho(&app)?;
    let tmp = p.with_extension("json.tmp");
    let txt = serde_json::to_string_pretty(&Value::Object(mapa)).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, txt).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}
