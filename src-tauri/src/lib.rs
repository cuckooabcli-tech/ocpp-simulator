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

            // 兜底：主窗口在配置里是隐藏的，正常情况下由前端 React 首帧后调用
            // `window_ready` 显示。万一前端脚本报错、IPC 不通，窗口就会永远不出来，
            // 用户只会觉得"点了没反应"。这里给一个超时兜底，宁可慢一点也要能看见。
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(4000));
                if let Some(w) = handle.get_webview_window("main") {
                    if !w.is_visible().unwrap_or(true) {
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
            });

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
            commands::window_ready,
            commands::clear_frames,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
