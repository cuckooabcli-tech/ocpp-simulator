//! 会话状态与本地 WebSocket 服务。
//! 一条会话 = 一个本地模拟 CSMS（或一条到外部 CSMS 的虚拟桩连接）。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use futures_util::{SinkExt, StreamExt};
use ocpp_core::{build_result, parse, respond_as_csms, respond_as_cp, Frame, ParsedFrame, Fuel};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::{
    accept_hdr_async, connect_async,
    tungstenite::{
        client::IntoClientRequest,
        handshake::server::{ErrorResponse, Request as WsRequest, Response as WsResponse},
        http::HeaderValue,
        Message,
    },
};

pub static SEQ: AtomicU64 = AtomicU64::new(0);
pub fn next_seq() -> u64 { SEQ.fetch_add(1, Ordering::Relaxed) }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub port: u16,
    pub version: String,
    pub mode: String,
    pub cp_id: String,
    pub connected: bool,
    pub connected_cp: Option<String>,
    /// 虚拟桩模式要连的 CSMS 地址；本地模拟 CSMS 模式下为 None。
    pub csms_url: Option<String>,
    /// 认证用户名（仅回传用户名，密码留在 Rust 侧）。
    pub auth_user: Option<String>,
}

pub struct SessionState {
    pub info: SessionInfo,
    pub frames: Vec<Frame>,
    pub seen: Vec<String>,
    pub next_tx: u32,
    pub fuel: Fuel,
    pub tx: Option<mpsc::UnboundedSender<Message>>,
    /// 握手用的 Basic Auth 密码，不回传前端。
    pub auth_pass: Option<String>,
}

impl SessionState {
    pub fn push(&mut self, dir: &str, frame_type: Option<u8>, id: Option<String>,
                action: Option<String>, payload: Option<Value>, error: Option<Value>, note: Option<String>) {
        self.frames.push(Frame {
            seq: next_seq(), ts: chrono::Utc::now().to_rfc3339(),
            dir: dir.into(), frame_type, id, action, payload, error, note,
        });
    }
    pub fn push_sys(&mut self, note: impl Into<String>) {
        self.push("sys", None, None, None, None, None, Some(note.into()));
    }
}

pub struct AppState {
    pub sessions: Mutex<HashMap<String, SessionState>>,
    /// 应用句柄，在 setup 阶段注入，供任意位置推送事件
    pub handle: Mutex<Option<AppHandle>>,
}

impl AppState {
    pub fn new() -> Self {
        AppState { sessions: Mutex::new(HashMap::new()), handle: Mutex::new(None) }
    }
    pub fn bind(&self, app: AppHandle) { *self.handle.lock().unwrap() = Some(app); }

    pub fn emit_frames(&self, id: &str) {
        let guard = self.handle.lock().unwrap();
        let Some(app) = guard.as_ref() else { return };
        let sessions = self.sessions.lock().unwrap();
        if let Some(s) = sessions.get(id) {
            let _ = app.emit("frames-updated", json!({ "sessionId": id, "frames": s.frames }));
        }
    }
    pub fn emit_status(&self, id: &str) {
        let guard = self.handle.lock().unwrap();
        let Some(app) = guard.as_ref() else { return };
        let sessions = self.sessions.lock().unwrap();
        if let Some(s) = sessions.get(id) {
            let _ = app.emit("session-updated", json!({ "sessionId": id, "info": s.info }));
        }
    }
}

pub(crate) fn sys_note(st: &AppState, id: &str, note: String) {
    let mut sessions = st.sessions.lock().unwrap();
    if let Some(s) = sessions.get_mut(id) { s.push_sys(note); }
    drop(sessions);
    st.emit_frames(id);
}

