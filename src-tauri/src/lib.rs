pub mod backup;
pub mod config;
pub mod logs;
pub mod monitor;
pub mod process;

use backup::DbParams;
use config::Issue;
use logs::LogLine;
use monitor::{ProcStats, Sampler};
use process::ServerProcess;
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use tauri::State;

struct AppState {
    server: Mutex<ServerProcess>,
    sampler: Mutex<Sampler>,
}

#[derive(Serialize)]
struct Status {
    running: bool,
    pid: Option<u32>,
    stats: Option<ProcStats>,
}

fn lock<'a, T>(m: &'a Mutex<T>) -> Result<std::sync::MutexGuard<'a, T>, String> {
    m.lock().map_err(|_| "internal state is poisoned".to_string())
}

#[tauri::command]
fn start_server(state: State<AppState>, exe: String, cwd: String, args: String) -> Result<u32, String> {
    lock(&state.server)?.start(&exe, &cwd, &args)
}

#[tauri::command]
fn stop_server(state: State<AppState>) -> Result<(), String> {
    lock(&state.server)?.stop()
}

#[tauri::command]
fn server_status(state: State<AppState>) -> Result<Status, String> {
    let pid = lock(&state.server)?.pid();
    let stats = match pid {
        Some(p) => lock(&state.sampler)?.sample(p),
        None => None,
    };
    Ok(Status { running: pid.is_some(), pid, stats })
}

#[tauri::command]
fn get_logs(state: State<AppState>, filter: String, since_id: u64) -> Result<Vec<LogLine>, String> {
    let server = lock(&state.server)?;
    let logs = lock(&server.logs)?;
    Ok(logs.query(&filter, since_id, 2000))
}

#[tauri::command]
fn clear_logs(state: State<AppState>) -> Result<(), String> {
    let server = lock(&state.server)?;
    lock(&server.logs)?.clear();
    Ok(())
}

#[tauri::command]
fn read_config(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))
}

#[tauri::command]
fn validate_config(text: String) -> Vec<Issue> {
    config::validate(&text)
}

/// Refuses to write a config that has errors, so a typo cannot brick the server.
#[tauri::command]
fn save_config(path: String, text: String) -> Result<Vec<Issue>, String> {
    let issues = config::validate(&text);
    if config::has_errors(&issues) {
        return Err("config has errors, not saved".into());
    }
    std::fs::write(&path, text).map_err(|e| format!("cannot write {path}: {e}"))?;
    Ok(issues)
}

#[tauri::command]
fn backup_db(mysqldump: String, params: DbParams, out_dir: String) -> Result<String, String> {
    backup::run_backup(&mysqldump, &params, Path::new(&out_dir)).map(|p| p.display().to_string())
}

#[tauri::command]
fn restore_db(mysql: String, params: DbParams, dump_file: String) -> Result<(), String> {
    backup::run_restore(&mysql, &params, Path::new(&dump_file))
}

pub fn run() {
    tauri::Builder::default()
        .manage(AppState {
            server: Mutex::new(ServerProcess::new(10_000)),
            sampler: Mutex::new(Sampler::new()),
        })
        .invoke_handler(tauri::generate_handler![
            start_server,
            stop_server,
            server_status,
            get_logs,
            clear_logs,
            read_config,
            validate_config,
            save_config,
            backup_db,
            restore_db
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
