//! Tauri commands：前端通过这些接口控制本地会话。
//! 异步任务里通过 AppHandle.state::<AppState>() 访问共享状态，不用裸全局指针。

use crate::state::{next_seq, run_local_csms, run_virtual_cp, AppState, SessionInfo, SessionState};
use ocpp_core::{
    build_call, build_cp_payload, build_csms_payload, cp_actions, csms_actions, new_message_id,
    redact::redact_value, Frame, Fuel,
};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateResult { pub info: SessionInfo }

#[tauri::command]
pub fn create_session(
    app: AppHandle,
    mode: String,
    version: String,
    cp_id: String,
    port: u16,
    csms_url: String,
    auth_user: String,
    auth_pass: String,
    fuel_patch: Option<Value>,
) -> Result<CreateResult, String> {
    let id = format!("s-{}", next_seq());
    let mut fuel = Fuel::default();
    fuel.cp_id = cp_id.clone();
    if let Some(p) = fuel_patch { fuel.apply(&p); }

    let url = csms_url.trim().to_string();
    if mode == "cp" && url.is_empty() {
        return Err("请填写 CSMS 地址（ws:// 或 wss://）".into());
    }
    let user = auth_user.trim().to_string();
    // 用户名或密码任一非空即视为要认证，允许只填密码的部署方式
    let has_auth = !user.is_empty() || !auth_pass.is_empty();

    let info = SessionInfo {
        id: id.clone(), port, version: version.clone(), mode: mode.clone(),
        cp_id,
        connected: false, connected_cp: None,
        csms_url: if url.is_empty() { None } else { Some(url) },
        auth_user: if has_auth { Some(user) } else { None },
    };
    let sess = SessionState {
        info: info.clone(), frames: vec![], seen: vec![], next_tx: 1, fuel, tx: None,
        auth_pass: if has_auth { Some(auth_pass) } else { None },
    };
    let st = app.state::<AppState>();
    st.sessions.lock().unwrap().insert(id, sess);
    Ok(CreateResult { info })
}

#[tauri::command]
pub fn start_session(app: AppHandle, id: String) -> Result<(), String> {
    let st = app.state::<AppState>();
    let (mode, port) = {
        let sessions = st.sessions.lock().unwrap();
        let s = sessions.get(&id).ok_or("会话不存在")?;
        (s.info.mode.clone(), s.info.port)
    };
    // 连接是异步的，失败必须回写到日志与状态栏，否则用户填错地址只会看到「未启动」
    tauri::async_runtime::spawn(async move {
        let result = if mode == "csms" {
            run_local_csms(app.clone(), id.clone(), port).await
        } else {
            run_virtual_cp(app.clone(), id.clone()).await
        };
        if let Err(e) = result {
            let st = app.state::<AppState>();
            crate::state::sys_note(&st, &id, format!("启动失败: {}", e));
            if let Some(s) = st.sessions.lock().unwrap().get_mut(&id) {
                s.info.connected = false;
            }
            st.emit_status(&id);
        }
    });
    Ok(())
}

#[tauri::command]
pub fn stop_session(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut sessions = state.sessions.lock().unwrap();
    if let Some(s) = sessions.get_mut(&id) {
        if let Some(tx) = &s.tx { let _ = tx.send(tokio_tungstenite::tungstenite::Message::Close(None)); }
        s.tx = None;
        s.info.connected = false;
        s.push_sys("会话已停止");
    }
    drop(sessions);
    let _ = app;
    Ok(())
}

#[tauri::command]
pub fn get_frames(state: State<'_, AppState>, id: String) -> Result<Vec<Frame>, String> {
    let sessions = state.sessions.lock().unwrap();
    Ok(sessions.get(&id).map(|s| s.frames.clone()).unwrap_or_default())
}

#[tauri::command]
pub fn get_actions(version: String) -> Result<Value, String> {
    Ok(json!({ "cp": cp_actions(&version), "csms": csms_actions(&version) }))
}

/// 虚拟桩模式：主动发一条 CALL（冒烟测试与手动指令）
#[tauri::command]
pub fn send_cp_call(app: AppHandle, id: String, key: String) -> Result<(), String> {
    let st = app.state::<AppState>();
    let (version, payload, mid, action, raw) = {
        let sessions = st.sessions.lock().unwrap();
        let s = sessions.get(&id).ok_or("会话不存在")?;
        let p = build_cp_payload(&s.info.version, &key, &s.fuel);
        let m = new_message_id();
        let a = if key.starts_with("TransactionEvent:") { "TransactionEvent" } else { &key };
        (s.info.version.clone(), p, m, a.to_string(), String::new())
    };
    // 先把出站帧记入日志，再异步发出
    let raw_final = build_call(&mid, &action, payload.clone());
    {
        let mut sessions = st.sessions.lock().unwrap();
        if let Some(s) = sessions.get_mut(&id) {
            s.frames.push(out_frame(next_seq(), mid.clone(), action.clone(), payload));
        }
    }
    st.emit_frames(&id);
    let tx = {
        let sessions = st.sessions.lock().unwrap();
        sessions.get(&id).and_then(|s| s.tx.clone())
    };
    if let Some(tx) = tx {
        let _ = tx.send(tokio_tungstenite::tungstenite::Message::Text(raw_final));
    }
    let _ = (version, raw);
    Ok(())
}