/// 在 127.0.0.1 起 WebSocket 服务当模拟 CSMS。
/// 真实桩的 CSMS 地址填 ws://127.0.0.1:<port>/<cpId> 即可连入。
pub async fn run_local_csms(app: AppHandle, id: String, port: u16) -> Result<(), String> {
    let st = app.state::<AppState>();
    let listener = TcpListener::bind(format!("127.0.0.1:{}", port)).await
        .map_err(|e| format!("端口 {} 绑定失败: {}", port, e))?;
    sys_note(&st, &id, format!("本地 CSMS 已监听 127.0.0.1:{}", port));

    loop {
        let (stream, _) = match listener.accept().await {
            Ok(v) => v,
            Err(e) => { sys_note(&st, &id, format!("接入失败: {}", e)); continue; }
        };
        // 桩在握手时会声明子协议（Sec-WebSocket-Protocol: ocpp1.6 / ocpp2.0.1）。
        // accept_async 不会把这个头回声给客户端，而按 RFC 6455 客户端有权因此判定握手失败 ——
        // 实测 Node 内置 WebSocket 直接报 "Server did not respond with sent protocols"，
        // 一部分真实桩同样会在这里断开，表现成"桩连不上本地 CSMS"。
        // 所以改成 accept_hdr_async：客户端声明了 OCPP 子协议，就原样回一个。
        let ws = match accept_hdr_async(stream, |req: &WsRequest, mut res: WsResponse| {
            let offered = req
                .headers()
                .get_all("sec-websocket-protocol")
                .iter()
                .filter_map(|v| v.to_str().ok())
                .flat_map(|v| v.split(','))
                .map(str::trim)
                .filter(|s| !s.is_empty());
            for proto in offered {
                let lower = proto.to_ascii_lowercase();
                if lower == "ocpp1.6" || lower == "ocpp2.0.1" || lower == "ocpp2.1" {
                    if let Ok(hv) = HeaderValue::from_str(proto) {
                        res.headers_mut().insert("sec-websocket-protocol", hv);
                    }
                    break;
                }
            }
            // 没声明子协议（多数手工调试脚本）就什么都不回，与原来的行为一致
            Ok::<WsResponse, ErrorResponse>(res)
        })
        .await
        {
            Ok(ws) => ws,
            Err(e) => { sys_note(&st, &id, format!("握手失败: {}", e)); continue; }
        };
        let (mut sink, mut source) = ws.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<Message>();

        {
            let mut sessions = st.sessions.lock().unwrap();
            if let Some(s) = sessions.get_mut(&id) {
                s.tx = Some(tx.clone());
                s.info.connected = true;
                s.info.connected_cp = Some(s.info.cp_id.clone());
                s.push_sys("充电桩已连接");
            }
        }
        st.emit_status(&id);
        st.emit_frames(&id);

        let out_handle = tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                if sink.send(msg).await.is_err() { break; }
            }
        });

        loop {
            let msg = match source.next().await {
                Some(Ok(Message::Text(t))) => t,
                Some(Ok(Message::Ping(p))) => { let _ = tx.send(Message::Pong(p)); continue; }
                Some(Ok(_)) => continue,
                Some(Err(e)) => { sys_note(&st, &id, format!("连接中断: {}", e)); break; }
                None => { sys_note(&st, &id, "充电桩断开连接".into()); break; }
            };

            let (version, next_tx) = {
                let sessions = st.sessions.lock().unwrap();
                sessions.get(&id).map(|s| (s.info.version.clone(), s.next_tx)).unwrap_or_else(|| ("1.6".into(), 1))
            };

            match parse(&msg) {
                ParsedFrame::Call { id: mid, action, payload } => {
                    let res = respond_as_csms(&version, &action, &payload, next_tx);
                    let reply = if let Some(e) = &res.error {
                        ocpp_core::build_error(&mid, e["code"].as_str().unwrap_or("GenericError"), e["description"].as_str().unwrap_or(""))
                    } else {
                        build_result(&mid, res.payload.clone().unwrap_or_else(|| json!({})))
                    };
                    {
                        let mut sessions = st.sessions.lock().unwrap();
                        if let Some(s) = sessions.get_mut(&id) {
                            s.push("in", Some(2), Some(mid.clone()), Some(action.clone()), Some(payload), None, None);
                            if !s.seen.contains(&action) { s.seen.push(action.clone()); }
                            s.next_tx += 1;
                            s.push("out", Some(3), Some(mid.clone()), None,
                                   res.payload.clone(), res.error.clone(), None);
                        }
                    }
                    let _ = tx.send(Message::Text(reply));
                    st.emit_frames(&id);
                }
                ParsedFrame::Result { id: mid, payload } => {
                    let mut sessions = st.sessions.lock().unwrap();
                    if let Some(s) = sessions.get_mut(&id) { s.push("in", Some(3), Some(mid), None, Some(payload), None, None); }
                    drop(sessions);
                    st.emit_frames(&id);
                }
                ParsedFrame::Error { id: mid, code, description, details } => {
                    let mut sessions = st.sessions.lock().unwrap();
                    if let Some(s) = sessions.get_mut(&id) {
                        s.push("in", Some(4), Some(mid), None, Some(details),
                               Some(json!({"code":code,"description":description})), None);
                    }
                    drop(sessions);
                    st.emit_frames(&id);
                }
                ParsedFrame::Invalid(reason) => {
                    sys_note(&st, &id, format!("非法帧: {}", reason));
                }
            }
        }
        out_handle.abort();
        {
            let mut sessions = st.sessions.lock().unwrap();
            if let Some(s) = sessions.get_mut(&id) { s.tx = None; s.info.connected = false; s.info.connected_cp = None; }
        }
        st.emit_status(&id);
    }
}

