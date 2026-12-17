//! Sentez Code masaüstü uygulaması: ince bir Tauri katmanı.
//! Tüm iş mantığı `sentez-core` içindeki `Engine`'dedir; burada yalnızca komutlar ve olay köprüsü vardır.

use sentez_core::engine::{self, Emit, Engine};
use serde_json::Value;
use std::sync::Arc;
use tauri::{Emitter, Manager, State};

struct App(Engine);

type R<T> = Result<T, String>;

#[tauri::command]
async fn get_config(app: State<'_, App>) -> R<Value> {
    Ok(app.0.config())
}

#[tauri::command]
async fn save_config(app: State<'_, App>, cfg: Value) -> R<Value> {
    app.0.set_config(cfg)
}

#[tauri::command]
async fn set_mode(app: State<'_, App>, mode: String) -> R<()> {
    app.0.set_mode(&mode)
}

#[tauri::command]
async fn list_models() -> R<Value> {
    Ok(Engine::models())
}

#[tauri::command]
async fn new_session(app: State<'_, App>, cwd: String) -> R<Value> {
    app.0.new_session(&cwd)
}

#[tauri::command]
async fn list_sessions(app: State<'_, App>) -> R<Vec<Value>> {
    Ok(app.0.sessions())
}

#[tauri::command]
async fn open_session(app: State<'_, App>, id: String) -> R<Value> {
    app.0.open_session(&id)
}

#[tauri::command]
async fn delete_session(app: State<'_, App>, id: String) -> R<()> {
    app.0.delete_session(&id);
    Ok(())
}

#[tauri::command]
async fn rename_session(app: State<'_, App>, id: String, title: String) -> R<()> {
    app.0.rename_session(&id, &title);
    Ok(())
}

#[tauri::command]
async fn set_cwd(app: State<'_, App>, id: String, cwd: String) -> R<Value> {
    app.0.set_cwd(&id, &cwd)
}

#[tauri::command]
async fn send_message(app: State<'_, App>, id: String, text: String) -> R<()> {
    app.0.send(&id, text)
}

#[tauri::command]
async fn stop_agent(app: State<'_, App>, id: String) -> R<bool> {
    Ok(app.0.stop(&id))
}

#[tauri::command]
async fn reply_permission(app: State<'_, App>, sid: String, id: String, decision: String) -> R<()> {
    app.0.reply_permission(&sid, &id, &decision)
}

#[tauri::command]
async fn list_dir(path: String) -> R<Value> {
    engine::list_dir(&path)
}

#[tauri::command]
async fn read_text(path: String) -> R<Value> {
    engine::read_text(&path)
}

#[tauri::command]
async fn home_dir() -> R<String> {
    Ok(engine::home_dir())
}

#[tauri::command]
async fn git_status(cwd: String) -> R<Value> {
    Ok(engine::git_status(&cwd))
}

#[tauri::command]
async fn git_diff(cwd: String, path: String) -> R<String> {
    Ok(engine::git_diff(&cwd, &path))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let emit: Emit = Arc::new(move |v: Value| {
                let _ = handle.emit("agent-event", v);
            });
            app.manage(App(Engine::new(emit)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            set_mode,
            list_models,
            new_session,
            list_sessions,
            open_session,
            delete_session,
            rename_session,
            set_cwd,
            send_message,
            stop_agent,
            reply_permission,
            list_dir,
            read_text,
            home_dir,
            git_status,
            git_diff,
        ])
        .run(tauri::generate_context!())
        .expect("Sentez Code başlatılamadı");
}