/// 本地 CSMS 模式：向已连接的桩下发一条 CALL
#[tauri::command]
pub fn send_csms_call(app: AppHandle, id: String, key: String) -> Result<(), String> {
    let st = app.state::<AppState>();
    let (payload, mid, raw) = {
        let sessions = st.sessions.lock().unwrap();
        let s = sessions.get(&id).ok_or("会话不存在")?;
        let p = build_csms_payload(&s.info.version, &key, &s.fuel);
        let m = new_message_id();
        (p.clone(), m.clone(), build_call(&m, &key, p))
    };
    {
        let mut sessions = st.sessions.lock().unwrap();
        if let Some(s) = sessions.get_mut(&id) {
            s.frames.push(out_frame(next_seq(), mid, key.clone(), payload));
        }
    }
    st.emit_frames(&id);
    let tx = {
        let sessions = st.sessions.lock().unwrap();
        sessions.get(&id).and_then(|s| s.tx.clone())
    };
    let tx = tx.ok_or("没有已连接的充电桩")?;
    tx.send(tokio_tungstenite::tungstenite::Message::Text(raw)).map_err(|e| e.to_string())?;
    Ok(())
}

fn out_frame(seq: u64, id: String, action: String, payload: Value) -> Frame {
    Frame {
        seq, ts: chrono::Utc::now().to_rfc3339(), dir: "out".into(),
        frame_type: Some(2), id: Some(id), action: Some(action),
        payload: Some(payload), error: None, note: None,
    }
}

#[tauri::command]
pub fn self_check(state: State<'_, AppState>, id: String) -> Result<Value, String> {
    let sessions = state.sessions.lock().unwrap();
    let s = sessions.get(&id).ok_or("会话不存在")?;
    let expected = ocpp_core::self_check_actions(&s.info.version);
    Ok(Value::Array(expected.iter().map(|a| json!({
        "action": a, "seen": s.seen.iter().any(|x| x == a),
    })).collect()))
}

/// 生成脱敏诊断报告（本地，不联网）
#[tauri::command]
pub fn build_report(state: State<'_, AppState>, id: String, note: String) -> Result<String, String> {
    let sessions = state.sessions.lock().unwrap();
    let s = sessions.get(&id).ok_or("会话不存在")?;
    let frames: Vec<Value> = s.frames.iter()
        .map(|f| redact_value(&serde_json::to_value(f).unwrap())).collect();
    let err_count = s.frames.iter().filter(|f| f.frame_type == Some(4)).count();
    let hint = if err_count == 0 { "未观察到 CALLERROR".to_string() }
        else { format!("观察到 {} 条 CALLERROR，优先检查首条错误码", err_count) };
    Ok(serde_json::to_string_pretty(&json!({
        "tool": "LinkChargeHub OCPP Simulator",
        "version": env!("CARGO_PKG_VERSION"),
        "session": { "mode": s.info.mode, "protocol": s.info.version, "cpId": s.info.cp_id, "port": s.info.port },
        "note": note,
        "frames": frames,
        "hint": hint,
    })).unwrap())
}

#[tauri::command]
pub fn app_version() -> Result<String, String> { Ok(env!("CARGO_PKG_VERSION").to_string()) }

/// 前端首帧提交后调用：把隐藏的主窗口显示出来。
///
/// 窗口在 tauri.conf.json 里是 `visible: false`，创建到首帧之间 WebView2 还在初始化，
/// 这时显示窗口只能看到空白（浅色主题白屏、系统深色主题黑屏）。
/// 由前端在 React 提交后主动调用本命令，把「能看见的时间」压缩到内容已就绪之后。
#[tauri::command]
pub fn window_ready(window: tauri::WebviewWindow) -> Result<(), String> {
    window.show().map_err(|e| e.to_string())?;
    // 首次启动时 Windows 可能把新窗口压在其它窗口下面，显式提到前台。
    let _ = window.set_focus();
    Ok(())
}

#[tauri::command]
pub fn clear_frames(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut sessions = state.sessions.lock().unwrap();
    if let Some(s) = sessions.get_mut(&id) { s.frames.clear(); }
    Ok(())
}