/// 虚拟桩模式：连接外部 CSMS，接收指令并应答。
pub async fn run_virtual_cp(app: AppHandle, id: String) -> Result<(), String> {
    let st = app.state::<AppState>();
    let (url, version, auth) = {
        let sessions = st.sessions.lock().unwrap();
        let s = sessions.get(&id).ok_or("会话不存在")?;
        let auth = s.info.auth_user.clone().map(|u| (u, s.auth_pass.clone().unwrap_or_default()));
        (s.info.csms_url.clone().unwrap_or_default(), s.info.version.clone(), auth)
    };
    if url.trim().is_empty() {
        return Err("请先填写 CSMS 地址（ws:// 或 wss://）".into());
    }

    // 浏览器的 WebSocket API 不能自定义请求头，桌面版可以在这里带上认证，
    // 这样 SteVe 那类启用了 Basic Auth 的 OCPP 端点才能连上。
    let req = ws_handshake_request(&url, auth.as_ref().map(|(u, p)| (u.as_str(), p.as_str())))?;

    let (ws, _) = connect_async(req).await
        .map_err(|e| format!("连接 CSMS 失败: {}", e))?;
    sys_note(&st, &id, format!("已连接 {}", url));
    if auth.is_some() {
        sys_note(&st, &id, "已随握手请求发送 Basic 认证头".into());
    }
    let (mut sink, mut source) = ws.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    {
        let mut sessions = st.sessions.lock().unwrap();
        if let Some(s) = sessions.get_mut(&id) { s.tx = Some(tx); s.info.connected = true; }
    }
    st.emit_status(&id);

    let out_handle = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if sink.send(msg).await.is_err() { break; }
        }
    });

    // 主动发 BootNotification
    {
        let payload = ocpp_core::build_cp_payload(&version, "BootNotification", &Fuel::default());
        let mid = new_msg_id();
        let raw = ocpp_core::build_call(&mid, "BootNotification", payload.clone());
        let mut sessions = st.sessions.lock().unwrap();
        if let Some(s) = sessions.get_mut(&id) {
            s.push("out", Some(2), Some(mid), Some("BootNotification".into()), Some(payload), None, None);
        }
        drop(sessions);
        let tx = { st.sessions.lock().unwrap().get(&id).and_then(|s| s.tx.clone()) };
        if let Some(tx) = tx { let _ = tx.send(Message::Text(raw)); }
        st.emit_frames(&id);
    }

    loop {
        let msg = match source.next().await {
            Some(Ok(Message::Text(t))) => t,
            Some(Ok(_)) => continue,
            Some(Err(e)) => { sys_note(&st, &id, format!("连接中断: {}", e)); break; }
            None => { sys_note(&st, &id, "CSMS 关闭连接".into()); break; }
        };
        let (v, next_tx) = {
            let sessions = st.sessions.lock().unwrap();
            sessions.get(&id).map(|s| (s.info.version.clone(), s.next_tx)).unwrap_or_else(|| ("1.6".into(), 1))
        };
        match parse(&msg) {
            ParsedFrame::Call { id: mid, action, payload } => {
                let (res, side) = respond_as_cp(&v, &action, &payload, next_tx);
                let reply = if let Some(e) = &res.error {
                    ocpp_core::build_error(&mid, e["code"].as_str().unwrap_or("GenericError"), e["description"].as_str().unwrap_or(""))
                } else {
                    build_result(&mid, res.payload.clone().unwrap_or_else(|| json!({})))
                };
                {
                    let mut sessions = st.sessions.lock().unwrap();
                    if let Some(s) = sessions.get_mut(&id) {
                        s.push("in", Some(2), Some(mid.clone()), Some(action), Some(payload), None, None);
                        s.push("out", Some(3), Some(mid.clone()), None, res.payload.clone(), res.error.clone(), side);
                        s.next_tx += 1;
                    }
                }
                let tx = { st.sessions.lock().unwrap().get(&id).and_then(|s| s.tx.clone()) };
                if let Some(tx) = tx { let _ = tx.send(Message::Text(reply)); }
                st.emit_frames(&id);
            }
            _ => {}
        }
    }
    out_handle.abort();
    {
        let mut sessions = st.sessions.lock().unwrap();
        if let Some(s) = sessions.get_mut(&id) { s.tx = None; s.info.connected = false; }
    }
    st.emit_status(&id);
    Ok(())
}

