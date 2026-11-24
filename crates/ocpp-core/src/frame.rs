//! OCPP-J 帧：CALL / CALLRESULT / CALLERROR 的解析与构造。
//! 纯数据，无 IO，供本地 CSMS 与虚拟桩共用。

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type OcppVersion = String;

pub const V16: &str = "1.6";
pub const V201: &str = "2.0.1";

pub fn subprotocol(v: &str) -> &'static str {
    if v == V201 { "ocpp2.0.1" } else { "ocpp1.6" }
}

/// 一条日志帧。dir: in / out / sys；type: 2=CALL 3=CALLRESULT 4=CALLERROR。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub seq: u64,
    pub ts: String,
    pub dir: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_type: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Frame {
    pub fn sys(seq: u64, note: impl Into<String>) -> Self {
        Frame {
            seq,
            ts: chrono::Utc::now().to_rfc3339(),
            dir: "sys".into(),
            frame_type: None,
            id: None,
            action: None,
            payload: None,
            error: None,
            note: Some(note.into()),
        }
    }
}

#[derive(Debug, Clone)]
pub enum ParsedFrame {
    Call { id: String, action: String, payload: Value },
    Result { id: String, payload: Value },
    Error { id: String, code: String, description: String, details: Value },
    Invalid(String),
}

pub fn parse(raw: &str) -> ParsedFrame {
    let v: Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(_) => return ParsedFrame::Invalid("invalid_json".into()),
    };
    let arr = match v.as_array() {
        Some(a) if a.len() >= 3 => a,
        _ => return ParsedFrame::Invalid("not_ocpp_j_array".into()),
    };
    let t = arr[0].as_u64().unwrap_or(0);
    let id = arr[1].as_str().unwrap_or("").to_string();
    match t {
        2 => {
            let action = arr[2].as_str().unwrap_or("").to_string();
            if action.is_empty() {
                ParsedFrame::Invalid("missing_action".into())
            } else {
                ParsedFrame::Call {
                    id,
                    action,
                    payload: arr.get(3).cloned().unwrap_or_else(|| serde_json::json!({})),
                }
            }
        }
        3 => ParsedFrame::Result {
            id,
            payload: arr.get(2).cloned().unwrap_or_else(|| serde_json::json!({})),
        },
        4 => ParsedFrame::Error {
            id,
            code: arr[2].as_str().unwrap_or("GenericError").to_string(),
            description: arr[3].as_str().unwrap_or("").to_string(),
            details: arr.get(4).cloned().unwrap_or_else(|| serde_json::json!({})),
        },
        _ => ParsedFrame::Invalid("unknown_message_type".into()),
    }
}

pub fn build_call(id: &str, action: &str, payload: Value) -> String {
    serde_json::json!([2, id, action, payload]).to_string()
}

pub fn build_result(id: &str, payload: Value) -> String {
    serde_json::json!([3, id, payload]).to_string()
}

pub fn build_error(id: &str, code: &str, description: &str) -> String {
    serde_json::json!([4, id, code, description, {}]).to_string()
}

/// 短消息 ID：时间戳(36 进制) + 自增计数。
pub fn new_message_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed) % 100_000;
    format!("{}{:03}", chrono::Utc::now().timestamp_millis(), n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_call() {
        let raw = r#"[2,"abc","BootNotification",{"chargePointVendor":"X"}]"#;
        match parse(raw) {
            ParsedFrame::Call { id, action, payload } => {
                assert_eq!(id, "abc");
                assert_eq!(action, "BootNotification");
                assert_eq!(payload["chargePointVendor"], "X");
            }
            _ => panic!("expected CALL"),
        }
    }

    #[test]
    fn parse_error() {
        let raw = r#"[4,"abc","NotImplemented","nope",{}]"#;
        match parse(raw) {
            ParsedFrame::Error { code, .. } => assert_eq!(code, "NotImplemented"),
            _ => panic!("expected CALLERROR"),
        }
    }

    #[test]
    fn roundtrip() {
        let raw = build_call("id1", "Heartbeat", serde_json::json!({}));
        assert!(matches!(parse(&raw), ParsedFrame::Call { .. }));
    }
}
