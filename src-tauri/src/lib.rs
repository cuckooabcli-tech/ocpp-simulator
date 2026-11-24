mod commands;
mod state;

use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // rustls 0.23 不再自动选择加密后端，未安装时首次 wss:// 握手会 panic。
    // 必须在任何 TLS 连接建立之前装好，否则连不上任何 https/wss 端点。
    let _ = rustls::crypto::ring::default_provider().install_default();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_fs::init())
        .manage(AppState::new())
        .setup(|app| {
            let st = app.state::<AppState>();
            st.bind(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::create_session,
            commands::start_session,
            commands::stop_session,
            commands::get_frames,
            commands::get_actions,
            commands::send_cp_call,
            commands::send_csms_call,
            commands::self_check,
            commands::build_report,
            commands::app_version,
            commands::clear_frames,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