fn new_msg_id() -> String { ocpp_core::new_message_id() }

/// 构造虚拟桩连 CSMS 的握手请求：校验 URL，有认证信息时附加 `Authorization: Basic ...`。
pub(crate) fn ws_handshake_request(
    url: &str,
    auth: Option<(&str, &str)>,
) -> Result<tokio_tungstenite::tungstenite::http::Request<()>, String> {
    // tungstenite 会接受相对 URI，缺 scheme 时要在这里拦住，否则用户只会看到连接超时
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("ws://") && !lower.starts_with("wss://") {
        return Err("CSMS 地址必须以 ws:// 或 wss:// 开头".into());
    }
    let mut req = trimmed.into_client_request().map_err(|e| format!("CSMS 地址无效: {}", e))?;
    if let Some((user, pass)) = auth {
        let value = ocpp_core::basic_auth_value(user, pass);
        let hv = HeaderValue::from_str(&value)
            .map_err(|_| "认证信息包含无法编码的字符".to_string())?;
        req.headers_mut().insert("Authorization", hv);
    }
    Ok(req)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex as StdMutex};
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

    /// 起一个本地 WS 端点，返回它收到的 Authorization 头，用于验证握手真的带了认证。
    async fn capture_auth(received: Arc<StdMutex<Option<String>>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let _ = tokio_tungstenite::accept_hdr_async(stream, move |req: &Request, resp: Response| {
                let v = req.headers().get("authorization").map(|h| h.to_str().unwrap_or("").to_string());
                *received.lock().unwrap() = v;
                Ok(resp)
            })
            .await;
        });
        url
    }

    #[tokio::test]
    async fn handshake_sends_basic_auth_header() {
        let received = Arc::new(StdMutex::new(None));
        let url = capture_auth(received.clone()).await;

        let req = ws_handshake_request(&url, Some(("alice", "s3cret"))).unwrap();
        let client = tokio::spawn(async move { connect_async(req).await });

        let _ = client.await.unwrap();
        for _ in 0..50 {
            if received.lock().unwrap().is_some() { break; }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert_eq!(
            received.lock().unwrap().as_deref(),
            Some("Basic YWxpY2U6czNjcmV0")
        );
    }

    #[tokio::test]
    async fn handshake_without_auth_omits_header() {
        let received = Arc::new(StdMutex::new(None));
        let url = capture_auth(received.clone()).await;

        let req = ws_handshake_request(&url, None).unwrap();
        let client = tokio::spawn(async move { connect_async(req).await });
        let _ = client.await.unwrap();

        assert!(received.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn url_without_ws_scheme_is_rejected() {
        // tungstenite 自身会接受相对 URI，必须由我们拦住
        assert!(ws_handshake_request("not-a-url", None).is_err());
        assert!(ws_handshake_request("https://example.com/ocpp", None).is_err());
        assert!(ws_handshake_request("wss://example.com/ocpp", None).is_ok());
    }
}
